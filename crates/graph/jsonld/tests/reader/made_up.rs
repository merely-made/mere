//! JSON-LD documents by chance

pub struct Random(pub u64);

#[derive(Clone)]
pub enum Json {
    Leaf(String),
    Array(Vec<Json>),
    Object(Vec<(&'static str, Json)>),
}

/// After a reversed property the expansion refuses a reverse map, so its alias is the first in the alphabet.
const ALIASES: [(&str, &str); 14] = [
    ("id", "@id"),
    ("type", "@type"),
    ("kind", "@type"),
    ("graph", "@graph"),
    ("list", "@list"),
    ("set", "@set"),
    ("value", "@value"),
    ("nest", "@nest"),
    ("Reverse", "@reverse"),
    ("included", "@included"),
    ("none", "@none"),
    ("index", "@index"),
    ("lang", "@language"),
    ("v", "http://v/"),
];

const CONTAINERS: [&str; 12] = [
    r#""@list""#,
    r#""@set""#,
    r#""@language""#,
    r#""@index""#,
    r#""@id""#,
    r#""@type""#,
    r#""@graph""#,
    r#"["@graph","@index"]"#,
    r#"["@graph","@id"]"#,
    r#"["@graph","@set"]"#,
    r#"["@type","@set"]"#,
    r#"["@set","@index"]"#,
];

/// What a term can mean, with `ID` for its IRI
const MEANINGS: [&str; 16] = [
    "ID",
    "ID",
    "ID",
    "null",
    r#"{"@id":ID,"@type":"@id"}"#,
    r#"{"@id":ID,"@type":"@vocab"}"#,
    r#"{"@id":ID,"@type":"@json"}"#,
    r#"{"@id":ID,"@type":"@none"}"#,
    r#"{"@id":ID,"@type":"http://v/t"}"#,
    r#"{"@id":ID,"@language":"en"}"#,
    r#"{"@id":ID,"@direction":"rtl"}"#,
    r#"{"@id":ID,"@protected":true}"#,
    r#"{"@id":ID,"@container":"@index","@index":"http://v/i"}"#,
    r#"{"@id":ID,"@container":"@index","@index":"a"}"#,
    r#"{"@reverse":ID}"#,
    r#"{"@reverse":ID,"@container":"@index"}"#,
];

/// It is in some nodes so that they always say something.
const KEPT: &str = "http://v/p";

fn leaf(text: impl Into<String>) -> Json {
    Json::Leaf(text.into())
}

impl Json {
    pub fn text(&self) -> String {
        let joined = |parts: Vec<String>| parts.join(",");
        match self {
            Self::Leaf(text) => text.clone(),
            Self::Array(items) => format!("[{}]", joined(items.iter().map(Self::text).collect())),
            Self::Object(entries) => {
                let entry = |(key, value): &(&str, Self)| format!("\"{key}\":{}", value.text());
                format!("{{{}}}", joined(entries.iter().map(entry).collect()))
            },
        }
    }

    /// Takes a part away. `false` if there is none.
    pub fn lose_a_part(&mut self, random: &mut Random) -> bool {
        let count = match self {
            Self::Leaf(_) => 0,
            Self::Array(items) => items.len(),
            Self::Object(entries) => entries.iter().filter(|(key, _)| *key != KEPT).count(),
        };
        if count == 0 {
            return false;
        }
        let at = random.below(count as u64) as usize;
        let from_inside = random.below(4) > 0;
        match self {
            Self::Leaf(_) => {},
            Self::Array(items) => {
                if !from_inside || !items[at].lose_a_part(random) {
                    items.remove(at);
                }
            },
            Self::Object(entries) => {
                entries.sort_by_key(|(key, _)| *key == KEPT);
                if !from_inside || !entries[at].1.lose_a_part(random) {
                    entries.remove(at);
                }
            },
        }
        true
    }
}

impl Random {
    pub fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len() as u64) as usize]
    }

    fn object(&mut self, mut entries: Vec<(&'static str, Json)>) -> Json {
        for at in (1..entries.len()).rev() {
            entries.swap(at, self.below(at as u64 + 1) as usize);
        }
        Json::Object(entries)
    }

    pub fn context(&mut self, depth: u64) -> Json {
        if self.below(25) == 0 {
            return leaf("null");
        }
        let mut entries = Vec::new();
        for (term, meaning) in ALIASES {
            if self.below(3) == 0 {
                entries.push((term, leaf(format!("\"{meaning}\""))));
            }
        }
        for term in ["a", "b", "c", "d", "T", "U"] {
            let iri = format!("\"http://v/{term}\"");
            let meaning = match self.below(9) {
                0..3 => continue,
                3 | 4 if depth > 0 => {
                    let mut parts = vec![("@id", leaf(iri)), ("@context", self.context(depth - 1))];
                    if self.below(3) == 0 {
                        parts.push(("@container", leaf(self.one(&CONTAINERS))));
                    }
                    Json::Object(parts)
                },
                5 | 6 => {
                    let container = self.one(&CONTAINERS);
                    leaf(format!(r#"{{"@id":{iri},"@container":{container}}}"#))
                },
                _ => leaf(self.one(&MEANINGS).replace("ID", &iri)),
            };
            entries.push((term, meaning));
        }
        for (key, values) in [
            ("@vocab", [r#""http://w/""#, r#""w/""#, "null"]),
            ("@base", [r#""http://b/""#, r#""b/""#, "null"]),
            ("@language", [r#""en""#, r#""de""#, "null"]),
            ("@direction", [r#""ltr""#, r#""rtl""#, "null"]),
            ("@propagate", ["true", "false", "false"]),
        ] {
            if self.below(6) == 0 {
                entries.push((key, leaf(self.one(&values))));
            }
        }
        self.object(entries)
    }

    fn array(&mut self, depth: u64) -> Json {
        let count = self.below(4);
        Json::Array((0..count).map(|_| self.value(depth)).collect())
    }

    fn literal(&mut self) -> Json {
        let mut entries = Vec::new();
        for (key, chance, values) in [
            ("@value", 1, [r#""v""#, "1", "null", r#"[1,{"b":2}]"#]),
            ("@type", 4, [r#""http://v/t""#, r#""@json""#, r#""a""#, "1"]),
            ("@language", 4, [r#""en""#, r#""de""#, "null", "1"]),
            ("@direction", 6, [r#""ltr""#, r#""rtl""#, "null", r#""x""#]),
            ("@index", 6, [r#""i""#, r#""j""#, r#""""#, "1"]),
        ] {
            if self.below(chance) == 0 {
                entries.push((key, leaf(self.one(&values))));
            }
        }
        self.object(entries)
    }

    fn map(&mut self, depth: u64) -> Json {
        let mut entries: Vec<(_, Json)> = Vec::new();
        for key in ["en", "http://e/s", "T", "@none", "none", "@x"] {
            if self.below(3) == 0 {
                entries.push((key, self.value(depth)));
            }
        }
        self.object(entries)
    }

    fn value(&mut self, depth: u64) -> Json {
        match self.below(12) {
            0 => leaf(self.one(&[r#""a""#, r#""T""#, r#""@x""#])),
            1 => leaf(self.one(&[r#""http://v/x""#, r#""_:b""#, r#""""#])),
            2 => leaf(self.one(&["1", "1.5", "true", "null"])),
            3 => leaf(self.one(&[r#"{"@id":"a"}"#, r#"{"@id":"_:b"}"#, r#"{"id":"T"}"#, "{}"])),
            4 => self.literal(),
            5 | 6 if depth > 0 => self.array(depth - 1),
            7 if depth > 0 => {
                let key = [("@list", "@set"), ("list", "set")][self.below(2) as usize];
                let key = if self.below(2) == 0 { key.0 } else { key.1 };
                let mut entries = vec![(key, self.array(depth - 1))];
                if self.below(4) == 0 {
                    entries.push(("@index", leaf(r#""i""#)));
                }
                self.object(entries)
            },
            8 if depth > 0 => self.map(depth - 1),
            _ if depth > 0 => self.node(depth - 1),
            _ => leaf(r#""x""#),
        }
    }

    fn properties(&mut self, entries: &mut Vec<(&'static str, Json)>, depth: u64) {
        for key in ["a", "b", "c", "d", "http://v/a", "v:b", "x"] {
            if self.below(3) == 0 {
                entries.push((key, self.value(depth)));
            }
        }
    }

    fn nodes(&mut self, depth: u64) -> Json {
        let count = self.below(3) + 1;
        let mut node = || {
            let mut node = self.node(depth);
            if let Json::Object(entries) = &mut node
                && entries.iter().all(|(key, _)| *key != KEPT)
            {
                entries.push((KEPT, leaf("1")));
            }
            node
        };
        Json::Array((0..count).map(|_| node()).collect())
    }

    fn node(&mut self, depth: u64) -> Json {
        let mut entries = Vec::new();
        if self.below(2) == 0 {
            entries.push(("@context", self.context(1)));
        }
        if self.below(2) == 0 {
            let key = ["@id", "@id", "id"][self.below(3) as usize];
            let ids = [
                r#""http://e/s""#,
                r#""_:b""#,
                r#""""#,
                r#""a""#,
                r#""@x""#,
                "1",
            ];
            entries.push((key, leaf(self.one(&ids))));
        }
        let kind = self.below(16);
        if self.below(2) == 0 {
            let key = ["@type", "type", "kind"][self.below(3) as usize];
            let types = [
                r#""T""#,
                r#""U""#,
                r#""http://v/T""#,
                "1",
                "[]",
                r#"["U","T"]"#,
            ];
            // The reader also takes an array for a literal if it has one type.
            let types = &types[..if kind == 0 { 5 } else { 6 }];
            entries.push((key, leaf(self.one(types))));
        }
        let inside = depth.saturating_sub(1);
        let is_alias = self.below(2) == 0;
        let named = |name, alias| if is_alias { alias } else { name };
        if kind > 1 {
            self.properties(&mut entries, depth);
        }
        match kind {
            // For the reader a property beside them is a mistake, also one that says nothing.
            0 => entries.push((named("@value", "value"), self.value(inside))),
            1 => entries.push((named("@list", "list"), self.array(inside))),
            2 | 3 => {
                entries.push((named("@graph", "graph"), self.nodes(inside)));
                entries.push((KEPT, leaf("1")));
            },
            4 => {
                let mut reversed = Vec::new();
                self.properties(&mut reversed, inside);
                entries.push((named("@reverse", "Reverse"), self.object(reversed)));
            },
            5 => entries.push((named("@included", "included"), self.nodes(inside))),
            6 => {
                let mut nested = Vec::new();
                self.properties(&mut nested, inside);
                entries.push((named("@nest", "nest"), self.object(nested)));
            },
            7 => entries.push((named("@index", "index"), leaf(r#""i""#))),
            8 => entries.push((named("@none", "none"), self.value(inside))),
            _ => {},
        }
        self.object(entries)
    }

    pub fn document(&mut self) -> Json {
        match self.below(6) {
            0 => Json::Array(vec![self.node(3), self.value(2), self.node(2)]),
            1 => {
                let entries = vec![("@context", self.context(2)), ("@graph", self.nodes(3))];
                self.object(entries)
            },
            _ => self.node(4),
        }
    }
}
