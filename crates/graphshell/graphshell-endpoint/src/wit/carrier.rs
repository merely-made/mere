// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A chirograph `Carrier` over the WIT calls.

use std::collections::BTreeMap;

use chirograph::{
    CapabilityProfile, Carrier, CarrierError, CarrierNotice, CarrierRequestBody,
    CarrierResponseBody, EndpointDescriptor, IntentResult, ProjectionSession, ProjectionSnapshot,
    ProtocolVersion, ResourceChunkResponse, ResourceResponse, ResumeReply, Revision, SceneEpoch,
    SessionOpen, SessionOpened, SessionStatus,
};

use super::{Failure, IntentCall, Notice, ProjectionAsk, payload};

/// Why a call returned no answer: the provider declined it, or the channel
/// is gone.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    Refused(Failure),
    Disconnected(String),
}

impl From<Failure> for Fault {
    fn from(f: Failure) -> Self {
        Fault::Refused(f)
    }
}

impl From<Fault> for CarrierError {
    fn from(f: Fault) -> Self {
        match f {
            // A lapse reaches the client as its status (D20).
            Fault::Refused(Failure::Revoked) => CarrierError::Lapsed(SessionStatus::Revoked),
            Fault::Refused(Failure::Expired) => CarrierError::Lapsed(SessionStatus::Expired),
            Fault::Refused(f) => CarrierError::Refused(format!("{f:?}")),
            Fault::Disconnected(m) => CarrierError::Disconnected(m),
        }
    }
}

/// The WIT interface's calls, through some binding: the generated client
/// natively, or a component's imports. `Session` is the binding's resource;
/// [`SessionCalls::close`] drops it.
pub trait SessionCalls {
    type Session;
    fn discover(&mut self) -> Result<Vec<u8>, Fault>;
    fn open(&mut self, request: Vec<u8>) -> Result<(Self::Session, Vec<u8>), Fault>;
    fn snapshot(&mut self, s: &Self::Session, ask: Vec<u8>) -> Result<Vec<u8>, Fault>;
    fn fetch(&mut self, s: &Self::Session, address: Vec<u8>) -> Result<Vec<u8>, Fault>;
    fn chunk(
        &mut self,
        s: &Self::Session,
        address: Vec<u8>,
        offset: u64,
        length: u32,
    ) -> Result<Vec<u8>, Fault>;
    fn resume(&mut self, s: &Self::Session, epoch: u64, revision: u64) -> Result<Vec<u8>, Fault>;
    fn intent(&mut self, s: &Self::Session, call: Vec<u8>) -> Result<Vec<u8>, Fault>;
    fn suspend(&mut self, s: &Self::Session) -> Result<(), Fault>;
    fn take_notice(&mut self, s: &Self::Session) -> Result<Option<Notice>, Fault>;
    fn wait_notice(&mut self, s: &Self::Session) -> Result<Notice, Fault>;
    /// Wait on several sessions at once: the index of the one that rang.
    fn wait_any(&mut self, sessions: &[&Self::Session]) -> Result<(u32, Notice), Fault>;
    fn close(&mut self, s: Self::Session) -> Result<(), Fault>;
}

/// A `Carrier` over [`SessionCalls`], holding one resource per opened
/// session (D22). It fills chirograph's session field from the resource and
/// refuses a request or reply naming a session it has not opened (D15).
///
/// An Open naming no offer takes the id its admission minted, and only one
/// such session is held. An Open naming an offer takes that offer's id. On a
/// local channel ([`WitCarrier::local`]), which serves several offers, a
/// snapshot of an advertised offer not yet open opens it first.
///
/// A `revoked` or `expired` failure is [`CarrierError::Lapsed`] (D20); one
/// met where it cannot be returned, in `take_notice`, is kept and returned
/// by the next call.
pub struct WitCarrier<C: SessionCalls> {
    calls: C,
    sessions: BTreeMap<ProjectionSession, C::Session>,
    /// The offers a snapshot may open; `None` where Opens are explicit.
    offers: Option<Vec<ProjectionSession>>,
    capabilities: CapabilityProfile,
    lapsed: Option<SessionStatus>,
}

