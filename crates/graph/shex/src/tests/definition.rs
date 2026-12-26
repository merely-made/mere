//! ShEx's definition of a conforming node (<https://shex.io/shex-semantics/>), by trying every way that it allows.

use std::collections::{BTreeSet, HashMap};
use std::fmt::{self, Display, Formatter};

pub(super) type Times = (usize, Option<usize>);

/// 0 to 2 are `<x>`, `<y>` and `<z>`, the others are numbers.
pub(super) type Node = u8;
pub(super) const IRIS: Node = 3;
pub(super) const NODES: Node = 5;

/// A subject, a predicate and an object.
pub(super) type Triple = (Node, char, Node);

#[derive(Clone, Debug)]
pub(super) enum Expression {
    Any,
    IsIri(bool),
    One(BTreeSet<Node>),
    Has(usize),
    Not(Box<Expression>),
    And(Vec<Expression>),
    Or(Vec<Expression>),
    Shape(Box<Shape>),
}

#[derive(Clone, Debug)]
pub(super) struct Shape {
    pub(super) closed: bool,
    pub(super) extra: BTreeSet<char>,
    pub(super) part: Option<Part>,
}

#[derive(Clone, Debug)]
pub(super) enum Part {
    Arc {
        inverse: bool,
        predicate: char,
        value: Expression,
        times: Times,
    },
    Group {
        all: bool,
        parts: Vec<Part>,
        times: Times,
    },
    /// The part of a shape before this one, see [`part_of`].
    Included(usize),
}

/// `<S0>`, `<S1>` …
pub(super) type Schema = [Expression];

fn list<T: Display>(items: &[T], between: &str) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join(between)
}

pub(super) struct Name(pub(super) Node);

impl Display for Name {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.0 {
            0 => write!(f, "<x>"),
            1 => write!(f, "<y>"),
            2 => write!(f, "<z>"),
            number => write!(f, "{number}"),
        }
    }
}

impl Display for Part {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let (least, most) = match self {
            Self::Arc {
                inverse,
                predicate,
                value,
                times,
            } => {
                let inverse = if *inverse { "^" } else { "" };
                write!(f, "{inverse}<{predicate}> {value}")?;
                times
            },
            Self::Group { all, parts, times } => {
                write!(f, "( {} )", list(parts, if *all { " ; " } else { " | " }))?;
                times
            },
            Self::Included(shape) => return write!(f, "&<E{shape}>"),
        };
        match most {
            Some(1) if *least == 1 => Ok(()),
            Some(most) => write!(f, " {{{least},{most}}}"),
            None => write!(f, " {{{least},*}}"),
        }
    }
}

impl Shape {
    pub(super) fn text(&self, label: &str) -> String {
        let closed = if self.closed { "CLOSED " } else { "" };
        let extra: String = self
            .extra
            .iter()
            .map(|it| format!("EXTRA <{it}> "))
            .collect();
        let part = self.part.as_ref().map(|part| format!("{label}{part} "));
        format!("{closed}{extra}{{ {}}}", part.unwrap_or_default())
    }
}

impl Display for Expression {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Any => write!(f, "."),
            Self::IsIri(is) => write!(f, "{}", if *is { "IRI" } else { "LITERAL" }),
            Self::One(nodes) => {
                let names: Vec<_> = nodes.iter().copied().map(Name).collect();
                write!(f, "[ {} ]", list(&names, " "))
            },
            Self::Has(shape) => write!(f, "@<S{shape}>"),
            Self::Not(inner) => write!(f, "( NOT ( {inner} ) )"),
            Self::And(inner) => write!(f, "( {} )", list(inner, " AND ")),
            Self::Or(inner) => write!(f, "( {} )", list(inner, " OR ")),
            Self::Shape(shape) => write!(f, "{}", shape.text("")),
        }
    }
}

pub(super) fn text(schema: &Schema) -> String {
    let one = |(at, it): (usize, &Expression)| match it {
        Expression::Shape(shape) if part_of(schema, at).is_some() => {
            format!("<S{at}> {}\n", shape.text(&format!("$<E{at}> ")))
        },
        _ => format!("<S{at}> {it}\n"),
    };
    schema.iter().enumerate().map(one).collect()
}

