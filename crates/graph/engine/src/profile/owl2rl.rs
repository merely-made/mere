#[cfg(feature = "query")]
pub mod conclusions;
mod identity;

pub use identity::{OWL2_RL_PACK_ID, OWL2_RL_RULE_SET};

pub static OWL2_RL_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/owl2_rl_pack.cbor"));

pub const VIOLATES: &str = "https://mere.computer/packs/owl2-rl#violates";
