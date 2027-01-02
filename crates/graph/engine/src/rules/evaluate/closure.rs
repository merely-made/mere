use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use oxiri::Iri;
use oxrdf::{BlankNode, Literal, NamedNode, Quad, Triple};
use spareval::CancellationToken;
use spargebra::algebra::QueryExpression;
use spargebra::term::TripleTemplate;

use super::carry::Edit;
use super::found::{Found, Places, Source, count_new};
use super::index::NONE;
use super::memo::Memo;
use super::plan::{self, Compiler, Input, Plan};
use super::replay::{self, Site};
use super::solve::{PIECE, Solver};
use super::store::{Premise, RowId, Store};
use super::terms::{Id, IdMap, IdSet, Terms};
use super::{
    Bindings, EvalOptions, RuleEvalError, RuleGraphScope, RuleReplayContext, algebra, fresh_blank,
    held, hex, instantiate, scope_data,
};
use crate::cores;
use crate::dataset::{self, DerivedFact, DerivedSupport, IndexedDataset};
use crate::rules::{ValidatedRule, ValidatedRuleSet};

/// Everything a rule set derives from one held graph, with one kept proof for each fact.
///
/// The other proofs are worked out on request, by [`Closure::routes`].
#[derive(Clone, Debug)]
pub struct Closure {
    pub(super) terms: Terms,
    pub(super) store: Store,
    pub(super) memo: Memo,
    pub(super) rules: Vec<Rule>,
    /// Every use of a rule that runs whole. Those are not worked out again on request.
    pub(super) recorded: IdMap<[Id; 3], Vec<(usize, Box<[Premise]>)>>,
    pub(super) generated: Generated,
    /// Set while an edit is carried through.
    pub(super) edit: Option<Edit>,
    pub(super) methods: Vec<NamedNode>,
    pub(super) scope: RuleGraphScope,
    pub(super) target: Id,
    /// The graphs that hold a row, for rows held anywhere but in the target graph alone.
    pub(super) homes: IdMap<RowId, Vec<Id>>,
    /// So many rows are worth another core.
    pub(super) piece: usize,
}

#[derive(Clone, Debug)]
pub(super) struct Rule {
    head: Vec<TripleTemplate>,
    anonymous: BTreeMap<oxrdf::Variable, String>,
    body: QueryExpression,
    pub stratum: usize,
    run_once: bool,
    pub volatile: bool,
    pub base: Option<Iri<oxstr::OxString>>,
    /// `None` for a rule whose answers depend on every solution at once.
    pub plan: Option<Plan>,
    /// What it reads as a whole: a change there can take conclusions away, so it starts over.
    pub closed: Vec<Input>,
    /// The rows this rule has already been run over, once it has run.
    pub seen: Option<RowId>,
}

/// What a run needs to generate names and values.
#[derive(Clone, Debug, Default)]
pub(super) struct Generated {
    digest: String,
    /// Whether there can be new blank nodes. Only then those of the data are `reserved`.
    pub blanks: bool,
    pub reserved: HashSet<BlankNode>,
    pub replay: Option<(uuid::Uuid, Literal, Arc<HashSet<BlankNode>>)>,
}

impl Closure {
    pub fn run(
        dataset: &IndexedDataset,
        set: &ValidatedRuleSet,
        scope: &RuleGraphScope,
        options: &EvalOptions,
        context: Option<&RuleReplayContext>,
    ) -> Result<Self, RuleEvalError> {
        Self::run_in_pieces(dataset, set, scope, options, context, PIECE)
    }

