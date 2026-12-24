use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use oxrdf::vocab::{rdf, rdfs};
use oxrdf::{
    GraphName, NamedNode, NamedNodeRef, NamedOrBlankNode, NamedOrBlankNodeRef, Quad, Term, TermRef,
};
use quadstore::TermId;

use super::names::{Names, Statement, is_membership, is_ours};
use super::{Cause, Regime, Run};
use crate::profile::rdfs::{RDFS_RULE_SET, RDFS_RULES};
use crate::query::QueryError;
use crate::rules::{Closure, ValidatedRuleSet, admit};
use crate::values::{Datatype, Datatypes, Reading};

const DATATYPE_RULE: &str = "
RULE { ?thing rdf:type ?whole }
WHERE { ?part <urn:mere:entailment:part-of> ?whole . ?thing rdf:type ?part }
";

static RDF: LazyLock<ValidatedRuleSet> = LazyLock::new(|| {
    let rules = [include_str!("rdf.srl"), DATATYPE_RULE].concat();
    admit(&rules, None).expect("right rules")
});

static RDFS: LazyLock<ValidatedRuleSet> = LazyLock::new(|| {
    let rules = [RDFS_RULES, DATATYPE_RULE].concat();
    admit(&rules, Some(RDFS_RULE_SET)).expect("right rules")
});

/// Nothing for `Regime::Simple`, which has no rules.
pub(super) fn rules(regime: Regime) -> Option<&'static ValidatedRuleSet> {
    match regime {
        Regime::Simple => None,
        Regime::Rdf => Some(&RDF),
        Regime::Rdfs => Some(&RDFS),
    }
}

/// Statements with these say something about a property or a class.
const SCHEMA: [NamedNodeRef<'_>; 4] = [
    rdfs::SUB_CLASS_OF,
    rdfs::SUB_PROPERTY_OF,
    rdfs::DOMAIN,
    rdfs::RANGE,
];

/// So does a type statement with one of these. The first puts a property under `rdfs:member`, and the second a class
/// under `rdfs:Literal`.
const SPECIAL: [NamedNodeRef<'_>; 2] = [rdfs::CONTAINER_MEMBERSHIP_PROPERTY, rdfs::DATATYPE];

/// What a thing is in the statements of a graph. The rules conclude the same for all things with the same role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Role {
    /// This very thing, in what is said of properties and classes.
    Thing(TermId),
    /// The subject of a type statement with this class.
    Member(TermId),
    /// The subject of a statement with this predicate.
    Subject(TermId),
    Object(TermId),
}

impl Role {
    /// The rows that give this role to a thing, or to anything. `Role::Thing` needs none.
    pub(super) fn rows<'a>(
        self,
        run: &'a Run<'_>,
        thing: Option<TermId>,
    ) -> impl Iterator<Item = quadstore::Quad> + 'a {
        let pattern = match self {
            Self::Thing(_) => None,
            Self::Member(class) => {
                let a = run.dataset.terms.lookup(rdf::TYPE);
                Some((thing, a, Some(class)))
            },
            Self::Subject(predicate) => Some((thing, Some(predicate), None)),
            Self::Object(predicate) => Some((None, Some(predicate), thing)),
        };
        let rows = pattern.into_iter();
        rows.flat_map(|(subject, predicate, object)| run.rows(subject, predicate, object))
    }

    /// The thing that a row gives this role.
    pub(super) fn of(self, row: &quadstore::Quad) -> TermId {
        match self {
            Self::Object(_) => row.object,
            _ => row.subject,
        }
    }
}

/// What the rules conclude for each role that leads to a datatype.
///
/// They do not read the whole graph. No rule joins two statements about ordinary things, so one made-up statement
/// for each property and each class stands for all others with it.
pub(super) struct Vocabulary {
    names: Names,
    closure: Closure,
    roles: BTreeMap<Role, NamedNode>,
    /// The datatypes that a name has to be in.
    datatypes: HashMap<NamedNode, Datatypes>,
    /// The rows behind the statements that the rules have read. Those that RDF makes itself have none.
    rows: HashMap<Statement, Option<quadstore::Quad>>,
}

impl Vocabulary {
    pub(super) fn close(run: &Run<'_>) -> Result<Self, QueryError> {
        let a = run.dataset.terms.lookup(rdf::TYPE);
        let predicates = run.different(None)?;
        let classes = a.map_or(Ok(Vec::new()), |a| run.different(Some(a)))?;
        let mut schema = Schema::new(run);
        loop {
            let mut vocabulary = Self::over(&schema, run, &predicates, &classes)?;
            let wider = vocabulary.read(run, &schema, &predicates)?;
            if wider == schema {
                return Ok(vocabulary);
            }
            schema = wider;
        }
    }

