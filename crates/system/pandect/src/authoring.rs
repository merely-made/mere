//! All-or-nothing statement changes for the common authoring protocol.
//!
//! A guest can nominate granted statements, not fabricate resource edits.
//! Keep the exact RDF terms and graph permissions here, including blank-node
//! identity and literal language/datatype. The host owns admission and calls
//! again at publication; this module owns representation and journal checks.

use std::collections::HashSet;
use std::fmt;
use std::hash::Hash;
use std::time::{SystemTime, UNIX_EPOCH};

use mere::ResourceGraph;
use mere::model::Author;
use mere::projection::resource_quads;
use mere::session::{ChangeEdits, ChangeSet, Left, SessionGraph};
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Quad};

use crate::graph_session::LegacyTransactionBackend;
use crate::{Applied, GraphSession, SessionId};

/// A batch with leftovers cannot report success for the representable subset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Stale,
    OutsideGrant,
    Invalid(String),
    Incomplete {
        statements: Vec<Left>,
        empty_graphs: Vec<NamedOrBlankNode>,
    },
    Session(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stale => f.write_str("the graph or resource revision changed"),
            Self::OutsideGrant => f.write_str("statement or graph operation not granted"),
            Self::Invalid(why) | Self::Session(why) => f.write_str(why),
            Self::Incomplete {
                statements,
                empty_graphs,
            } => {
                f.write_str("batch not applied")?;
                for row in statements {
                    write!(f, "; {}: {:?}", row.quad, row.reason)?;
                }
                for graph in empty_graphs {
                    write!(f, "; cannot store an empty graph: {graph}")?;
                }
                Ok(())
            },
        }
    }
}

impl std::error::Error for Refusal {}

/// Build a single default graph relation without accepting RDF syntax from the caller.
///
/// # Errors
/// Reject any IRI that cannot be represented as an RDF named node.
pub fn assertion(from_iri: &str, predicate: &str, to_iri: &str) -> Result<ChangeSet, Refusal> {
    let node = |s: &str| NamedNode::new(s.to_owned()).map_err(|e| Refusal::Invalid(e.to_string()));
    Ok(ChangeSet {
        asserted: vec![Quad::new(
            node(from_iri)?,
            node(predicate)?,
            node(to_iri)?,
            GraphName::DefaultGraph,
        )],
        ..ChangeSet::default()
    })
}

/// Authorize each direction independently. Recombining three individually
/// visible terms is not authority to assert a fourth statement.
fn within<T: Eq + Hash>(offered: &[T], selected: &[T]) -> Result<(), Refusal> {
    let mut remaining: HashSet<_> = offered.iter().collect();
    if selected.iter().all(|value| remaining.remove(value)) {
        Ok(())
    } else {
        Err(Refusal::OutsideGrant)
    }
}

fn graph_membership(resources: &ResourceGraph, proposed: &ChangeSet) -> Result<(), Refusal> {
    let created: HashSet<_> = proposed
        .graphs_created
        .iter()
        .cloned()
        .map(GraphName::from)
        .collect();
    let dropped: HashSet<_> = proposed
        .graphs_dropped
        .iter()
        .cloned()
        .map(GraphName::from)
        .collect();
    if !created.is_disjoint(&dropped)
        || proposed
            .asserted
            .iter()
            .any(|q| dropped.contains(&q.graph_name))
    {
        return Err(Refusal::Invalid("contradictory graph operations".into()));
    }
    // The resource store represents a graph by its members. Removing the
    // last member is also a graph deletion. Check even an implicit request.
    let touched: HashSet<_> = proposed
        .asserted
        .iter()
        .chain(&proposed.withdrawn)
        .map(|q| &q.graph_name)
        .filter(|g| **g != GraphName::DefaultGraph)
        .collect();
    if touched.is_empty() && created.is_empty() && dropped.is_empty() {
        return Ok(());
    }
    let withdrawn: HashSet<_> = proposed.withdrawn.iter().collect();
    let mut before = HashSet::new();
    let mut after = HashSet::new();
    for row in resource_quads(resources) {
        let name = &row.graph_name;
        if !touched.contains(name) && !created.contains(name) && !dropped.contains(name) {
            continue;
        }
        // These are projections of their named statements, not members
        // that survive independently after a withdrawal.
        if let NamedOrBlankNode::NamedNode(iri) = &row.subject
            && matches!(
                mere::reifier::statement_id_from_reifier(iri.as_str()),
                Ok(Some(_))
            )
        {
            continue;
        }
        before.insert(name.clone());
        if !withdrawn.contains(&row) {
            after.insert(name.clone());
        }
    }
    after.extend(
        proposed
            .asserted
            .iter()
            .map(|q| q.graph_name.clone())
            .filter(|g| *g != GraphName::DefaultGraph),
    );
    if before.difference(&after).any(|g| !dropped.contains(g))
        || after.difference(&before).any(|g| !created.contains(g))
    {
        return Err(Refusal::OutsideGrant);
    }
    if dropped
        .iter()
        .any(|g| !before.contains(g) || after.contains(g))
        || created.iter().any(|g| before.contains(g))
    {
        return Err(Refusal::Invalid(
            "graph already exists, absent, or still has members".into(),
        ));
    }
    Ok(())
}

