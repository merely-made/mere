use std::collections::HashMap;

use oxrdf::vocab::{rdf, xsd};
use oxrdf::{BaseDirection, GraphName, Literal, NamedOrBlankNode, Quad, Term};
use serde_json::{Number, Value};

use crate::error::{Error, ErrorCode, invalid};
use crate::nodes::{Graphs, Node};
use crate::value::{Object, single};
use crate::{Options, ProcessingMode, RdfDirection};

const I18N: &str = "https://www.w3.org/ns/i18n#";
const RDF_JSON: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#JSON";
const RDF_DIRECTION: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#direction";
const RDF_LANGUAGE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#language";

const AROUND_A_LIST: usize = 6;
const LEVELS_PER_LIST: usize = 2;

#[derive(Clone)]
struct Usage {
    graph: usize,
    node: usize,
    property: String,
    at: usize,
}

struct List {
    target: Usage,
    chain: Vec<usize>,
}

struct Builder<'o> {
    options: &'o Options,
    graphs: Graphs,
    once: HashMap<String, Option<Usage>>,
    nil: Vec<Usage>,
    compound: Vec<(usize, String)>,
}

/// Convert quads to expanded JSON-LD, restoring lists and compound literals.
///
/// # Errors
///
/// Returns an error for triple terms, invalid JSON literals or invalid
/// language or direction values in a compound literal.
pub fn from_rdf<Q>(quads: impl IntoIterator<Item = Q>, options: &Options) -> Result<Value, Error>
where
    Q: std::borrow::Borrow<Quad>,
{
    let mut builder = Builder {
        options,
        graphs: Graphs::new(),
        once: HashMap::new(),
        nil: Vec::new(),
        compound: Vec::new(),
    };
    for quad in quads {
        builder.add(quad.borrow())?;
    }
    builder.restore_compound_literals()?;
    builder.restore_lists();
    Ok(builder.graphs.into_document())
}

impl Builder<'_> {
    fn add(&mut self, quad: &Quad) -> Result<(), Error> {
        let graph = match &quad.graph_name {
            GraphName::DefaultGraph => Graphs::DEFAULT,
            GraphName::NamedNode(name) => self.graphs.named(name.as_str()),
            GraphName::BlankNode(name) => self.graphs.named(&name.to_string()),
        };
        let subject = match &quad.subject {
            NamedOrBlankNode::NamedNode(subject) => subject.as_str().to_owned(),
            NamedOrBlankNode::BlankNode(subject) => subject.to_string(),
        };
        let predicate = quad.predicate.as_str();
        let node = self.graphs.graphs[graph].node(&subject);
        if predicate == RDF_DIRECTION
            && self.options.rdf_direction == Some(RdfDirection::CompoundLiteral)
        {
            self.compound.push((graph, subject));
        }
        let object = match &quad.object {
            Term::NamedNode(object) => object.as_str().to_owned(),
            Term::BlankNode(object) => object.to_string(),
            Term::Literal(literal) => {
                let value = self.literal(literal)?;
                self.graphs.graphs[graph].nodes[node].include(predicate, value);
                return Ok(());
            },
            Term::Triple(_) => return Err(Error::TripleTerm),
        };
        let held = &mut self.graphs.graphs[graph].nodes[node];
        if quad.predicate == rdf::TYPE && !self.options.use_rdf_type {
            held.include("@type", Value::from(object));
            return Ok(());
        }
        let (at, added) = held.include(predicate, single("@id", Value::from(object.as_str())));
        if !added {
            return Ok(());
        }
        let usage = Usage {
            graph,
            node,
            property: predicate.to_owned(),
            at,
        };
        if quad.object == rdf::NIL {
            self.nil.push(usage);
        } else if quad.object.is_blank_node() {
            self.once
                .entry(object)
                .and_modify(|held| *held = None)
                .or_insert(Some(usage));
        }
        Ok(())
    }

    fn literal(&self, literal: &Literal) -> Result<Value, Error> {
        let text = literal.value();
        let datatype = literal.datatype();
        let mut result = Object::new();
        if self.options.use_native_types
            && let Some(native) = native(text, datatype.as_str())
        {
            return Ok(single("@value", native));
        }
        let json = datatype.as_str() == RDF_JSON
            && self.options.processing_mode != ProcessingMode::JsonLd1_0;
        if json {
            let value = serde_json::from_str(text)
                .map_err(|error| invalid(ErrorCode::InvalidJsonLiteral, error.to_string()))?;
            result.insert("@value".to_owned(), value);
            result.insert("@type".to_owned(), Value::from("@json"));
            return Ok(Value::Object(result));
        }
        result.insert("@value".to_owned(), Value::from(text));
        if let Some(language) = literal.language() {
            result.insert("@language".to_owned(), Value::from(language));
            if let Some(direction) = literal.direction() {
                let direction = match direction {
                    BaseDirection::Ltr => "ltr",
                    BaseDirection::Rtl => "rtl",
                };
                result.insert("@direction".to_owned(), Value::from(direction));
            }
        } else if self.options.rdf_direction == Some(RdfDirection::I18nDatatype)
            && let Some((language, direction)) = datatype
                .as_str()
                .strip_prefix(I18N)
                .and_then(|tag| tag.split_once('_'))
        {
            if !language.is_empty() {
                result.insert("@language".to_owned(), Value::from(language));
            }
            result.insert("@direction".to_owned(), Value::from(direction));
        } else if *datatype != xsd::STRING {
            result.insert("@type".to_owned(), Value::from(datatype.as_str()));
        }
        Ok(Value::Object(result))
    }

    fn usage_within(&self, id: &str, graph: usize) -> Option<&Usage> {
        self.once
            .get(id)?
            .as_ref()
            .filter(|usage| usage.graph == graph)
    }

    fn restore_compound_literals(&mut self) -> Result<(), Error> {
        for (graph, id) in std::mem::take(&mut self.compound) {
            let Some(usage) = self.usage_within(&id, graph).cloned() else {
                continue;
            };
            let nodes = &mut self.graphs.graphs[graph];
            let Some(at) = nodes.find(&id) else {
                continue;
            };
            let Some(value) = compound_literal(&nodes.nodes[at])? else {
                continue;
            };
            nodes.nodes[at].entries.clear();
            nodes.nodes[usage.node].values(&usage.property)[usage.at] = value;
        }
        Ok(())
    }

    fn restore_lists(&mut self) {
        let lists: Vec<List> = std::mem::take(&mut self.nil)
            .into_iter()
            .map(|end| self.trace(end))
            .collect();
        let mut owners = HashMap::new();
        for (at, list) in lists.iter().enumerate() {
            for node in &list.chain {
                owners.insert((list.target.graph, *node), at);
            }
        }
        let parent = |list: &List| owners.get(&(list.target.graph, list.target.node)).copied();
        let mut waiting = vec![0_usize; lists.len()];
        for list in &lists {
            if let Some(parent) = parent(list) {
                waiting[parent] += 1;
            }
        }
        let mut ready: Vec<usize> = (0..lists.len()).filter(|at| waiting[*at] == 0).collect();
        let mut inner = vec![0_usize; lists.len()];
        let deepest = self.options.limits.depth.saturating_sub(AROUND_A_LIST) / LEVELS_PER_LIST;
        while let Some(at) = ready.pop() {
            let list = &lists[at];
            let nodes = &mut self.graphs.graphs[list.target.graph].nodes;
            let folds = inner[at] < deepest;
            if folds {
                let mut items = Vec::with_capacity(list.chain.len());
                for node in list.chain.iter().rev() {
                    items.append(nodes[*node].values(rdf::FIRST.as_str()));
                    nodes[*node].entries.clear();
                }
                nodes[list.target.node].values(&list.target.property)[list.target.at] =
                    single("@list", Value::Array(items));
            }
            if let Some(parent) = parent(list) {
                if folds {
                    inner[parent] = inner[parent].max(inner[at] + 1);
                }
                waiting[parent] -= 1;
                if waiting[parent] == 0 {
                    ready.push(parent);
                }
            }
        }
    }

    fn trace(&self, end: Usage) -> List {
        let mut target = end;
        let mut chain = Vec::new();
        while target.property == rdf::REST.as_str() {
            let node = &self.graphs.graphs[target.graph].nodes[target.node];
            let Some(usage) = self.usage_within(node.id(), target.graph) else {
                break;
            };
            if !is_list_node(node) {
                break;
            }
            chain.push(target.node);
            target = usage.clone();
        }
        List { target, chain }
    }
}

