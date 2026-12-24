mod finish;
mod matching;
mod pattern;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::Value;

use self::finish::drop_lone_labels;
use self::pattern::{Frame, Pattern, Property, node_frame};
use crate::compact::Listed;
use crate::error::{Error, ErrorCode, invalid};
use crate::keyword::is_keyword;
use crate::nodes::Graphs;
use crate::processor::Processor;
use crate::value::{Object, as_slice, single, sorted, weight};
use crate::{Document, Embed, Framing};

#[derive(Clone, Copy)]
struct Flags {
    embed: Embed,
    explicit: bool,
    require_all: bool,
}

/// Where a frame is applied: in a graph, to all of its nodes or to one that a property refers to.
#[derive(Clone, Copy)]
struct Place {
    graph: usize,
    referenced: Option<usize>,
}

struct Framer<'f> {
    processor: &'f Processor<'f>,
    framing: &'f Framing,
    graphs: &'f Graphs,
    merged: bool,
    anything: &'f Frame,
    listed: HashMap<(usize, usize, bool), Rc<[usize]>>,
    compared: HashMap<(usize, usize, usize, bool), bool>,
    referring: HashMap<(usize, &'f str), HashMap<&'f str, Vec<usize>>>,
    shown: HashMap<usize, HashSet<usize>>,
    open: Vec<(usize, usize)>,
    entered: Vec<usize>,
    size: usize,
}

impl Processor<'_> {
    pub(crate) fn frame_document(
        &mut self,
        document: Document<'_>,
        frame: Document<'_>,
        framing: &Framing,
    ) -> Result<Value, Error> {
        let frame = match as_slice(frame.value) {
            [only] => Document {
                value: only,
                ..frame
            },
            _ => return Err(invalid(ErrorCode::InvalidFrame, "a frame is one object")),
        };
        let context = frame.value.get("@context").unwrap_or(&Value::Null);
        let (pattern, has_graph) = self.expand_frame(frame)?;
        let pattern = Frame::read(&pattern)?;
        let expanded = self.expand_document(document)?;
        let mut graphs = self.node_map(expanded)?;
        let merged = !framing.frame_default && !has_graph;
        if merged {
            graphs.merge_into_default(self)?;
        }
        let mut framer = Framer {
            processor: self,
            framing,
            graphs: &graphs,
            merged,
            anything: &Frame::default(),
            listed: HashMap::new(),
            compared: HashMap::new(),
            referring: HashMap::new(),
            shown: HashMap::new(),
            open: Vec::new(),
            entered: Vec::new(),
            size: 0,
        };
        let mut results = framer.run(&pattern)?;
        if !self.is_1_0() {
            drop_lone_labels(&mut results);
        }
        let listed = if framing.omit_graph.unwrap_or(!self.is_1_0()) {
            Listed::IfSeveral
        } else {
            Listed::Always
        };
        let results = Value::Array(results);
        self.compact_document(&results, context, frame.url, document.url, listed)
    }
}

impl<'f> Framer<'f> {
    fn run(&mut self, frame: &'f Frame) -> Result<Vec<Value>, Error> {
        let flags = self.flags(frame);
        let place = Place {
            graph: Graphs::DEFAULT,
            referenced: None,
        };
        let mut results = Vec::new();
        for node in self.matching(place.graph, frame, flags.require_all)?.iter() {
            self.shown.clear();
            self.show(place, *node, frame, flags, &mut results)?;
        }
        Ok(results)
    }

    fn flags(&self, frame: &Frame) -> Flags {
        Flags {
            embed: frame.embed.unwrap_or(self.framing.embed),
            explicit: frame.explicit.unwrap_or(self.framing.explicit),
            require_all: frame.require_all.unwrap_or(self.framing.require_all),
        }
    }

    fn spend(&mut self, size: usize) -> Result<(), Error> {
        self.size += size;
        let limit = self.processor.options.limits.framed_size;
        if self.size > limit {
            return Err(Error::TooLarge(limit));
        }
        Ok(())
    }