    pub(super) fn run_in_pieces(
        dataset: &IndexedDataset,
        set: &ValidatedRuleSet,
        scope: &RuleGraphScope,
        options: &EvalOptions,
        context: Option<&RuleReplayContext>,
        piece: usize,
    ) -> Result<Self, RuleEvalError> {
        let digest = hex(&set.digest().0.to_multihash_bytes());
        let mut terms = Terms::of(&dataset.terms);
        let blanks = set.makes_blanks();
        let reserved = if blanks {
            held::blanks(dataset, &terms)
        } else {
            HashSet::new()
        };
        let methods = std::iter::once(None)
            .chain(set.rules().iter().map(ValidatedRule::name))
            .enumerate()
            .map(|(index, name)| {
                name.cloned().unwrap_or_else(|| {
                    NamedNode::new_unchecked(format!("urn:mere:sparql-rl:{digest}:{index}"))
                })
            })
            .collect();
        let target = terms.intern_graph(&scope.target);
        let mut closure = Self {
            terms,
            store: Store::default(),
            memo: Memo::default(),
            rules: Vec::new(),
            recorded: IdMap::default(),
            generated: Generated {
                digest,
                blanks,
                reserved,
                replay: None,
            },
            edit: None,
            methods,
            scope: scope.clone(),
            target,
            homes: IdMap::default(),
            piece,
        };
        closure.hold(dataset);
        closure.compile(set);
        closure.state(set.data());
        closure.generated.replay = closure.clock(context)?;
        closure.settle(options)?;
        Ok(closure)
    }

    pub(super) fn clock(
        &self,
        context: Option<&RuleReplayContext>,
    ) -> Result<Option<(uuid::Uuid, Literal, Arc<HashSet<BlankNode>>)>, RuleEvalError> {
        let clock = context.map(RuleReplayContext::clock).transpose()?;
        Ok(clock.map(|(seed, now)| (seed, now, Arc::new(self.generated.reserved.clone()))))
    }

    fn hold(&mut self, dataset: &IndexedDataset) {
        let schema = self.scope.schema.iter();
        let schema = schema.filter_map(|graph| self.terms.get_graph(graph));
        let graphs: IdSet<_> = schema.chain([self.target]).collect();
        let statements = held::statements(dataset, &mut self.terms, graphs);
        let (mut last, mut next) = (None, 0);
        // The same statement in several graphs comes several times in a row.
        self.store.fill(statements.into_iter().filter_map(|row| {
            let [subject, predicate, object, graph] = row;
            let triple = [subject, predicate, object];
            let known = last.replace(triple) == Some(triple);
            next += RowId::from(!known);
            if known || graph != self.target {
                let homes = self.homes.entry(next - 1);
                let homes =
                    homes.or_insert_with(|| known.then_some(self.target).into_iter().collect());
                homes.push(graph);
            }
            (!known).then_some(triple)
        }));
    }

    pub(super) fn compile(&mut self, set: &ValidatedRuleSet) {
        let mut tests = 0;
        for rule in set.rules() {
            let volatile = replay::requires_replay(rule.body());
            let whole = rule.run_once() || volatile;
            let plan = (!whole)
                .then(|| Compiler::plan(&mut self.terms, &mut tests, rule.body(), rule.head()))
                .flatten();
            let closed = plan::closed_inputs(rule.body(), plan.is_none(), &mut self.terms);
            self.rules.push(Rule {
                head: rule.head().to_vec(),
                anonymous: rule.anonymous.clone(),
                body: rule.body().clone(),
                stratum: rule.stratum(),
                run_once: rule.run_once(),
                volatile,
                base: rule
                    .base_iri()
                    .map(|base| Iri::parse(base.to_owned().into()).expect("admitted base IRI")),
                plan,
                closed,
                seen: None,
            });
        }
        self.memo = Memo::new(tests);
    }

    /// Adds the statements the rule set itself makes, as uses of rule 0 without premises.
    fn state(&mut self, data: &[Triple]) {
        let generated = std::mem::take(&mut self.generated);
        let mut labels = HashMap::<BlankNode, BlankNode>::new();
        for triple in data {
            let triple = scope_data(triple, &mut |label| {
                labels
                    .entry(label.clone())
                    .or_insert_with(|| {
                        let name = format!("{}:data:{label}", generated.digest);
                        fresh_blank(&name, &generated.reserved)
                    })
                    .clone()
            });
            self.conclude(&triple, 0, Vec::new());
        }
        self.generated = generated;
    }

    /// Adds a proof of a statement that has none. Whether the statement itself is new.
    pub(super) fn add(&mut self, triple: [Id; 3], rule: usize, premises: &[Premise]) -> bool {
        let working = self.terms.is_working(triple[1]);
        if let Some(edit) = &mut self.edit {
            edit.touch(&self.store, triple, self.store.row(&triple));
        }
        self.store.derive(triple, working, rule, premises)
    }

