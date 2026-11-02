// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Wrappers that complete an endpoint lacking resume or notices, so it can
//! be served through the WIT calls, which need both (D22). Each says what it
//! supplies; they compose: `Silent(NoResume(endpoint))`.

use chirograph::{
    CarrierNotice, EndpointDescriptor, IntentInvocation, IntentResult, ProjectionRequest,
    ProjectionSnapshot, ResourceChunkRequest, ResourceChunkResponse, ResourceRequest,
    ResourceResponse, ResumeReply, ResumeRequest,
};

use crate::{
    IntentSink, NoticeBell, PresentationSource, ProjectionCatalog, ProjectionNoticeSource,
    ProjectionSource, ResumableProjectionSource,
};

/// An endpoint that cannot resume: every resume is refused, and the client
/// takes a fresh snapshot instead.
pub struct NoResume<E>(pub E);

/// An endpoint that never raises a notice: its bell never rings.
pub struct Silent<E>(pub E, NoticeBell);

impl<E> Silent<E> {
    pub fn new(endpoint: E) -> Self {
        Self(endpoint, NoticeBell::rung())
    }
}

impl<E> ResumableProjectionSource for NoResume<E> {
    type Error = String;
    fn resume(&mut self, _: ResumeRequest) -> Result<ResumeReply, String> {
        Err("this endpoint does not support resume".into())
    }
}

impl<E> ProjectionNoticeSource for Silent<E> {
    type Error = String;
    fn poll_notice(&mut self) -> Result<Option<CarrierNotice>, String> {
        Ok(None)
    }
    fn notice_bell(&self) -> NoticeBell {
        self.1.clone()
    }
}

/// Forward the rest of the endpoint traits through a wrapper's first field.
macro_rules! forward {
    ($wrapper:ident) => {
        impl<E: ProjectionCatalog> ProjectionCatalog for $wrapper<E> {
            fn describe(&self) -> EndpointDescriptor {
                self.0.describe()
            }
        }

        impl<E: ProjectionSource> ProjectionSource for $wrapper<E> {
            type Error = E::Error;
            fn snapshot(&mut self, request: ProjectionRequest) -> Result<ProjectionSnapshot, E::Error> {
                self.0.snapshot(request)
            }
        }

        impl<E: PresentationSource> PresentationSource for $wrapper<E> {
            type Error = E::Error;
            fn resource(&mut self, request: ResourceRequest) -> Result<ResourceResponse, E::Error> {
                self.0.resource(request)
            }
            fn resource_chunk(
                &mut self,
                request: ResourceChunkRequest,
            ) -> Result<ResourceChunkResponse, E::Error> {
                self.0.resource_chunk(request)
            }
        }

        impl<E: IntentSink> IntentSink for $wrapper<E> {
            type Error = E::Error;
            fn invoke(&mut self, intent: IntentInvocation) -> Result<IntentResult, E::Error> {
                self.0.invoke(intent)
            }
        }
    };
}

forward!(NoResume);
forward!(Silent);

impl<E: ProjectionNoticeSource> ProjectionNoticeSource for NoResume<E> {
    type Error = E::Error;
    fn poll_notice(&mut self) -> Result<Option<CarrierNotice>, E::Error> {
        self.0.poll_notice()
    }
    fn notice_bell(&self) -> NoticeBell {
        self.0.notice_bell()
    }
}

impl<E: ResumableProjectionSource> ResumableProjectionSource for Silent<E> {
    type Error = E::Error;
    fn resume(&mut self, request: ResumeRequest) -> Result<ResumeReply, E::Error> {
        self.0.resume(request)
    }
}
