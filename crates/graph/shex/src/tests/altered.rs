//! ShEx's own tests with a few words or fields of their schemas changed: whatever a schema from elsewhere says, reading
//! it and checking data with it comes to an end, with the answers of rudof's engine.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use mere::query::{Ended, QueryLimits};
use serde_json::Value;

use super::extending::Alone;
use super::suite::{Suite, action};
use super::{address, name};
use crate::{CompiledSchema, GraphSelector, Nodes, Parts, Schema, SchemaFormat, ValidationOptions};

struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % end.max(1) as u64).unwrap()
    }
}

/// Words, addresses, texts and single signs.
fn tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(first) = chars.next() {
        let goes_on: fn(char) -> bool = match first {
            it if it.is_whitespace() => char::is_whitespace,
            it if it.is_alphanumeric() || it == '_' => {
                |it| it.is_alphanumeric() || "_:-.".contains(it)
            },
            '<' => |it| it != '>',
            '"' => |it| it != '"',
            '#' => |it| it != '\n',
            _ => |_| false,
        };
        let mut token = String::from(first);
        while let Some(next) = chars.next_if(|it| goes_on(*it)) {
            token.push(next);
        }
        if first == '<' || first == '"' {
            token.extend(chars.next());
        }
        tokens.push(token);
    }
    tokens
}

/// What can stand in the place of another.
fn kind(token: &str) -> usize {
    let kinds: [fn(char) -> bool; 9] = [
        char::is_whitespace,
        |it| it.is_ascii_digit(),
        |it| it.is_ascii_uppercase(),
        |it| it.is_alphabetic() || it == '_',
        |it| it == '<',
        |it| it == '"',
        |it| "*+?".contains(it),
        |it| "([{".contains(it),
        |it| ")]}".contains(it),
    ];
    let first = token.chars().next().unwrap_or(' ');
    let known = kinds.iter().position(|is_it| is_it(first));
    known.unwrap_or(kinds.len())
}

/// The text with one more sign.
fn with_sign(text: &str, random: &mut Random) -> String {
    let more = [
        'é',
        '名',
        '\u{10400}',
        '\u{10FFFF}',
        '\u{300}',
        '\0',
        '\\',
        '%',
        '"',
        ':',
        '.',
        '_',
    ];
    let mut signs: Vec<_> = text.chars().collect();
    let at = random.below(signs.len() + 1);
    signs.insert(at, more[random.below(more.len())]);
    signs.into_iter().collect()
}

fn altered(text: &str, pool: &[String], random: &mut Random) -> String {
    let mut tokens = tokens(text);
    if tokens.is_empty() {
        tokens.push(" ".to_owned());
    }
    for _ in 0..=random.below(3) {
        let at = random.below(tokens.len());
        let other = random.below(tokens.len());
        let from_pool = pool[random.below(pool.len())].clone();
        let alike = |it: &&String| kind(it) == kind(&tokens[at]);
        match random.below(14) {
            0 if tokens.len() > 1 => drop(tokens.remove(at)),
            1 => tokens.insert(at, tokens[at].clone()),
            2 => tokens.swap(at, other),
            3 => tokens.insert(at, from_pool),
            4 => tokens[at] = from_pool,
            5 => {
                let end = (at + 1 + random.below(12)).min(tokens.len());
                let part = tokens[at..end].to_vec();
                tokens.splice(other..other, part);
            },
            6 | 7 => tokens[at] = with_sign(&tokens[at], random),
            8..=10 => {
                let alike: Vec<_> = pool.iter().filter(alike).collect();
                if !alike.is_empty() {
                    tokens[at] = alike[random.below(alike.len())].clone();
                }
            },
            _ => {
                let alike: Vec<_> = tokens.iter().filter(alike).cloned().collect();
                tokens[at] = alike[random.below(alike.len())].clone();
            },
        }
    }
    tokens.concat()
}

/// Values as JSON, by the name of their field. Those of a list have a name of their own.
type Fields = BTreeMap<String, BTreeSet<String>>;