    fn referenced(&self, graph: usize, value: &Value) -> Option<usize> {
        self.graphs.graphs[graph].find(value.get("@id")?.as_str()?)
    }

    fn apply(
        &mut self,
        place: Place,
        frame: &'f Frame,
        flags: Flags,
        into: &mut Vec<Value>,
    ) -> Result<(), Error> {
        if let Some(node) = place.referenced {
            if self.matches(place.graph, node, frame, flags.require_all)? {
                self.show(place, node, frame, flags, into)?;
            }
            return Ok(());
        }
        for node in self.matching(place.graph, frame, flags.require_all)?.iter() {
            self.show(place, *node, frame, flags, into)?;
        }
        Ok(())
    }

    fn show(
        &mut self,
        place: Place,
        node: usize,
        frame: &'f Frame,
        flags: Flags,
        into: &mut Vec<Value>,
    ) -> Result<(), Error> {
        let at = (place.graph, node);
        let nodes = self.shown.entry(place.graph).or_default();
        let seen = nodes.contains(&node);
        if seen && place.referenced.is_none() {
            return Ok(());
        }
        self.processor.check_interrupted()?;
        self.spend(1)?;
        let referred = match flags.embed {
            Embed::Always => false,
            Embed::Once => seen,
            Embed::Never => true,
        };
        let mut output = Object::new();
        let id = self.graphs.graphs[place.graph].nodes[node].id();
        output.insert("@id".to_owned(), Value::from(id));
        let only_named = referred || self.open.contains(&at);
        if place.referenced.is_none() || !only_named {
            let depth = self.processor.options.limits.depth;
            if self.open.len() >= depth {
                return Err(Error::TooDeep(depth));
            }
            self.shown.entry(place.graph).or_default().insert(node);
            self.open.push(at);
            self.describe(place, node, frame, flags, &mut output)?;
            self.open.pop();
        }
        into.push(Value::Object(output));
        Ok(())
    }

    fn describe(
        &mut self,
        place: Place,
        node: usize,
        frame: &'f Frame,
        flags: Flags,
        output: &mut Object,
    ) -> Result<(), Error> {
        let graphs = self.graphs;
        let node = &graphs.graphs[place.graph].nodes[node];
        if let Some(named) = graphs.find(node.id()) {
            self.show_graph(place, named, frame, flags, output)?;
        }
        if let Some(included) = &frame.included
            && place.referenced.is_none()
        {
            let mut nodes = Vec::new();
            self.apply(place, included, self.flags(included), &mut nodes)?;
            keep(output, "@included", nodes);
        }
        for (property, values) in sorted(&node.entries) {
            if is_keyword(property) {
                if property != "@id" {
                    self.spend(weight(values))?;
                    output.insert(property.clone(), values.clone());
                }
                continue;
            }
            let wanted = frame.property(property);
            if wanted.is_none() && flags.explicit {
                continue;
            }
            let mut shown = Vec::new();
            for value in as_slice(values) {
                self.show_value(place, value, wanted, flags, &mut shown)?;
            }
            keep(output, property, shown);
        }
        self.fill(frame, output)?;
        self.show_referring(place, node.id(), frame, output)
    }

    /// A graph that is shown a second time under `@always` lists its nodes again.
    fn show_graph(
        &mut self,
        place: Place,
        named: usize,
        frame: &'f Frame,
        flags: Flags,
        output: &mut Object,
    ) -> Result<(), Error> {
        let inner = match &frame.graph {
            Some(inner) => &**inner,
            None if self.merged && place.graph == Graphs::DEFAULT => return Ok(()),
            None => self.anything,
        };
        if flags.embed == Embed::Always && !self.entered.contains(&named) {
            self.shown.remove(&named);
        }
        let place = Place {
            graph: named,
            referenced: None,
        };
        let mut nodes = Vec::new();
        self.entered.push(named);
        self.apply(place, inner, self.flags(inner), &mut nodes)?;
        self.entered.pop();
        keep(output, "@graph", nodes);
        Ok(())
    }

