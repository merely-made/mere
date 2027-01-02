//! The rule digest covers a historical SPARQL spelling, not the query printer's
//! current choice of whitespace, operators or parentheses. Only RL constructs
//! reach this writer. Keep the syntax and the ordinary query display independent.
use super::super::validate::{Names, express_variables};
use super::{RuleError, syntax};
use oxrdf::NamedNode;
use spargebra::algebra::{AggregateExpression, Expression as Expr, QueryExpression as Body};
use spargebra::term::{GraphName, TripleTemplate};
use spargebra::update::UpdateOperation;
use std::fmt::{self, Display, Write};

pub(super) fn data(update: &spargebra::Update) -> Result<String, RuleError> {
    let [UpdateOperation::InsertData(op)] = update.operations.as_slice() else {
        return Err(syntax("expected inline data"));
    };
    let mut out = String::from("INSERT DATA {\n");
    for q in &op.data {
        if q.graph_name != GraphName::DefaultGraph {
            return Err(syntax("DATA cannot declare a named graph"));
        }
        writeln!(out, "\t{} {} {} .", q.subject, q.predicate, q.object).unwrap();
    }
    out.push_str("} ;\n");
    Ok(out)
}

pub(super) fn construct(
    base: Option<&str>,
    head: &[TripleTemplate],
    body: &Body,
) -> Result<String, RuleError> {
    let mut out = String::new();
    if let Some(base) = base {
        writeln!(out, "BASE <{base}>").unwrap();
    }
    out.push_str("CONSTRUCT { ");
    for t in head {
        write!(out, "{t} . ").unwrap();
    }
    write!(
        out,
        "}} WHERE {{ SELECT * WHERE {{ {} }} }}",
        Elements(body, &Names::new())
    )
    .map_err(|_| syntax("outside the rule grammar"))?;
    Ok(out)
}

struct Elements<'a>(&'a Body, &'a Names);

fn changes_left(mut part: &Body) -> bool {
    while let Body::Join { left, .. } = part {
        part = left;
    }
    matches!(part, Body::Filter { .. } | Body::Extend { .. })
}

fn first(f: &mut fmt::Formatter<'_>, inner: &Body, names: &Names) -> fmt::Result {
    if let Body::Filter { expr, .. } = inner {
        let mut used = Names::new();
        express_variables(expr, &mut used);
        if !used.is_disjoint(names) {
            return write!(f, "{{ {} }}", Elements(inner, &Names::new()));
        }
    }
    write!(f, "{}", Elements(inner, names))
}

impl Display for Elements<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let later = self.1;
        match self.0 {
            Body::Bgp { patterns } => {
                for t in patterns {
                    write!(f, "{t} .")?;
                }
                Ok(())
            },
            Body::Path {
                subject,
                path,
                object,
            } => write!(f, "{subject} {path} {object} ."),
            Body::Join { left, right } => {
                let mut names = later.clone();
                right.on_in_scope_variable(|v| {
                    names.insert(v.as_str().to_owned());
                });
                first(f, left, &names)?;
                if changes_left(right) {
                    write!(f, " {{ {} }}", Elements(right, &Names::new()))
                } else {
                    write!(f, " {}", Elements(right, later))
                }
            },
            Body::Filter { expr, inner } => {
                first(f, inner, later)?;
                write!(f, " FILTER({})", Value(expr, 0))
            },
            Body::Extend {
                inner,
                variable,
                expression,
            } => {
                let mut names = later.clone();
                names.insert(variable.as_str().to_owned());
                first(f, inner, &names)?;
                write!(f, " BIND({} AS {variable})", Value(expression, 0))
            },
            Body::Graph { name, inner } => {
                write!(f, "GRAPH {name} {{ {} }}", Elements(inner, &Names::new()))
            },
            Body::Group {
                inner,
                variables,
                aggregates,
            } => {
                f.write_str("{SELECT")?;
                for (v, aggregate) in aggregates {
                    f.write_str(" (")?;
                    let (name, distinct, argument) = match aggregate {
                        AggregateExpression::CountSolutions { distinct } => {
                            ("COUNT", distinct, None)
                        },
                        AggregateExpression::FunctionCall {
                            name,
                            expr,
                            distinct,
                            ..
                        } => (
                            match local(name) {
                                "agg-count" => "COUNT",
                                "agg-min" => "MIN",
                                "agg-max" => "MAX",
                                "agg-sum" => "SUM",
                                _ => return Err(fmt::Error),
                            },
                            distinct,
                            Some(expr),
                        ),
                    };
                    write!(f, "{name}(")?;
                    if *distinct {
                        f.write_str("DISTINCT ")?;
                    }
                    if let Some(expr) = argument {
                        write!(f, "{}", Value(expr, 0))?;
                    } else {
                        f.write_char('*')?;
                    }
                    write!(f, ") AS {v})")?;
                }
                for v in variables {
                    write!(f, " {v}")?;
                }
                write!(f, " WHERE {{ {} }}", Elements(inner, &Names::new()))?;
                if !variables.is_empty() {
                    f.write_str(" GROUP BY")?;
                    for v in variables {
                        write!(f, " {v}")?;
                    }
                }
                f.write_char('}')
            },
            _ => Err(fmt::Error),
        }
    }
}

