mod identity;

pub use identity::{RDFS_PACK_ID, RDFS_RULE_SET};

pub static RDFS_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rdfs_pack.cbor"));
