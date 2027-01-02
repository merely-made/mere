use std::collections::{BTreeMap, BTreeSet};

use oxrdf::{NamedNode, Triple, Variable};
use spargebra::algebra::{AggregateExpression, Expression, QueryExpression};
use spargebra::term::TermTemplate;
use spargebra::vocab::sparql as op;
use spargebra::{Query, SparqlParser};

use super::validate::{Element, Group};
use super::{BASE_GRAPH, RuleError, ValidatedRule};

pub(super) mod canonical;
mod identity;
mod lex;

use self::canonical::{RuleBlanks, stable_identifiers};
use self::lex::tokens;

pub(super) struct Parsed {
    pub rules: Vec<ValidatedRule>,
    pub data: Vec<Triple>,
    pub canonical: Vec<u8>,
    pub imports: bool,
    pub unsupported_data: bool,
    pub well_formed: Result<(), RuleError>,
}

fn syntax(message: impl ToString) -> RuleError {
    RuleError::Syntax(message.to_string())
}

struct Tokens<'a> {
    source: &'a str,
    remaining: &'a [&'a str],
}

impl<'a> Tokens<'a> {
    fn expect(&mut self, word: &str) -> Result<(), RuleError> {
        self.take(word)
            .then_some(())
            .ok_or_else(|| syntax(format!("expected {word}")))
    }

    fn take(&mut self, word: &str) -> bool {
        if self
            .remaining
            .first()
            .is_some_and(|token| token.eq_ignore_ascii_case(word))
        {
            self.remaining = &self.remaining[1..];
            true
        } else {
            false
        }
    }

