use std::collections::HashSet;

use serde_json::Value;

use crate::Embed;
use crate::error::{Error, ErrorCode, invalid};
use crate::iri;
use crate::keyword::is_keyword;
use crate::value::{Object, as_slice, single, sorted};

/// A frame, read and checked as a whole before any node is compared with it.
#[derive(Default)]
pub(super) struct Frame {
    pub(super) number: usize,
    pub(super) ids: Option<Names>,
    pub(super) types: Option<Names>,
    pub(super) default_type: Option<Value>,
    pub(super) properties: Vec<Property>,
    pub(super) embed: Option<Embed>,
    pub(super) explicit: Option<bool>,
    pub(super) require_all: Option<bool>,
    omit_default: Option<bool>,
    default: Option<Vec<Value>>,
    pub(super) graph: Option<Box<Self>>,
    pub(super) included: Option<Box<Self>>,
    pub(super) reverse: Vec<(String, Self)>,
}

impl Frame {
    pub(super) fn read(expanded: &Value) -> Result<Self, Error> {
        Self::only(expanded, &mut 0)
    }

    fn only(value: &Value, count: &mut usize) -> Result<Self, Error> {
        match as_slice(value) {
            [Value::Object(map)] => Self::from_map(map, count),
            _ => Err(refused("a frame is one node object", value)),
        }
    }

    fn first(value: &Value, count: &mut usize) -> Result<Self, Error> {
        match as_slice(value).first() {
            Some(first) => Self::only(first, count),
            None => Self::from_map(&Object::new(), count),
        }
    }

    fn from_map(map: &Object, count: &mut usize) -> Result<Self, Error> {
        *count += 1;
        let mut frame = Self {
            number: *count,
            ..Self::default()
        };
        for (key, value) in sorted(map) {
            match key.as_str() {
                "@id" => frame.ids = Some(read_ids(value)?),
                "@type" => (frame.types, frame.default_type) = read_types(value)?,
                "@embed" => frame.embed = Some(read_embed(value)?),
                "@explicit" => frame.explicit = Some(read_flag(value)?),
                "@omitDefault" => frame.omit_default = Some(read_flag(value)?),
                "@requireAll" => frame.require_all = Some(read_flag(value)?),
                "@default" if names_a_blank_node(value) => {
                    return Err(refused("a default cannot name a blank node", value));
                },
                "@default" => frame.default = Some(as_slice(value).to_vec()),
                "@graph" => frame.graph = Some(Box::new(Self::first(value, count)?)),
                "@included" => frame.included = Some(Box::new(Self::only(value, count)?)),
                "@reverse" => {
                    for (property, value) in value.as_object().into_iter().flat_map(sorted) {
                        let inner = Self::first(value, count)?;
                        frame.reverse.push((property.clone(), inner));
                    }
                },
                keyword if is_keyword(keyword) => {},
                property => frame
                    .properties
                    .push(Property::read(property, value, count)?),
            }
        }
        Ok(frame)
    }

    pub(super) fn property(&self, name: &str) -> Option<&Property> {
        let at = self
            .properties
            .binary_search_by(|property| property.name.as_str().cmp(name));
        Some(&self.properties[at.ok()?])
    }

    /// Every node fits a frame that asks for no identifier, type or property.
    pub(super) fn fits_every_node(&self) -> bool {
        self.ids.is_none() && self.types.is_none() && self.properties.is_empty()
    }

    fn fits_everything(&self) -> bool {
        self.fits_every_node()
            && self.graph.is_none()
            && self.included.is_none()
            && self.reverse.is_empty()
    }
}

pub(super) enum Names {
    Missing,
    Any,
    OneOf(HashSet<String>),
    Whatever,
}

impl Names {
    fn read(names: &[Value]) -> Self {
        match names {
            [] => Self::Missing,
            [only] if is_empty_map(only) => Self::Any,
            names => {
                let names = names.iter().filter_map(Value::as_str);
                Self::OneOf(names.map(str::to_owned).collect())
            },
        }
    }

    pub(super) fn fit<'h>(&self, mut held: impl Iterator<Item = &'h str>) -> bool {
        match self {
            Self::Missing => held.next().is_none(),
            Self::Any => held.next().is_some(),
            Self::OneOf(names) => held.any(|name| names.contains(name)),
            Self::Whatever => true,
        }
    }
}