fn add_fields(value: &Value, name: &str, to: &mut Fields) {
    let values = to.entry(name.to_owned()).or_default();
    values.insert(value.to_string());
    match value {
        Value::Array(items) => {
            let name = format!("{name}[]");
            items.iter().for_each(|it| add_fields(it, &name, to));
        },
        Value::Object(fields) => fields
            .iter()
            .for_each(|(name, it)| add_fields(it, name, to)),
        _ => {},
    }
}

fn size(value: &Value) -> usize {
    1 + match value {
        Value::Array(items) => items.iter().map(size).sum(),
        Value::Object(fields) => fields.values().map(size).sum(),
        _ => 0,
    }
}

/// The value at a place, counted from the top, and the name of its field.
fn at_place<'a>(
    value: &'a mut Value,
    name: &str,
    place: &mut usize,
) -> Option<(String, &'a mut Value)> {
    if *place == 0 {
        return Some((name.to_owned(), value));
    }
    *place -= 1;
    match value {
        Value::Array(items) => {
            let name = format!("{name}[]");
            items.iter_mut().find_map(|it| at_place(it, &name, place))
        },
        Value::Object(fields) => {
            let mut fields = fields.iter_mut();
            fields.find_map(|(name, it)| at_place(it, name, place))
        },
        _ => None,
    }
}

fn altered_fields(text: &str, pool: &Fields, random: &mut Random) -> String {
    let mut schema: Value = serde_json::from_str(text).unwrap_or_default();
    for _ in 0..=random.below(3) {
        let mut place = random.below(size(&schema));
        let (name, value) = at_place(&mut schema, "", &mut place).unwrap();
        match (random.below(8), value) {
            (0, Value::Array(items)) if !items.is_empty() => {
                items.remove(random.below(items.len()));
            },
            (0 | 1, Value::Object(fields)) if !fields.is_empty() => {
                let name = fields.keys().nth(random.below(fields.len()));
                let name = name.unwrap().clone();
                fields.remove(&name);
            },
            (1, Value::Array(items)) if !items.is_empty() => {
                items.push(items[random.below(items.len())].clone());
            },
            (1, Value::String(text)) => *text = with_sign(text, random),
            (2, Value::Array(items)) => items.clear(),
            (2, Value::Object(fields)) => fields.clear(),
            (2, Value::Number(number)) => *number = [0, -1, i64::MAX][random.below(3)].into(),
            (2, value) => *value = Value::Null,
            (_, value) => {
                let others = &pool[&name];
                let other = others.iter().nth(random.below(others.len()));
                *value = serde_json::from_str(other.unwrap()).unwrap();
            },
        }
    }
    schema.to_string()
}

/// How far a schema and its test get, or what is wrong.
fn outcome(
    suite: &Suite,
    entry: &Value,
    text: &str,
    format: SchemaFormat,
) -> Result<&'static str, String> {
    let Ok(schema) = Schema::parse(text, format, address()) else {
        return Ok("not read");
    };
    let Ok(schema) = CompiledSchema::new(&schema, Parts::default()) else {
        return Ok("refused");
    };
    let (data, map) = (suite.data(entry), suite.map(entry));
    let limits = QueryLimits {
        time: Some(Duration::from_secs(20)),
        ..QueryLimits::default()
    };
    let options = ValidationOptions {
        limits,
        ..ValidationOptions::default()
    };
    let Ok(report) = schema.validate(data.clone(), GraphSelector::Default, &map, &options) else {
        return Ok("without the shape");
    };
    if report.ended != Ended::Complete {
        return Ok("stopped");
    }
    if let Some(finding) = report.findings.iter().find(|it| it.reasons.is_empty()) {
        return Err(format!("no reason: {finding}"));
    }
    let mut alone = Alone::new(&schema, &data);
    for (nodes, shape) in &map.0 {
        let Nodes::Node(node) = nodes else {
            continue;
        };
        let conforms = alone.conforms(node.clone(), shape);
        let mut findings = report.findings.iter();
        let found = findings.any(|it| &it.node == node && &it.shape == shape);
        match conforms {
            Some(conforms) if conforms == found => {
                return Err(format!(
                    "{node} {shape}: rudof says {conforms}\n{:?}",
                    report.findings
                ));
            },
            Some(_) => {},
            None => return Ok("too long for rudof"),
        }
    }
    Ok(if report.conforms {
        "conforms"
    } else {
        "does not conform"
    })
}

