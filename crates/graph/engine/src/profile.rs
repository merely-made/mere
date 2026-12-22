pub mod core;
pub mod intern;
pub mod lens;
pub mod load;
pub mod local;
pub mod owl2rl;
pub mod pack;
pub mod rdfs;
pub mod resolve;
pub mod vocab;

#[cfg(feature = "query")]
pub use load::{
    ActiveRuleSet, RuleShapeSelection, load_local_rule_shape_lens, load_local_rule_shape_selection,
    load_rule_shape_selection,
};

#[cfg(test)]
pub(crate) mod tests;
