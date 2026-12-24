use std::collections::BTreeSet;
use std::sync::Arc;

use mere_jsonld::{
    ContextError, Document, Embed, Error, ErrorCode, Framing, Options, RemoteDocument, flatten,
    frame,
};
use serde_json::{Value, json};

fn no_contexts(_: &str) -> Result<RemoteDocument, ContextError> {
    Err(ContextError::NotSupplied)
}

fn framed_with(data: &Value, pattern: &Value, framing: &Framing) -> Result<Value, Error> {
    frame(data, pattern, framing, &Options::default(), &no_contexts)
}

fn framed(data: &Value, pattern: &Value) -> Value {
    framed_with(data, pattern, &Framing::default()).unwrap()
}

fn people() -> Value {
    json!({
        "@context": { "@vocab": "http://e/", "knows": { "@type": "@id" } },
        "@graph": [
            { "@id": "http://e/ann", "@type": "Person", "name": "Ann",
              "knows": ["http://e/bob", "http://e/cat"] },
            { "@id": "http://e/bob", "@type": "Person", "name": "Bob", "knows": "http://e/cat" },
            { "@id": "http://e/cat", "@type": ["Person", "Poet"], "age": 30 }
        ]
    })
}

#[test]
fn the_flags_of_the_call_say_what_the_keywords_of_a_frame_say() {
    let plain = json!({
        "@context": { "@vocab": "http://e/" },
        "@type": "Person",
        "name": {},
        "knows": {}
    });
    let with = |keyword: &str, value: Value| {
        let mut pattern = plain.clone();
        pattern["knows"][keyword] = value.clone();
        pattern[keyword] = value;
        pattern
    };
    let flags = Framing::default();
    let embed = |embed| Framing { embed, ..flags };
    let cases = [
        (with("@embed", json!("@always")), embed(Embed::Always)),
        (with("@embed", json!("@once")), flags),
        (with("@embed", json!(true)), flags),
        (with("@embed", json!("@never")), embed(Embed::Never)),
        (with("@embed", json!(false)), embed(Embed::Never)),
        (
            with("@explicit", json!(true)),
            Framing {
                explicit: true,
                ..flags
            },
        ),
        (
            with("@requireAll", json!(true)),
            Framing {
                require_all: true,
                ..flags
            },
        ),
    ];
    let mut results = BTreeSet::new();
    for (pattern, flags) in cases {
        let wanted = framed(&people(), &pattern);
        assert_eq!(framed_with(&people(), &plain, &flags), Ok(wanted.clone()));
        results.insert(wanted.to_string());
    }
    assert_eq!(results.len(), 5, "each flag changes the result");
}

fn matched(data: &Value, pattern: Value) -> Vec<String> {
    let framing = Framing {
        omit_graph: Some(false),
        ..Framing::default()
    };
    let result = framed_with(data, &pattern, &framing).unwrap();
    let names = result["@graph"].as_array().unwrap().iter();
    names
        .map(|node| node["@id"].as_str().unwrap().replace("http://e/", ""))
        .collect()
}

#[test]
fn a_node_fits_as_the_specification_says() {
    let people = people();
    let everyone = ["ann", "bob", "cat"];
    let is = |pattern: Value| matched(&people, pattern);
    assert_eq!(is(json!({ "http://e/name": [] })), ["cat"]);
    assert_eq!(is(json!({ "http://e/age": { "@default": 0 } })), ["cat"]);
    assert_eq!(is(json!({ "@id": [], "http://e/age": 5 })), everyone);
    let ann_the_poet = json!({ "@id": "http://e/ann", "@type": "http://e/Poet" });
    assert_eq!(is(ann_the_poet), ["ann"], "the identifier decides alone");
    let who_knows_none = json!({ "@type": "http://e/Person", "http://e/knows": [] });
    assert_eq!(
        is(who_knows_none.clone()),
        everyone,
        "the type decides alone"
    );
    let mut all_of_it = who_knows_none;
    all_of_it["@requireAll"] = true.into();
    assert_eq!(is(all_of_it), ["cat"]);
    let knows = json!({ "@requireAll": true, "http://e/age": {}, "http://e/name": {} });
    let knows_someone_with_either = json!({ "http://e/knows": knows });
    assert_eq!(
        is(knows_someone_with_either),
        ["ann", "bob"],
        "the outer flag counts"
    );

    let lists = json!([
        { "@id": "http://e/none", "http://e/p": { "@list": [] } },
        { "@id": "http://e/one", "http://e/p": { "@list": [1] } }
    ]);
    let listed = |items: Value| matched(&lists, json!({ "http://e/p": { "@list": items } }));
    assert_eq!(listed(json!([])), ["none"]);
    assert_eq!(listed(json!([1.0, 2])), ["one"]);
}