fn local(name: &NamedNode) -> &str {
    name.as_str()
        .strip_prefix("http://www.w3.org/ns/sparql#")
        .unwrap_or_default()
}

fn arguments(f: &mut fmt::Formatter<'_>, items: &[Expr]) -> fmt::Result {
    f.write_char('(')?;
    for (index, item) in items.iter().enumerate() {
        if index != 0 {
            f.write_str(", ")?;
        }
        write!(f, "{}", Value(item, 0))?;
    }
    f.write_char(')')
}

// The second field is the minimum precedence allowed without brackets.
struct Value<'a>(&'a Expr, u8);
impl Display for Value<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = |e| Value(e, 0);
        match self.0 {
            Expr::NamedNode(n) => n.fmt(f),
            Expr::Variable(v) => v.fmt(f),
            Expr::Literal(l) => l.fmt(f),
            Expr::Bound(v) => write!(f, "BOUND({v})"),
            Expr::Exists(body) => write!(f, "EXISTS {{ {} }}", Elements(body, &Names::new())),
            Expr::Or(l, r) => write!(f, "({} || {})", value(l), value(r)),
            Expr::And(l, r) => write!(f, "({} && {})", value(l), value(r)),
            Expr::If(c, t, e) => write!(f, "IF({}, {}, {})", value(c), value(t), value(e)),
            Expr::In(item, items) => {
                write!(f, "({} IN ", value(item))?;
                arguments(f, items)?;
                f.write_char(')')
            },
            Expr::Coalesce(items) => {
                f.write_str("COALESCE")?;
                arguments(f, items)
            },
            Expr::FunctionCall(name, args) => {
                let id = local(name);
                let op = match id {
                    "equals" | "not-equals" => "=",
                    "greater-than" => ">",
                    "greater-than-or-equal" => ">=",
                    "less-than" => "<",
                    "less-than-or-equal" => "<=",
                    "add" | "unary-plus" => "+",
                    "subtract" | "unary-minus" => "-",
                    "multiply" => "*",
                    "divide" => "/",
                    "logical-not" => "!",
                    _ => "",
                };
                match args.as_slice() {
                    [Expr::Exists(body)] if op == "!" => {
                        write!(f, "NOT EXISTS {{ {} }}", Elements(body, &Names::new()))
                    },
                    [e] if matches!(id, "logical-not" | "unary-minus" | "unary-plus") => {
                        if self.1 > 2 {
                            f.write_char('(')?;
                        }
                        write!(f, "{op}{}", Value(e, 3))?;
                        if self.1 > 2 {
                            f.write_char(')')?;
                        }
                        Ok(())
                    },
                    [l, r] if matches!(id, "add" | "subtract" | "multiply" | "divide") => {
                        let level = u8::from(matches!(id, "multiply" | "divide"));
                        if self.1 > level {
                            f.write_char('(')?;
                        }
                        write!(f, "{} {op} {}", Value(l, level), Value(r, level + 1))?;
                        if self.1 > level {
                            f.write_char(')')?;
                        }
                        Ok(())
                    },
                    [l, r] if matches!(op, "=" | ">" | ">=" | "<" | "<=") => {
                        let negated = id == "not-equals";
                        if negated {
                            if self.1 > 2 {
                                f.write_char('(')?;
                            }
                            f.write_char('!')?;
                        }
                        write!(f, "({} {op} {})", value(l), value(r))?;
                        if negated && self.1 > 2 {
                            f.write_char(')')?;
                        }
                        Ok(())
                    },
                    _ => {
                        function(f, name)?;
                        arguments(f, args)
                    },
                }
            },
        }
    }
}

fn function(f: &mut fmt::Formatter<'_>, name: &NamedNode) -> fmt::Result {
    let id = local(name);
    match id {
        "sameTerm" => f.write_str("sameTerm")?,
        "uri" => f.write_str("IRI")?,
        "isURI" => f.write_str("isIRI")?,
        "isIRI" | "isBlank" | "isLiteral" | "isNumeric" | "isTriple" => {
            write!(f, "is{}", id[2..].to_ascii_uppercase())?
        },
        "hasLang" | "hasLangdir" => write!(f, "has{}", id[3..].to_ascii_uppercase())?,
        "encodeForUri" => f.write_str("ENCODE_FOR_URI")?,
        "str" | "lang" | "langdir" | "datatype" | "iri" | "bnode" | "strdt" | "strlang"
        | "strlangdir" | "uuid" | "struuid" | "strlen" | "substr" | "ucase" | "lcase"
        | "strstarts" | "strends" | "contains" | "strbefore" | "strafter" | "concat"
        | "langMatches" | "regex" | "replace" | "abs" | "round" | "ceil" | "floor" | "rand"
        | "now" | "year" | "month" | "day" | "hours" | "minutes" | "seconds" | "timezone"
        | "tz" | "triple" | "subject" | "predicate" | "object" | "md5" | "sha1" | "sha256"
        | "sha384" | "sha512" => f.write_str(&id.to_ascii_uppercase())?,
        _ => Display::fmt(name, f)?,
    }
    Ok(())
}