pub(super) struct Property {
    pub(super) name: String,
    patterns: Vec<Pattern>,
    default: Option<Vec<Value>>,
    pub(super) omit_default: Option<bool>,
}

impl Property {
    fn read(name: &str, value: &Value, count: &mut usize) -> Result<Self, Error> {
        let patterns = Pattern::read_all(value, count)?;
        let mut first = patterns.first();
        let listed = matches!(first, Some(Pattern::List(_)));
        if let Some(Pattern::List(items)) = first {
            first = items.first();
        }
        let (default, omit_default) = match first {
            Some(Pattern::Node(frame)) => (frame.default.as_deref(), frame.omit_default),
            _ => (None, None),
        };
        let default = default.map(|values| match values.first() {
            Some(null) if null == "@null" => vec![Value::Null],
            Some(_) if listed => vec![single("@list", Value::Array(values.to_vec()))],
            first => first.cloned().into_iter().collect(),
        });
        Ok(Self {
            name: name.to_owned(),
            default,
            omit_default,
            patterns,
        })
    }

    pub(super) fn patterns(&self) -> &[Pattern] {
        &self.patterns
    }

    pub(super) fn has_default(&self) -> bool {
        self.default.is_some()
    }

    /// The null stays in the expanded result, where nothing else is null, until it is compacted.
    pub(super) fn default(&self) -> Value {
        let null = || vec![Value::Null];
        Value::Array(self.default.clone().unwrap_or_else(null))
    }

    /// The patterns of the first list that the frame asks for.
    pub(super) fn list(&self) -> Option<&[Pattern]> {
        self.patterns.iter().find_map(|pattern| match pattern {
            Pattern::List(items) => Some(&items[..]),
            _ => None,
        })
    }

    /// A value is left out of the result only when the frame asks for values and not for this one.
    pub(super) fn shows(&self, value: &Value) -> bool {
        let mut asked = self.patterns.iter().filter_map(|pattern| match pattern {
            Pattern::Value(wanted) => Some(wanted.fits(value)),
            _ => None,
        });
        asked
            .next()
            .is_none_or(|fits| fits || asked.any(|fits| fits))
    }
}

pub(super) enum Pattern {
    Node(Frame),
    Value(ValuePattern),
    List(Vec<Self>),
}

impl Pattern {
    fn read(value: &Value, count: &mut usize) -> Result<Self, Error> {
        let Value::Object(map) = value else {
            return Err(refused("a property is framed by objects", value));
        };
        if let Some(wanted) = map.get("@value") {
            *count += 1;
            return Ok(Self::Value(ValuePattern::read(wanted, map, *count)));
        }
        match map.get("@list") {
            Some(items) => Self::read_all(items, count).map(Self::List),
            None => Frame::from_map(map, count).map(Self::Node),
        }
    }

    fn read_all(values: &Value, count: &mut usize) -> Result<Vec<Self>, Error> {
        let values = as_slice(values).iter();
        values.map(|value| Self::read(value, count)).collect()
    }

    pub(super) fn is_wildcard(&self) -> bool {
        matches!(self, Self::Node(frame) if frame.fits_everything())
    }
}

/// The frame for a node that is held against these patterns.
pub(super) fn node_frame(patterns: &[Pattern]) -> Option<&Frame> {
    let of_nodes = patterns.iter().find_map(|pattern| match pattern {
        Pattern::Node(frame) => Some(frame),
        _ => None,
    });
    of_nodes.or_else(|| match patterns.first() {
        Some(Pattern::Value(wanted)) => Some(&wanted.of_nodes),
        _ => None,
    })
}

pub(super) struct ValuePattern {
    value: Part,
    datatype: Part,
    language: Part,
    /// Where a node is found in place of a value, W3C's rules ask only for the `@type`.
    of_nodes: Frame,
}

impl ValuePattern {
    fn read(value: &Value, map: &Object, number: usize) -> Self {
        let part = |key| {
            map.get(key)
                .map_or(Part::Missing, |value| Part::read(as_slice(value)))
        };
        let json = map.get("@type").is_some_and(|datatype| datatype == "@json");
        Self {
            value: Part::read(if json {
                std::slice::from_ref(value)
            } else {
                as_slice(value)
            }),
            datatype: part("@type"),
            language: part("@language"),
            of_nodes: Frame {
                number,
                types: map.get("@type").map(|types| Names::read(as_slice(types))),
                ..Frame::default()
            },
        }
    }

