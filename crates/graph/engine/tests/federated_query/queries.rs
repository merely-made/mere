//! Random queries that ask servers.

use std::fmt::{self, Write};

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, select, subsequence};

use super::{ONE, TWO};

pub const VARIABLES: [&str; 7] = ["x", "y", "z", "w", "m", "n", "q"];

/// Some queries have fewer variables, so that more of their parts share one.
const MERGED: [Merged; 4] = [
    &[],
    &[("?w", "?y")],
    &[("?z", "?x"), ("?w", "?y")],
    &[("?m", "?z"), ("?n", "?y")],
];

/// What can stand around a group, `@`.
const LAYERS: &str = "
    ?x :p ?y . @
    ?x :p ?z . @
    ?z :p ?y . @
    @ ?z :q ?x .
    @ ?z :p ?z .
    OPTIONAL { ?x :q ?z } @
    ?z :q ?q . OPTIONAL { ?z :p ?y } @
    { ?x :p ?z } UNION { ?x :q ?y } @
    VALUES (?x ?z) { (:a 1) (:b UNDEF) (UNDEF 2) } @
    @ VALUES ?y { 1 2 :a }
    ?x :p ?y . OPTIONAL @
    ?x :p ?z . OPTIONAL @
    ?z :p ?y . OPTIONAL @
    ?z :q ?q . OPTIONAL @
    @ OPTIONAL { ?x :q ?z }
    @ OPTIONAL { ?z :q ?y }
    @ OPTIONAL { ?x :q ?z FILTER(?y = 1) }
    ?x :p ?y . MINUS @
    ?x :p ?z . MINUS @
    @ MINUS { ?x :q ?y }
    @ MINUS { ?x :q ?z }
    @ MINUS { ?z :p 1 }
    @ MINUS { ?x :p ?q OPTIONAL { ?q :q ?z } }
    ?x :p ?y . LATERAL @
    ?x :p ?z . LATERAL @
    ?z :p ?y . LATERAL @
    ?x :p ?y . OPTIONAL { ?x :q ?z } LATERAL @
    @ LATERAL { ?x :q ?z }
    @ LATERAL { SELECT ?x { ?x :q ?z FILTER(?z != 1) } }
    @ UNION { ?x :p ?z }
    @ UNION { ?z :q ?y }
    { ?y :p ?z } UNION @
    @ FILTER(?x != :a)
    @ FILTER(?y = 1)
    @ FILTER(?z = 1)
    @ FILTER(?z)
    @ FILTER(!?z)
    @ FILTER(BOUND(?z))
    @ FILTER(!BOUND(?z))
    @ FILTER(!BOUND(?y))
    @ FILTER(?x = ?z || ?y = 1)
    @ FILTER(COALESCE(?z, ?y) = 1)
    @ FILTER EXISTS { ?x :q ?z }
    @ FILTER NOT EXISTS { ?x :q ?y }
    @ FILTER NOT EXISTS { ?z :q ?q FILTER(?y = 1) }
    @ FILTER NOT EXISTS { MINUS { ?z :p ?y } }
    ?x :p ?y . FILTER EXISTS @
    ?x :p ?z . FILTER EXISTS @
    ?z :p ?y . FILTER NOT EXISTS @
    ?x :p ?z . OPTIONAL { ?x :q ?y FILTER(?y = 1 || EXISTS @ ) }
    @ BIND(?x + 1 AS ?z)
    @ BIND(?y + 1 AS ?z)
    @ BIND(?y AS ?z)
    @ BIND(?z AS ?y)
    @ BIND(?q AS ?z)
    @ BIND(1 AS ?z)
    @ BIND(BOUND(?x) AS ?z)
    @ BIND(BOUND(?y) AS ?z)
    @ BIND(BOUND(?z) AS ?y)
    @ BIND(BOUND(?z) AS ?q)
    @ BIND(EXISTS { ?x :q ?y } AS ?z)
    ?x :p ?y . BIND(EXISTS @ AS ?z)
    { SELECT ?x @ }
    { SELECT ?y @ }
    { SELECT ?z @ }
    { SELECT ?x ?y @ }
    { SELECT ?x ?z @ }
    { SELECT DISTINCT ?y ?z @ }
    { SELECT * @ SORTED LIMIT 1 }
    { SELECT ?x ?y @ SORTED LIMIT 2 }
    { SELECT ?x (COUNT(?y) AS ?z) @ GROUP BY ?x }
    { SELECT ?y (MIN(STR(?x)) AS ?z) @ GROUP BY ?y }
    { SELECT ?z (COUNT(*) AS ?y) @ GROUP BY ?z }
    { SELECT ?y (SAMPLE(1) AS ?z) @ GROUP BY ?y HAVING(COUNT(?x) > 1) }
    { SELECT (COUNT(*) AS ?z) @ }
    GRAPH :a @
    GRAPH ?x @
    GRAPH ?y @
    GRAPH ?z @
    GRAPH ?q @
