//! Random texts in Turtle and TriG, and mistakes in them.

use crate::dataset::terms::tests::Random;

pub(super) fn one<'a>(random: &mut Random, of: &[&'a str]) -> &'a str {
    of[random.below(of.len() as u64) as usize]
}

pub(super) fn text(random: &mut Random, graphs: bool) -> Vec<u8> {
    let text = String::new();
    let mut writer = Writer { random, text };
    writer.write(graphs);
    let mut text = writer.text.into_bytes();
    for _ in 0..random.below(3) {
        damage(random, &mut text);
    }
    text
}

/// Writes all of the syntax, above all dots at all places.
struct Writer<'r> {
    random: &'r mut Random,
    text: String,
}

const NAMES: [&str; 22] = [
    ":a",
    "a:b.c",
    "a:b",
    ":",
    "<http://e.example/x.y>",
    "<a.b>",
    "<\\u0061.>",
    "_:b",
    "_:b.1",
    "_:c-",
    ":5.5",
    ":x\\.",
    ":\\-.y",
    ":%41.b",
    ":a:b.:c",
    "é:é.é",
    "b:prefix",
    ":a.prefix",
    "a:\\,",
    "prefix:base",
    "a:graph",
    ":a..b",
];
const VALUES: [&str; 29] = [
    "5",
    "5.5",
    ".5",
    "-1.e3",
    "+1",
    "1e0",
    "true",
    "false",
    "\"x\"",
    "\"a. b\"",
    "\"\\\"\"",
    "''",
    "\"\"",
    "'\"'",
    "\"\"\"a \" . \"\" \\\"\"\"\"",
    "'''it's .\n :a :b :c .\r\n'''",
    "\"\"\"\\u00E9\\U0001F600\r\"\"\"",
    "\"x\"@en",
    "\"x.\"@en-GB",
    "'x'@en--ltr",
    "\"5\"^^:int",
    "'5'^^<int>",
    "\"\\u00E9.\\n\"",
    "\"#\"",
    "'{'",
    "\"}\"",
    "\"@prefix\"",
    "\"é漢\"",
    "'<'",
];
const SPACES: [&str; 14] = [
    " ",
    " ",
    " ",
    "\n",
    "\t",
    "\r\n",
    "\r",
    "  ",
    " # a. comment { \" <\n",
    "\n#\r",
    "\n\n",
    " #}\r\n",
    "",
    "",
];