impl<C: SessionCalls> WitCarrier<C> {
    /// A carrier whose sessions come from explicit Opens, as on an admitted
    /// channel.
    pub fn new(calls: C) -> Self {
        Self {
            calls,
            sessions: BTreeMap::new(),
            offers: None,
            capabilities: CapabilityProfile::default(),
            lapsed: None,
        }
    }

    /// A carrier for a local channel: a snapshot of a discovered offer opens
    /// it with `capabilities` if it is not yet open (D22).
    pub fn local(calls: C, capabilities: CapabilityProfile) -> Self {
        Self {
            offers: Some(Vec::new()),
            capabilities,
            ..Self::new(calls)
        }
    }

    /// The binding beneath.
    pub fn calls(&self) -> &C {
        &self.calls
    }

    pub fn calls_mut(&mut self) -> &mut C {
        &mut self.calls
    }

    /// Call through `session`'s resource, refusing one not opened here.
    fn call<R>(
        &mut self,
        session: &ProjectionSession,
        f: impl FnOnce(&mut C, &C::Session) -> Result<R, Fault>,
    ) -> Result<R, CarrierError> {
        let s = self.sessions.get(session).ok_or_else(|| {
            CarrierError::Refused(format!("session {} is not this carrier's", session.0))
        })?;
        Ok(f(&mut self.calls, s)?)
    }

    fn open(&mut self, open: SessionOpen) -> Result<SessionOpened, CarrierError> {
        let taken = match &open.offer {
            Some(id) => self.sessions.contains_key(id),
            None => !self.sessions.is_empty(),
        };
        if taken {
            return Err(CarrierError::Refused("a session is already open".into()));
        }
        let offer = open.offer.clone();
        let (session, opened) = self.calls.open(encode(&open)?)?;
        // One admission mints one id, which every offer carries; a named
        // offer keeps its own.
        let opened = decode::<SessionOpened>(&opened).and_then(|opened| {
            let id = offer.or_else(|| {
                opened
                    .descriptor
                    .projections
                    .first()
                    .map(|o| o.request.session.clone())
            });
            id.map(|id| (id, opened))
                .ok_or_else(|| CarrierError::Refused("the opened session offers nothing".into()))
        });
        match opened {
            Ok((id, opened)) => {
                self.sessions.insert(id, session);
                Ok(opened)
            },
            Err(e) => {
                let _ = self.calls.close(session);
                Err(e)
            },
        }
    }

    /// On a local channel, open `session` if it is a discovered offer not
    /// yet open.
    fn ensure(&mut self, session: &ProjectionSession) -> Result<(), CarrierError> {
        let wanted = self
            .offers
            .as_ref()
            .is_some_and(|offers| offers.contains(session));
        if !wanted || self.sessions.contains_key(session) {
            return Ok(());
        }
        self.open(SessionOpen {
            version: ProtocolVersion::V1,
            capabilities: self.capabilities.clone(),
            offer: Some(session.clone()),
        })
        .map(|_| ())
    }

    fn notice(session: &ProjectionSession, n: Notice) -> CarrierNotice {
        CarrierNotice {
            session: session.clone(),
            epoch: SceneEpoch(n.epoch),
            revision: Revision(n.revision),
        }
    }
}

fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, CarrierError> {
    payload::decode(bytes).map_err(|f| Fault::Refused(f).into())
}

fn encode<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, CarrierError> {
    payload::encode(value).map_err(|f| Fault::Refused(f).into())
}