/// The part of a shape that others can include.
pub(super) fn part_of(schema: &Schema, shape: usize) -> Option<&Part> {
    match &schema[shape] {
        Expression::Shape(shape) => shape.part.as_ref().filter(|it| !it.only_includes()),
        _ => None,
    }
}

impl Part {
    /// Such a part cannot have a label or a cardinality of its own.
    pub(super) fn only_includes(&self) -> bool {
        match self {
            Self::Arc { .. } => false,
            Self::Group { parts, .. } => parts.len() == 1 && parts[0].only_includes(),
            Self::Included(_) => true,
        }
    }
}

struct Constraint<'a> {
    inverse: bool,
    predicate: char,
    value: &'a Expression,
}

impl Part {
    fn constraints<'a>(&'a self, schema: &'a Schema, all: &mut Vec<Constraint<'a>>) {
        match self {
            Self::Arc {
                inverse,
                predicate,
                value,
                ..
            } => all.push(Constraint {
                inverse: *inverse,
                predicate: *predicate,
                value,
            }),
            Self::Group { parts, .. } => parts.iter().for_each(|it| it.constraints(schema, all)),
            Self::Included(shape) => {
                let part = part_of(schema, *shape);
                part.expect("a part to include").constraints(schema, all);
            },
        }
    }

    /// Whether it holds with so many triples for each of its constraints. Leaves the numbers for what comes after it.
    fn accepts(&self, schema: &Schema, numbers: &mut &[usize]) -> bool {
        match self {
            Self::Arc {
                times: (least, most),
                ..
            } => {
                let number = numbers[0];
                *numbers = &numbers[1..];
                number >= *least && most.is_none_or(|most| number <= most)
            },
            Self::Group { all, parts, times } => {
                let mut constraints = Vec::new();
                self.constraints(schema, &mut constraints);
                let (own, others) = numbers.split_at(constraints.len());
                *numbers = others;
                times_over(schema, *all, parts, *times, own)
            },
            Self::Included(shape) => {
                let part = part_of(schema, *shape);
                part.expect("a part to include").accepts(schema, numbers)
            },
        }
    }
}

fn times_over(
    schema: &Schema,
    all: bool,
    parts: &[Part],
    (least, most): Times,
    numbers: &[usize],
) -> bool {
    if numbers.iter().all(|it| *it == 0) {
        return least == 0 || (most != Some(0) && once(schema, all, parts, numbers));
    }
    let fewer = (least.saturating_sub(1), most.map(|it| it.saturating_sub(1)));
    let mut some = vec![0; numbers.len()];
    // Each way to give this time some of the triples, and the rest to the other times.
    while let Some(at) = (0..some.len()).find(|&at| some[at] < numbers[at]) {
        some[at] += 1;
        some[..at].fill(0);
        let rest: Vec<_> = numbers
            .iter()
            .zip(&some)
            .map(|(all, some)| all - some)
            .collect();
        if most != Some(0)
            && once(schema, all, parts, &some)
            && times_over(schema, all, parts, fewer, &rest)
        {
            return true;
        }
    }
    false
}

fn once(schema: &Schema, all: bool, parts: &[Part], mut numbers: &[usize]) -> bool {
    let mut holding = Vec::new();
    for part in parts {
        let before = numbers;
        let holds = part.accepts(schema, &mut numbers);
        let own = &before[..before.len() - numbers.len()];
        holding.push((holds, own.iter().any(|it| *it > 0)));
    }
    match all {
        true => holding.iter().all(|(holds, _)| *holds),
        false => (0..parts.len()).any(|one| {
            let mut others = (0..parts.len()).filter(|&it| it != one);
            holding[one].0 && !others.any(|it| holding[it].1)
        }),
    }
}

/// A shape that needs a triple to conform to another one, or not to.
struct Need {
    to: usize,
    negated: bool,
}

/// A schema that the specification allows.
pub(super) struct Definition<'a> {
    schema: &'a Schema,
    shapes: Vec<(&'a Shape, Vec<Constraint<'a>>)>,
    numbers: HashMap<*const Shape, usize>,
    /// The shapes that need each other are together, after all others that they need.
    strata: Vec<Vec<usize>>,
}