    fn show_value(
        &mut self,
        place: Place,
        value: &Value,
        wanted: Option<&'f Property>,
        flags: Flags,
        shown: &mut Vec<Value>,
    ) -> Result<(), Error> {
        if let Some(items) = value.get("@list") {
            let patterns = wanted.and_then(Property::list);
            let mut members = Vec::new();
            for item in as_slice(items) {
                match self.referenced(place.graph, item) {
                    Some(node) => {
                        self.show_reference(place, node, patterns, flags, &mut members)?;
                    },
                    None => {
                        self.spend(weight(item))?;
                        members.push(item.clone());
                    },
                }
            }
            shown.push(single("@list", Value::Array(members)));
            return Ok(());
        }
        match self.referenced(place.graph, value) {
            Some(node) => {
                let patterns = wanted.map(Property::patterns);
                self.show_reference(place, node, patterns, flags, shown)?;
            },
            None if wanted.is_none_or(|wanted| wanted.shows(value)) => {
                self.spend(weight(value))?;
                shown.push(value.clone());
            },
            None => {},
        }
        Ok(())
    }

    fn show_reference(
        &mut self,
        place: Place,
        node: usize,
        patterns: Option<&'f [Pattern]>,
        flags: Flags,
        shown: &mut Vec<Value>,
    ) -> Result<(), Error> {
        let (frame, flags) = match patterns {
            None | Some([]) => (self.anything, flags),
            Some(patterns) => {
                let frame = node_frame(patterns).unwrap_or(self.anything);
                (frame, self.flags(frame))
            },
        };
        let place = Place {
            referenced: Some(node),
            ..place
        };
        self.apply(place, frame, flags, shown)
    }

    fn fill(&mut self, frame: &Frame, output: &mut Object) -> Result<(), Error> {
        let omitted = self.framing.omit_default;
        let types = frame.default_type.iter().filter(|_| !omitted);
        let types = types.map(|names| ("@type", names.clone()));
        let properties = frame.properties.iter();
        let properties = properties.filter(|property| !property.omit_default.unwrap_or(omitted));
        let defaults = properties.map(|property| (property.name.as_str(), property.default()));
        for (property, default) in types.chain(defaults) {
            if !output.contains_key(property) {
                self.spend(weight(&default))?;
                output.insert(property.to_owned(), default);
            }
        }
        Ok(())
    }

    fn show_referring(
        &mut self,
        place: Place,
        id: &str,
        frame: &'f Frame,
        output: &mut Object,
    ) -> Result<(), Error> {
        let mut reversed = Object::new();
        for (property, inner) in &frame.reverse {
            let referring = self.referring(place.graph, property, id)?;
            if referring.is_empty() {
                continue;
            }
            let mut nodes = Vec::new();
            for node in referring {
                let place = Place {
                    referenced: Some(node),
                    ..place
                };
                self.apply(place, inner, self.flags(inner), &mut nodes)?;
            }
            reversed.insert(property.clone(), Value::Array(nodes));
        }
        if !reversed.is_empty() {
            output.insert("@reverse".to_owned(), Value::Object(reversed));
        }
        Ok(())
    }

    /// The nodes that have the property with a reference to `id`, in the order of their identifiers.
    fn referring(
        &mut self,
        graph: usize,
        property: &'f str,
        id: &str,
    ) -> Result<Vec<usize>, Error> {
        let key = (graph, property);
        if !self.referring.contains_key(&key) {
            let nodes = &self.graphs.graphs[graph].nodes;
            let mut index: HashMap<&str, Vec<usize>> = HashMap::new();
            for node in self.matching(graph, self.anything, false)?.iter() {
                let values = nodes[*node].entries.get(property);
                for value in values.map_or(&[][..], as_slice) {
                    if let Some(id) = value.get("@id").and_then(Value::as_str) {
                        index.entry(id).or_default().push(*node);
                    }
                }
            }
            self.referring.insert(key, index);
        }
        Ok(self.referring[&key].get(id).cloned().unwrap_or_default())
    }
}

fn keep(output: &mut Object, key: &str, values: Vec<Value>) {
    if !values.is_empty() {
        output.insert(key.to_owned(), Value::Array(values));
    }
}