    /// Adds one use of a rule that runs whole. Whether its statement is new.
    pub(super) fn conclude(
        &mut self,
        triple: &Triple,
        rule: usize,
        premises: Vec<Premise>,
    ) -> bool {
        let triple = self.terms.intern_triple(triple);
        let new = self.add(triple, rule, &premises);
        let uses = self.recorded.entry(triple).or_default();
        if !uses
            .iter()
            .any(|(known, rows)| *known == rule && **rows == *premises)
        {
            uses.push((rule, premises.into()));
        }
        new
    }

    /// Runs each stratum until no rule finds a new statement.
    pub(super) fn settle(&mut self, options: &EvalOptions) -> Result<(), RuleEvalError> {
        let mut strata = BTreeMap::<usize, Vec<usize>>::new();
        for (index, rule) in self.rules.iter().enumerate() {
            strata.entry(rule.stratum).or_default().push(index);
        }
        for (stratum, mut rules) in strata {
            rules.sort_by_key(|&index| !self.rules[index].run_once);
            if self.edit.is_some() {
                self.reopen(stratum, &rules)?;
            }
            let mut converged = false;
            for _ in 0..options.max_passes_per_stratum {
                let mut changed = false;
                for &index in &rules {
                    if options
                        .cancellation
                        .as_ref()
                        .is_some_and(CancellationToken::is_cancelled)
                    {
                        return Err(RuleEvalError::Cancelled);
                    }
                    let end = self.store.end();
                    let rule = &mut self.rules[index];
                    if rule.seen.is_some_and(|seen| rule.run_once || seen == end) {
                        continue;
                    }
                    let seen = rule.seen.replace(end);
                    changed |= if rule.plan.is_some() {
                        self.run_new(index, seen, end, options)?
                    } else {
                        self.run_whole(index)?
                    };
                    match options.max_statements {
                        Some(max) if self.store.end() as usize > max => {
                            return Err(RuleEvalError::StatementLimit { max });
                        },
                        _ => {},
                    }
                }
                if !changed {
                    converged = true;
                    break;
                }
            }
            if !converged {
                return Err(RuleEvalError::FixedPointLimit {
                    stratum,
                    passes: options.max_passes_per_stratum,
                });
            }
        }
        // No rule reads what a later stratum concludes.
        let end = self.store.end();
        self.rules.iter_mut().for_each(|rule| rule.seen = Some(end));
        Ok(())
    }

    /// Joins only what is new since row `seen`, or everything the first time.
    fn run_new(
        &mut self,
        index: usize,
        seen: Option<RowId>,
        end: RowId,
        options: &EvalOptions,
    ) -> Result<bool, RuleEvalError> {
        let rule = &self.rules[index];
        let plan = rule.plan.as_ref().expect("a planned rule");
        if seen.is_some_and(|seen| !plan.reads_since(&self.store, seen)) {
            return Ok(false);
        }
        let solver = Solver {
            store: &self.store,
            terms: &self.terms,
            memo: &self.memo,
            base: rule.base.as_ref(),
            cancellation: options.cancellation.as_ref(),
            piece: self.piece,
        };
        let free = options.max_statements.unwrap_or(usize::MAX);
        let free = free.saturating_sub(end as usize);
        let run = |shared| {
            let places = &Places::new(free);
            let mut found = Found::new(Source {
                plan,
                store: &self.store,
                terms: &self.terms,
                places,
                shared,
            });
            let outcome = match seen {
                Some(seen) => solver.since(&plan.steps, plan.slots, seen..end, &mut found),
                None => solver.all(&plan.steps, plan.slots, end, &mut found),
            };
            (found.finish(), outcome, places.was_missing())
        };
        let (mut found, mut outcome, missing) = run(cores::count() > 1);
        // Several cores can find the same and so run out of places too early.
        let several = missing && found.len() > 1;
        if several && !matches!(outcome, Err(RuleEvalError::Cancelled)) {
            let sure = outcome.is_ok() && count_new(&found, &self.store) > free;
            if !sure {
                (found, outcome, _) = run(false);
            }
        }
        // If there are too many, `settle` says so once these are added.
        outcome?;
        if let Some(edit) = &mut self.edit {
            for found in &found {
                for (&triple, &row) in found.triples.iter().zip(&found.rows) {
                    edit.touch(&self.store, triple, (row != NONE).then_some(row));
                }
            }
        }
        let working = |triple: [Id; 3]| self.terms.is_working(triple[1]);
        Ok(self.store.derive_all(index + 1, &found, working))
    }

