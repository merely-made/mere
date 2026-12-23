//! The statements that one syntax makes, gathered by the elements that make them.

use std::cell::Cell;
use std::rc::Rc;

use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Quad, Term};

use super::ReadOptions;
use crate::acquire::page_claims::{
    ClaimIssue, Limits, PageClaimBlock, PageClaimDiagnostic, PageClaims, Syntax, text_of,
};

pub(super) struct Statements {
    syntax: Syntax,
    pub quads: Vec<(usize, Quad)>,
    issues: Vec<PageClaimDiagnostic>,
    warnings: bool,
    pub limits: Limits,
    text: usize,
    pub work: Work,
}

/// How much may still be gone through to read the page. Past the end, the readers go on without
/// doing much, until they notice.
#[derive(Clone)]
pub(super) struct Work(Rc<Cell<usize>>);

impl Work {
    /// Counts something with this many bytes. Says whether there is enough left for it.
    pub fn take(&self, bytes: usize) -> bool {
        let left = self.0.get().checked_sub(bytes);
        self.0.set(left.unwrap_or_default());
        left.is_some()
    }

    /// Counts one of many small steps.
    pub fn step(&self) -> bool {
        self.take(64)
    }
}

impl Statements {
    pub fn new(syntax: Syntax, options: &ReadOptions) -> Self {
        Self {
            syntax,
            quads: Vec::new(),
            issues: Vec::new(),
            warnings: options.warnings,
            limits: options.limits,
            text: 0,
            work: Work(Rc::new(Cell::new(options.limits.work))),
        }
    }

    pub fn add(
        &mut self,
        place: usize,
        subject: NamedOrBlankNode,
        predicate: NamedNode,
        object: Term,
    ) {
        let quad = Quad::new(subject, predicate, object, GraphName::DefaultGraph);
        self.text = self.text.saturating_add(text_of(&quad));
        if !self.too_much() {
            self.quads.push((place, quad));
        }
    }

    /// Whether the page is past one of the limits.
    pub fn too_much(&self) -> bool {
        self.quads.len() > self.limits.statements
            || self.text > self.limits.text
            || self.work.0.get() == 0
    }

    pub fn error(&mut self, place: usize, message: impl Into<String>) {
        self.report(place, ClaimIssue::Error, message.into());
    }

    /// Reports something that has no meaning, if the host wants to know.
    pub fn warn(&mut self, place: usize, issue: ClaimIssue, message: impl FnOnce() -> String) {
        if self.warnings && self.issues.len() < self.limits.statements {
            self.report(place, issue, message());
        }
    }

    fn report(&mut self, place: usize, issue: ClaimIssue, message: String) {
        self.issues.push(PageClaimDiagnostic {
            order: place as u64,
            message,
            syntax: self.syntax,
            issue,
        });
    }

    pub fn finish(mut self) -> PageClaims {
        if self.too_much() {
            self.quads.clear();
            self.report(0, ClaimIssue::Error, self.limits.exceeded());
        }
        self.quads.sort_by_key(|(place, _)| *place);
        let mut blocks: Vec<PageClaimBlock> = Vec::new();
        for (place, quad) in self.quads {
            let order = place as u64;
            match blocks.last_mut() {
                Some(block) if block.order == order => block.quads.push(quad),
                _ => blocks.push(PageClaimBlock {
                    order,
                    syntax: self.syntax,
                    quads: vec![quad],
                }),
            }
        }
        for block in &mut blocks {
            block.quads.sort_by_cached_key(ToString::to_string);
            block.quads.dedup();
        }
        PageClaims {
            blocks,
            diagnostics: self.issues,
        }
    }
}
