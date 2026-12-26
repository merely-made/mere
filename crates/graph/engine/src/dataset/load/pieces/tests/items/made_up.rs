//! Random JSON-LD, and mistakes in it.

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

const SPACES: [&str; 12] = ["", "", "", "", "", "", " ", " ", "\n", "\r\n", "\r", "\t "];
const TEXTS: [&str; 14] = [
    r#""a""#,
    r#""""#,
    r#""a, b""#,
    r#""[{""#,
    r#""}]""#,
    r#"",""#,
    r#""\"""#,
    r#""\\""#,
    r#""\\\"],[\"""#,
    r#""\u005d,\u00E9\n""#,
    r#""é漢""#,
    r#""p:x""#,
    r#""@id""#,
    r#""http://e/x""#,
];
const OTHERS: [&str; 8] = ["5", "-1.5e3", "true", "false", "null", "0.1", "{}", "[]"];
const IRIS: [&str; 9] = [
    r#""http://e/x""#,
    r#""x""#,
    r#""""#,
    r#""p:y""#,
    r#""_:b""#,
    r#""_:c1""#,
    r#""../a?b=[c],""#,
    r#""\u0061""#,
    r#""a b""#,
];
const KEYS: [&str; 12] = [
    "a",
    "b",
    "l",
    "p:q",
    "http://v/c",
    "k",
    "t",
    "o",
    "\\u0061",
    "x,y",
    "[",
    "p:\\\"",
];
const CONTEXTS: [&str; 10] = [
    r#""http://c/""#,
    r#""http://c/""#,
    r#"{"b": "http://v/b"}"#,
    r#"{"@vocab": "http://v/#", "t": "@type"}"#,
    r#"{"b": {"@id": "p:b", "@type": "@id"}, "p": "http://p/"}"#,
    r#"{"@base": "d/", "o": {"@id": "http://v/o", "@container": "@graph"}}"#,
    r#"{"@language": "en", "x,y": "http://v/["}"#,
    r#"{"k": {"@id": "http://v/k", "@container": "@language"}}"#,
    "null",
    r#"{"b": {"@reverse": "http://v/r"}}"#,
];

impl Writer<'_> {
    fn chance(&mut self, of: u64) -> bool {
        self.random.below(of) == 0
    }

    fn put(&mut self, token: &str) {
        self.text += token;
        self.text += one(self.random, &SPACES);
    }

    fn one(&mut self, of: &[&str]) {
        let token = one(self.random, of);
        self.put(token);
    }

    fn key(&mut self, name: &str) {
        self.put(&format!("\"{name}\""));
        self.put(":");
    }

    fn context(&mut self) {
        if self.chance(3) {
            let parts = self.random.below(4);
            self.list(parts, |writer| writer.one(&CONTEXTS));
        } else {
            self.one(&CONTEXTS);
        }
    }

    fn list(&mut self, count: u64, mut item: impl FnMut(&mut Self)) {
        self.put("[");
        for at in 0..count {
            if at > 0 {
                self.put(",");
            }
            item(self);
        }
        self.put("]");
    }

    fn value(&mut self, depth: u64) {
        match self.random.below(9) {
            0..3 => self.one(&TEXTS),
            3 | 4 => self.one(&OTHERS),
            5 => {
                let count = self.random.below(4);
                self.list(count, |writer| match depth {
                    0 => writer.one(&TEXTS),
                    _ => writer.value(depth - 1),
                });
            },
            6 => {
                self.put("{");
                self.key("@value");
                self.one(&TEXTS);
                self.put("}");
            },
            _ if depth > 0 => self.node(depth - 1),
            _ => self.one(&OTHERS),
        }
    }

    fn node(&mut self, depth: u64) {
        self.put("{");
        let mut first = true;
        let mut key = |writer: &mut Self, name: &str| {
            if !std::mem::take(&mut first) {
                writer.put(",");
            }
            writer.key(name);
        };
        if self.chance(8) {
            key(self, "@context");
            self.context();
        }
        if !self.chance(4) {
            key(self, "@id");
            self.one(&IRIS);
        }
        if self.chance(4) {
            key(self, "@type");
            self.one(&IRIS);
        }
        if depth > 0 && self.chance(12) {
            key(self, "@graph");
            let count = self.random.below(3);
            self.list(count, |writer| writer.node(depth - 1));
        }
        for name in KEYS {
            if self.chance(7) {
                key(self, name);
                self.value(depth);
            }
        }
        self.put("}");
    }

    fn items(&mut self) {
        let count = self.random.below(9);
        self.list(count, |writer| match writer.random.below(12) {
            0 => writer.value(1),
            _ => writer.node(2),
        });
    }

    fn object(&mut self) {
        self.put("{");
        let context = 1 + self.random.below(2);
        for (name, of) in [
            ("@context", context),
            ("@id", 4),
            ("@context", 90),
            ("a", 60),
        ] {
            if self.random.below(of) == 0 {
                self.key(name);
                match name {
                    "@context" => self.context(),
                    _ => self.one(&IRIS),
                }
                self.put(",");
            }
        }
        self.key("@graph");
        self.items();
        while self.chance(3) {
            self.put(",");
            match self.random.below(9) {
                0..5 => {
                    self.key("@context");
                    self.context();
                },
                5..8 => {
                    self.key("@id");
                    self.one(&IRIS);
                },
                _ => {
                    self.key("p:q");
                    self.value(1);
                },
            }
        }
        self.put("}");
    }

    fn write(&mut self) {
        if self.chance(20) {
            self.text += "\u{FEFF}";
        }
        self.one(&["", "", "", " ", "\n"]);
        match self.random.below(20) {
            0 => self.node(2),
            1..10 => self.items(),
            _ => self.object(),
        }
    }
}

fn damage(random: &mut Random, text: &mut Vec<u8>) {
    let at = random.below(text.len() as u64 + 1) as usize;
    let end = (at + random.below(4) as usize).min(text.len());
    let more = one(
        random,
        &[
            "", "", "", ",", "{", "}", "[", "]", "\"", "\\", ":", "\n", "é", "5", "null", "@",
        ],
    );
    text.splice(at..end, more.bytes());
}
