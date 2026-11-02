// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! An endpoint in a child process, over its standard streams.
//!
//! The child's stdin and stdout carry the projection session's WIT calls in
//! script-wire's stream framing (capability door D21, D22), the same calls
//! every local channel carries. Inherited pipes prove no principal, so the
//! child serves behind a [`ChannelGate`] unless its host supplies another
//! gate: an Open is admitted only for an offer the endpoint advertises.
//!
//! The child writes nothing else to stdout; a stray line there breaks the
//! stream, as it always did.

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::ffi::OsStr;
    use std::fmt::Display;
    use std::io::{self, Read, Write};
    use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

    use chirograph::{
        CapabilityProfile, Carrier, CarrierError, CarrierNotice, CarrierRequestBody,
        CarrierResponseBody,
    };
    use script_wire::stream;

    use crate::wit::{Calls, ChannelGate, MAX_FRAME, SessionGate, WitCarrier, WitServer};
    use crate::{
        IntentSink, PresentationSource, ProjectionCatalog, ProjectionNoticeSource,
        ProjectionSource, ResumableProjectionSource,
    };

    /// Serve `endpoint` behind `gate` on `reader` and `writer` until the host
    /// hangs up, then close every session the host opened.
    pub fn serve<E, G>(endpoint: E, gate: G, reader: impl Read, writer: impl Write) -> io::Result<()>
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
        let mut server = WitServer::new(endpoint, gate);
        crate::wit::serve(&mut server, stream::Server::new(reader, writer, MAX_FRAME))
    }

    /// Serve `endpoint` on this process's stdin and stdout behind a
    /// [`ChannelGate`]: what a child endpoint's `main` calls.
    pub fn serve_process<E>(endpoint: E) -> io::Result<()>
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
        serve(endpoint, ChannelGate, io::stdin().lock(), io::stdout().lock())
    }

    type Wire = WitCarrier<Calls<stream::Client<ChildStdout, ChildStdin>>>;

    /// A host's carrier to one endpoint child process.
    pub struct ChildCarrier {
        child: Child,
        wire: Option<Wire>,
    }

    impl ChildCarrier {
        /// Start the endpoint. Its offers are opened with `capabilities` as
        /// they are first asked for.
        pub fn spawn(
            program: impl AsRef<OsStr>,
            args: impl IntoIterator<Item = impl AsRef<OsStr>>,
            capabilities: CapabilityProfile,
        ) -> io::Result<Self> {
            let mut child = Command::new(program)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()?;
            let input = child
                .stdin
                .take()
                .ok_or_else(|| io::Error::other("endpoint stdin was not piped"))?;
            let output = child
                .stdout
                .take()
                .ok_or_else(|| io::Error::other("endpoint stdout was not piped"))?;
            let client = stream::Client::new(output, input, MAX_FRAME);
            Ok(Self {
                child,
                wire: Some(WitCarrier::local(Calls::new(client), capabilities)),
            })
        }

        fn wire(&mut self) -> Result<&mut Wire, CarrierError> {
            self.wire
                .as_mut()
                .ok_or_else(|| CarrierError::Disconnected("endpoint input is closed".into()))
        }

        /// Close every session, hang up, and wait for the child to exit.
        pub fn shutdown(mut self) -> Result<(), CarrierError> {
            Carrier::shutdown(&mut self)
        }
    }

    impl Carrier for ChildCarrier {
        fn request(
            &mut self,
            body: CarrierRequestBody,
        ) -> Result<CarrierResponseBody, CarrierError> {
            self.wire()?.request(body)
        }

        fn take_notice(&mut self) -> Option<CarrierNotice> {
            self.wire.as_mut()?.take_notice()
        }

        fn wait_for_notice(&mut self) -> Result<CarrierNotice, CarrierError> {
            self.wire()?.wait_for_notice()
        }

        /// Close the sessions, then drop the child's stdin so it ends. A
        /// second call reports the already-reaped child, which a caller
        /// closing twice deserves to hear about.
        fn shutdown(&mut self) -> Result<(), CarrierError> {
            let closed = match self.wire.take() {
                Some(mut wire) => wire.shutdown(),
                None => Ok(()),
            };
            let status = self.child.wait().map_err(|error| {
                CarrierError::Disconnected(format!("endpoint did not stop cleanly: {error}"))
            })?;
            closed?;
            if status.success() {
                Ok(())
            } else {
                Err(CarrierError::Disconnected(format!(
                    "endpoint exited with status {status}"
                )))
            }
        }
    }

    impl Drop for ChildCarrier {
        fn drop(&mut self) {
            if let Some(mut wire) = self.wire.take() {
                let _ = wire.shutdown();
            }
            let _ = self.child.wait();
        }
    }

    #[cfg(all(test, feature = "wit-testkit"))]
    mod tests {
        use std::io;

        use chirograph::{
            CapabilityProfile, Carrier, CarrierRequestBody, CarrierResponseBody,
            PresentationCapability, ProjectionRequest, ProtocolVersion,
        };
        use sceno::{Arrangement, Score, Spiral};
        use script_wire::stream;

        use super::serve;
        use crate::wit::testkit::FixtureEndpoint;
        use crate::wit::{Calls, ChannelGate, MAX_FRAME, WitCarrier};

        type Pipes = stream::Client<io::PipeReader, io::PipeWriter>;

        /// The stdio server over a pipe pair, as a child's streams would be.
        fn carrier() -> (WitCarrier<Calls<Pipes>>, std::thread::JoinHandle<io::Result<()>>) {
            let (server_rx, client_tx) = io::pipe().unwrap();
            let (client_rx, server_tx) = io::pipe().unwrap();
            let served = std::thread::spawn(move || {
                serve(FixtureEndpoint::default(), ChannelGate, server_rx, server_tx)
            });
            let client = stream::Client::new(client_rx, client_tx, MAX_FRAME);
            let carrier = WitCarrier::local(
                Calls::new(client),
                CapabilityProfile::new([PresentationCapability::PortableCard]),
            );
            (carrier, served)
        }

        fn snapshot(session: chirograph::ProjectionSession) -> CarrierRequestBody {
            CarrierRequestBody::Snapshot(ProjectionRequest {
                version: ProtocolVersion::V1,
                session,
                score: Score::new(Arrangement::Spiral(Spiral::default())),
            })
        }

        #[test]
        fn a_discovered_offer_opens_on_its_first_snapshot() {
            let (mut carrier, served) = carrier();
            let CarrierResponseBody::Descriptor(descriptor) =
                carrier.request(CarrierRequestBody::Discover).unwrap()
            else {
                panic!("discovery answers a descriptor");
            };
            let session = descriptor.projections[0].request.session.clone();
            let reply = carrier.request(snapshot(session.clone())).unwrap();
            assert!(
                matches!(&reply, CarrierResponseBody::Snapshot(s) if s.session == session),
                "{reply:?}"
            );
            assert!(matches!(
                carrier.request(CarrierRequestBody::Close),
                Ok(CarrierResponseBody::Closed)
            ));
            drop(carrier);
            served.join().unwrap().unwrap();
        }

        #[test]
        fn an_undiscovered_session_is_refused_not_opened() {
            let (mut carrier, served) = carrier();
            let reply = carrier.request(snapshot(chirograph::ProjectionSession("nobody".into())));
            assert!(
                reply
                    .as_ref()
                    .is_err_and(|e| e.message().contains("not this carrier's")),
                "{reply:?}"
            );
            drop(carrier);
            served.join().unwrap().unwrap();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