#[test]
fn a_pattern_for_a_node_does_not_fit_a_text() {
    let named = |pattern: Value| matched(&people(), json!({ "http://e/name": pattern }));
    assert_eq!(named(json!({})), ["ann", "bob"]);
    let of_nodes = [
        json!({ "@graph": {} }),
        json!({ "@included": {} }),
        json!({ "@reverse": { "http://e/p": {} } }),
        json!({ "@type": {} }),
    ];
    for pattern in of_nodes {
        assert_eq!(named(pattern), [""; 0]);
    }
}

#[test]
fn graphs_are_merged_in_the_order_of_their_names() {
    let graph = |at| {
        let node = json!({ "@id": "http://e/x", "http://e/p": at });
        json!({ "@id": format!("http://e/g{at}"), "@graph": node })
    };
    let data: Value = (0..8).rev().map(graph).collect();
    let merged = framed(&data, &json!({ "@id": "http://e/x" }));
    assert_eq!(merged["http://e/p"], json!([0, 1, 2, 3, 4, 5, 6, 7]));
}

#[test]
fn a_label_is_dropped_only_when_nothing_refers_to_it() {
    let literal = json!({ "@type": "@json", "@value": { "@id": "_:b0", "@type": "_:b0" } });
    let alone = json!({ "http://e/json": literal });
    assert_eq!(framed(&alone, &json!({})), alone);
    let referring = [
        json!({ "@id": "_:x", "http://e/p": { "@id": "_:x" } }),
        json!([{ "@id": "_:x", "http://e/p": 1 }, { "@id": "http://e/a", "@type": "_:x" }]),
        json!([{ "@id": "_:x", "http://e/p": 1 }, { "@id": "http://e/a", "_:x": 1 }]),
    ];
    for data in referring {
        let labels = framed(&data, &json!({}))
            .to_string()
            .matches("_:b0")
            .count();
        assert_eq!(labels, 2, "{data}");
    }
}

#[test]
fn a_property_that_is_not_framed_takes_the_flags_around_it() {
    for unframed in [None, Some(json!([]))] {
        let mut pattern = json!({ "@id": "http://e/ann", "@embed": "@never" });
        if let Some(nothing) = unframed {
            pattern["http://e/knows"] = nothing;
        }
        let known = json!([{ "@id": "http://e/bob" }, { "@id": "http://e/cat" }]);
        assert_eq!(framed(&people(), &pattern)["http://e/knows"], known);
    }
}

#[test]
fn only_a_whole_graph_includes_other_nodes() {
    let bob = json!({ "@id": "http://e/bob", "@explicit": true });
    let name_of = |included: &Value| included["@id"].clone();
    let top = json!({ "@id": "http://e/ann", "@embed": "@never", "@included": bob });
    assert_eq!(
        name_of(&framed(&people(), &top)["@included"]),
        "http://e/bob"
    );
    let inside = json!({ "@id": "http://e/bob", "http://e/knows": { "@included": {} } });
    let cat = &framed(&people(), &inside)["http://e/knows"];
    assert_eq!(
        (name_of(cat), cat.get("@included")),
        (json!("http://e/cat"), None)
    );
}

#[test]
fn a_node_is_shown_with_those_that_refer_to_it() {
    let pattern = |name: &str| {
        let known_by = json!({ "http://e/knows": { "@explicit": true, "http://e/name": {} } });
        json!({ "@id": name, "@explicit": true, "@reverse": known_by })
    };
    let bob = json!({ "@id": "http://e/bob", "@type": "http://e/Person", "http://e/name": "Bob" });
    let mut ann = bob.clone();
    (ann["@id"], ann["http://e/name"]) = ("http://e/ann".into(), "Ann".into());
    let cat = framed(&people(), &pattern("http://e/cat"));
    assert_eq!(cat["@reverse"], json!({ "http://e/knows": [ann, bob] }));
    assert_eq!(
        framed(&people(), &pattern("http://e/ann")).get("@reverse"),
        None
    );
}