    fn over(
        schema: &Schema,
        run: &Run<'_>,
        predicates: &[TermId],
        classes: &[TermId],
    ) -> Result<Self, QueryError> {
        let mut names = Names::new(run);
        let mut roles = BTreeMap::new();
        let leads = schema.leads(run, &names)?;
        for &row in &leads.rows {
            run.check()?;
            let [subject, _, object] = names.state_row(run, row);
            roles.insert(Role::Thing(row.subject), subject);
            roles.insert(Role::Thing(row.object), object);
        }
        for &id in predicates {
            if let Some(first) = run.rows(None, Some(id), None).next()
                && leads.has_predicate(&run.term(id))
            {
                let [subject, predicate, object] = names.state_like(run, first, false);
                roles.insert(Role::Thing(id), predicate);
                roles.insert(Role::Subject(id), subject);
                roles.insert(Role::Object(id), object);
            }
        }
        let a = run.dataset.terms.lookup(rdf::TYPE);
        for &id in classes {
            run.check()?;
            if leads.has(&run.term(id))
                && let Some(first) = run.rows(None, a, Some(id)).next()
            {
                let [member, _, class] = names.state_like(run, first, true);
                roles.insert(Role::Thing(id), class);
                roles.insert(Role::Member(id), member);
            }
        }
        let rules = rules(run.regime).expect("not asked for without rules");
        let closure = run.close(&names.dataset(), rules)?;
        let mut rows = HashMap::with_capacity(names.statements.len());
        for (statement, row) in std::mem::take(&mut names.statements) {
            // Those that RDF makes itself come first.
            rows.entry(statement).or_insert(row);
        }
        Ok(Self {
            closure,
            names,
            roles,
            datatypes: HashMap::new(),
            rows,
        })
    }

    /// Finds the datatypes of all names. Returns the schema with the statements that turn out to say something about
    /// properties and classes too.
    fn read(
        &mut self,
        run: &Run<'_>,
        schema: &Schema,
        predicates: &[TermId],
    ) -> Result<Schema, QueryError> {
        let mut found = HashMap::<NamedNode, Datatypes>::new();
        let mut special = HashSet::new();
        let mut like_schema = HashSet::new();
        self.each(run, |subject, predicate, object| {
            if predicate == rdf::TYPE {
                if SPECIAL.contains(&object) {
                    special.insert(subject.into_owned());
                } else if let Some(datatype) = Datatype::from_iri(object.as_str())
                    && run.datatypes.contains(datatype)
                {
                    let known = found.entry(subject.into_owned()).or_insert(Datatypes::NONE);
                    *known = known.with(datatype);
                }
            } else if predicate == rdfs::SUB_PROPERTY_OF
                && subject != object
                && (SCHEMA.contains(&object) || object == rdf::TYPE)
            {
                like_schema.insert(subject.into_owned());
            }
        })?;
        for name in found.keys().filter(|name| !is_ours(name.as_ref())) {
            if let Some(id) = run.dataset.terms.lookup(name) {
                self.roles.insert(Role::Thing(id), name.clone());
            }
        }
        self.datatypes = found;

        let mut wider = schema.clone();
        for (role, name) in &self.roles {
            match *role {
                Role::Thing(id) if like_schema.contains(name) => wider.predicates.insert(id),
                Role::Subject(id) | Role::Object(id) if special.contains(name) => {
                    wider.whole.insert(id)
                },
                Role::Member(id) if special.contains(name) => wider.classes.insert(id),
                _ => false,
            };
        }
        // A property or a proposition can also be a part of a triple term only.
        let general = self.names.general.iter();
        let mut general = general.map(|(name, _)| self.datatypes(name));
        let everything = general.next();
        if general.any(|datatypes| Some(datatypes) != everything) {
            wider.whole.extend(predicates);
        }
        Ok(wider)
    }

    /// Everything that is held or concluded.
    fn each(
        &self,
        run: &Run<'_>,
        mut see: impl FnMut(NamedNodeRef<'_>, NamedNodeRef<'_>, NamedNodeRef<'_>),
    ) -> Result<(), QueryError> {
        for [subject, predicate, object] in self.rows.keys() {
            run.check()?;
            see(subject.as_ref(), predicate.as_ref(), object.as_ref());
        }
        for quad in self.closure.quads() {
            run.check()?;
            if let (NamedOrBlankNodeRef::NamedNode(subject), TermRef::NamedNode(object)) =
                (quad.subject.as_ref(), quad.object.as_ref())
            {
                see(subject, quad.predicate.as_ref(), object);
            }
        }
        Ok(())
    }

    fn datatypes(&self, name: &NamedNode) -> Datatypes {
        self.datatypes.get(name).copied().unwrap_or(Datatypes::NONE)
    }

    /// The roles that put a thing in datatypes.
    pub(super) fn roles(&self) -> impl Iterator<Item = (Role, Datatypes)> + '_ {
        let roles = self.roles.iter();
        let roles = roles.map(|(role, name)| (*role, self.datatypes(name)));
        roles.filter(|(_, datatypes)| !datatypes.is_empty())
    }

