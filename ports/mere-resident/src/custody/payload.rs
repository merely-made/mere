// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Retained-content seal operations under stable custody/profile authority.
use crate::keeper::Keeper;
use ostiary::declaration::AppAuthority;
use castellan_client::custody::{CustodyAnswer, CustodyRefusal};
use castellan_client::custody_payload::PayloadRequest;
use personae::{PersonaId, ProfileId};
use std::path::PathBuf;

pub(crate) struct PayloadCustody {
    pub profile: ProfileId,
    pub persona: PersonaId,
    pub root: PathBuf,
}

pub(super) fn answer(
    keeper: &Keeper,
    authority: &AppAuthority,
    request: PayloadRequest,
) -> Result<CustodyAnswer, CustodyRefusal> {
    // Route admission alone does not authorize use of retained-content keys.
    // The scope is the one declared and granted (capability door D30, D31).
    let app_scope = authority.payload_scope()?;
    request.validate().map_err(super::refused)?;
    if let Some(expected) = request.custody_epoch.as_ref() {
        if keeper.host().custody_epoch()?.as_ref() != Some(expected) {
            return Err(super::refused(
                "retained-content custody generation changed",
            ));
        }
    }
    let binding = keeper.payload_custody().ok_or_else(|| {
        super::refused("retained-content custody has no configured wallet namespace")
    })?;
    if request.profile != binding.profile {
        return Err(super::refused("retained-content profile is not admitted"));
    }
    // The admitted application cannot use this operation to decrypt another
    // lane's wallet-sealed artifacts. This AAD binding is independent from the
    // immutable payload's canonical content identity.
    let scope = serde_json::to_vec(&(app_scope, &request.profile.0, &request.master))
        .map_err(super::failed)?;
    let result = keeper
        .host()
        .payload(&binding.root, binding.persona, request, scope)?;
    Ok(CustodyAnswer::Payload { result })
}
