//! A page as html5ever or quick-xml parses it, lent to the engine the way a host lends its own tree.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, ExpandedName, ParseOpts, QualName, parse_document};
use mere::acquire::markup::{Content, Markup};
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::{NsReader, XmlVersion};

pub struct Tree(Vec<Node>);

struct Node {
    parent: Option<usize>,
    children: Vec<usize>,
    data: Data,
}

enum Data {
    Element {
        namespace: String,
        name: String,
        attributes: Vec<(String, String)>,
        /// Where the content of a `template` is.
        content: Option<usize>,
    },
    Text(String),
    Comment(String),
    Other,
}

impl Tree {
    pub fn html(source: &str) -> Self {
        let sink = Sink(RefCell::new(vec![Node::new(Data::Other)]));
        parse_document(sink, ParseOpts::default()).one(source)
    }

    pub fn xml(source: &str) -> Result<Self, String> {
        let sink = Sink(RefCell::new(vec![Node::new(Data::Other)]));
        let mut open = vec![sink.get_document()];
        let mut reader = NsReader::from_str(source);
        let element = |namespace: ResolveResult<'_>, tag: &BytesStart<'_>| Data::Element {
            namespace: match namespace {
                ResolveResult::Bound(namespace) => namespace.into_inner().to_owned(),
                _ => String::new(),
            },
            name: tag.local_name().into_inner().to_owned(),
            // One page of the RDFa suite has an attribute without a value.
            attributes: tag
                .html_attributes()
                .map(|attribute| {
                    let attribute = attribute.expect("a readable attribute");
                    let value = attribute.normalized_value(XmlVersion::Implicit1_0);
                    let name = attribute.key.into_inner().to_owned();
                    (name, value.expect("a readable value").into_owned())
                })
                .collect(),
            content: None,
        };
        loop {
            let parent = open.last().expect("the document is open").clone();
            let (namespace, event) = reader.read_resolved_event().map_err(|e| e.to_string())?;
            let child = match event {
                Event::Start(tag) => {
                    let element = sink.create(element(namespace, &tag));
                    open.push(element.clone());
                    NodeOrText::AppendNode(element)
                },
                Event::Empty(tag) => NodeOrText::AppendNode(sink.create(element(namespace, &tag))),
                Event::End(_) => {
                    open.pop();
                    continue;
                },
                Event::Text(text) => NodeOrText::AppendText((*text.xml10_content()).into()),
                Event::CData(text) => NodeOrText::AppendText((*text.xml10_content()).into()),
                Event::GeneralRef(entity) => {
                    NodeOrText::AppendText(match entity.resolve_char_ref().expect("a character") {
                        Some(character) => character.to_string().as_str().into(),
                        None => resolve_predefined_entity(&entity)
                            .expect("an entity")
                            .into(),
                    })
                },
                Event::Comment(text) => NodeOrText::AppendNode(sink.create_comment((*text).into())),
                Event::Decl(_) => continue,
                Event::PI(_) | Event::DocType(_) => {
                    NodeOrText::AppendNode(sink.create(Data::Other))
                },
                Event::Eof if open.len() == 1 => return Ok(sink.finish()),
                Event::Eof => return Err("an element is not closed".to_owned()),
            };
            sink.append(&parent, child);
        }
    }

    /// The place of a node in document order.
    pub fn order_of(&self, element: &str) -> u64 {
        let mut order = 0;
        let mut pending = vec![0];
        while let Some(node) = pending.pop() {
            if matches!(&self.0[node].data, Data::Element { name, .. } if name == element) {
                return order;
            }
            order += 1;
            pending.extend(self.0[node].children.iter().rev());
        }
        panic!("the page has no {element}")
    }
}

impl Markup for Tree {
    type Node = usize;

    fn document(&self) -> usize {
        0
    }

    fn children(&self, node: usize) -> impl Iterator<Item = usize> {
        self.0[node].children.iter().copied()
    }

    fn content(&self, node: usize) -> Content<'_> {
        match &self.0[node].data {
            Data::Element {
                namespace, name, ..
            } => Content::Element { namespace, name },
            Data::Text(text) => Content::Text(text),
            Data::Comment(text) => Content::Comment(text),
            Data::Other => Content::Other,
        }
    }

    fn attributes(&self, node: usize) -> impl Iterator<Item = (Cow<'_, str>, &str)> {
        let attributes = match &self.0[node].data {
            Data::Element { attributes, .. } => attributes.as_slice(),
            _ => &[],
        };
        attributes
            .iter()
            .map(|(name, value)| (Cow::Borrowed(name.as_str()), value.as_str()))
    }
}

impl Node {
    fn new(data: Data) -> Self {
        Self {
            parent: None,
            children: Vec::new(),
            data,
        }
    }
}

struct Sink(RefCell<Vec<Node>>);

