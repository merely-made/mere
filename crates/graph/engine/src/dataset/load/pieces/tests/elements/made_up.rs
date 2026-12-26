//! Random texts in RDF/XML, and mistakes in them.

use super::super::made_up::one;
use crate::dataset::terms::tests::Random;

pub(super) fn text(random: &mut Random) -> Vec<u8> {
    let text = String::new();
    let mut writer = Writer { random, text };
    writer.write();
    let mut text = writer.text.into_bytes();
    for _ in 0..random.below(3) {
        damage(random, &mut text);
    }
    text
}

struct Writer<'r> {
    random: &'r mut Random,
    text: String,
}

/// What can be before the first element, and between two.
const BETWEEN: [&str; 12] = [
    "",
    "",
    "\n",
    "\r\n  ",
    " \t",
    "<!-- <a> -- > </rdf:RDF> 'it\" -->",
    "<!---->",
    "<!-- - -->\n",
    "<?x <a b='?' > ?>",
    "<?y?>",
    "\n\n<!--\r--> ",
    "<!--é漢-->",
];
const TEXTS: [&str; 14] = [
    "a",
    "",
    " a. b\n",
    "&lt;a&gt;",
    "&e;x",
    "&#233;&#x1F600;",
    "é漢",
    "a > b ' \" /",
    "<![CDATA[ </rdf:RDF> <a> ]] > ]]>",
    "a<!-- > -->b",
    "<![CDATA[]]>",
    "5",
    "a<?x > ?>b",
    "\r\n\r",
];
const IRIS: [&str; 9] = [
    "http://e.example/x",
    "x",
    "",
    "#y",
    "&e;z",
    "../a?b=1&amp;c=/",
    "urn:é",
    "x/&#x61;",
    "//f.example/'",
];
const NODES: [&str; 5] = ["rdf:Description", "a:T", "T", "a:U", "rdf:Bag"];
const PROPERTIES: [&str; 7] = [
    "a:p",
    "q",
    "rdf:li",
    "rdf:_2",
    "a:r",
    "rdf:type",
    "rdf:value",
];