    fn run_whole(&mut self, index: usize) -> Result<bool, RuleEvalError> {
        let generated = &self.generated;
        let rule = &self.rules[index];
        let context = algebra::Context {
            store: &self.store,
            scheduled: None,
            anonymous: Some(&rule.anonymous),
            terms: &self.terms,
            replay: generated.replay.as_ref().map(|(seed, now, blanks)| {
                Site::new(*seed, now, blanks, &generated.digest, index + 1)
            }),
            base_iri: rule.base.clone(),
        };
        let mut solutions = context.run(&rule.body, false, &Bindings::default())?;
        if rule.run_once {
            solutions.sort_by_cached_key(|solution| {
                (solution.bindings.order_key(), solution.premises.clone())
            });
        }
        let mut found = Vec::new();
        for (row_index, solution) in solutions.into_iter().enumerate() {
            let mut allocated = HashMap::new();
            let mut blank = |label: &BlankNode| {
                let label_index = allocated.len();
                allocated
                    .entry(label.clone())
                    .or_insert_with(|| {
                        let digest = &generated.digest;
                        let name = format!("{digest}:{}:{row_index}:{label_index}", index + 1);
                        fresh_blank(&name, &generated.reserved)
                    })
                    .clone()
            };
            let mut premises = solution.premises;
            premises.sort_unstable();
            premises.dedup();
            for head in &rule.head {
                if let Some(triple) = instantiate(head, &solution.bindings, &mut blank) {
                    found.push((triple, premises.clone()));
                }
            }
        }
        let mut changed = false;
        for (triple, premises) in found {
            changed |= self.conclude(&triple, index + 1, premises);
        }
        Ok(changed)
    }

