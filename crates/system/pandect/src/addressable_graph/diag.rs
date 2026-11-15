// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! DROPPABLE (catalog assessment): phase timings for the bench.
use std::sync::Mutex;
use std::time::Instant;

/// Nanoseconds spent per phase since the last [`take`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Timings {
    pub snapshot: u128,
    pub reload: u128,
    pub records: u128,
    pub catalog_encode: u128,
    pub catalog_hash: u128,
    pub decide_head: u128,
    pub decide_rest: u128,
    pub read_catalog: u128,
    pub select: u128,
    pub materialize: u128,
    pub footprint_encode: u128,
}
static TIMINGS: Mutex<Timings> = Mutex::new(Timings {
    snapshot: 0,
    reload: 0,
    records: 0,
    catalog_encode: 0,
    catalog_hash: 0,
    decide_head: 0,
    decide_rest: 0,
    read_catalog: 0,
    select: 0,
    materialize: 0,
    footprint_encode: 0,
});
/// The timings so far, reset.
pub fn take() -> Timings {
    std::mem::take(&mut *TIMINGS.lock().unwrap_or_else(|e| e.into_inner()))
}
pub(super) fn add(at: Instant, field: fn(&mut Timings) -> &mut u128) {
    let elapsed = at.elapsed().as_nanos();
    *field(&mut TIMINGS.lock().unwrap_or_else(|e| e.into_inner())) += elapsed;
}
/// Whether `CATALOG_BREAK` names `part`: a control breaks that part on purpose.
pub(super) fn broken(part: &str) -> bool {
    std::env::var("CATALOG_BREAK").is_ok_and(|v| v == part)
}
/// `CATALOG_CHUNK_TARGET` when set, for the bench's sweep; else `default`.
pub(super) fn chunk_target(default: u32) -> u32 {
    static TARGET: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    TARGET
        .get_or_init(|| std::env::var("CATALOG_CHUNK_TARGET").ok()?.parse().ok())
        .unwrap_or(default)
}