    fn next(&mut self) -> Result<&'a str, RuleError> {
        let (first, rest) = self
            .remaining
            .split_first()
            .ok_or_else(|| syntax("unexpected end"))?;
        self.remaining = rest;
        Ok(first)
    }

    fn text(&self, parts: &[&str]) -> &'a str {
        let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
            return "";
        };
        let base = self.source.as_ptr() as usize;
        &self.source[(first.as_ptr() as usize - base)..(last.as_ptr() as usize - base + last.len())]
    }

    fn inner(&mut self, open: &str, close: &str) -> Result<&'a [&'a str], RuleError> {
        self.expect(open)?;
        let mut depth = 1;
        for (index, token) in self.remaining.iter().enumerate() {
            if *token == open {
                depth += 1;
            } else if *token == close {
                depth -= 1;
                if depth == 0 {
                    let inner = &self.remaining[..index];
                    self.remaining = &self.remaining[index + 1..];
                    return Ok(inner);
                }
            }
        }
        Err(syntax(format!("unclosed {open}")))
    }

    fn group(&mut self) -> Result<Element, RuleError> {
        let keys = if self.take("BY") {
            let index = self
                .remaining
                .iter()
                .position(|token| *token == "{")
                .ok_or_else(|| syntax("missing group pattern"))?;
            let (keys, rest) = self.remaining.split_at(index);
            if keys.is_empty() || keys.iter().any(|key| !variable(key)) {
                return Err(syntax("GROUP BY requires a list of variables"));
            }
            self.remaining = rest;
            keys.iter()
                .map(|key| parse_variable(key))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            Vec::new()
        };
        let elements = self.pattern(Mode::Group)?;
        self.expect("[")?;
        let mut aggregations = Vec::new();
        if !self.take("]") {
            loop {
                let target = parse_variable(self.next()?)?;
                self.expect(":=")?;
                let function = self.next()?.to_ascii_uppercase();
                let function = match function.as_str() {
                    "COUNT" => op::AGG_COUNT,
                    "MIN" => op::AGG_MIN,
                    "MAX" => op::AGG_MAX,
                    "SUM" => op::AGG_SUM,
                    _ => return Err(syntax("unknown aggregation function")),
                };
                self.expect("(")?;
                let count = function == op::AGG_COUNT;
                let distinct = count && self.take("DISTINCT");
                let argument = self.next()?;
                let aggregation = if count && argument == "*" {
                    AggregateExpression::CountSolutions { distinct }
                } else {
                    AggregateExpression::FunctionCall {
                        name: function,
                        scalarvals: BTreeMap::new(),
                        expr: Expression::Variable(parse_variable(argument)?),
                        distinct,
                    }
                };
                self.expect(")")?;
                aggregations.push((target, aggregation));
                if self.take("]") {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(Element::Group(Group {
            keys,
            elements,
            aggregations,
        }))
    }

    fn pattern(&mut self, mode: Mode) -> Result<Vec<Element>, RuleError> {
        let inner = self.inner("{", "}")?;
        let mut pattern = Self {
            source: self.source,
            remaining: inner,
        };
        let mut elements = Vec::new();
        let mut tail = pattern.remaining;
        while let Some(&token) = pattern.remaining.first() {
            let upper = token.to_ascii_uppercase();
            if matches!(
                upper.as_str(),
                "OPTIONAL"
                    | "SERVICE"
                    | "GRAPH"
                    | "UNION"
                    | "VALUES"
                    | "MINUS"
                    | "SELECT"
                    | "BIND"
                    | "EXISTS"
            ) {
                return Err(syntax(format!("{token} is outside the rule grammar")));
            }
            if matches!(upper.as_str(), "SET" | "NOT" | "GROUP" | "FILTER") {
                let triples = pattern.text(&tail[..tail.len() - pattern.remaining.len()]);
                if !triples.is_empty() {
                    elements.push(Element::Triples(triples.to_owned()));
                }
                pattern.next()?;
                let element = match upper.as_str() {
                    "SET" if mode != Mode::Negation => {
                        pattern.expect("(")?;
                        let target = parse_variable(pattern.next()?)?;
                        pattern.expect(":=")?;
                        let start = pattern.remaining;
                        let mut depth = 0;
                        loop {
                            match pattern.next()? {
                                "(" => depth += 1,
                                ")" if depth == 0 => break,
                                ")" => depth -= 1,
                                _ => {},
                            }
                        }
                        let expression = &start[..start.len() - pattern.remaining.len() - 1];
                        if expression.iter().any(|e| e.eq_ignore_ascii_case("EXISTS")) {
                            return Err(syntax("EXISTS is outside rule expressions"));
                        }
                        let expression = pattern.text(expression);
                        Element::Assignment(target, expression.to_owned())
                    },
                    "NOT" if mode == Mode::Body => {
                        let ground = pattern.take("GROUND");
                        let elements = pattern.pattern(Mode::Negation)?;
                        Element::Negation { ground, elements }
                    },
                    "GROUP" if mode == Mode::Body => pattern.group()?,
                    "FILTER" => {
                        let start = pattern.remaining;
                        if start.first() != Some(&"(") {
                            pattern.next()?;
                        }
                        let expression = pattern.inner("(", ")")?;
                        if expression.iter().any(|e| e.eq_ignore_ascii_case("EXISTS")) {
                            return Err(syntax("EXISTS is outside rule expressions"));
                        }
                        let expression =
                            pattern.text(&start[..start.len() - pattern.remaining.len()]);
                        Element::Filter(expression.to_owned())
                    },
                    _ => return Err(syntax(format!("{token} cannot appear in this pattern"))),
                };
                elements.push(element);
                pattern.take(".");
                tail = pattern.remaining;
            } else {
                if token == "{" && pattern.remaining.get(1) != Some(&"|") {
                    return Err(syntax("unexpected nested group pattern"));
                }
                pattern.remaining = &pattern.remaining[1..];
            }
        }
        let triples = pattern.text(tail);
        if !triples.is_empty() {
            elements.push(Element::Triples(triples.to_owned()));
        }
        Ok(elements)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Body,
    Negation,
    Group,
}

fn variable(token: &str) -> bool {
    token.starts_with(['?', '$']) && token.len() > 1
}

fn parse_variable(token: &str) -> Result<Variable, RuleError> {
    if !variable(token) {
        return Err(syntax("expected a variable"));
    }
    Variable::new(token[1..].to_owned()).map_err(syntax)
}

fn ground_pattern(ground: bool, body: QueryExpression) -> QueryExpression {
    if ground {
        QueryExpression::Graph {
            name: NamedNode::new_unchecked(BASE_GRAPH).into(),
            inner: Box::new(body),
        }
    } else {
        body
    }
}

pub(super) fn query_pattern(
    prologue: &str,
    body: &str,
    base: Option<&str>,
) -> Result<QueryExpression, RuleError> {
    let (_, query) = construct(prologue, "", body, base)?;
    let Query::Construct(spargebra::query::ConstructQuery {
        expression: pattern,
        ..
    }) = query
    else {
        unreachable!("construct query")
    };
    if let QueryExpression::Project { inner, .. } = pattern {
        Ok(*inner)
    } else {
        Ok(pattern)
    }
}

pub(super) fn expression(
    var: Option<&Variable>,
    expression: &str,
    prologue: &str,
    base: Option<&str>,
) -> Result<Expression, RuleError> {
    let text = if let Some(var) = var {
        format!("BIND({expression} AS {var})")
    } else {
        format!("FILTER {expression}")
    };
    match query_pattern(prologue, &text, base)? {
        QueryExpression::Extend { expression, .. }
        | QueryExpression::Filter {
            expr: expression, ..
        } => Ok(expression),
        _ => Err(syntax("expected expression")),
    }
}

fn join(left: QueryExpression, right: QueryExpression) -> QueryExpression {
    if matches!(&left, QueryExpression::Bgp { patterns } if patterns.is_empty()) {
        right
    } else {
        QueryExpression::Join {
            left: Box::new(left),
            right: Box::new(right),
        }
    }
}

fn lower(
    elements: &[Element],
    blanks: &mut RuleBlanks,
    authored: &BTreeSet<&str>,
    prologue: &str,
    base: Option<&str>,
) -> Result<QueryExpression, RuleError> {
    let mut pattern = QueryExpression::default();
    for element in elements {
        pattern = match element {
            Element::Triples(text) => {
                let mut part = query_pattern(prologue, text, base)?;
                blanks.body(&mut part, text, authored);
                join(pattern, part)
            },
            Element::Filter(text) => QueryExpression::Filter {
                expr: expression(None, text, prologue, base)?,
                inner: Box::new(pattern),
            },
            Element::Assignment(variable, text) => QueryExpression::Extend {
                expression: expression(Some(variable), text, prologue, base)?,
                variable: variable.clone(),
                inner: Box::new(pattern),
            },
            Element::Negation { ground, elements } => {
                let negation =
                    ground_pattern(*ground, lower(elements, blanks, authored, prologue, base)?);
                QueryExpression::Filter {
                    expr: Expression::FunctionCall(
                        op::LOGICAL_NOT,
                        vec![Expression::Exists(Box::new(negation))],
                    ),
                    inner: Box::new(pattern),
                }
            },
            Element::Group(group) => join(
                pattern,
                QueryExpression::Group {
                    inner: Box::new(lower(&group.elements, blanks, authored, prologue, base)?),
                    variables: group.keys.clone(),
                    aggregates: group.aggregations.clone(),
                },
            ),
        };
    }
    Ok(pattern)
}

fn parser(base: Option<&str>) -> Result<SparqlParser, RuleError> {
    if let Some(base) = base {
        SparqlParser::new().with_base_iri(base).map_err(syntax)
    } else {
        Ok(SparqlParser::new())
    }
}

fn resolve_iri(prologue: &str, iri: &str, base: Option<&str>) -> Result<NamedNode, RuleError> {
    let (head, _) = construct(prologue, iri, "", base)?;
    match head.first().map(|pattern| &pattern.subject) {
        Some(spargebra::term::TermTemplate::NamedNode(node)) => Ok(node.clone()),
        _ => Err(syntax("expected rule or import IRI")),
    }
}

pub(super) fn construct(
    prologue: &str,
    head: &str,
    body: &str,
    base: Option<&str>,
) -> Result<(Vec<spargebra::term::TripleTemplate>, Query), RuleError> {
    let query = parser(base)?
        .parse_query(&format!(
            "{prologue} CONSTRUCT {{ {head} }} WHERE {{ {body} }}"
        ))
        .map_err(syntax)?;
    let Query::Construct(spargebra::query::ConstructQuery { template, .. }) = &query else {
        unreachable!("construct query")
    };
    Ok((template.clone(), query))
}

pub(super) fn parse(
    source: &str,
    base: Option<&str>,
    max_rules: usize,
) -> Result<Parsed, RuleError> {
    let tokens = tokens(source);
    let authored: BTreeSet<_> = tokens
        .iter()
        .filter_map(|token| token.strip_prefix(['?', '$']))
        .collect();
    let mut input = Tokens {
        source,
        remaining: &tokens,
    };
    let mut prologue = String::new();
    let mut rendered = String::new();
    let mut data_blanks = BTreeMap::new();
    let mut parsed = Parsed {
        rules: Vec::new(),
        data: Vec::new(),
        canonical: Vec::new(),
        imports: false,
        unsupported_data: false,
        well_formed: Ok(()),
    };
    while !input.remaining.is_empty() {
        let next = input.next()?;
        let start = &input.remaining[..];
        match next.to_ascii_uppercase().as_str() {
            "BASE" | "PREFIX" => {
                if next.eq_ignore_ascii_case("PREFIX") {
                    input.next()?;
                }
                input.next()?;
                prologue.push_str(next);
                prologue.push(' ');
                prologue.push_str(input.text(&start[..start.len() - input.remaining.len()]));
                prologue.push('\n');
                construct(&prologue, "", "", base)?;
            },
            "VERSION" => {
                let version = input.next()?;
                if !(version.len() > 1
                    && version.starts_with(['"', '\''])
                    && version.ends_with(['"', '\''])
                    && version.as_bytes().first() == version.as_bytes().last()
                    && !version.starts_with("\"\"\"")
                    && !version.starts_with("'''"))
                {
                    return Err(syntax("expected a short version string"));
                }
            },
            "IMPORTS" => {
                let iri = input.next()?;
                resolve_iri(&prologue, &format!("{iri} <urn:p> <urn:o>"), base)?;
                parsed.imports = true;
            },
            "DATA" => {
                let inner = input.inner("{", "}")?;
                let text = input.text(inner);
                let data = match parser(base)?
                    .parse_update(&format!("{prologue} INSERT DATA {{ {text} }}"))
                {
                    Ok(data) => data,
                    Err(error) => {
                        let (template, _) = construct(&prologue, text, "", base)?;
                        if template.iter().any(|triple| {
                            matches!(
                                triple.subject,
                                TermTemplate::Literal(_) | TermTemplate::Triple(_)
                            )
                        }) && template
                            .iter()
                            .all(|triple| !super::validate::contains_variable(triple))
                        {
                            parsed.unsupported_data = true;
                            continue;
                        }
                        return Err(syntax(error));
                    },
                };
                let canonical =
                    stable_identifiers(&identity::data(&data)?, &authored, &mut data_blanks);
                rendered.push_str(&canonical);
                let data = SparqlParser::new()
                    .parse_update(&canonical)
                    .map_err(syntax)?;
                let [
                    spargebra::update::UpdateOperation::InsertData(
                        spargebra::update::InsertDataOperation { data },
                    ),
                ] = data.operations.as_slice()
                else {
                    return Err(syntax("expected inline data"));
                };
                for quad in data {
                    if quad.graph_name != spargebra::term::GraphName::DefaultGraph {
                        return Err(syntax("DATA cannot declare a named graph"));
                    }
                    parsed.data.push(Triple::new(
                        quad.subject.clone(),
                        quad.predicate.clone(),
                        quad.object.clone(),
                    ));
                }
            },
            "RULE" => {
                if parsed.rules.len() >= max_rules {
                    return Err(RuleError::RuleLimit { max: max_rules });
                }
                let name = if input.remaining.first() == Some(&"{") {
                    None
                } else {
                    let iri = input.next()?;
                    Some(resolve_iri(
                        &prologue,
                        &format!("{iri} <urn:p> <urn:o>"),
                        base,
                    )?)
                };
                let head = input.inner("{", "}")?;
                input.expect("WHERE")?;
                let ground = input.take("GROUND");
                let elements = input.pattern(Mode::Body)?;
                let (mut head, query) = construct(&prologue, input.text(head), "", base)?;
                let Query::Construct(spargebra::query::ConstructQuery { base_iri, .. }) = query
                else {
                    unreachable!("construct query")
                };
                let mut blanks = RuleBlanks::default();
                for triple in &mut head {
                    blanks.triple(triple);
                }

                let pattern = ground_pattern(
                    ground,
                    lower(&elements, &mut blanks, &authored, &prologue, base)?,
                );
                let written = identity::construct(
                    base_iri.as_ref().map(|iri| iri.as_str()),
                    &head,
                    &pattern,
                )?;
                let canonical =
                    stable_identifiers(&blanks.restore(&written), &authored, &mut BTreeMap::new());
                if let Some(name) = &name {
                    rendered.push_str(&format!("{name}\n"));
                }
                rendered.push_str(&canonical);
                rendered.push('\n');
                if parsed.well_formed.is_ok() {
                    parsed.well_formed =
                        super::validate::well_formed(&head, &elements, &prologue, base);
                }
                let run_once = elements
                    .iter()
                    .any(|element| matches!(element, Element::Assignment(..) | Element::Group(..)))
                    || head.iter().any(super::validate::allocates_head);
                parsed.rules.push(ValidatedRule {
                    name,
                    base_iri: base_iri.map(|iri| iri.into_inner().to_string()),
                    head,
                    anonymous: blanks.anonymous,
                    body: pattern,
                    canonical,
                    stratum: 0,
                    run_once,
                });
            },
            _ => return Err(syntax(format!("unexpected rule-set token {next}"))),
        }
    }
    parsed.canonical = eidetic::pack::to_canonical(&rendered).map_err(syntax)?;
    Ok(parsed)
}
