// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The in-process carrier: an endpoint hosted where its host runs.
//!
//! The degenerate carrier, and the one that makes "an embeddable component"
//! and "a projectable remote surface" the same statement instead of competing
//! ones. A host that embeds an endpoint uses the same client, the same calls
//! and the same capability negotiation it would use across a process or a
//! network; only the transport goes away.
//!
//! ## It still serializes, on purpose
//!
//! Every call is the projection session's WIT call in wRPC encoding with its
//! CBOR payloads (capability door D22), handed straight to the generated
//! dispatcher on the same thread. Only the I/O is skipped. That costs a
//! local call one encode and one decode, and buys the guarantee that the
//! in-process path exercises the wire every other local channel carries.
//!
//! Skipping it would give the local case a private path that drifts from the
//! wire silently, and the drift surfaces as "works embedded, breaks
//! remotely": the most expensive place to discover it. A type that fails to
//! serialize is a bug on every carrier; this one just finds it first.
//!
//! ## Waiting blocks
//!
//! `wait_for_notice` blocks on the endpoint's [`crate::NoticeBell`], as on
//! every carrier. The wait runs on the caller's thread, so a host whose
//! notices are raised on that same thread calls `take_notice` instead.

use std::fmt::Display;
use std::io;

use chirograph::{CapabilityProfile, Carrier, CarrierError, CarrierNotice, CarrierRequestBody,
    CarrierResponseBody};
use script_wire::Transport;

use crate::wit::bindings::{Handler, dispatch};
use crate::wit::{Calls, ChannelGate, SessionGate, WitCarrier, WitServer};
use crate::{
    IntentSink, PresentationSource, ProjectionCatalog, ProjectionNoticeSource, ProjectionSource,
    ResumableProjectionSource,
};

/// A transport whose far end is a handler in this process.
pub struct Direct<H>(pub H);

impl<H: Handler> Transport for Direct<H> {
    fn call(&mut self, frame: Vec<u8>) -> io::Result<Vec<u8>> {
        dispatch(&mut self.0, &frame)
    }
}

/// An endpoint carried in the host's own process, behind `G`.
pub struct InProcessCarrier<E, G = ChannelGate>
where
    WitServer<E, G>: Handler,
{
    wire: WitCarrier<Calls<Direct<WitServer<E, G>>>>,
}

impl<E> InProcessCarrier<E, ChannelGate>
where
    E: ProjectionCatalog
        + ProjectionSource
        + PresentationSource
        + IntentSink
        + ResumableProjectionSource
        + ProjectionNoticeSource,
    <E as ProjectionSource>::Error: Display,
    <E as PresentationSource>::Error: Display,
    <E as IntentSink>::Error: Display,
    <E as ResumableProjectionSource>::Error: Display,
    <E as ProjectionNoticeSource>::Error: Display,
{
    /// Host `endpoint` behind a [`ChannelGate`]; its offers are opened with
    /// `capabilities` as they are first asked for.
    pub fn new(endpoint: E, capabilities: CapabilityProfile) -> Self {
        Self::with_gate(endpoint, ChannelGate, capabilities)
    }
}

impl<E, G> InProcessCarrier<E, G>
where
    E: ProjectionCatalog
        + ProjectionSource
        + PresentationSource
        + IntentSink
        + ResumableProjectionSource
        + ProjectionNoticeSource,
    <E as ProjectionSource>::Error: Display,
    <E as PresentationSource>::Error: Display,
    <E as IntentSink>::Error: Display,
    <E as ResumableProjectionSource>::Error: Display,
    <E as ProjectionNoticeSource>::Error: Display,
    G: SessionGate,
{
    pub fn with_gate(endpoint: E, gate: G, capabilities: CapabilityProfile) -> Self {
        let server = WitServer::new(endpoint, gate);
        Self {
            wire: WitCarrier::local(Calls::new(Direct(server)), capabilities),
        }
    }

    fn server(&self) -> &WitServer<E, G> {
        &self.wire.calls().0.0.0
    }

    fn server_mut(&mut self) -> &mut WitServer<E, G> {
        &mut self.wire.calls_mut().0.0.0
    }

    /// The hosted endpoint, for a caller that also drives it directly.
    pub fn endpoint(&self) -> &E {
        &self.server().endpoint
    }

    pub fn endpoint_mut(&mut self) -> &mut E {
        &mut self.server_mut().endpoint
    }

    pub fn gate(&self) -> &G {
        &self.server().gate
    }
}

