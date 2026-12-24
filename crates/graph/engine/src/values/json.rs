//! JSON as RFC 8259 writes it and RFC 7493 limits it: no name twice in an object, and no character that is none.
//!
//! A string, a number and a truth value of JSON are the same values as those of `xsd:string`, `xsd:double` and
//! `xsd:boolean`.

use std::collections::BTreeMap;

use super::{Family, Reading, Value, numbers};

type Read<T> = Result<T, Reading>;

const DEPTH: usize = 128;

pub(super) fn read(text: &str) -> Read<Value> {
    let mut rest = Rest(text);
    let value = rest.value(DEPTH)?;
    rest.space();
    if rest.0.is_empty() {
        Ok(value)
    } else {
        Err(Reading::IllTyped)
    }
}

/// What Unicode calls a noncharacter.
pub(super) fn no_character(c: char) -> bool {
    matches!(c, '\u{FDD0}'..='\u{FDEF}') || u32::from(c) & 0xFFFE == 0xFFFE
}

struct Rest<'a>(&'a str);

impl Rest<'_> {
    fn space(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\t', '\n', '\r']);
    }

    /// Whether the mark is next, behind space. If so, it is read.
    fn mark(&mut self, mark: &str) -> bool {
        self.space();
        let rest = self.0.strip_prefix(mark);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    fn expect(&mut self, mark: &str) -> Read<()> {
        self.mark(mark).then_some(()).ok_or(Reading::IllTyped)
    }

    fn value(&mut self, depth: usize) -> Read<Value> {
        let depth = depth.checked_sub(1).ok_or(Reading::Unknown)?;
        self.space();
        if self.0.starts_with('"') {
            return Ok(Value::new(Family::Text, self.string()?));
        }
        if self.mark("[") {
            return self.array(depth);
        }
        if self.mark("{") {
            return self.object(depth);
        }
        for (name, family) in [
            ("true", Family::Boolean),
            ("false", Family::Boolean),
            ("null", Family::Json),
        ] {
            if self.mark(name) {
                return Ok(Value::new(family, name));
            }
        }
        self.number()
    }

    fn array(&mut self, depth: usize) -> Read<Value> {
        let mut items = Vec::new();
        if !self.mark("]") {
            loop {
                items.push(nested(&self.value(depth)?));
                if self.mark("]") {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(Value::new(Family::Json, format!("[{}]", items.join(","))))
    }

    fn object(&mut self, depth: usize) -> Read<Value> {
        let mut members = BTreeMap::new();
        if !self.mark("}") {
            loop {
                self.space();
                let name = self.string()?;
                self.expect(":")?;
                let value = nested(&self.value(depth)?);
                if members.insert(name, value).is_some() {
                    return Err(Reading::IllTyped);
                }
                if self.mark("}") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let members: Vec<_> = members
            .iter()
            .map(|(name, value)| format!("{}:{value}", quoted(name)))
            .collect();
        Ok(Value::new(Family::Json, format!("{{{}}}", members.join(","))))
    }

    fn string(&mut self) -> Read<String> {
        let bytes = self.0.as_bytes();
        let mut end = 1;
        while *bytes.get(end).ok_or(Reading::IllTyped)? != b'"' {
            end += if bytes[end] == b'\\' { 2 } else { 1 };
        }
        let text = self.0.get(..=end).ok_or(Reading::IllTyped)?;
        self.0 = &self.0[end + 1..];
        let string: String = serde_json::from_str(text).map_err(|_| Reading::IllTyped)?;
        if string.contains(no_character) {
            return Err(Reading::IllTyped);
        }
        Ok(string)
    }

    fn number(&mut self) -> Read<Value> {
        let inside = |c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E');
        let end = self.0.find(|c| !inside(c)).unwrap_or(self.0.len());
        let (text, rest) = self.0.split_at(end);
        let unsigned = text.strip_prefix('-').unwrap_or(text);
        let whole = unsigned.split(['.', 'e', 'E']).next().unwrap_or_default();
        // XSD reads more: `+1`, `01`, `.5` and `1.`.
        let short = numbers::digits(whole) && (whole == "0" || !whole.starts_with('0'));
        let point = unsigned.split_once('.');
        let part = point.is_none_or(|(_, part)| part.starts_with(|c: char| c.is_ascii_digit()));
        self.0 = rest;
        (short && part)
            .then(|| numbers::double(text))
            .flatten()
            .map(|number| Value::new(Family::Double, number))
            .ok_or(Reading::IllTyped)
    }
}

/// The text of a value inside of another one.
fn nested(value: &Value) -> String {
    match value.family {
        Family::Text => quoted(&value.text),
        _ => value.text.clone(),
    }
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}
