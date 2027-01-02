//! The values that literals stand for, for the datatypes of RDF 1.2 and XSD 1.1.
//!
//! Two literals stand for the same value exactly when their [`Value`]s are equal. This is XSD's identity, and not its
//! equality: `0` and `-0` are two doubles, and one moment has a value for each time zone it is written in.

mod datatype;
mod json;
mod numbers;
mod samples;
#[cfg(test)]
mod tests;
mod text;
mod times;
mod xml;

use crate::dataset::LiteralParts;
use datatype::Family;
pub use datatype::{Datatype, Datatypes};
use oxrdf::BaseDirection;
#[cfg(feature = "query")]
pub(crate) use samples::samples;

/// What a literal stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Value(Value),
    /// The datatype does not have this text, so the literal stands for nothing.
    IllTyped,
    /// The datatype is not recognized, or the value is too large to be held.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Value {
    family: Family,
    /// Each value of a family has one text.
    text: String,
}

impl Value {
    fn new(family: Family, text: impl Into<String>) -> Self {
        let text = text.into();
        Self { family, text }
    }
}

impl Datatypes {
    /// The datatype of a literal that stands for one of its values, but for one that is too large to be held.
    pub fn of_unknown<'a>(self, literal: impl Into<LiteralParts<'a>>) -> Option<Datatype> {
        let literal = literal.into();
        let datatype = Datatype::from_iri(literal.datatype())?;
        (self.contains(datatype) && self.read(literal) == Reading::Unknown).then_some(datatype)
    }

    pub fn read<'a>(self, literal: impl Into<LiteralParts<'a>>) -> Reading {
        let literal = literal.into();
        let datatype = Datatype::from_iri(literal.datatype());
        let Some(datatype) = datatype.filter(|datatype| self.contains(*datatype)) else {
            return Reading::Unknown;
        };
        let Some(language) = literal.language() else {
            return datatype.read(literal.value());
        };
        let direction = match literal.direction() {
            None => "",
            Some(BaseDirection::Ltr) => "--ltr",
            Some(BaseDirection::Rtl) => "--rtl",
        };
        let language = language.to_ascii_lowercase();
        let text = format!("{language}{direction} {}", literal.value());
        Reading::Value(Value::new(datatype.family(), text))
    }
}