impl<E, G> Carrier for InProcessCarrier<E, G>
where
    WitServer<E, G>: Handler,
{
    fn request(&mut self, body: CarrierRequestBody) -> Result<CarrierResponseBody, CarrierError> {
        self.wire.request(body)
    }

    fn take_notice(&mut self) -> Option<CarrierNotice> {
        self.wire.take_notice()
    }

    fn wait_for_notice(&mut self) -> Result<CarrierNotice, CarrierError> {
        self.wire.wait_for_notice()
    }

    fn shutdown(&mut self) -> Result<(), CarrierError> {
        self.wire.shutdown()
    }
}

impl<E, G> Drop for InProcessCarrier<E, G>
where
    WitServer<E, G>: Handler,
{
    /// Close what is open, so the gate hears every session end.
    fn drop(&mut self) {
        let _ = self.wire.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirograph::{
        CarrierNotice, EndpointDescriptor, IntentInvocation, IntentResult, PresentationCapability,
        ProjectionOffer, ProjectionRequest, ProjectionSession, ProjectionSnapshot,
        ProtocolVersion, ResourceRequest, ResourceResponse, Revision, SceneEpoch, SceneSnapshot,
    };
    use sceno::{Arrangement, InstanceId, Scene, Score, Spiral};

    use crate::{NoResume, NoticeBell};

    const SCENE: &str = "counting:scene";
    const OTHER: &str = "counting:other";

    /// The smallest endpoint with one offer, so the carrier is what is under
    /// test rather than any product's adapter. An intent raises a notice.
    #[derive(Default)]
    struct CountingEndpoint {
        describes: std::cell::Cell<usize>,
        notice: Option<CarrierNotice>,
        bell: NoticeBell,
    }

    fn score() -> Score {
        Score::new(Arrangement::Spiral(Spiral::default()))
    }

    impl ProjectionCatalog for CountingEndpoint {
        fn describe(&self) -> EndpointDescriptor {
            self.describes.set(self.describes.get() + 1);
            let offer = |id: &str| ProjectionOffer {
                label: id.into(),
                request: ProjectionRequest {
                    version: ProtocolVersion::V1,
                    session: ProjectionSession(id.into()),
                    score: score(),
                },
            };
            EndpointDescriptor {
                label: "counting".into(),
                projections: vec![offer(SCENE), offer(OTHER)],
            }
        }
    }

    impl ProjectionSource for CountingEndpoint {
        type Error = String;
        fn snapshot(&mut self, request: ProjectionRequest) -> Result<ProjectionSnapshot, String> {
            Ok(ProjectionSnapshot {
                version: request.version,
                session: request.session,
                scene: SceneSnapshot::from_dense(SceneEpoch(1), Revision(1), Scene::new())
                    .map_err(|e| format!("{e:?}"))?,
                presentation: Default::default(),
                cache_policy: Default::default(),
            })
        }
    }

    impl PresentationSource for CountingEndpoint {
        type Error = String;
        fn resource(&mut self, _: ResourceRequest) -> Result<ResourceResponse, String> {
            Err("no resources".into())
        }
    }

    impl IntentSink for CountingEndpoint {
        type Error = String;
        fn invoke(&mut self, intent: IntentInvocation) -> Result<IntentResult, String> {
            self.notice = Some(CarrierNotice {
                session: intent.session,
                epoch: SceneEpoch(1),
                revision: Revision(2),
            });
            self.bell.ring();
            Ok(IntentResult::Accepted)
        }
    }

    impl ProjectionNoticeSource for CountingEndpoint {
        type Error = String;
        fn poll_notice(&mut self) -> Result<Option<CarrierNotice>, String> {
            Ok(self.notice.take())
        }
        fn notice_bell(&self) -> NoticeBell {
            self.bell.clone()
        }
    }

    fn carrier() -> InProcessCarrier<NoResume<CountingEndpoint>> {
        InProcessCarrier::new(
            NoResume(CountingEndpoint::default()),
            CapabilityProfile::new([PresentationCapability::PortableCard]),
        )
    }

    fn mount(carrier: &mut InProcessCarrier<NoResume<CountingEndpoint>>) {
        mount_offer(carrier, SCENE);
    }

    fn mount_offer(carrier: &mut InProcessCarrier<NoResume<CountingEndpoint>>, id: &str) {
        carrier.request(CarrierRequestBody::Discover).unwrap();
        let reply = carrier
            .request(CarrierRequestBody::Snapshot(ProjectionRequest {
                version: ProtocolVersion::V1,
                session: ProjectionSession(id.into()),
                score: score(),
            }))
            .unwrap();
        assert!(matches!(reply, CarrierResponseBody::Snapshot(_)), "{reply:?}");
    }

    fn intent(id: &str) -> CarrierRequestBody {
        CarrierRequestBody::Intent(IntentInvocation {
            session: ProjectionSession(id.into()),
            target: InstanceId(0),
            observed_epoch: SceneEpoch(1),
            observed_revision: Revision(1),
            intent: "select".into(),
            payload: Vec::new(),
        })
    }

    #[test]
    fn a_request_reaches_the_endpoint_and_its_answer_comes_back() {
        let mut carrier = carrier();
        match carrier.request(CarrierRequestBody::Discover).unwrap() {
            CarrierResponseBody::Descriptor(descriptor) => {
                assert_eq!(descriptor.label, "counting");
            },
            other => panic!("expected a descriptor, got {other:?}"),
        }
        assert_eq!(carrier.endpoint().0.describes.get(), 1, "reached exactly once");
    }

    #[test]
    fn an_endpoint_failure_arrives_as_a_failure_not_a_panic() {
        let mut carrier = carrier();
        mount(&mut carrier);
        let error = carrier
            .request(CarrierRequestBody::Resource(ResourceRequest {
                session: ProjectionSession(SCENE.into()),
                resource: chirograph::ContentHash::of(b"absent"),
            }))
            .unwrap_err();
        assert!(error.message().contains("no resources"), "{error}");
        assert!(
            !error.is_disconnected(),
            "an endpoint saying no leaves the session intact"
        );
    }

    #[test]
    fn a_notice_is_delivered_once_and_a_wait_blocks_for_it() {
        let mut carrier = carrier();
        mount(&mut carrier);
        carrier.request(intent(SCENE)).unwrap();
        let notice = carrier.take_notice().expect("the intent raised a notice");
        assert_eq!(notice.session.0, SCENE);
        assert_eq!(carrier.take_notice(), None, "a notice is delivered once");
        carrier.request(intent(SCENE)).unwrap();
        assert_eq!(carrier.wait_for_notice().unwrap().revision, Revision(2));
    }

    /// Two offers on one channel are two sessions, and a wait covers both
    /// (wait-any): the notice comes back under the session that rang.
    #[test]
    fn a_wait_covers_every_open_session() {
        let mut carrier = carrier();
        mount_offer(&mut carrier, SCENE);
        mount_offer(&mut carrier, OTHER);
        assert_eq!(carrier.server().open_sessions(), 2);
        carrier.request(intent(OTHER)).unwrap();
        assert_eq!(carrier.wait_for_notice().unwrap().session.0, OTHER);
    }

    #[test]
    fn an_unoffered_session_is_refused_rather_than_opened() {
        let mut carrier = carrier();
        carrier.request(CarrierRequestBody::Discover).unwrap();
        let error = carrier
            .request(CarrierRequestBody::Snapshot(ProjectionRequest {
                version: ProtocolVersion::V1,
                session: ProjectionSession("elsewhere".into()),
                score: score(),
            }))
            .unwrap_err();
        assert!(error.message().contains("not this carrier's"), "{error}");
    }

    #[test]
    fn close_ends_every_session_the_carrier_opened() {
        let mut carrier = carrier();
        mount(&mut carrier);
        assert!(matches!(
            carrier.request(CarrierRequestBody::Close),
            Ok(CarrierResponseBody::Closed)
        ));
        assert_eq!(carrier.server().open_sessions(), 0);
    }
}
