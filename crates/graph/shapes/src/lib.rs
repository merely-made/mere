//! What the checks of data against shapes share, be the shapes in SHACL or in ShEx.

use std::cmp::Ordering;

use oxrdf::{NamedOrBlankNode, Term};

pub mod circles;
mod data;
pub mod links;
pub mod parts;
mod read;
mod rows;
mod sorted;
mod watch;

pub use data::{Checked, Data, Datatype, Value, concrete};
pub use read::{IndexedGraph, QueryScope};
pub use rows::{Loaded, Remembered};
pub use sorted::{once, sort};
pub use watch::{Ticks, Watch};

/// The graph of a dataset that is checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphSelector {
    Default,
    Named(NamedOrBlankNode),
    Union,
}

/// The order of nodes in a report: by kind, and then by text.
pub fn order(a: &Term, b: &Term) -> Ordering {
    let kind = |term: &Term| match term {
        Term::NamedNode(_) => 0,
        Term::BlankNode(_) => 1,
        Term::Literal(_) => 2,
        Term::Triple(_) => 3,
    };
    let by_text = || a.to_string().cmp(&b.to_string());
    match (a, b) {
        (Term::NamedNode(a), Term::NamedNode(b)) => a.cmp(b),
        (Term::BlankNode(a), Term::BlankNode(b)) => a.as_str().cmp(b.as_str()),
        (Term::Literal(a), Term::Literal(b)) => a.value().cmp(b.value()).then_with(by_text),
        (Term::Triple(_), Term::Triple(_)) => by_text(),
        _ => kind(a).cmp(&kind(b)),
    }
}