";

pub type Group = Vec<Part>;
pub type Merged = &'static [(&'static str, &'static str)];

/// A part of the text between the brackets of a query.
#[derive(Clone, Debug)]
pub enum Part {
    Text(String),
    /// Words before a group.
    Around(&'static str, Group),
    Union(Group, Group),
    Service {
        silent: bool,
        server: &'static str,
        group: Group,
    },
    /// What a SELECT chooses, its group, and what stands after it.
    Select(&'static str, Group, String),
}

/// The text of a group. `whole` writes a variable for a server as one clause for each server that there is.
pub struct Text<'a> {
    pub group: &'a [Part],
    pub whole: bool,
}

impl fmt::Display for Text<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.whole;
        let text = |group| Text { group, whole };
        f.write_str("{ ")?;
        for part in self.group {
            match part {
                Part::Text(own) => write!(f, "{own} ")?,
                Part::Around(before, group) => write!(f, "{before} {} ", text(group))?,
                Part::Union(a, b) => write!(f, "{} UNION {} ", text(a), text(b))?,
                Part::Select(names, group, end) => {
                    write!(f, "{{ SELECT {names} {} {end} }} ", text(group))?;
                },
                Part::Service {
                    silent,
                    server,
                    group,
                } => {
                    let word = if *silent { "SERVICE SILENT" } else { "SERVICE" };
                    let group = text(group);
                    if !whole || !server.starts_with('?') {
                        write!(f, "{word} {server} {group} ")?;
                        continue;
                    }
                    f.write_str("{ ")?;
                    for one in [ONE, TWO] {
                        write!(
                            f,
                            "{{ VALUES {server} {{ <{one}> }} {word} <{one}> {group} }} UNION "
                        )?;
                    }
                    // A value that names no server is a failure, which SILENT turns into one row.
                    let odd = if *silent { "1 2 1.0" } else { "" };
                    write!(f, "{{ VALUES {server} {{ {odd} }} }} }} ")?;
                },
            }
        }
        f.write_str("}")
    }
}

fn node() -> impl Strategy<Value = &'static str> {
    select(&[":a", ":b", ":c", "1", "2", "1.0"][..])
}

fn variable() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        8 => select(&["?x", "?y", "?z", "?w"][..]),
        1 => select(&["?m", "?n"][..]),
    ]
}

fn term() -> impl Strategy<Value = &'static str> {
    prop_oneof![5 => variable(), 1 => node()]
}

fn triple() -> impl Strategy<Value = String> {
    let subject = prop_oneof![6 => variable(), 1 => select(&[":a", ":b"][..])];
    let predicate =
        prop_oneof![12 => select(&[":p", ":p", ":q"][..]), 1 => variable(), 1 => Just(":p*")];
    (subject, predicate, term()).prop_map(|(s, p, o)| format!("{s} {p} {o} ."))
}