#[test]
#[ignore = "needs ShEx's test suite"]
fn altered_schemas_have_an_answer() {
    let suite = Suite::new();
    let entries = suite.entries("validation");
    let formats = [
        ("shex", SchemaFormat::ShExC, false),
        ("json", SchemaFormat::ShExJ, false),
        ("json", SchemaFormat::ShExJ, true),
    ];
    let rounds = std::env::var("ALTERED_ROUNDS").map_or(1, |it| it.parse().unwrap());
    let mut wrong = Vec::new();
    for (ending, format, by_fields) in formats {
        let mut outcomes = BTreeMap::<_, usize>::new();
        let texts: Vec<_> = entries
            .iter()
            .map(|entry| {
                let schema = action(entry, "schema").unwrap();
                let file = schema.replace(".shex", &format!(".{ending}"));
                let is_there =
                    ending == "shex" || !entry["trait"].to_string().contains("relativeIRI");
                if is_there {
                    suite.read(&file)
                } else {
                    String::new()
                }
            })
            .collect();
        let mut pool: Vec<_> = texts.iter().flat_map(|it| tokens(it)).collect();
        pool.extend(
            [
                "EXTENDS",
                "ABSTRACT",
                "\\uD800",
                "/\\uDFFF/",
                "99999999999999999999",
                "{0,0}",
                "{5,2}",
                "-1",
                "1e999",
            ]
            .map(String::from),
        );
        pool.sort();
        pool.dedup();
        let mut fields = Fields::new();
        if by_fields {
            let schemas = texts.iter().map(|it| serde_json::from_str(it));
            schemas.for_each(|it| add_fields(&it.unwrap_or_default(), "", &mut fields));
        }
        for (at, (entry, text)) in entries
            .iter()
            .zip(&texts)
            .cycle()
            .take(rounds * entries.len())
            .enumerate()
        {
            let seed = (at as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93);
            let text = if by_fields {
                altered_fields(text, &fields, &mut Random(seed))
            } else {
                altered(text, &pool, &mut Random(seed))
            };
            let outcome = catch_unwind(AssertUnwindSafe(|| outcome(&suite, entry, &text, format)));
            match outcome.unwrap_or_else(|_| Err("it panics".to_owned())) {
                Ok(outcome) => *outcomes.entry(outcome).or_default() += 1,
                Err(why) => wrong.push(format!("{} {ending}: {why}\n{text}\n-----", entry["name"])),
            }
        }
        println!("ALTERED {ending} {by_fields} {outcomes:?}");
    }
    wrong.sort_by_key(String::len);
    wrong.iter().take(20).for_each(|it| println!("{it}"));
    assert!(wrong.is_empty(), "{} are wrong", wrong.len());
}

const MAPS: [&str; 6] = [
    "<n>@<S>, _:b@START",
    "\"a\"^^<d>@<S>, \"b\"@en@START, 5@<S>",
    "{FOCUS a <C>}@<S>, {_ <p> FOCUS}@START",
    "{FOCUS <p> _}@<S>, {<n> <p> FOCUS}@<S>",
    "{FOCUS <p> \"a\"}@_:s",
    "SPARQL \"SELECT ?x WHERE { ?x a <C> }\"@<S>",
];

#[test]
fn altered_maps_have_an_answer() {
    let schema = super::schema("PREFIX : <http://a.example/> start = @<S>\n<S> { <p> . }").unwrap();
    let mut pool: Vec<_> = MAPS.iter().flat_map(|it| tokens(it)).collect();
    pool.extend(
        [
            "\\u12", "\\uD800", "'''", "^", "/", ":", "@en-", "!<p>", "-", "1e", "é",
        ]
        .map(String::from),
    );
    let mut read = 0;
    for at in 0..4_000 {
        let mut random = Random((at as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93));
        let text = altered(MAPS[at % MAPS.len()], &pool, &mut random);
        let prefixes = [("ex".to_owned(), name("ex/"))];
        let map = catch_unwind(AssertUnwindSafe(|| {
            schema.shape_map(&text, &prefixes, Some(&address()))
        }));
        let map = map.unwrap_or_else(|_| panic!("reading {text}"));
        read += usize::from(map.is_ok());
    }
    assert!(read > 100, "only {read} can be read");
}