/// Check a reviewed change against a live resource graph. Canvas hosts can
/// use this before their own journaled write. The returned deltas are a
/// candidate, not an application or storage receipt.
///
/// # Errors
/// Refuse stale, ungranted, duplicate, contradictory or partial batches.
pub fn checked_edits(
    resources: &ResourceGraph,
    expected_version: u64,
    author: &Author,
    allowed: &ChangeSet,
    proposed: &ChangeSet,
    at_ms: Option<u64>,
) -> Result<ChangeEdits, Refusal> {
    if expected_version != resources.version() {
        return Err(Refusal::Stale);
    }
    within(&allowed.asserted, &proposed.asserted)?;
    within(&allowed.withdrawn, &proposed.withdrawn)?;
    within(&allowed.graphs_created, &proposed.graphs_created)?;
    within(&allowed.graphs_dropped, &proposed.graphs_dropped)?;
    let asserted: HashSet<_> = proposed.asserted.iter().collect();
    if proposed.withdrawn.iter().any(|q| asserted.contains(q)) {
        return Err(Refusal::Invalid(
            "conflicting assertion and withdrawal".into(),
        ));
    }
    let edits = proposed.edits(resources, author, at_ms);
    if !edits.left.is_empty() || !edits.empty_graphs.is_empty() {
        return Err(Refusal::Incomplete {
            statements: edits.left,
            empty_graphs: edits.empty_graphs,
        });
    }
    graph_membership(resources, proposed)?;
    Ok(edits)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Base {
    pub session: SessionId,
    pub revision: u64,
    pub resources: u64,
}

/// This record never crosses the component boundary.
pub struct Statements {
    base: Base,
    author: Author,
    allowed: ChangeSet,
}

fn refused(e: impl fmt::Display) -> Refusal {
    Refusal::Session(e.to_string())
}

fn base<B: LegacyTransactionBackend, G: SessionGraph>(session: &GraphSession<B, G>) -> Base {
    Base {
        session: session.id(),
        revision: session.revision(),
        resources: session.graph().resources().version(),
    }
}

impl Statements {
    /// Capture independently authorized statements, never a whole graph by implication.
    ///
    /// # Errors
    /// Refuse an empty scope or a read-only session.
    pub fn capture<B: LegacyTransactionBackend, G: SessionGraph>(
        session: &GraphSession<B, G>,
        author: Author,
        allowed: ChangeSet,
    ) -> Result<Self, Refusal> {
        session.ensure_writable().map_err(refused)?;
        if allowed.is_empty() {
            return Err(Refusal::OutsideGrant);
        }
        Ok(Self {
            base: base(session),
            author,
            allowed,
        })
    }

    pub fn base(&self) -> Base {
        self.base
    }
    pub fn author(&self) -> &Author {
        &self.author
    }
    pub fn allowed(&self) -> &ChangeSet {
        &self.allowed
    }

    fn lower<B: LegacyTransactionBackend, G: SessionGraph>(
        &self,
        session: &GraphSession<B, G>,
        proposed: &ChangeSet,
        at: SystemTime,
    ) -> Result<Vec<G::Delta>, Refusal> {
        session.ensure_writable().map_err(refused)?;
        if self.base != base(session) {
            return Err(Refusal::Stale);
        }
        let ms = at.duration_since(UNIX_EPOCH).map_err(refused)?.as_millis();
        let checked = checked_edits(
            session.graph().resources(),
            self.base.resources,
            &self.author,
            &self.allowed,
            proposed,
            Some(u64::try_from(ms).map_err(refused)?),
        )?;
        Ok(checked.edits.into_iter().map(G::Delta::from).collect())
    }

    /// Run session validators and the replay check without changing the live journal.
    ///
    /// # Errors
    /// Return a stale base or any grant, statement or session refusal.
    pub fn check<B: LegacyTransactionBackend + Clone, G: SessionGraph>(
        &self,
        session: &GraphSession<B, G>,
        proposed: &ChangeSet,
        at: SystemTime,
    ) -> Result<(), Refusal> {
        let deltas = self.lower(session, proposed, at)?;
        session
            .detached_candidate()
            .apply_now(self.author.clone(), deltas)
            .map_err(refused)?;
        Ok(())
    }

    /// Apply a single journaled edit. The host still owns save and flush.
    ///
    /// # Errors
    /// Recheck the grant bounds, base, validators and journal replay.
    pub fn apply<B: LegacyTransactionBackend, G: SessionGraph>(
        &self,
        session: &mut GraphSession<B, G>,
        proposed: &ChangeSet,
        at: SystemTime,
    ) -> Result<Applied, Refusal> {
        let deltas = self.lower(session, proposed, at)?;
        session
            .apply_now(self.author.clone(), deltas)
            .map_err(refused)
    }

    /// Commit through the session transaction, including its stored head check.
    ///
    /// # Errors
    /// Return any grant, representation, validation or storage refusal.
    pub async fn transact<B: LegacyTransactionBackend + Clone, G: SessionGraph>(
        &self,
        session: &mut GraphSession<B, G>,
        proposed: &ChangeSet,
        at: SystemTime,
    ) -> Result<Applied, Refusal> {
        let deltas = self.lower(session, proposed, at)?;
        let edits = deltas
            .iter()
            .map(|d| G::edit_of(d, &self.author))
            .collect::<Result<Vec<_>, _>>()
            .map_err(refused)?;
        session
            .transact_deltas(self.author.clone(), edits, at)
            .await
            .map_err(refused)
    }
}