    /// The sorted rows that put the things with a role in a datatype, without the one that gives them the role.
    pub(super) fn rows_for(&self, role: Role, datatype: Datatype) -> Vec<quadstore::Quad> {
        let name = &self.roles[&role];
        self.rows(name, datatype, matches!(role, Role::Thing(_)))
    }

    /// These rows for each datatype. One that only follows from a narrower one is left out.
    pub(super) fn reasons(&self, role: Role) -> Vec<(Datatype, Vec<quadstore::Quad>)> {
        let name = &self.roles[&role];
        self.all_rows(name, matches!(role, Role::Thing(_)))
    }

    fn all_rows(&self, name: &NamedNode, own: bool) -> Vec<(Datatype, Vec<quadstore::Quad>)> {
        let all = self.datatypes(name).iter();
        let all: Vec<_> = all.map(|one| (one, self.rows(name, one, own))).collect();
        let is_needed = |(whole, rows): &&(Datatype, Vec<quadstore::Quad>)| {
            let mut same = all.iter().filter(|(_, others)| others == rows);
            !same.any(|(part, _)| part.is_part_of(*whole) && !whole.is_part_of(*part))
        };
        all.iter().filter(is_needed).cloned().collect()
    }

    fn rows(&self, name: &NamedNode, datatype: Datatype, own: bool) -> Vec<quadstore::Quad> {
        let class = datatype.iri().into_owned();
        let quad = Quad::new(name.clone(), rdf::TYPE, class, GraphName::DefaultGraph);
        let premises = if self.closure.holds(&quad) {
            vec![quad]
        } else {
            let kept = self.closure.kept(&quad);
            kept.map_or_else(Vec::new, |kept| kept.premises)
        };
        let premises = premises.into_iter().filter_map(|premise| {
            let (NamedOrBlankNode::NamedNode(subject), Term::NamedNode(object)) =
                (premise.subject, premise.object)
            else {
                return None;
            };
            let needed = own || subject != *name && object != *name;
            needed.then_some([subject, premise.predicate, object])
        });
        let rows = premises.filter_map(|premise| *self.rows.get(&premise)?);
        let rows: BTreeSet<_> = rows.collect();
        rows.into_iter().collect()
    }

    /// What cannot be true in what is said of properties and classes, each with its sorted rows, the fewest first.
    pub(super) fn clashes(
        &self,
        run: &Run<'_>,
    ) -> Result<Vec<(Cause, Vec<quadstore::Quad>)>, QueryError> {
        let mut clashes = Vec::new();
        for (name, literal, value) in &self.names.samples {
            let wrong = self.all_rows(name, true).into_iter();
            clashes.extend(
                wrong
                    .filter(|(one, _)| !one.has(value))
                    .map(|(datatype, rows)| {
                        let literal = literal.clone();
                        (Cause::NotOfDatatype { literal, datatype }, rows)
                    }),
            );
        }
        for (name, thing) in self.things(run) {
            run.check()?;
            let datatypes = self.datatypes(&name).without_a_common_value();
            let rows = datatypes.iter().flat_map(|one| self.rows(&name, one, true));
            let rows: BTreeSet<_> = rows.collect();
            let cause = Cause::NothingInCommon { thing, datatypes };
            clashes.push((cause, rows.into_iter().collect()));
        }
        clashes.sort_by_key(|(_, rows)| rows.len());
        Ok(clashes)
    }

    /// The things without a known value that are in datatypes with nothing in common. Some are here twice.
    fn things(&self, run: &Run<'_>) -> Vec<(NamedNode, Term)> {
        let clash = |name: &NamedNode| !self.datatypes(name).share_a_value();
        let general = self.names.general.iter().filter(|(name, _)| clash(name));
        let iris = self.datatypes.keys().filter(|name| !is_ours(name.as_ref()));
        let mut iris: Vec<_> = iris.filter(|name| clash(name)).cloned().collect();
        iris.sort_unstable();
        let iris = iris.into_iter().map(|iri| (iri.clone(), iri.into()));
        let mentioned = self.roles.iter().filter_map(|(role, name)| match role {
            Role::Thing(id) if clash(name) && run.reading(*id) == Reading::Unknown => {
                Some((name.clone(), run.term(*id)))
            },
            _ => None,
        });
        general.cloned().chain(iris).chain(mentioned).collect()
    }
}

