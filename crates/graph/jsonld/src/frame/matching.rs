use std::rc::Rc;

use serde_json::Value;

use super::Framer;
use super::pattern::{Frame, Pattern};
use crate::error::Error;
use crate::value::{as_slice, is_value_object};

impl<'f> Framer<'f> {
    /// The nodes of a graph that fit a frame, in the order of their identifiers.
    pub(super) fn matching(
        &mut self,
        graph: usize,
        frame: &'f Frame,
        require_all: bool,
    ) -> Result<Rc<[usize]>, Error> {
        let key = (graph, frame.number, require_all);
        if let Some(known) = self.listed.get(&key) {
            return Ok(Rc::clone(known));
        }
        let nodes = &self.graphs.graphs[graph].nodes;
        let mut fitting = Vec::new();
        for node in 0..nodes.len() {
            if self.matches(graph, node, frame, require_all)? {
                fitting.push(node);
            }
        }
        fitting.sort_unstable_by_key(|node| nodes[*node].id());
        let fitting: Rc<[usize]> = fitting.into();
        self.listed.insert(key, Rc::clone(&fitting));
        Ok(fitting)
    }

    pub(super) fn matches(
        &mut self,
        graph: usize,
        node: usize,
        frame: &'f Frame,
        require_all: bool,
    ) -> Result<bool, Error> {
        if frame.fits_every_node() {
            return Ok(true);
        }
        let key = (graph, node, frame.number, require_all);
        if let Some(known) = self.compared.get(&key) {
            return Ok(*known);
        }
        self.processor.check_interrupted()?;
        let fits = self.compare(graph, node, frame, require_all)?;
        self.compared.insert(key, fits);
        Ok(fits)
    }

    /// Unless everything is required, the first of `@id` and `@type` in a frame decides alone.
    fn compare(
        &mut self,
        graph: usize,
        node: usize,
        frame: &'f Frame,
        require_all: bool,
    ) -> Result<bool, Error> {
        let node = &self.graphs.graphs[graph].nodes[node];
        let ids = frame
            .ids
            .as_ref()
            .map(|ids| ids.fit(std::iter::once(node.id())));
        let types = frame.types.as_ref().map(|types| {
            let held = node.entries.get("@type").map_or(&[][..], as_slice);
            types.fit(held.iter().filter_map(Value::as_str))
        });
        let named = ids.or(types);
        if !require_all && let Some(fits) = named {
            return Ok(fits);
        }
        if ids == Some(false) || types == Some(false) {
            return Ok(false);
        }
        let mut found = named.is_some();
        for property in &frame.properties {
            let values = node.entries.get(&property.name).map_or(&[][..], as_slice);
            let fits = match (values.is_empty(), property.patterns().is_empty()) {
                (true, true) => true,
                (false, true) => return Ok(false),
                (true, false) if property.has_default() => continue,
                (true, false) => false,
                (false, false) => {
                    let patterns = property.patterns();
                    found && !require_all || self.any_fits(graph, values, patterns, require_all)?
                },
            };
            if require_all && !fits {
                return Ok(false);
            }
            found |= fits;
        }
        Ok(found)
    }

    fn any_fits(
        &mut self,
        graph: usize,
        values: &'f [Value],
        patterns: &'f [Pattern],
        require_all: bool,
    ) -> Result<bool, Error> {
        for pattern in patterns {
            if pattern.is_wildcard() && !values.is_empty() {
                return Ok(true);
            }
            for value in values {
                let fits = match pattern {
                    Pattern::Value(wanted) => is_value_object(value) && wanted.fits(value),
                    Pattern::Node(frame) => match self.referenced(graph, value) {
                        Some(node) => self.matches(graph, node, frame, require_all)?,
                        None => false,
                    },
                    Pattern::List(patterns) => match value.get("@list").map(as_slice) {
                        Some([]) => patterns.is_empty(),
                        Some(items) => self.any_fits(graph, items, patterns, require_all)?,
                        None => false,
                    },
                };
                if fits {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