fn condition() -> impl Strategy<Value = String> {
    let signs = [
        "{a} = {t}",
        "{a} != {t}",
        "{a} < {t}",
        "{a} >= {t}",
        "BOUND({a})",
        "!BOUND({a})",
        "isIRI({a})",
        "!isBlank({a})",
        "sameTerm({a}, {t})",
        "COALESCE({a}, {b}) = {t}",
        "{a} IN ({t}, {b}, 1)",
        "IF(BOUND({a}), {a}, 1) = {b}",
        "STRLEN(STR({a})) > 1",
        "!({a} = {t})",
        "{a} = {b} || {a} = {t}",
        "{a} = {b} && {b} != {t}",
        "?m",
        "!?m",
        "?m || {a} = {t}",
    ];
    (select(signs.to_vec()), variable(), variable(), term()).prop_map(filled)
}

fn filled((text, a, b, t): (&str, &str, &str, &str)) -> String {
    text.replace("{a}", a).replace("{b}", b).replace("{t}", t)
}

fn leaf() -> impl Strategy<Value = Part> {
    let new = [
        "BIND({a} AS ?m)",
        "BIND({t} AS ?n)",
        "BIND({a} + 1 AS ?m)",
        "BIND(BOUND({a}) AS ?m)",
        "BIND(!BOUND({a}) AS ?m)",
        "BIND(COALESCE({a}, {b}) AS ?n)",
        "BIND(IF(BOUND({a}), {b}, {t}) AS ?m)",
        "BIND({a} AS ?x)",
    ];
    let new = (select(new.to_vec()), variable(), variable(), term()).prop_map(filled);
    let cell = prop_oneof![4 => node(), 1 => Just("UNDEF")];
    let table = (
        subsequence(&VARIABLES[..], 1..3),
        vec((cell.clone(), cell), 0..4),
    );
    let table = table.prop_map(|(names, rows)| {
        let mut text = "VALUES (".to_owned();
        for name in &names {
            write!(text, " ?{name}").unwrap();
        }
        text.push_str(" ) {");
        for (a, b) in rows {
            let b = if names.len() == 2 { b } else { "" };
            write!(text, " ({a} {b})").unwrap();
        }
        text + " }"
    });
    prop_oneof![
        8 => triple(),
        3 => condition().prop_map(|text| format!("FILTER({text})")),
        2 => new,
        1 => table,
    ]
    .prop_map(Part::Text)
}

/// Mostly something that has rows comes first.
fn begun(group: impl Strategy<Value = Group>) -> impl Strategy<Value = Group> {
    let first = (variable(), select(&[":p", ":p", ":q"][..]), variable());
    let first = first.prop_map(|(s, p, o)| Part::Text(format!("{s} {p} {o} .")));
    (proptest::option::weighted(0.7, first), group).prop_map(|(first, mut group)| {
        group.splice(0..0, first);
        group
    })
}

/// An order of all variables that leaves nothing open, for a LIMIT.
fn sorted() -> String {
    let keys = VARIABLES.map(|v| format!("isBlank(?{v}) isIRI(?{v}) STR(?{v}) DATATYPE(?{v})"));
    format!("ORDER BY {}", keys.join(" "))
}

/// Words before a group.
fn words() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        3 => Just("OPTIONAL"),
        1 => Just("MINUS"),
        2 => Just(""),
        3 => select(&["GRAPH ?z", "GRAPH ?w", "GRAPH :a"][..]),
        2 => select(&["FILTER EXISTS", "FILTER NOT EXISTS"][..]),
        2 => Just("LATERAL"),
    ]
}

/// What a SELECT chooses, and what stands after its group.
fn chosen() -> impl Strategy<Value = (&'static str, String)> {
    let chosen = [
        ("*", ""),
        ("?x ?y", ""),
        ("?x ?y ?m", ""),
        ("?z ?m", ""),
        ("DISTINCT ?x", ""),
        ("?w ?z", ""),
        ("(COUNT(*) AS ?n)", ""),
        ("?x (COUNT(?y) AS ?m)", "GROUP BY ?x"),
        ("?y (MIN(STR(?x)) AS ?m)", "GROUP BY ?y"),
    ];
    let chosen = (select(chosen.to_vec()), proptest::option::of(0..3));
    chosen.prop_map(|((names, end), most)| match most {
        Some(most) if end.is_empty() && !names.contains("COUNT") => {
            (names, format!("{} LIMIT {most}", sorted()))
        },
        _ => (names, end.to_owned()),
    })
}