#[test]
fn a_default_stands_in_unless_defaults_are_left_out() {
    let mut pattern = json!({ "@context": { "@vocab": "http://e/" }, "@id": "http://e/cat" });
    let leave_out = Framing {
        omit_default: true,
        ..Framing::default()
    };
    let cases = [
        (json!({}), Value::Null),
        (json!({ "@default": "@null" }), Value::Null),
        (json!({ "@default": null }), Value::Null),
        (json!({ "@default": "unknown" }), json!("unknown")),
        (
            json!({ "@default": { "@id": "http://e/x" } }),
            json!({ "@id": "http://e/x" }),
        ),
        (
            json!({ "@list": [{ "@default": ["a", "b"] }] }),
            json!({ "@list": ["a", "b"] }),
        ),
    ];
    for (asked, wanted) in cases {
        pattern["name"] = asked;
        assert_eq!(framed(&people(), &pattern)["name"], wanted);
        let without = framed_with(&people(), &pattern, &leave_out).unwrap();
        assert_eq!((without.get("name"), &without["age"]), (None, &json!(30)));
    }
}

#[test]
fn a_null_in_the_data_is_data() {
    let data = json!({
        "@id": "http://e/a",
        "http://e/text": "@null",
        "http://e/json": { "@type": "@json", "@value": { "gone": null } }
    });
    assert_eq!(framed(&data, &json!({})), data);
}

#[test]
fn a_frame_that_is_not_one_is_refused() {
    let property = |value: Value| json!({ "http://e/p": value });
    let invalid = [
        json!([]),
        json!([{}, {}]),
        json!("http://e/frame"),
        json!({ "@id": "_:b" }),
        json!({ "@id": "relative" }),
        json!({ "@type": "_:T" }),
        json!({ "@type": "relative" }),
        json!({ "@type": { "@default": "_:T" } }),
        json!({ "@explicit": "yes" }),
        json!({ "@requireAll": [true, false] }),
        property(json!({ "@type": "relative" })),
        property(json!({ "@omitDefault": 1 })),
        property(json!({ "@default": { "@id": "_:b" } })),
        property(json!({ "@list": [{ "@id": "_:b" }] })),
        json!({ "@included": [{}, {}] }),
        json!({ "@graph": { "@id": "_:b" }, "@type": "http://e/T" }),
        json!({ "@reverse": { "http://e/p": { "@id": "_:b" } } }),
    ];
    let code = |pattern: &Value| {
        let refused = framed_with(&people(), pattern, &Framing::default());
        refused.err().and_then(|error| error.code())
    };
    for pattern in invalid {
        assert_eq!(code(&pattern), Some(ErrorCode::InvalidFrame), "{pattern}");
    }
    for embed in [json!("@first"), json!("@last"), json!("@link"), json!(1)] {
        let pattern = property(json!({ "@embed": embed }));
        assert_eq!(code(&pattern), Some(ErrorCode::InvalidEmbedValue));
    }
}

#[test]
fn a_property_can_ask_for_values_and_for_nodes() {
    let data = json!({
        "@context": { "@vocab": "http://e/" },
        "@id": "http://e/a",
        "p": [
            1.0, 2, "three",
            { "@value": "drei", "@language": "de" },
            { "@id": "http://e/b", "@type": "B", "name": "b" },
            { "@id": "http://e/c", "@type": "C", "name": "c" }
        ]
    });
    let shown = |asked: Value| {
        let pattern = json!({
            "@context": { "@vocab": "http://e/" },
            "@id": "http://e/a",
            "p": asked
        });
        framed(&data, &pattern)["p"].clone()
    };
    let b = json!({ "@id": "http://e/b", "@type": "B", "name": "b" });
    assert_eq!(shown(json!([1, { "@type": "B" }])), json!([1.0, b]));
    assert_eq!(
        shown(json!([{ "@value": {}, "@language": "DE" }, { "@type": "B" }])),
        json!([{ "@language": "de", "@value": "drei" }, b])
    );
    assert_eq!(
        shown(json!({ "@type": "B" })),
        json!([1.0, 2, "three", { "@language": "de", "@value": "drei" }, b])
    );
}

fn two_mentions_of_a_graph() -> Value {
    json!({
        "@context": { "@vocab": "http://e/", "said": { "@type": "@id" } },
        "@graph": [
            { "@id": "http://e/top", "said": ["http://e/one", "http://e/two"] },
            { "@id": "http://e/one", "said": "http://e/g" },
            { "@id": "http://e/two", "said": "http://e/g" },
            { "@id": "http://e/g", "@graph": { "@id": "http://e/x", "name": "x" } }
        ]
    })
}