    /// RDFS 1.2 classifies a triple term as a proposition. Such a term cannot
    /// occupy the subject slot of an RDF quad. The pack keeps the inverse
    /// relationship in working memory, with the same proof as any conclusion.
    pub fn propositions(&self) -> impl Iterator<Item = (Triple, DerivedSupport)> + '_ {
        let class = self.terms.get(oxrdf::NamedNode::new_unchecked(
            "http://www.w3.org/2000/01/rdf-schema#Proposition",
        ));
        let predicate = self.terms.get(oxrdf::NamedNode::new_unchecked(
            "urn:mere:sparql-rl:working:hasTripleTerm",
        ));
        let mut walk = Walk::default();
        self.store.alive().filter_map(move |row| {
            let [s, p, t] = self.store.triple(row);
            if s != class? || p != predicate? || self.store.proof(row).is_none() {
                return None;
            }
            let oxrdf::Term::Triple(term) = self.terms.term(t) else {
                return None;
            };
            Some((*term, self.kept_by(row, &mut walk)))
        })
    }

    /// The derived statements, held ones that a rule also derives included.
    pub fn quads(&self) -> impl Iterator<Item = Quad> + '_ {
        self.derived().map(|row| self.quad(row))
    }

    /// The derived statements that the target graph does not hold, by the numbers of the dataset. `terms` are what
    /// the run began with.
    pub(super) fn layer<'a>(
        &'a self,
        terms: &'a mut dataset::Terms,
    ) -> impl Iterator<Item = dataset::Quad> + 'a {
        let mut number = self.terms.numbers_in(terms);
        let graph = number(self.target);
        let rows = self.derived().filter(|&row| !self.is_given(row));
        rows.map(move |row| {
            let [subject, predicate, object] = self.store.triple(row).map(&mut number);
            dataset::Quad {
                subject,
                predicate,
                object,
                graph,
            }
        })
    }

    /// Every derived statement with the held premises of its kept proof.
    pub fn facts(&self) -> impl Iterator<Item = DerivedFact> + '_ {
        let mut walk = Walk::default();
        self.derived().map(move |row| DerivedFact {
            quad: self.quad(row),
            support: self.kept_by(row, &mut walk),
        })
    }

    /// The held premises of the one proof kept for `quad`, or `None` when no rule derives it.
    pub fn kept(&self, quad: &Quad) -> Option<DerivedSupport> {
        let row = self.derived_row(quad)?;
        Some(self.kept_by(row, &mut Walk::default()))
    }

    /// Whether `quad` was given, and not only derived.
    pub fn holds(&self, quad: &Quad) -> bool {
        quad.graph_name == self.scope.target
            && self
                .terms
                .get_statement(quad)
                .and_then(|triple| self.store.row(&triple))
                .is_some_and(|row| self.is_given(row))
    }

    /// Whether the target graph itself holds a row.
    fn is_given(&self, row: RowId) -> bool {
        let homes = self.homes.get(&row);
        self.store.is_held(row) && homes.is_none_or(|homes| homes.contains(&self.target))
    }

    pub(super) fn derived_row(&self, quad: &Quad) -> Option<RowId> {
        if quad.graph_name != self.scope.target {
            return None;
        }
        let row = self.store.row(&self.terms.get_statement(quad)?)?;
        self.is_derived(row).then_some(row)
    }

    fn derived(&self) -> impl Iterator<Item = RowId> + '_ {
        self.store.alive().filter(|&row| self.is_derived(row))
    }

    fn is_derived(&self, row: RowId) -> bool {
        self.store.proof(row).is_some() && !self.store.is_working(row)
    }

    fn quad(&self, row: RowId) -> Quad {
        self.triple(row).in_graph(self.scope.target.clone())
    }

    fn triple(&self, row: RowId) -> Triple {
        self.terms
            .triple(self.store.triple(row))
            .expect("rows hold statements")
    }

    fn kept_by(&self, row: RowId, walk: &mut Walk) -> DerivedSupport {
        let (rule, _) = self.store.proof(row).expect("a derived row");
        let held = self.kept_rows(row, walk);
        self.support(rule, held.into_iter().map(|row| (row, 0)))
    }

    /// The held rows that the kept proof of a derived row rests on.
    pub(super) fn kept_rows(&self, row: RowId, walk: &mut Walk) -> Vec<RowId> {
        let (_, premises) = self.store.proof(row).expect("a derived row");
        walk.start(self.store.end());
        let mut waiting = premises.to_vec();
        let mut held = Vec::new();
        while let Some(row) = waiting.pop() {
            if !walk.enter(row) {
                continue;
            }
            if self.store.is_held(row) {
                held.push(row);
            } else if let Some((_, premises)) = self.store.proof(row) {
                waiting.extend_from_slice(premises);
            }
        }
        held.sort_unstable();
        held
    }

    /// Names a rule and held statements, each by its row and which of its graphs is meant.
    pub(super) fn support(
        &self,
        rule: usize,
        premises: impl Iterator<Item = (RowId, usize)>,
    ) -> DerivedSupport {
        DerivedSupport {
            method: self.methods[rule].clone(),
            premises: premises
                .map(|(row, home)| {
                    let homes = self.homes.get(&row);
                    let graph = homes.map_or(self.target, |homes| homes[home]);
                    self.triple(row).in_graph(self.terms.graph(graph))
                })
                .collect(),
        }
    }

    /// How many of the scope's graphs hold a row.
    pub(super) fn copies(&self, row: RowId) -> usize {
        if self.store.is_held(row) {
            self.homes.get(&row).map_or(1, Vec::len)
        } else {
            0
        }
    }
}

/// Marks the rows one walk has met, without clearing the marks between walks.
#[derive(Default)]
pub(super) struct Walk {
    marks: Vec<u32>,
    current: u32,
}

impl Walk {
    fn start(&mut self, rows: RowId) {
        self.marks.resize(rows as usize, 0);
        self.current += 1;
    }

    fn enter(&mut self, row: RowId) -> bool {
        let mark = &mut self.marks[row as usize];
        let new = *mark != self.current;
        *mark = self.current;
        new
    }
}

#[cfg(test)]
#[path = "closure_tests.rs"]
mod tests;