#[derive(Clone)]
struct Handle {
    node: usize,
    name: Option<Rc<QualName>>,
}

impl Sink {
    fn create(&self, data: Data) -> Handle {
        let mut nodes = self.0.borrow_mut();
        nodes.push(Node::new(data));
        Handle {
            node: nodes.len() - 1,
            name: None,
        }
    }

    fn insert(&self, parent: usize, at: usize, child: NodeOrText<Handle>) {
        let mut nodes = self.0.borrow_mut();
        let child = match child {
            NodeOrText::AppendText(text) => {
                let before = at
                    .checked_sub(1)
                    .map(|before| nodes[parent].children[before]);
                if let Some(before) = before
                    && let Data::Text(old) = &mut nodes[before].data
                {
                    old.push_str(&text);
                    return;
                }
                nodes.push(Node::new(Data::Text(text.to_string())));
                nodes.len() - 1
            },
            NodeOrText::AppendNode(child) => child.node,
        };
        nodes[child].parent = Some(parent);
        nodes[parent].children.insert(at, child);
    }
}

fn written(attributes: Vec<Attribute>) -> impl Iterator<Item = (String, String)> {
    attributes.into_iter().map(|Attribute { name, value }| {
        let written = match &name.prefix {
            Some(prefix) => format!("{prefix}:{}", name.local),
            None => name.local.to_string(),
        };
        (written, value.to_string())
    })
}

impl TreeSink for Sink {
    type Handle = Handle;
    type Output = Tree;
    type ElemName<'a> = ExpandedName<'a>;

    fn finish(self) -> Tree {
        Tree(self.0.into_inner())
    }

    fn parse_error(&self, _: Cow<'static, str>) {}

    fn get_document(&self) -> Handle {
        Handle {
            node: 0,
            name: None,
        }
    }

    fn elem_name<'a>(&'a self, target: &'a Handle) -> ExpandedName<'a> {
        target.name.as_ref().expect("an element").expanded()
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> Handle {
        let content = flags.template.then(|| self.create(Data::Other).node);
        let data = Data::Element {
            namespace: name.ns.to_string(),
            name: name.local.to_string(),
            attributes: written(attrs).collect(),
            content,
        };
        Handle {
            name: Some(Rc::new(name)),
            ..self.create(data)
        }
    }

    fn create_comment(&self, text: StrTendril) -> Handle {
        self.create(Data::Comment(text.to_string()))
    }

    fn create_pi(&self, _: StrTendril, _: StrTendril) -> Handle {
        self.create(Data::Other)
    }

    fn append(&self, parent: &Handle, child: NodeOrText<Handle>) {
        let end = self.0.borrow()[parent.node].children.len();
        self.insert(parent.node, end, child);
    }

    fn append_based_on_parent_node(
        &self,
        element: &Handle,
        previous: &Handle,
        child: NodeOrText<Handle>,
    ) {
        if self.0.borrow()[element.node].parent.is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(previous, child);
        }
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {
        let doctype = self.create(Data::Other);
        self.append(&self.get_document(), NodeOrText::AppendNode(doctype));
    }

    fn get_template_contents(&self, target: &Handle) -> Handle {
        let Data::Element {
            content: Some(node),
            ..
        } = self.0.borrow()[target.node].data
        else {
            panic!("not a template")
        };
        Handle { node, name: None }
    }

    fn same_node(&self, x: &Handle, y: &Handle) -> bool {
        x.node == y.node
    }

    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &Handle, new: NodeOrText<Handle>) {
        if let NodeOrText::AppendNode(node) = &new {
            self.remove_from_parent(node);
        }
        let (parent, at) = {
            let nodes = self.0.borrow();
            let parent = nodes[sibling.node].parent.expect("a sibling has a parent");
            let at = nodes[parent]
                .children
                .iter()
                .position(|c| *c == sibling.node);
            (parent, at.expect("the parent has its child"))
        };
        self.insert(parent, at, new);
    }

    fn add_attrs_if_missing(&self, target: &Handle, attrs: Vec<Attribute>) {
        let Data::Element { attributes, .. } = &mut self.0.borrow_mut()[target.node].data else {
            panic!("not an element")
        };
        for (name, value) in written(attrs) {
            if attributes.iter().all(|(old, _)| *old != name) {
                attributes.push((name, value));
            }
        }
    }

    fn remove_from_parent(&self, target: &Handle) {
        let mut nodes = self.0.borrow_mut();
        if let Some(parent) = nodes[target.node].parent.take() {
            nodes[parent].children.retain(|child| *child != target.node);
        }
    }

    fn reparent_children(&self, node: &Handle, new_parent: &Handle) {
        let mut nodes = self.0.borrow_mut();
        let children = std::mem::take(&mut nodes[node.node].children);
        for child in &children {
            nodes[*child].parent = Some(new_parent.node);
        }
        nodes[new_parent.node].children.extend(children);
    }
}