impl<'a> Definition<'a> {
    pub(super) fn new(schema: &'a Schema) -> Option<Self> {
        let mut new = Self {
            schema,
            shapes: Vec::new(),
            numbers: HashMap::new(),
            strata: Vec::new(),
        };
        schema.iter().for_each(|it| new.collect(it));

        // 5.7.2: a label must not be in its own definition.
        let mut same_node = vec![vec![false; schema.len()]; schema.len()];
        for (at, expression) in schema.iter().enumerate() {
            labels(expression, &mut |it| same_node[at][it] = true);
        }
        close(&mut same_node);
        if (0..schema.len()).any(|at| same_node[at][at]) {
            return None;
        }

        // 5.7.4: a negated need must not lead back.
        let needs: Vec<_> = (0..new.shapes.len()).map(|at| new.needs(at)).collect();
        let mut leads = vec![vec![false; needs.len()]; needs.len()];
        for (at, need) in needs
            .iter()
            .enumerate()
            .flat_map(|(at, all)| all.iter().map(move |it| (at, it)))
        {
            leads[at][need.to] = true;
        }
        close(&mut leads);
        let is_forbidden =
            |at: usize, need: &Need| need.negated && (need.to == at || leads[need.to][at]);
        if (0..needs.len()).any(|at| needs[at].iter().any(|need| is_forbidden(at, need))) {
            return None;
        }

        let mut left: BTreeSet<_> = (0..needs.len()).collect();
        while let Some(&first) = left.first() {
            let mut at = first;
            // Goes on to a shape that needs only those that need it too.
            while let Some(&next) = left.iter().find(|&&it| leads[at][it] && !leads[it][at]) {
                at = next;
            }
            let together: Vec<_> = left
                .iter()
                .copied()
                .filter(|&it| it == at || (leads[at][it] && leads[it][at]))
                .collect();
            together.iter().for_each(|it| _ = left.remove(it));
            new.strata.push(together);
        }
        Some(new)
    }

    fn collect(&mut self, expression: &'a Expression) {
        match expression {
            Expression::Any | Expression::IsIri(_) | Expression::One(_) | Expression::Has(_) => {},
            Expression::Not(inner) => self.collect(inner),
            Expression::And(inner) | Expression::Or(inner) => {
                inner.iter().for_each(|it| self.collect(it))
            },
            Expression::Shape(shape) => {
                let key: *const Shape = &raw const **shape;
                // The shapes in a part that is included are there already.
                if self.numbers.contains_key(&key) {
                    return;
                }
                self.numbers.insert(key, self.shapes.len());
                let mut constraints = Vec::new();
                if let Some(part) = &shape.part {
                    part.constraints(self.schema, &mut constraints);
                }
                let values: Vec<_> = constraints.iter().map(|it| it.value).collect();
                self.shapes.push((shape, constraints));
                values.into_iter().for_each(|it| self.collect(it));
            },
        }
    }

    fn needs(&self, at: usize) -> Vec<Need> {
        let (shape, constraints) = &self.shapes[at];
        let mut needs = Vec::new();
        for constraint in constraints {
            let extra = shape.extra.contains(&constraint.predicate);
            let mut seen = BTreeSet::new();
            self.shapes_in(constraint.value, false, &mut seen, &mut |to, odd| {
                needs.push(Need {
                    to,
                    negated: odd || extra,
                });
            });
        }
        needs
    }

    /// The shapes in an expression, each with whether an odd number of `NOT`s is before it.
    fn shapes_in(
        &self,
        expression: &Expression,
        odd: bool,
        seen: &mut BTreeSet<(usize, bool)>,
        give: &mut impl FnMut(usize, bool),
    ) {
        match expression {
            Expression::Any | Expression::IsIri(_) | Expression::One(_) => {},
            Expression::Has(shape) => {
                if seen.insert((*shape, odd)) {
                    self.shapes_in(&self.schema[*shape], odd, seen, give);
                }
            },
            Expression::Not(inner) => self.shapes_in(inner, !odd, seen, give),
            Expression::And(inner) | Expression::Or(inner) => {
                inner
                    .iter()
                    .for_each(|it| self.shapes_in(it, odd, seen, give));
            },
            Expression::Shape(shape) => give(self.numbers[&(&raw const **shape)], odd),
        }
    }

