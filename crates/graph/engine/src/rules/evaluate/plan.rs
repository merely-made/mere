use std::collections::BTreeSet;

use oxrdf::{Term, Variable};
use spargebra::algebra::{Expression, Function, GraphPattern, PropertyPathExpression};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern};

use super::terms::{Id, Terms, UNBOUND};
use crate::rules::BASE_GRAPH;

/// A rule body as statements to match and tests to pass, with every variable a numbered slot.
#[derive(Clone, Debug)]
pub(super) struct Plan {
    pub steps: Vec<Step>,
    pub slots: usize,
    pub head: Vec<[Arg; 3]>,
}

#[derive(Clone, Debug)]
pub(super) enum Step {
    Match(Pattern),
    Test(Test),
    /// `NOT`: passes when the inner steps have no solution.
    Absent {
        steps: Vec<Step>,
        needs: Vec<usize>,
    },
}

#[derive(Clone, Debug)]
pub(super) struct Pattern {
    pub args: [Arg; 3],
    pub ground: bool,
    /// Whether the text names the predicate, so that working statements are visible.
    pub working: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Test {
    pub id: usize,
    pub needs: Vec<(Variable, usize)>,
    pub check: Check,
}

#[derive(Clone, Debug)]
pub(super) enum Check {
    Same(Arg, Arg, bool),
    Holds(Expression),
    /// `REGEX(STR(?slot), "...")`, compiled once. It answers for IRIs; other terms take the
    /// expression.
    Matches(usize, regex::Regex, Expression),
}

#[derive(Clone, Debug)]
pub(super) enum Arg {
    Is(Id),
    Slot(usize),
    Quoted(Box<[Arg; 3]>),
}

impl Arg {
    pub fn slots(&self, found: &mut Vec<usize>) {
        match self {
            Self::Is(_) => {},
            Self::Slot(slot) => found.push(*slot),
            Self::Quoted(parts) => parts.iter().for_each(|part| part.slots(found)),
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Name {
    Variable(String),
    Blank(String),
}

/// The names visible at one place in the text, and the slot of each.
type Scope = std::collections::BTreeMap<Name, usize>;

pub(super) struct Compiler<'a> {
    terms: &'a mut Terms,
    tests: &'a mut usize,
    slots: usize,
}

impl<'a> Compiler<'a> {
    /// `None` for a body that assigns or groups: those run whole, through the algebra.
    pub fn plan(
        terms: &'a mut Terms,
        tests: &'a mut usize,
        body: &GraphPattern,
        head: &[TriplePattern],
    ) -> Option<Plan> {
        let mut compiler = Self {
            terms,
            tests,
            slots: 0,
        };
        let mut names = Scope::new();
        let mut steps = Vec::new();
        compiler.pattern(body, false, &Scope::new(), &mut names, &mut steps)?;
        let head = head
            .iter()
            .map(|triple| compiler.triple(triple, &mut names))
            .collect();
        Some(Plan {
            steps,
            slots: compiler.slots,
            head,
        })
    }

    /// `outer` is what the pattern may read; `names` collects every slot the rule shares by name.
    fn pattern(
        &mut self,
        pattern: &GraphPattern,
        ground: bool,
        outer: &Scope,
        names: &mut Scope,
        steps: &mut Vec<Step>,
    ) -> Option<Scope> {
        let mut scope = outer.clone();
        match pattern {
            GraphPattern::Bgp { patterns } => {
                for triple in patterns {
                    let working = match &triple.predicate {
                        NamedNodePattern::NamedNode(_) => true,
                        NamedNodePattern::Variable(name) => {
                            scope.contains_key(&Name::Variable(name.as_str().to_owned()))
                        },
                    };
                    let args = self.triple(triple, names);
                    enter_triple(triple, names, &mut scope);
                    steps.push(Step::Match(Pattern {
                        args,
                        ground,
                        working,
                    }));
                }
            },
            GraphPattern::Path {
                subject,
                path,
                object,
            } => {
                let from = self.term(subject, names);
                let to = self.term(object, names);
                enter_term(subject, names, &mut scope);
                enter_term(object, names, &mut scope);
                self.path(path, from, to, ground, steps)?;
            },
            GraphPattern::Join { left, right } => {
                let left = self.pattern(left, ground, outer, names, steps)?;
                let right = self.pattern(right, ground, outer, names, steps)?;
                scope.extend(left);
                scope.extend(right);
            },
            GraphPattern::Graph {
                name: NamedNodePattern::NamedNode(name),
                inner,
            } if name.as_str() == BASE_GRAPH => {
                scope = self.pattern(inner, true, outer, names, steps)?;
            },
            GraphPattern::Filter { expr, inner } => {
                scope = self.pattern(inner, ground, outer, names, steps)?;
                self.filter(expr, ground, &scope, steps)?;
            },
            _ => return None,
        }
        Some(scope)
    }

    fn filter(
        &mut self,
        expression: &Expression,
        ground: bool,
        scope: &Scope,
        steps: &mut Vec<Step>,
    ) -> Option<()> {
        match expression {
            Expression::And(left, right) => {
                self.filter(left, ground, scope, steps)?;
                self.filter(right, ground, scope, steps)?;
            },
            Expression::Not(inner) if matches!(inner.as_ref(), Expression::Exists(_)) => {
                let Expression::Exists(pattern) = inner.as_ref() else {
                    unreachable!()
                };
                let mut inner = Vec::new();
                self.pattern(pattern, ground, scope, &mut scope.clone(), &mut inner)?;
                let visible: BTreeSet<_> = scope.values().copied().collect();
                let mut needs = Vec::new();
                inner.iter().for_each(|step| step.slots(&mut needs));
                needs.retain(|slot| visible.contains(slot));
                needs.sort_unstable();
                needs.dedup();
                steps.push(Step::Absent {
                    steps: inner,
                    needs,
                });
            },
            _ => {
                let mut names = BTreeSet::new();
                crate::rules::validate::express_variables(expression, &mut names);
                let needs = names
                    .into_iter()
                    .filter_map(|name| {
                        let slot = *scope.get(&Name::Variable(name.clone()))?;
                        Some((Variable::new_unchecked(name), slot))
                    })
                    .collect();
                let same = match expression {
                    Expression::Not(inner) => self.same(inner, scope).map(|pair| (pair, false)),
                    _ => self.same(expression, scope).map(|pair| (pair, true)),
                };
                let check = if let Some(((left, right), expected)) = same {
                    Check::Same(left, right, expected)
                } else if let Some((slot, regex)) = iri_pattern(expression, scope) {
                    Check::Matches(slot, regex, expression.clone())
                } else {
                    Check::Holds(expression.clone())
                };
                *self.tests += 1;
                steps.push(Step::Test(Test {
                    id: *self.tests,
                    needs,
                    check,
                }));
            },
        }
        Some(())
    }

    fn same(&mut self, expression: &Expression, scope: &Scope) -> Option<(Arg, Arg)> {
        let Expression::SameTerm(left, right) = expression else {
            return None;
        };
        let mut arg = |expression: &Expression| match expression {
            Expression::Variable(name) => scope
                .get(&Name::Variable(name.as_str().to_owned()))
                .map(|&slot| Arg::Slot(slot)),
            Expression::NamedNode(name) => Some(Arg::Is(self.terms.intern(&name.clone().into()))),
            _ => None,
        };
        Some((arg(left)?, arg(right)?))
    }

    fn path(
        &mut self,
        path: &PropertyPathExpression,
        from: Arg,
        to: Arg,
        ground: bool,
        steps: &mut Vec<Step>,
    ) -> Option<()> {
        match path {
            PropertyPathExpression::NamedNode(name) => {
                let predicate = Arg::Is(self.terms.intern(&name.clone().into()));
                steps.push(Step::Match(Pattern {
                    args: [from, predicate, to],
                    ground,
                    working: true,
                }));
            },
            PropertyPathExpression::Reverse(inner) => {
                self.path(inner, to, from, ground, steps)?;
            },
            PropertyPathExpression::Sequence(left, right) => {
                let middle = Arg::Slot(self.slot());
                self.path(left, from, middle.clone(), ground, steps)?;
                self.path(right, middle, to, ground, steps)?;
            },
            _ => return None,
        }
        Some(())
    }

    fn slot(&mut self) -> usize {
        self.slots += 1;
        self.slots - 1
    }

    fn named(&mut self, name: Name, names: &mut Scope) -> Arg {
        Arg::Slot(*names.entry(name).or_insert_with(|| {
            self.slots += 1;
            self.slots - 1
        }))
    }

    fn triple(&mut self, triple: &TriplePattern, names: &mut Scope) -> [Arg; 3] {
        let subject = self.term(&triple.subject, names);
        let predicate = match &triple.predicate {
            NamedNodePattern::NamedNode(name) => Arg::Is(self.terms.intern(&name.clone().into())),
            NamedNodePattern::Variable(name) => {
                self.named(Name::Variable(name.as_str().to_owned()), names)
            },
        };
        [subject, predicate, self.term(&triple.object, names)]
    }

    fn term(&mut self, term: &TermPattern, names: &mut Scope) -> Arg {
        match term {
            TermPattern::NamedNode(name) => Arg::Is(self.terms.intern(&name.clone().into())),
            TermPattern::Literal(literal) => {
                Arg::Is(self.terms.intern(&Term::from(literal.clone())))
            },
            TermPattern::Variable(name) => {
                self.named(Name::Variable(name.as_str().to_owned()), names)
            },
            TermPattern::BlankNode(label) => {
                self.named(Name::Blank(label.as_str().to_owned()), names)
            },
            TermPattern::Triple(triple) => Arg::Quoted(Box::new(self.triple(triple, names))),
        }
    }
}

fn iri_pattern(expression: &Expression, scope: &Scope) -> Option<(usize, regex::Regex)> {
    let Expression::FunctionCall(Function::Regex, arguments) = expression else {
        return None;
    };
    let [
        Expression::FunctionCall(Function::Str, text),
        Expression::Literal(pattern),
    ] = arguments.as_slice()
    else {
        return None;
    };
    let [Expression::Variable(name)] = text.as_slice() else {
        return None;
    };
    if pattern.datatype() != oxrdf::vocab::xsd::STRING {
        return None;
    }
    let slot = *scope.get(&Name::Variable(name.as_str().to_owned()))?;
    Some((slot, regex::Regex::new(pattern.value()).ok()?))
}

fn enter_triple(triple: &TriplePattern, names: &Scope, scope: &mut Scope) {
    if let NamedNodePattern::Variable(name) = &triple.predicate {
        enter(Name::Variable(name.as_str().to_owned()), names, scope);
    }
    enter_term(&triple.subject, names, scope);
    enter_term(&triple.object, names, scope);
}

fn enter_term(term: &TermPattern, names: &Scope, scope: &mut Scope) {
    match term {
        TermPattern::Variable(name) => {
            enter(Name::Variable(name.as_str().to_owned()), names, scope);
        },
        TermPattern::BlankNode(label) => {
            enter(Name::Blank(label.as_str().to_owned()), names, scope);
        },
        TermPattern::Triple(triple) => enter_triple(triple, names, scope),
        TermPattern::NamedNode(_) | TermPattern::Literal(_) => {},
    }
}

fn enter(name: Name, names: &Scope, scope: &mut Scope) {
    let slot = names[&name];
    scope.insert(name, slot);
}

impl Step {
    pub fn slots(&self, found: &mut Vec<usize>) {
        match self {
            Self::Match(pattern) => pattern.args.iter().for_each(|arg| arg.slots(found)),
            Self::Test(test) => found.extend(test.needs.iter().map(|(_, slot)| *slot)),
            Self::Absent { needs, .. } => found.extend(needs),
        }
    }
}

/// Statements a rule reads, by predicate where the text names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Input {
    pub predicate: Option<Id>,
    pub ground: bool,
}

/// What a rule body reads inside `NOT` and groups, or everything it reads when it runs `whole`.
pub(super) fn closed_inputs(body: &GraphPattern, whole: bool, terms: &mut Terms) -> Vec<Input> {
    let mut inputs = Vec::new();
    read(body, false, whole, terms, &mut inputs);
    inputs
}

fn read(
    pattern: &GraphPattern,
    ground: bool,
    closed: bool,
    terms: &mut Terms,
    inputs: &mut Vec<Input>,
) {
    match pattern {
        GraphPattern::Bgp { patterns } if closed => {
            inputs.extend(patterns.iter().map(|triple| Input {
                predicate: match &triple.predicate {
                    NamedNodePattern::NamedNode(name) => Some(terms.intern(&name.clone().into())),
                    NamedNodePattern::Variable(_) => None,
                },
                ground,
            }));
        },
        GraphPattern::Path { path, .. } if closed => read_path(path, ground, terms, inputs),
        GraphPattern::Join { left, right } => {
            read(left, ground, closed, terms, inputs);
            read(right, ground, closed, terms, inputs);
        },
        GraphPattern::Graph { inner, .. } => read(inner, true, closed, terms, inputs),
        GraphPattern::Extend { inner, .. } => read(inner, ground, closed, terms, inputs),
        GraphPattern::Group { inner, .. } => read(inner, ground, true, terms, inputs),
        GraphPattern::Filter { expr, inner } => {
            read(inner, ground, closed, terms, inputs);
            read_filter(expr, ground, terms, inputs);
        },
        _ => {},
    }
}

fn read_filter(expression: &Expression, ground: bool, terms: &mut Terms, inputs: &mut Vec<Input>) {
    match expression {
        Expression::And(left, right) => {
            read_filter(left, ground, terms, inputs);
            read_filter(right, ground, terms, inputs);
        },
        Expression::Not(inner) => {
            if let Expression::Exists(pattern) = inner.as_ref() {
                read(pattern, ground, true, terms, inputs);
            }
        },
        _ => {},
    }
}

fn read_path(
    path: &PropertyPathExpression,
    ground: bool,
    terms: &mut Terms,
    inputs: &mut Vec<Input>,
) {
    match path {
        PropertyPathExpression::NamedNode(name) => inputs.push(Input {
            predicate: Some(terms.intern(&name.clone().into())),
            ground,
        }),
        PropertyPathExpression::Reverse(inner) => read_path(inner, ground, terms, inputs),
        PropertyPathExpression::Sequence(left, right) => {
            read_path(left, ground, terms, inputs);
            read_path(right, ground, terms, inputs);
        },
        _ => {},
    }
}

/// The slots `triple` fills when `args` is matched against it, or `None` when it does not match.
pub(super) fn unify(
    args: &[Arg; 3],
    triple: [Id; 3],
    terms: &Terms,
    row: &mut [Id],
    filled: &mut Vec<usize>,
) -> bool {
    args.iter().zip(triple).all(|(arg, id)| match arg {
        Arg::Is(expected) => *expected == id,
        Arg::Slot(slot) if row[*slot] == UNBOUND => {
            row[*slot] = id;
            filled.push(*slot);
            true
        },
        Arg::Slot(slot) => row[*slot] == id,
        Arg::Quoted(parts) => terms
            .parts(id)
            .is_some_and(|triple| unify(parts, triple, terms, row, filled)),
    })
}

/// What `arg` stands for under `row`.
pub(super) enum Value {
    Is(Id),
    Open,
    /// A triple term nothing has mentioned.
    Unknown,
}

pub(super) fn value(arg: &Arg, terms: &Terms, row: &[Id]) -> Value {
    match arg {
        Arg::Is(id) => Value::Is(*id),
        Arg::Slot(slot) if row[*slot] == UNBOUND => Value::Open,
        Arg::Slot(slot) => Value::Is(row[*slot]),
        Arg::Quoted(parts) => {
            let mut ids = [0; 3];
            let mut unknown = false;
            for (id, part) in ids.iter_mut().zip(parts.iter()) {
                match value(part, terms, row) {
                    Value::Is(found) => *id = found,
                    Value::Unknown => unknown = true,
                    Value::Open => return Value::Open,
                }
            }
            if unknown {
                Value::Unknown
            } else {
                terms.quoted(ids).map_or(Value::Unknown, Value::Is)
            }
        },
    }
}

/// The head statement under a complete `row`, as far as it can be named without a new term.
pub(super) enum Head {
    Is([Id; 3]),
    Unnamed,
    Never,
}

pub(super) fn head(args: &[Arg; 3], terms: &Terms, row: &[Id]) -> Head {
    let mut ids = [0; 3];
    for (id, arg) in ids.iter_mut().zip(args) {
        match value(arg, terms, row) {
            Value::Is(found) => *id = found,
            Value::Unknown => return Head::Unnamed,
            Value::Open => return Head::Never,
        }
    }
    if terms.is_statement(ids) {
        Head::Is(ids)
    } else {
        Head::Never
    }
}

/// The head statement under a complete `row`, making triple terms as needed.
pub(super) fn instantiate(args: &[Arg; 3], terms: &mut Terms, row: &[Id]) -> Option<[Id; 3]> {
    let triple = parts(args, terms, row)?;
    terms.is_statement(triple).then_some(triple)
}

fn parts(args: &[Arg; 3], terms: &mut Terms, row: &[Id]) -> Option<[Id; 3]> {
    let mut ids = [0; 3];
    for (id, arg) in ids.iter_mut().zip(args) {
        *id = match arg {
            Arg::Is(id) => *id,
            Arg::Slot(slot) => (row[*slot] != UNBOUND).then(|| row[*slot])?,
            Arg::Quoted(inner) => {
                let inner = parts(inner, terms, row)?;
                terms.intern_quoted(inner)?
            },
        };
    }
    Some(ids)
}