#[test]
fn a_graph_is_shown_wherever_its_node_is() {
    let mut pattern = json!({
        "@context": { "@vocab": "http://e/" },
        "@id": "http://e/top",
        "said": { "said": { "@graph": {} } }
    });
    let graph = json!({ "@id": "http://e/g", "@graph": { "@id": "http://e/x", "name": "x" } });
    let named = json!({ "@id": "http://e/g" });
    for (embed, second) in [("@once", &named), ("@always", &graph)] {
        pattern["@embed"] = embed.into();
        pattern["said"]["@embed"] = embed.into();
        pattern["said"]["said"]["@embed"] = embed.into();
        assert_eq!(
            framed(&two_mentions_of_a_graph(), &pattern)["said"],
            json!([
                { "@id": "http://e/one", "said": graph },
                { "@id": "http://e/two", "said": second }
            ])
        );
    }
}

#[test]
fn a_graph_that_holds_its_own_name_ends() {
    let inner = json!({ "@id": "http://e/g", "http://e/name": "inner" });
    let data = json!({ "@id": "http://e/g", "@graph": inner });
    let pattern = json!({ "@id": "http://e/g", "@graph": {} });
    let always = Framing {
        embed: Embed::Always,
        ..Framing::default()
    };
    let wanted = json!({ "@id": "http://e/g", "@graph": [inner] });
    assert_eq!(framed_with(&data, &pattern, &always), Ok(wanted));
}

#[test]
fn a_graph_named_in_two_places_is_listed_once() {
    let data = json!([
        { "@id": "http://e/a", "http://e/p": { "@id": "http://e/g" } },
        { "@id": "http://e/g", "@graph": { "@id": "http://e/x", "http://e/name": "x" } },
        { "@id": "http://e/a", "@graph": { "@id": "http://e/g", "http://e/name": "g" } }
    ]);
    let listed = |embed: &str| {
        let pattern = json!({ "@graph": { "@id": "http://e/a", "@embed": embed } });
        let framing = Framing {
            embed: if embed == "@once" {
                Embed::Once
            } else {
                Embed::Always
            },
            ..Framing::default()
        };
        let result = framed_with(&data, &pattern, &framing).unwrap();
        result.to_string().matches("http://e/name").count()
    };
    assert_eq!((listed("@once"), listed("@always")), (2, 3));
}

#[test]
fn the_default_graph_can_be_framed_alone() {
    let data = two_mentions_of_a_graph();
    let context = json!({ "@vocab": "http://e/" });
    let pattern = json!({ "@context": context, "@id": "http://e/x" });
    assert_eq!(framed(&data, &pattern)["name"], "x");
    let alone = Framing {
        frame_default: true,
        ..Framing::default()
    };
    let nothing = json!({ "@context": context });
    assert_eq!(framed_with(&data, &pattern, &alone), Ok(nothing.clone()));
    let in_a_graph = json!({ "@context": context, "@graph": { "@id": "http://e/x" } });
    assert_eq!(framed(&data, &in_a_graph), nothing);
}

#[test]
fn a_result_is_listed_when_the_caller_asks() {
    let context = json!({ "@vocab": "http://e/" });
    let cases = [("Poet", 1), ("Person", 3), ("Robot", 0)];
    for (name, count) in cases {
        let pattern = json!({ "@context": context, "@type": name, "@embed": "@never" });
        let listed = |omit_graph| {
            let framing = Framing {
                omit_graph,
                ..Framing::default()
            };
            let result = framed_with(&people(), &pattern, &framing).unwrap();
            assert_eq!(result["@context"], context);
            result["@graph"].as_array().map(Vec::len)
        };
        assert_eq!(listed(Some(false)), Some(count));
        assert_eq!(listed(Some(true)), (count > 1).then_some(count));
        assert_eq!(listed(None), listed(Some(true)));
    }
}