    /// Whether each node conforms, by the shapes with a label.
    pub(super) fn check(&self, triples: &[Triple]) -> Vec<Vec<bool>> {
        let mut typing = vec![vec![true; NODES.into()]; self.shapes.len()];
        for stratum in &self.strata {
            // The most pairs that can be true together.
            loop {
                let pairs = stratum
                    .iter()
                    .flat_map(|&at| (0..NODES).map(move |node| (at, node)));
                let mut wrong = pairs.filter(|&(at, node)| {
                    typing[at][usize::from(node)] && !self.matches(at, node, triples, &typing)
                });
                let Some((at, node)) = wrong.next() else {
                    break;
                };
                typing[at][usize::from(node)] = false;
            }
        }
        let of_label = |it: &Expression| {
            (0..NODES)
                .map(|node| self.satisfies(it, node, &typing))
                .collect()
        };
        self.schema.iter().map(of_label).collect()
    }

    fn satisfies(&self, expression: &Expression, node: Node, typing: &[Vec<bool>]) -> bool {
        match expression {
            Expression::Any => true,
            Expression::IsIri(is) => (node < IRIS) == *is,
            Expression::One(nodes) => nodes.contains(&node),
            Expression::Has(shape) => self.satisfies(&self.schema[*shape], node, typing),
            Expression::Not(inner) => !self.satisfies(inner, node, typing),
            Expression::And(inner) => inner.iter().all(|it| self.satisfies(it, node, typing)),
            Expression::Or(inner) => inner.iter().any(|it| self.satisfies(it, node, typing)),
            Expression::Shape(shape) => {
                typing[self.numbers[&(&raw const **shape)]][usize::from(node)]
            },
        }
    }

    fn matches(&self, at: usize, node: Node, triples: &[Triple], typing: &[Vec<bool>]) -> bool {
        let (shape, constraints) = &self.shapes[at];
        let outgoing = triples
            .iter()
            .filter(|it| it.0 == node)
            .map(|it| (false, it.1, it.2));
        let incoming = triples
            .iter()
            .filter(|it| it.2 == node)
            .map(|it| (true, it.1, it.0));
        // The numbers of triples that the constraints can get.
        let mut ways = BTreeSet::from([vec![0; constraints.len()]]);
        for (inverse, predicate, value) in outgoing.chain(incoming) {
            let about = |it: &Constraint<'_>| it.inverse == inverse && it.predicate == predicate;
            if !constraints.iter().any(about) {
                if shape.closed && !inverse {
                    return false;
                }
                continue;
            }
            let fits = |it: &Constraint<'_>| about(it) && self.satisfies(it.value, value, typing);
            let fitting: Vec<_> = (0..constraints.len())
                .filter(|&it| fits(&constraints[it]))
                .collect();
            if fitting.is_empty() {
                if inverse || !shape.extra.contains(&predicate) {
                    return false;
                }
                continue;
            }
            let with = |way: &Vec<usize>, it: usize| {
                let mut way = way.clone();
                way[it] += 1;
                way
            };
            ways = ways
                .iter()
                .flat_map(|way| fitting.iter().map(move |&it| with(way, it)))
                .collect();
        }
        let accepts = |part: &Part, way: &[usize]| part.accepts(self.schema, &mut { way });
        shape
            .part
            .as_ref()
            .is_none_or(|part| ways.iter().any(|way| accepts(part, way)))
    }
}

/// The labels in an expression that are about the same node.
fn labels(expression: &Expression, give: &mut impl FnMut(usize)) {
    match expression {
        Expression::Has(shape) => give(*shape),
        Expression::Not(inner) => labels(inner, give),
        Expression::And(inner) | Expression::Or(inner) => {
            inner.iter().for_each(|it| labels(it, give))
        },
        Expression::Any | Expression::IsIri(_) | Expression::One(_) | Expression::Shape(_) => {},
    }
}

/// Adds what can be reached by several steps.
fn close(leads: &mut [Vec<bool>]) {
    for by in 0..leads.len() {
        for from in 0..leads.len() {
            if leads[from][by] {
                let further = leads[by].clone();
                leads[from]
                    .iter_mut()
                    .zip(further)
                    .for_each(|(it, further)| *it |= further);
            }
        }
    }
}
