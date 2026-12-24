mod identity;

pub use identity::{RDFS_PACK_ID, RDFS_RULE_SET};

#[cfg(feature = "query")]
pub(crate) const RDFS_RULES: &str = include_str!("rdfs/rules.srl");
pub static RDFS_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rdfs_pack.cbor"));