#[test]
fn a_frame_and_a_document_have_addresses_of_their_own() {
    let data = json!({ "@id": "note", "http://e/about": { "@id": "/people/ann" } });
    let pattern = json!([{ "@context": "terms", "@id": "../a/note", "about": {} }]);
    let terms = |iri: &str| match iri {
        "http://data.example/frames/terms" | "http://other.example/frames/terms" => {
            Ok(RemoteDocument {
                url: iri.to_owned(),
                document: Arc::new(json!({ "@context": { "about": "http://e/about" } })),
            })
        },
        _ => Err(ContextError::NotSupplied),
    };
    let data = Document {
        url: Some("http://data.example/a/notes"),
        ..Document::from(&data)
    };
    let at = |url| Document {
        url: Some(url),
        ..Document::from(&pattern)
    };
    let shown = |pattern| {
        let framing = Framing::default();
        frame(data, pattern, &framing, &Options::default(), &terms)
    };
    let about = json!({ "@id": "../people/ann" });
    assert_eq!(
        shown(at("http://data.example/frames/note")),
        Ok(json!({ "@context": "terms", "@id": "note", "about": about }))
    );
    let elsewhere = shown(at("http://other.example/frames/note"));
    assert_eq!(elsewhere, Ok(json!({ "@context": "terms" })));
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn document(&mut self) -> Value {
        let mut nodes = Vec::new();
        for _ in 0..1 + self.roll(8) {
            let mut node = json!({ "@id": format!("http://e/n{}", self.roll(8)) });
            for _ in 0..self.roll(4) {
                let types = node.as_object_mut().unwrap().entry("@type");
                let types = types.or_insert_with(|| json!([])).as_array_mut();
                types
                    .unwrap()
                    .push(format!("http://e/T{}", self.roll(3)).into());
            }
            for _ in 0..self.roll(5) {
                let property = format!("http://e/p{}", self.roll(3));
                node[property] = self.value();
            }
            nodes.push(node);
        }
        json!({ "@graph": nodes })
    }

    fn value(&mut self) -> Value {
        match self.roll(6) {
            0 => json!(self.roll(3)),
            1 => json!({ "@value": "hello", "@language": "en" }),
            2 => json!({ "@list": [self.reference(), "in a list", self.reference()] }),
            _ => json!([self.reference(), self.reference()]),
        }
    }

    fn reference(&mut self) -> Value {
        json!({ "@id": format!("http://e/n{}", self.roll(8)) })
    }
}

fn nodes(document: &Value) -> Vec<Value> {
    let flat = flatten(document, None, &Options::default(), &no_contexts);
    flat.unwrap().as_array().cloned().unwrap()
}

/// Every node with its properties, one value to an entry.
fn said(document: &Value) -> BTreeSet<String> {
    let mut said = BTreeSet::new();
    for node in nodes(document) {
        for (property, values) in node.as_object().unwrap() {
            for value in values.as_array().into_iter().flatten() {
                said.insert(format!("{} {property} {value}", node["@id"]));
            }
        }
    }
    said
}

#[test]
fn a_frame_that_asks_for_nothing_shows_everything() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    for round in 0..400 {
        let data = dice.document();
        for embed in [Embed::Always, Embed::Once, Embed::Never] {
            let framing = Framing {
                embed,
                ..Framing::default()
            };
            let shown = framed_with(&data, &json!({}), &framing).unwrap();
            assert_eq!(said(&shown), said(&data), "{round}, {embed:?}: {data}");
        }
    }
}

#[test]
fn a_frame_shows_what_fits_and_adds_nothing() {
    let mut dice = Dice(0x2545_F491_4F6C_DD1D);
    let mut shown_in_part = 0;
    for round in 0..400 {
        let data = dice.document();
        let known = said(&data);
        let wanted = json!(format!("http://e/T{}", dice.roll(3)));
        let pattern = json!({
            "@type": wanted,
            "http://e/p0": { "@type": format!("http://e/T{}", dice.roll(3)) },
            "http://e/p1": { "@embed": "@never" },
            "http://e/p2": { "@explicit": true, "http://e/p0": {} }
        });
        let fits = |node: &Value| {
            node["@type"]
                .as_array()
                .is_some_and(|types| types.contains(&wanted))
        };
        let fitting: Vec<_> = nodes(&data)
            .into_iter()
            .filter(fits)
            .map(|node| node["@id"].clone())
            .collect();
        for embed in [Embed::Always, Embed::Once, Embed::Never] {
            let framing = Framing {
                embed,
                omit_default: true,
                omit_graph: Some(false),
                ..Framing::default()
            };
            let result = framed_with(&data, &pattern, &framing).unwrap();
            let results = result["@graph"].as_array().unwrap();
            let names: Vec<_> = results.iter().map(|node| node["@id"].clone()).collect();
            assert_eq!(names, fitting, "{round}, {embed:?}: {data} as {pattern}");
            let shown = said(&result);
            assert!(
                shown.is_subset(&known),
                "{round}, {embed:?}: {data} as {pattern}"
            );
            shown_in_part += usize::from(!shown.is_empty() && shown.len() < known.len());
        }
    }
    assert!(
        shown_in_part > 300,
        "only {shown_in_part} frames left something out"
    );
}