fn is_list_node(node: &Node) -> bool {
    let alone = |key: &str| {
        node.entries
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(|values| values.len() == 1)
    };
    alone(rdf::FIRST.as_str())
        && alone(rdf::REST.as_str())
        && node.entries.iter().all(|(key, value)| {
            matches!(key.as_str(), "@id")
                || key == rdf::FIRST.as_str()
                || key == rdf::REST.as_str()
                || key == "@type"
                    && value
                        .as_array()
                        .is_some_and(|types| types.len() == 1 && types[0] == rdf::LIST.as_str())
        })
}

fn compound_literal(node: &Node) -> Result<Option<Value>, Error> {
    let known = |key: &str| {
        matches!(key, "@id" | RDF_LANGUAGE | RDF_DIRECTION) || key == rdf::VALUE.as_str()
    };
    let simple = node
        .entries
        .iter()
        .all(|(key, value)| known(key) && value.as_array().is_none_or(|values| values.len() == 1));
    let text = |key: &str| node.entries.get(key)?.get(0)?.get("@value");
    let Some(value) = text(rdf::VALUE.as_str()).filter(|_| simple) else {
        return Ok(None);
    };
    let mut result = Object::new();
    result.insert("@value".to_owned(), value.clone());
    if let Some(language) = text(RDF_LANGUAGE) {
        let well_formed = language
            .as_str()
            .is_some_and(|tag| Literal::new_language_tagged("", tag.to_owned()).is_ok());
        if !well_formed {
            return Err(invalid(
                ErrorCode::InvalidLanguageTaggedString,
                language.to_string(),
            ));
        }
        result.insert("@language".to_owned(), language.clone());
    }
    if let Some(direction) = text(RDF_DIRECTION) {
        if direction != "ltr" && direction != "rtl" {
            return Err(invalid(
                ErrorCode::InvalidBaseDirection,
                direction.to_string(),
            ));
        }
        result.insert("@direction".to_owned(), direction.clone());
    }
    Ok(Some(Value::Object(result)))
}

fn native(text: &str, datatype: &str) -> Option<Value> {
    if datatype == xsd::BOOLEAN.as_str() {
        return match text {
            "true" | "1" => Some(Value::Bool(true)),
            "false" | "0" => Some(Value::Bool(false)),
            _ => None,
        };
    }
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if datatype == xsd::INTEGER.as_str() {
        let whole = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
        return whole
            .then(|| text.parse::<i64>().ok())
            .flatten()
            .map(Value::from);
    }
    if datatype == xsd::DOUBLE.as_str() {
        let numeric = digits
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'));
        let number = text.parse::<f64>().ok().filter(|_| numeric)?;
        let shown = format!("{number:.0}");
        if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
            return shown.parse::<i64>().ok().map(Value::from);
        }
        return Number::from_f64(number).map(Value::Number);
    }
    None
}