/// Which statements say something about properties and classes.
#[derive(Clone, PartialEq, Eq)]
struct Schema {
    /// Predicates that mean one of `SCHEMA` or `rdf:type`. Only what leads to a datatype is read of them.
    predicates: BTreeSet<TermId>,
    /// Predicates that have properties or classes as their subjects or objects. All is read of them.
    whole: BTreeSet<TermId>,
    /// Classes whose members are properties or classes.
    classes: BTreeSet<TermId>,
}

impl Schema {
    fn new(run: &Run<'_>) -> Self {
        let iris = SCHEMA.iter().filter(|_| run.regime == Regime::Rdfs);
        let known = iris.filter_map(|iri| run.dataset.terms.lookup(*iri));
        Self {
            predicates: known.collect(),
            whole: BTreeSet::new(),
            classes: BTreeSet::new(),
        }
    }

    /// Goes back from the datatypes, from the object of each statement to its subject.
    fn leads(&self, run: &Run<'_>, names: &Names) -> Result<Leads, QueryError> {
        let mut leads = Leads::default();
        let own = names.statements.iter().map(|(statement, _)| {
            let [subject, predicate, object] = statement.clone();
            (Term::from(subject), predicate, Term::from(object))
        });
        let data = rules(run.regime)
            .map_or(&[][..], ValidatedRuleSet::data)
            .iter();
        let axioms = data
            .cloned()
            .map(|axiom| (axiom.subject.into(), axiom.predicate, axiom.object));
        let axioms = axioms.chain(own);
        let axioms: Vec<_> = axioms
            .filter(|(_, predicate, _)| SCHEMA.contains(&predicate.as_ref()))
            .collect();
        let mut waiting: Vec<Term> = run.datatypes.iter().map(|one| one.iri().into()).collect();
        if run.regime == Regime::Rdfs {
            waiting.extend(SCHEMA.map(Term::from));
            waiting.push(rdf::TYPE.into());
        }
        for &predicate in &self.whole {
            for row in run.rows(None, Some(predicate), None) {
                run.check()?;
                run.room(leads.rows.len(), 400)?;
                leads.rows.insert(row);
                waiting.extend([row.subject, row.object].map(|id| run.term(id)));
            }
        }
        let a = run.dataset.terms.lookup(rdf::TYPE);
        while let Some(term) = waiting.pop() {
            run.check()?;
            if !leads.terms.insert(term.clone()) {
                continue;
            }
            // Two rules put something under these.
            if term == rdfs::LITERAL.into() {
                waiting.push(rdfs::DATATYPE.into());
            } else if term == rdfs::MEMBER.into() {
                waiting.push(rdfs::CONTAINER_MEMBERSHIP_PROPERTY.into());
            }
            let mut subjects = Vec::new();
            for (subject, ..) in axioms.iter().filter(|(.., object)| *object == term) {
                subjects.push(subject.clone());
            }
            if let Some(id) = run.dataset.terms.lookup(&term) {
                let special = a.filter(|_| self.classes.contains(&id));
                for predicate in self.predicates.iter().copied().chain(special) {
                    for row in run.rows(None, Some(predicate), Some(id)) {
                        run.check()?;
                        run.room(leads.rows.len(), 400)?;
                        leads.rows.insert(row);
                        subjects.push(run.term(row.subject));
                    }
                }
            }
            for subject in subjects {
                // Every property and every class gets statements with these two.
                if subject == rdfs::SUB_PROPERTY_OF.into() {
                    waiting.push(rdf::PROPERTY.into());
                } else if subject == rdfs::SUB_CLASS_OF.into() {
                    waiting.push(rdfs::CLASS.into());
                }
                leads.all |= subject == rdf::TYPE.into();
                waiting.push(subject);
            }
        }
        if leads.all {
            for &predicate in &self.predicates {
                leads.rows.extend(run.rows(None, Some(predicate), None));
            }
            for &class in &self.classes {
                leads.rows.extend(run.rows(None, a, Some(class)));
            }
        }
        Ok(leads)
    }
}

/// What leads to a datatype.
#[derive(Default)]
struct Leads {
    terms: HashSet<Term>,
    /// The statements by which it does.
    rows: BTreeSet<quadstore::Quad>,
    /// Then each thing with a type does.
    all: bool,
}

impl Leads {
    fn has(&self, term: &Term) -> bool {
        self.all || self.terms.contains(term)
    }

    fn has_predicate(&self, predicate: &Term) -> bool {
        let member = matches!(predicate, Term::NamedNode(iri) if is_membership(iri.as_ref()));
        self.has(predicate)
            || self.has(&rdf::PROPERTY.into())
            || member && self.has(&rdfs::CONTAINER_MEMBERSHIP_PROPERTY.into())
    }
}