fn group(inner: BoxedStrategy<Group>) -> BoxedStrategy<Group> {
    let around = (words(), inner.clone());
    let around = around.prop_map(|(words, group)| Part::Around(words, group));
    let union = (inner.clone(), inner.clone()).prop_map(|(a, b)| Part::Union(a, b));

    let named = select(&["<http://one.example/sparql>", "<http://two.example/sparql>"][..]);
    let server = prop_oneof![
        8 => (any::<bool>(), named),
        1 => Just((true, "<http://down.example/sparql>")),
    ];
    let service =
        (server, begun(inner.clone())).prop_map(|((silent, server), group)| Part::Service {
            silent,
            server,
            group,
        });
    let finding = prop_oneof![3 => Just("?x :at ?w ."), 1 => Just("?w :p ?x ."), 1 => Just("")];
    let found = (any::<bool>(), finding, begun(inner.clone()));
    let found = found.prop_map(|(silent, first, group)| {
        let server = "?w";
        let service = Part::Service {
            silent,
            server,
            group,
        };
        Part::Around("", vec![Part::Text(first.to_owned()), service])
    });

    let chosen = (chosen(), inner);
    let chosen = chosen.prop_map(|((names, end), group)| Part::Select(names, group, end));
    let part =
        prop_oneof![5 => leaf(), 4 => around, 1 => union, 6 => service, 2 => found, 2 => chosen];
    vec(part, 1..5).boxed()
}

fn around(layer: &'static str, group: Group) -> Group {
    let (before, after) = layer.split_once('@').unwrap();
    let after = Part::Text(after.replace("SORTED", &sorted()));
    vec![Part::Around(before.trim_end(), group), after]
}

/// One small clause with much around it.
fn layered() -> impl Strategy<Value = Group> {
    let finding = [
        "?x :at ?w . @",
        "?z :at ?w . @",
        "@ ?z :at ?w .",
        "?x :at ?w . LATERAL @",
        "?x :at ?w . OPTIONAL @",
        "?z :at ?w . MINUS @",
        "?z :at ?w . FILTER EXISTS @",
    ];
    let finding = proptest::option::weighted(0.2, select(finding.to_vec()));
    let triple = select(&["?x :p ?y", "?x :p ?y", "?x ?y ?z", "?x :p ?x"][..]);
    let clause = (any::<bool>(), triple, finding).prop_map(|(silent, triple, finding)| {
        let clause = |server| Part::Service {
            silent,
            server,
            group: vec![Part::Text(triple.to_owned())],
        };
        match finding {
            Some(finding) => around(finding, vec![clause("?w")]),
            None => vec![clause("<http://one.example/sparql>")],
        }
    });
    let layers: Vec<_> = LAYERS
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let layers = vec(select(layers), 1..7);
    (clause, layers).prop_map(|(clause, layers)| {
        let around = |group, layer| around(layer, group);
        layers.into_iter().fold(clause, around)
    })
}

pub fn query() -> impl Strategy<Value = (Group, Merged)> {
    let few = || vec(leaf(), 1..3).boxed();
    let grown = |depth, size| few().prop_recursive(depth, size, 4, group);
    let asking = (any::<bool>(), begun(few()));
    let asking = asking.prop_map(|(silent, group)| Part::Service {
        silent,
        server: "<http://one.example/sparql>",
        group,
    });
    let asking = proptest::option::weighted(0.5, asking);
    let all = (
        begun(prop_oneof![grown(2, 8), grown(4, 24)]),
        asking,
        any::<Index>(),
    );
    let all = all.prop_map(|(mut group, asking, at)| {
        let at = at.index(group.len() + 1);
        group.splice(at..at, asking);
        group
    });
    let merged = select(&MERGED[..]);
    prop_oneof![(all, merged), (layered(), Just(MERGED[0]))]
}
