//! RDFa's [processor graph](https://www.w3.org/TR/rdfa-core/#processor-status).

use oxrdf::vocab::{rdf, xsd};
use oxrdf::{BlankNode, GraphName, Literal, NamedNode, Quad, Term};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::acquire::page_claims::{ClaimIssue, PageClaimDiagnostic, Syntax};

/// What reading the RDFa of a page has reported, as statements of RDFa's own vocabulary.
#[must_use]
pub fn processor_graph(diagnostics: &[PageClaimDiagnostic], read_at: OffsetDateTime) -> Vec<Quad> {
    let date = read_at.format(&Rfc3339).unwrap_or_default();
    let mut quads = Vec::new();
    for issue in diagnostics {
        if issue.syntax != Syntax::Rdfa {
            continue;
        }
        let class = match issue.issue {
            ClaimIssue::Error => "Error",
            ClaimIssue::UnresolvedTerm => "UnresolvedTerm",
            ClaimIssue::UnresolvedPrefix => "UnresolvedCURIE",
            ClaimIssue::PrefixRedefinition => "PrefixRedefinition",
        };
        let node = BlankNode::new_unchecked(format!("page_rdfa_issue_{}", quads.len() / 3));
        let mut state = |predicate: NamedNode, object: Term| {
            let graph = GraphName::DefaultGraph;
            quads.push(Quad::new(node.clone(), predicate, object, graph));
        };
        let class = NamedNode::new_unchecked(format!("http://www.w3.org/ns/rdfa#{class}"));
        let about = Literal::new_simple_literal(&issue.message);
        let at = Literal::new_typed_literal(&date, xsd::DATE_TIME);
        let terms =
            |name: &str| NamedNode::new_unchecked(format!("http://purl.org/dc/terms/{name}"));
        state(rdf::TYPE.into_owned(), class.into());
        state(terms("description"), about.into());
        state(terms("date"), at.into());
    }
    quads
}
