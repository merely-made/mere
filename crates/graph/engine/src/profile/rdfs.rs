mod identity;

pub use identity::{RDFS_PACK_ID, RDFS_RULE_SET};

#[cfg(feature = "query")]
pub(crate) const RDFS_RULES: &str = include_str!("rdfs/rules.srl");
pub static RDFS_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rdfs_pack.cbor"));
/// The immutable earlier offer for saved lenses that select the 0.1 line.
pub static RDFS_PACK_01: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rdfs_01_pack.cbor"));