impl<C: SessionCalls> Carrier for WitCarrier<C> {
    fn request(&mut self, body: CarrierRequestBody) -> Result<CarrierResponseBody, CarrierError> {
        if let Some(status) = self.lapsed.take() {
            return Err(CarrierError::Lapsed(status));
        }
        use CarrierRequestBody as Q;
        use CarrierResponseBody as A;
        Ok(match body {
            Q::Discover => {
                let descriptor = decode::<EndpointDescriptor>(&self.calls.discover()?)?;
                if let Some(offers) = &mut self.offers {
                    *offers = descriptor
                        .projections
                        .iter()
                        .map(|o| o.request.session.clone())
                        .collect();
                }
                A::Descriptor(descriptor)
            },
            Q::Open(open) => A::Opened(Box::new(self.open(*open)?)),
            Q::Snapshot(request) => {
                self.ensure(&request.session)?;
                let id = request.session;
                let ask = encode(&ProjectionAsk {
                    version: request.version,
                    score: request.score,
                })?;
                let snapshot: ProjectionSnapshot =
                    decode(&self.call(&id, |c, s| c.snapshot(s, ask))?)?;
                if snapshot.session != id {
                    return Err(CarrierError::Refused(format!(
                        "session {} is not this carrier's {}",
                        snapshot.session.0, id.0
                    )));
                }
                A::Snapshot(Box::new(snapshot))
            },
            Q::Resource(request) => {
                let address = encode(&request.resource)?;
                let bytes = self.call(&request.session, |c, s| c.fetch(s, address))?;
                A::Resource(decode::<ResourceResponse>(&bytes)?)
            },
            Q::ResourceChunk(request) => {
                let address = encode(&request.resource)?;
                let (offset, length) = (request.offset, request.length);
                let bytes =
                    self.call(&request.session, |c, s| c.chunk(s, address, offset, length))?;
                A::ResourceChunk(Box::new(decode::<ResourceChunkResponse>(&bytes)?))
            },
            Q::Resume(request) => {
                let (epoch, revision) = (request.epoch.0, request.revision.0);
                let bytes = self.call(&request.session, |c, s| c.resume(s, epoch, revision))?;
                A::Resume(decode::<ResumeReply>(&bytes)?)
            },
            Q::Intent(intent) => {
                let session = intent.session.clone();
                // Refuse another session's intent before encoding it.
                self.call(&session, |_, _| Ok(()))?;
                let call = encode(&IntentCall {
                    target: intent.target,
                    observed_epoch: intent.observed_epoch,
                    observed_revision: intent.observed_revision,
                    intent: intent.intent,
                    payload: intent.payload,
                })?;
                A::Intent(decode::<IntentResult>(
                    &self.call(&session, |c, s| c.intent(s, call))?,
                )?)
            },
            // The session plane names no session: it acts on every one held.
            Q::Suspend => {
                if self.sessions.is_empty() {
                    return Err(CarrierError::Refused("no session is open".into()));
                }
                for s in self.sessions.values() {
                    self.calls.suspend(s)?;
                }
                A::Suspended
            },
            Q::Close => {
                if self.sessions.is_empty() {
                    return Err(CarrierError::Refused("no session is open".into()));
                }
                self.shutdown()?;
                A::Closed
            },
        })
    }

    fn take_notice(&mut self) -> Option<CarrierNotice> {
        for (id, s) in &self.sessions {
            match self.calls.take_notice(s) {
                Ok(Some(n)) => return Some(Self::notice(id, n)),
                Ok(None) => {},
                Err(fault) => {
                    self.lapsed = CarrierError::from(fault).lapse();
                    return None;
                },
            }
        }
        None
    }

    fn wait_for_notice(&mut self) -> Result<CarrierNotice, CarrierError> {
        if let Some(status) = self.lapsed.take() {
            return Err(CarrierError::Lapsed(status));
        }
        let (ids, held): (Vec<_>, Vec<_>) = self.sessions.iter().unzip();
        let (index, n) = match held.as_slice() {
            [] => return Err(CarrierError::Refused("no session is open".into())),
            [one] => (0, self.calls.wait_notice(one)?),
            many => self.calls.wait_any(many)?,
        };
        let id = ids
            .get(index as usize)
            .ok_or_else(|| CarrierError::Disconnected(format!("no session at index {index}")))?;
        Ok(Self::notice(id, n))
    }

    fn shutdown(&mut self) -> Result<(), CarrierError> {
        let mut result = Ok(());
        for (_, s) in std::mem::take(&mut self.sessions) {
            if let Err(e) = self.calls.close(s) {
                result = result.and(Err(e.into()));
            }
        }
        result
    }
}
