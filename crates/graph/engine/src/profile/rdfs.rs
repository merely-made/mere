// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

mod identity;

pub use identity::{RDFS_PACK_ID, RDFS_RULE_SET};

/// The RDF Schema rules pack's canonical CBOR.
pub static RDFS_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rdfs_pack.cbor"));
