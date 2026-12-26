//! Property paths over the numbers of terms.

use std::collections::HashSet;

use mere::dataset::TermId;
use mere_shapes::once;
use rudof_rdf::rdf_core::SHACLPath;

use super::data::Data;
use super::worker::Worker;

#[derive(Debug)]
pub(super) enum Path {
    Step {
        /// `None` if the dataset does not have it.
        predicate: Option<TermId>,
        inverse: bool,
    },
    Sequence(Vec<Path>),
    Alternative(Vec<Path>),
    Repeat {
        path: Box<Path>,
        /// Whether the start is one of the nodes.
        none: bool,
        /// Whether it goes further than once.
        more: bool,
    },
}

impl Path {
    pub(super) fn new(path: &SHACLPath, data: &Data) -> Self {
        Self::directed(path, false, data)
    }

    /// It calls itself for each level, of which rudof allows 64.
    fn directed(path: &SHACLPath, inverse: bool, data: &Data) -> Self {
        let inner = |path: &SHACLPath, inverse| Self::directed(path, inverse, data);
        let each = |paths: &[SHACLPath]| -> Vec<Self> {
            paths.iter().map(|path| inner(path, inverse)).collect()
        };
        let repeat = |path, none, more| Self::Repeat {
            path: Box::new(inner(path, inverse)),
            none,
            more,
        };
        match path {
            SHACLPath::Predicate { pred } => Self::Step {
                predicate: data.iri(pred),
                inverse,
            },
            SHACLPath::Alternative { paths } => Self::Alternative(each(paths)),
            SHACLPath::Sequence { paths } => {
                let mut paths = each(paths);
                if inverse {
                    paths.reverse();
                }
                Self::Sequence(paths)
            },
            SHACLPath::Inverse { path } => inner(path, !inverse),
            SHACLPath::ZeroOrMore { path } => repeat(path, true, true),
            SHACLPath::OneOrMore { path } => repeat(path, false, true),
            SHACLPath::ZeroOrOne { path } => repeat(path, true, false),
        }
    }

    /// Whether it only reads what the node itself says.
    pub(super) fn is_forward_step(&self) -> bool {
        matches!(self, Self::Step { inverse: false, .. })
    }
}

impl<'a> Worker<'a> {
    /// The nodes that a path leads to, in order and each once.
    pub(super) fn values(&mut self, path: &'a Path, node: TermId) -> Vec<TermId> {
        let mut found = self.buffer();
        self.follow(path, node, &mut found);
        self.once(&mut found);
        found
    }

    fn once(&self, nodes: &mut Vec<TermId>) {
        once(nodes, self.quick.data.read.term_count(), self.quick.watch);
    }

    fn follow(&mut self, path: &'a Path, node: TermId, found: &mut Vec<TermId>) {
        match path {
            Path::Step { predicate, inverse } => {
                if let Some(predicate) = predicate {
                    self.step(node, *predicate, *inverse, found);
                }
            },
            Path::Alternative(paths) => {
                for path in paths {
                    self.follow(path, node, found);
                }
            },
            Path::Sequence(paths) => {
                let mut nodes = self.buffer();
                nodes.push(node);
                for path in paths {
                    let mut next = self.buffer();
                    for &node in &nodes {
                        self.follow(path, node, &mut next);
                    }
                    self.once(&mut next);
                    self.give_back(std::mem::replace(&mut nodes, next));
                }
                found.extend_from_slice(&nodes);
                self.give_back(nodes);
            },
            Path::Repeat { path, none, more } => {
                let mut seen = HashSet::new();
                if *none {
                    seen.insert(node);
                }
                let mut next = vec![node];
                while let Some(node) = next.pop() {
                    let mut reached = self.buffer();
                    self.follow(path, node, &mut reached);
                    let all = reached.iter().take_while(|_| self.ticks.tick());
                    next.extend(all.filter(|node| seen.insert(**node)));
                    self.give_back(reached);
                    if !more {
                        break;
                    }
                }
                found.extend(seen);
            },
        }
    }
}
