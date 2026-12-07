// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Declared-lens D18 had a journal and a sync record the engine wrote before
//! L7 reopen with identical held assertions. Graphshell long-runs D82 turned
//! that around: each is an old form, refused by name and left as it is. The
//! fixtures stay as the old forms' samples.

mod support;

use std::path::Path;

use muniment::DirectoryBackend;
use pandect::{MereSessions, SessionError, SessionId};
use support::Surface;
use uuid::Uuid;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/l7");

#[derive(serde::Deserialize)]
struct Expected {
    session_id: Uuid,
}

fn expected() -> Expected {
    let text = std::fs::read(Path::new(FIXTURE).join("expected.json")).unwrap();
    serde_json::from_slice(&text).unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_dir(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// The old form a refusal names, from an error's text.
fn form(error: &str) -> Option<&str> {
    mere::model::old_form::form_in(error)
}

#[test]
fn a_journal_written_before_l7_is_refused_by_name() {
    pollster::block_on(async {
        let expected = expected();
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&Path::new(FIXTURE).join("session"), dir.path());
        let sessions = MereSessions::<DirectoryBackend, Surface>::new_with(
            DirectoryBackend::open(dir.path()).unwrap(),
        );
        let Err(SessionError::Corrupt(refused)) = sessions
            .open_with(SessionId::from_uuid(expected.session_id))
            .await
        else {
            panic!("a journal written before L7 is refused");
        };
        let entry = format!("sessions/{}/journal.jsonl/", expected.session_id);
        assert!(refused.starts_with(&entry), "{refused}");
        assert!(refused.ends_with("; it is left as it is"), "{refused}");
        assert_eq!(
            form(&refused),
            Some(mere::model::old_form::PREDICATE_TEXT),
            "{refused}"
        );
    });
}

#[cfg(feature = "personal-sync")]
#[test]
fn a_sync_record_written_before_l7_is_refused_by_name() {
    use pandect::personal_sync::PersonalGraphRecord;

    let bytes = std::fs::read(Path::new(FIXTURE).join("sync_record.cbor")).unwrap();
    let error = p2panda_core::cbor::decode_cbor_strict::<PersonalGraphRecord, _>(&bytes[..])
        .expect_err("the old record is refused")
        .to_string();
    assert!(form(&error).is_some(), "{error}");
}