impl Writer<'_> {
    fn chance(&mut self, of: u64) -> bool {
        self.random.below(of) == 0
    }

    fn put(&mut self, token: &str) {
        self.text += token;
        // Most tokens need one before the next
        let space = match one(self.random, &SPACES) {
            "" if !self.chance(8) => " ",
            space => space,
        };
        self.text += space;
    }

    fn name(&mut self) {
        let name = one(self.random, &NAMES);
        self.put(name);
    }

    /// A name that a predicate can have.
    fn iri(&mut self) {
        let names = NAMES.iter().copied().filter(|name| !name.starts_with("_:"));
        let name = one(self.random, &names.collect::<Vec<_>>());
        self.put(name);
    }

    fn object(&mut self, depth: u64) {
        match self.random.below(9 + depth) {
            0..5 => self.name(),
            5..10 => {
                let value = one(self.random, &VALUES);
                self.put(value);
            },
            10 => {
                self.put("(");
                for _ in 0..self.random.below(3) {
                    self.object(depth - 1);
                }
                self.put(")");
            },
            _ => {
                self.put("[");
                if self.chance(2) {
                    self.iri();
                    self.object(depth - 1);
                }
                self.put("]");
            },
        }
        while depth == 3 && self.chance(6) {
            if self.chance(2) {
                self.reifier();
            } else {
                self.put("{|");
                self.iri();
                self.object(2);
                self.put("|}");
            }
        }
    }

    fn reifier(&mut self) {
        self.put("~");
        if !self.chance(3) {
            self.name();
        }
    }

    /// `<<( … )>>`, or `<< … >>` with a name for it.
    fn triple_term(&mut self, reified: bool) {
        self.put(if reified { "<<" } else { "<<(" });
        self.name();
        self.iri();
        match self.random.below(5) {
            0 => {
                let reified = reified && self.chance(2);
                self.triple_term(reified);
            },
            1 => self.put("[]"),
            _ => self.object(0),
        }
        if reified && self.chance(3) {
            self.reifier();
        }
        self.put(if reified { ">>" } else { ")>>" });
    }

    fn statement(&mut self) {
        match self.random.below(12) {
            0 => {
                self.put("[");
                self.iri();
                self.object(2);
                self.put("]");
                return;
            },
            1 => {
                self.triple_term(true);
                if self.chance(3) {
                    return;
                }
                self.iri();
                self.object(3);
            },
            2 => {
                self.name();
                self.iri();
                let reified = self.chance(2);
                self.triple_term(reified);
            },
            3 => {
                self.put("(");
                self.object(1);
                self.put(")");
                self.iri();
                self.object(3);
            },
            _ => {
                self.name();
                self.iri();
                self.object(3);
            },
        }
        while self.chance(4) {
            let more = one(self.random, &[",", ";", ";"]);
            self.put(more);
            if more == ";" {
                self.iri();
            }
            self.object(3);
        }
    }

    /// A dot is often right behind its statement.
    fn dot(&mut self) {
        let text = self.text.trim_end();
        // One of these ends each comment
        if !text.ends_with(['#', '<', '}']) && self.chance(2) {
            self.text.truncate(self.text.trim_end().len());
        }
        self.put(".");
        if self.chance(4) {
            self.text.truncate(self.text.trim_end().len());
        }
    }

    fn directive(&mut self) {
        let name = one(
            self.random,
            &[
                "", "a", "b", "é", "prefix", "x.y", "z", "c", "d", "e", "f", "g", "h", "i", "j",
                "k",
            ],
        );
        let iri = one(
            self.random,
            &[
                "<http://e.example/>",
                "<http://f.example/#>",
                "<r/>",
                "<>",
                "<../\\u0062>",
            ],
        );
        let dot = match self.random.below(10) {
            0 | 1 => {
                self.put("@base");
                self.put(iri);
                true
            },
            2 => {
                let word = one(self.random, &["BASE", "base", "Base"]);
                self.put(word);
                self.put(iri);
                false
            },
            3 => {
                let dot = self.chance(2);
                self.put(if dot { "@version" } else { "VERSION" });
                let version = one(self.random, &["\"1.2\"", "'1.2'", "\"\"", "'1.2-basic'"]);
                self.put(version);
                dot
            },
            more => {
                let word = one(self.random, &["PREFIX", "prefix", "PreFix"]);
                self.put(if more < 7 { word } else { "@prefix" });
                self.text += name;
                self.put(":");
                self.put(iri);
                more >= 7
            },
        };
        if dot {
            self.dot();
        }
    }

    fn graph(&mut self) {
        if self.chance(3) {
            let word = one(self.random, &["GRAPH", "graph"]);
            self.put(word);
        }
        match self.random.below(8) {
            0 => {},
            1 => self.put("[]"),
            2 => self.put(&format!("<http://e.example/{}>", "long.".repeat(20))),
            _ => self.name(),
        }
        self.put("{");
        let statements = self.random.below(6);
        for at in 0..statements {
            self.statement();
            if at + 1 < statements || self.chance(2) {
                self.dot();
            }
        }
        self.put("}");
    }

    fn write(&mut self, graphs: bool) {
        for name in ["", "a", "b", "é", "prefix"] {
            if !self.chance(40) {
                self.text += &format!("@prefix {name}: <http://{name}.example/> .\n");
            }
        }
        for _ in 0..self.random.below(12) {
            match self.random.below(10) {
                0 | 1 => self.directive(),
                2..5 if graphs => self.graph(),
                _ => {
                    self.statement();
                    self.dot();
                },
            }
        }
    }
}

/// A few bytes are gone, or are there twice, or something is put between them.
pub(in crate::dataset::load) fn damage(random: &mut Random, text: &mut Vec<u8>) {
    const MORE: [&[u8]; 45] = [
        b".",
        b"\"",
        b"'",
        b"<",
        b">",
        b"{",
        b"}",
        b"[",
        b"]",
        b"(",
        b")",
        b"\\",
        b"#",
        b"\n",
        b"\r",
        b";",
        b",",
        b"\"\"\"",
        b"'''",
        b"@prefix ",
        b"PREFIX ",
        b"BASE ",
        b"VERSION ",
        b"GRAPH ",
        b"@base",
        b"\\u12",
        b"\\uD800",
        b"\\x",
        b"%",
        b"{|",
        b"|}",
        b"<<",
        b">>",
        b"^^",
        b"@",
        b"~",
        b"\xC3\xA9",
        b"\xC2\xA0",
        b"\xFF",
        b" . ",
        b"+.e",
        b"1.e",
        b"0.",
        b"|",
        b"\0",
    ];
    let at = random.below(text.len() as u64 + 1) as usize;
    let end = (at + 1 + random.below(3) as usize).min(text.len());
    match random.below(8) {
        0 | 1 => drop(text.drain(at..end)),
        2 => {
            let end = (at + random.below(40) as usize).min(text.len());
            let again = text[at..end].to_vec();
            let at = random.below(text.len() as u64 + 1) as usize;
            text.splice(at..at, again);
        },
        3 if random.below(4) == 0 => text.truncate(at),
        _ => {
            let more = MORE[random.below(MORE.len() as u64) as usize];
            text.splice(at..at, more.iter().copied());
        },
    }
}