impl Writer<'_> {
    fn chance(&mut self, of: u64) -> bool {
        self.random.below(of) == 0
    }

    fn put(&mut self, of: &[&str]) {
        self.text += one(self.random, of);
    }

    fn attribute(&mut self, name: &str, value: &str) {
        self.put(&[" ", " ", "\n ", "\t"]);
        self.text += name;
        self.put(&["=", "=", "=", " = "]);
        let quote = if value.contains('\'') || !value.contains('"') && self.chance(2) {
            '"'
        } else {
            '\''
        };
        self.text.push(quote);
        self.text += value;
        self.text.push(quote);
    }

    fn iri(&mut self, name: &str) {
        let iri = one(self.random, &IRIS);
        self.attribute(name, iri);
    }

    /// Seldom one that is there already.
    fn id(&mut self) {
        let name = match self.random.below(40) {
            0 => "a".to_string(),
            1 => "b".to_string(),
            _ => format!("é-{}", self.random.below(1 << 30)),
        };
        self.attribute("rdf:ID", &name);
    }

    /// What holds for the element and all in it.
    fn surroundings(&mut self) {
        if self.chance(12) {
            let base = one(self.random, &["http://c.example/d/", "../e/", "&e;b/", ""]);
            self.attribute("xml:base", base);
        }
        if self.chance(12) {
            let language = one(self.random, &["en", "de-AT", ""]);
            self.attribute("xml:lang", language);
        }
        if self.chance(30) {
            let direction = one(self.random, &["ltr", "rtl"]);
            self.attribute("its:dir", direction);
        }
        if self.chance(20) {
            self.attribute("xmlns:a", "http://other.example/#");
        }
    }

    fn node(&mut self, depth: u64) {
        let name = one(self.random, &NODES);
        self.text += &format!("<{name}");
        match self.random.below(8) {
            0..4 => self.iri("rdf:about"),
            4 | 5 => {
                let name = one(self.random, &["b", "b1", "é"]);
                self.attribute("rdf:nodeID", name);
            },
            6 => self.id(),
            _ => {},
        }
        self.surroundings();
        if self.chance(6) {
            let value = one(self.random, &["ID", "a > b", "&lt;", "/>", "'", ""]);
            self.attribute("a:q", value);
        }
        let properties = self.random.below(if depth == 0 { 1 } else { 4 });
        if properties == 0 && self.chance(2) {
            self.put(&["/>", " />"]);
            return;
        }
        self.put(&[">", ">", " >"]);
        for _ in 0..properties {
            self.put(&BETWEEN);
            self.property(depth - 1);
        }
        self.put(&BETWEEN);
        self.text += &format!("</{name}");
        self.put(&[">", ">", " >"]);
    }

    fn property(&mut self, depth: u64) {
        let name = one(self.random, &PROPERTIES);
        self.text += &format!("<{name}");
        self.surroundings();
        if self.chance(20) {
            self.iri("rdf:annotation");
        }
        if self.chance(10) {
            self.id();
        }
        match self.random.below(6 + 2 * depth) {
            0..3 => {
                self.iri("rdf:resource");
                self.put(&["/>", " />"]);
                return;
            },
            3..5 => {
                if self.chance(3) {
                    self.iri("rdf:datatype");
                }
                self.text.push('>');
                for _ in 0..1 + self.random.below(2) {
                    self.put(&TEXTS);
                }
            },
            5 => {
                self.attribute("rdf:parseType", "Literal");
                self.put(&[
                    ">",
                    "><b ID='x'>c</b>",
                    ">a <a:b xmlns:a='x'> <c/></a:b><!-- > -->",
                ]);
            },
            6 => {
                self.attribute("rdf:parseType", "Resource");
                self.text.push('>');
                for _ in 0..self.random.below(3) {
                    self.property(depth - 1);
                    self.put(&BETWEEN);
                }
            },
            7 => {
                self.attribute("rdf:parseType", "Collection");
                self.text.push('>');
                for _ in 0..self.random.below(3) {
                    self.node(depth - 1);
                    self.put(&BETWEEN);
                }
            },
            8 => {
                self.attribute("rdf:parseType", "Triple");
                self.text += "><rdf:Description rdf:about='s'><a:p>o</a:p></rdf:Description>";
            },
            _ => {
                self.text.push('>');
                self.put(&BETWEEN);
                self.node(depth - 1);
                self.put(&BETWEEN);
            },
        }
        self.text += &format!("</{name}>");
    }

    fn write(&mut self) {
        self.put(&["", "", "", "\u{FEFF}"]);
        self.put(&[
            "",
            "<?xml version='1.0'?>",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n",
            "<?xml version='1.1'?>",
        ]);
        self.put(&BETWEEN);
        self.put(&[
            "<!DOCTYPE rdf:RDF [<!ENTITY e 'http://e.example/'>]>",
            "<!DOCTYPE rdf:RDF [\n <!ENTITY e \"http://e.example/\">\n <!-- ]> --> <!ENTITY f '>'>\n]>\n",
        ]);
        self.put(&BETWEEN);
        let name = one(
            self.random,
            &[
                "rdf:RDF",
                "rdf:RDF",
                "rdf:RDF",
                "rdf:RDF",
                "rdf:RDF",
                "r:RDF",
                "rdf:Description",
                "a:RDF",
            ],
        );
        self.text += &format!("<{name}");
        self.attribute("xmlns:rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#");
        self.attribute("xmlns:r", "http://www.w3.org/1999/02/22-rdf-syntax-ns#");
        self.attribute("xmlns:a", "&e;a#");
        self.attribute("xmlns", "http://d.example/");
        self.attribute("xmlns:its", "http://www.w3.org/2005/11/its");
        self.surroundings();
        if self.chance(2) {
            self.attribute("rdf:version", "1.2");
        }
        self.text.push('>');
        for _ in 0..self.random.below(8) {
            self.put(&BETWEEN);
            if name.ends_with("RDF") {
                self.node(3);
            } else {
                self.property(2);
            }
        }
        self.put(&BETWEEN);
        self.text += &format!("</{name}>");
        self.put(&BETWEEN);
    }
}

/// Mistakes, and what changes how the text has to be read from there on.
const MORE: [&str; 36] = [
    "<",
    ">",
    "/",
    "/>",
    "</",
    "\"",
    "'",
    "&",
    ";",
    "=",
    "<!--",
    "-->",
    "--",
    "<![CDATA[",
    "]]>",
    "<?",
    "?>",
    "<?xml version='1.1'?>",
    "<!DOCTYPE a [<!ENTITY e 'http://f.example/'>]>",
    "<!",
    "</rdf:RDF>",
    "</rdf:Description>",
    "<rdf:Description rdf:ID='one'/>",
    "<rdf:Description rdf:ID='one' xml:base='http://other.example/'/>",
    " rdf:ID='two'",
    " r:ID = 'two'",
    "<a:T>",
    "</a:T>",
    "<rdf:RDF>",
    "<a xmlns='x'>",
    "text",
    "&e;",
    "&none;",
    "\0",
    "é",
    " ",
];

/// Something of the text is gone, or is there twice, or something is put in.
fn damage(random: &mut Random, text: &mut Vec<u8>) {
    let at = random.below(text.len() as u64 + 1) as usize;
    match random.below(8) {
        0 => {
            let end = (at + 1 + random.below(3) as usize).min(text.len());
            drop(text.drain(at..end));
        },
        1 => {
            let end = (at + random.below(200) as usize).min(text.len());
            let again = text[at..end].to_vec();
            let at = random.below(text.len() as u64 + 1) as usize;
            text.splice(at..at, again);
        },
        2 if random.below(4) == 0 => text.truncate(at),
        3 => {
            // Here it may be between two elements
            let at = text[at..]
                .iter()
                .position(|byte| *byte == b'<')
                .map_or(at, |more| at + more);
            text.splice(at..at, one(random, &MORE).bytes());
        },
        _ => {
            text.splice(at..at, one(random, &MORE).bytes());
        },
    }
}