    pub(super) fn fits(&self, value: &Value) -> bool {
        self.value.fits(value.get("@value"), same)
            && self.datatype.fits(value.get("@type"), same)
            && self.language.fits(value.get("@language"), |left, right| {
                let pair = left.as_str().zip(right.as_str());
                pair.is_some_and(|(left, right)| left.eq_ignore_ascii_case(right))
            })
    }
}

enum Part {
    Missing,
    Any,
    OneOf(Vec<Value>),
}

impl Part {
    fn read(wanted: &[Value]) -> Self {
        match wanted {
            [] => Self::Missing,
            [only] if is_empty_map(only) => Self::Any,
            wanted => Self::OneOf(wanted.to_vec()),
        }
    }

    fn fits(&self, held: Option<&Value>, same: impl Fn(&Value, &Value) -> bool) -> bool {
        match self {
            Self::Missing => held.is_none(),
            Self::Any => held.is_some(),
            Self::OneOf(wanted) => {
                held.is_some_and(|held| wanted.iter().any(|wanted| same(wanted, held)))
            },
        }
    }
}

/// `1` and `1.0` are one number in JSON-LD, and two in serde_json.
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) if left.is_f64() != right.is_f64() => {
            left.as_f64() == right.as_f64()
        },
        _ => left == right,
    }
}

fn refused(rule: &str, value: &Value) -> Error {
    invalid(ErrorCode::InvalidFrame, format!("{rule}, not {value}"))
}

fn is_empty_map(value: &Value) -> bool {
    value.as_object().is_some_and(Object::is_empty)
}

/// W3C's note says that no node fits an empty `@id`, but its rule and other processors let all fit.
fn read_ids(value: &Value) -> Result<Names, Error> {
    let ids = as_slice(value);
    check_names(ids)?;
    Ok(if ids.is_empty() {
        Names::Any
    } else {
        Names::read(ids)
    })
}

/// Every node fits a type with a default, which stands in where a node has no type.
fn read_types(value: &Value) -> Result<(Option<Names>, Option<Value>), Error> {
    let mut names = Vec::new();
    let mut default = None;
    for name in as_slice(value) {
        match name.get("@default") {
            Some(types) => {
                check_names(as_slice(types))?;
                default.get_or_insert_with(|| as_slice(types).iter().take(1).cloned().collect());
            },
            None => names.push(name.clone()),
        }
    }
    check_names(&names)?;
    let names = if default.is_some() {
        Names::Whatever
    } else {
        Names::read(&names)
    };
    Ok((Some(names), default))
}

fn check_names(names: &[Value]) -> Result<(), Error> {
    if matches!(names, [only] if is_empty_map(only)) {
        return Ok(());
    }
    let is_iri = |name: &str| iri::is_iri(name) && !iri::is_blank(name);
    match names.iter().find(|name| !name.as_str().is_some_and(is_iri)) {
        Some(name) => Err(refused("a frame names nodes and types by IRI", name)),
        None => Ok(()),
    }
}

fn setting(value: &Value) -> Option<&Value> {
    match as_slice(value) {
        [only] => only.get("@value"),
        _ => None,
    }
}

/// W3C's own frames also write `"true"`.
fn read_flag(value: &Value) -> Result<bool, Error> {
    match setting(value) {
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(text) if text == "true" => Ok(true),
        Some(text) if text == "false" => Ok(false),
        _ => Err(refused("a flag is true or false", value)),
    }
}

fn read_embed(value: &Value) -> Result<Embed, Error> {
    match setting(value) {
        Some(Value::Bool(true)) => Ok(Embed::Once),
        Some(Value::Bool(false)) => Ok(Embed::Never),
        Some(name) if name == "@always" => Ok(Embed::Always),
        Some(name) if name == "@once" => Ok(Embed::Once),
        Some(name) if name == "@never" => Ok(Embed::Never),
        _ => Err(invalid(ErrorCode::InvalidEmbedValue, value.to_string())),
    }
}

fn names_a_blank_node(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(names_a_blank_node),
        Value::Object(map) if !map.contains_key("@value") => map.iter().any(|(key, value)| {
            let names = matches!(key.as_str(), "@id" | "@type");
            let mut texts = as_slice(value).iter().filter_map(Value::as_str);
            names && texts.any(iri::is_blank) || names_a_blank_node(value)
        }),
        _ => false,
    }
}
