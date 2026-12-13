// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;
#[test]
fn reservation_never_publishes_a_failed_write() {
    pollster::block_on(async {
        let mut db = MemoryBackend::default();
        let mut service = owner(&mut db);
        let req = request();
        let unrelated = Some((Some(Hash::of(b"external")), Hash::of(b"other revision")));
        assert!(
            service
                .prepare(req.clone(), &sample(), unrelated, |_, _| true)
                .await
                .is_err()
        );
        assert!(service.requests().await.unwrap().is_empty());
        let write = Some((Some(Hash::of(b"saved")), Hash::of(b"# draft\r\n")));
        service
            .prepare(req.clone(), &sample(), write, |_, _| true)
            .await
            .unwrap();
        service.quota = 1;
        assert!(service.reserve_save(req.id).await.is_err());
        service.quota = 1 << 28;
        let root = service.reserve_save(req.id).await.unwrap();
        assert_eq!(service.reserve_save(req.id).await.unwrap(), root);
        let mut gate = Gate::default();
        assert!(service.complete(req.id, &mut gate).await.is_err());
        assert_eq!(
            service.written(req.id, false).await.unwrap(),
            State::Cancelled
        );
        assert!(service.complete(req.id, &mut gate).await.is_err());
        assert!(gate.events.is_empty());
        assert_eq!(
            eidetic::custody::holds::charged_bytes(service.store, service.scope)
                .await
                .unwrap(),
            0
        );
    })
}
