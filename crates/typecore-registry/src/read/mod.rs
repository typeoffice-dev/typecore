//! An element written by the model back to the node a deck writes for it: the inverse of
//! the writer, through the same binding tables, so whatever the model holds prints as
//! components and props.
//!
//! Attributes and simple child elements become props, and a child element becomes an
//! object prop, or `true` when it is empty. A child element that holds text or child
//! nodes of its own becomes a child node; the writer fills the field whose element type
//! is that node's component. A repeated choice whose variants are mixed takes its field's
//! name with the variants in order. A relationship attribute takes the target its part's
//! relationship names (a deck path, an address, `slide:key`), and an attribute value
//! takes a number or a boolean when its type has one and the value reads back the same.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::mem;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_model::relationship::Relationship;
use typecore_ooxml::{
    ChoiceBinding, FieldBinding, FieldKind, MAX_DEPTH, TypeBinding, attribute_value, reference_text,
};

use crate::Registry;
use crate::alternate;
use crate::compatibility;
use crate::diagnostic::{Code, Diagnostic};
use crate::node::{Child, Node, Prop};
use crate::rels;
use crate::units::number;
use crate::write::{
    ALTERNATE_CONTENT, CHOICE, FALLBACK, PRESERVED, Target, Writer, child_target, prop_name,
    prop_names, schema_order_fields,
};

mod preserved;
mod registry;
mod xml;

pub use preserved::*;
use xml::*;

/// The element whose branches are alternatives of markup compatibility.
const ALTERNATE: &str = "mc:AlternateContent";

/// What one child element became.
enum Entry {
    Value(Prop),
    Node(Node),
}

/// A place among an element's children, in document order.
enum Slot {
    /// A child as read: text, alternate content, XML kept as written.
    Child(Child),
    /// The next entry of a field.
    Entry(usize),
}

/// A node's props as the object prop that writes the same element.
fn as_prop(node: Node) -> Prop {
    if node.props.is_empty() {
        Prop::Bool(true)
    } else {
        Prop::Object(node.props)
    }
}

/// An object prop as the child node that writes the same element.
fn as_node(component: String, value: Prop) -> Node {
    let mut node = Node::new(component);
    if let Prop::Object(props) = value {
        node.props = props;
    }
    node
}

/// The most problems one reading lists; how many more there are is its last line.
const MAX_PROBLEMS: usize = 1000;

/// Where an element stands: its name, its place among its parent's content and the parent. It
/// is spelled out only where a problem is told.
#[derive(Clone, Copy)]
struct Path<'p> {
    parent: Option<&'p Path<'p>>,
    name: &'p str,
    at: usize,
}

impl fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.parent {
            Some(parent) => write!(f, "{parent}/{}[{}]", self.name, self.at),
            None => f.write_str(self.name),
        }
    }
}

/// An element being read: what its attributes and children became so far.
struct Reading<'t> {
    ty: &'t TypeBinding,
    node: Node,
    /// Each child element, by the field it fills and the variant it takes.
    entries: BTreeMap<usize, Vec<(Option<usize>, Entry)>>,
    /// The children in document order: a child as read, or the next entry of a field, which
    /// is a child node when its field is written as child nodes.
    order: Vec<Slot>,
    /// The fields the branches of alternate content fill.
    alternated: Vec<usize>,
    /// The first element from some place on that a field takes, as last looked for: its place
    /// among the content and its name, or the content's end and none.
    upcoming: Option<(usize, Option<String>)>,
}

/// Reads model-written XML back into nodes, collecting what no prop or child can hold.
pub struct NodeReader<'r> {
    registry: &'r Registry,
    rels: &'r BTreeMap<String, Prop>,
    /// Where something could not be expressed, by element path.
    pub problems: Vec<String>,
    /// Elements no type declares, kept as written: their deck paths, XML and the type of
    /// the element they sit in.
    pub preserved: Vec<PreservedFile>,
    /// The number the next preserved file takes.
    next_preserved: usize,
    /// How many problems there are past [`MAX_PROBLEMS`].
    untold: usize,
}

impl<'r> NodeReader<'r> {
    pub fn new(registry: &'r Registry, rels: &'r BTreeMap<String, Prop>) -> Self {
        NodeReader {
            registry,
            rels,
            problems: Vec::new(),
            preserved: Vec::new(),
            next_preserved: 1,
            untold: 0,
        }
    }

    fn problem(&mut self, problem: fmt::Arguments<'_>) {
        if self.problems.len() < MAX_PROBLEMS {
            self.problems.push(problem.to_string());
        } else {
            self.untold += 1;
        }
    }

    /// The node the parsed element `e` of type `ty` is written from.
    fn root(&mut self, ty: &TypeBinding, e: &Element) -> Node {
        let path = Path {
            parent: None,
            name: &e.name,
            at: 0,
        };
        let node = self.node(ty, &e.attrs, &e.content, &path);
        if self.untold > 0 {
            self.problems.push(format!("{} more", self.untold));
        }
        node
    }

    fn component(&self, f: Option<fn() -> TypeBinding>) -> Option<String> {
        f.map(|e| self.registry.component_name(e().ct))
    }

    /// The node an element of type `ty` with `attrs` and `content` is written from.
    ///
    /// Reading goes one call deeper for each element inside another, and an element of a deck
    /// can hold others of its own type to any depth the parts' reader takes: what an element
    /// is read with is on the heap ([`Reading`]), and each step is a function of its own, so
    /// that a level takes little of the stack.
    fn node(
        &mut self,
        ty: &TypeBinding,
        attrs: &[(String, String)],
        content: &[Content],
        path: &Path<'_>,
    ) -> Node {
        let mut reading = Box::new(Reading {
            ty,
            node: Node::new(self.registry.component_name(ty.ct)),
            entries: BTreeMap::new(),
            order: Vec::new(),
            alternated: Vec::new(),
            upcoming: None,
        });
        self.attributes(&mut reading, attrs, path);
        for at in 0..content.len() {
            match &content[at] {
                Content::Text(t) => self.text(&mut reading, t, path),
                Content::Element(c) => {
                    let here = Path {
                        parent: Some(path),
                        name: &c.name,
                        at,
                    };
                    if c.name == ALTERNATE {
                        self.alternate(&mut reading, c, &here);
                    } else {
                        self.child(&mut reading, content, c, &here);
                    }
                }
            }
        }
        self.finish(&mut reading, path)
    }

    /// Reads the attributes of an element into props.
    #[inline(never)]
    fn attributes(
        &mut self,
        reading: &mut Reading<'_>,
        attrs: &[(String, String)],
        path: &Path<'_>,
    ) {
        let ty = reading.ty;
        if let Some(prop) = compatibility::read(attrs) {
            reading
                .node
                .props
                .insert(compatibility::MARKUP_COMPATIBILITY.into(), prop);
        }
        let mc = compatibility::prefix(attrs);
        for (qname, raw) in attrs {
            // Namespace declarations, and what the package writer sets from the deck's
            // structure, are no props; the markup compatibility attributes are one.
            if qname.starts_with("xmlns")
                || self
                    .registry
                    .product()
                    .package_writer_sets
                    .contains(&(ty.ct, qname.as_str()))
                || compatibility::is_attribute(mc.as_deref(), qname)
            {
                continue;
            }
            let Some(f) = ty
                .fields
                .iter()
                .find(|f| f.kind == FieldKind::Attribute && f.xml == qname)
            else {
                self.problem(format_args!("{path}/@{qname}"));
                continue;
            };
            if qname.starts_with("r:") && self.registry.rel_kind(ty.ct, qname).is_none() {
                self.problem(format_args!(
                    "{path}/@{qname}: {}@{qname} is a reference no relationship kind takes",
                    ty.ct
                ));
                continue;
            }
            let prop = if qname.starts_with("r:") && !raw.is_empty() {
                match (self.rels.get(raw), self.registry.rel_kind(ty.ct, qname)) {
                    (Some(Prop::String(target)), Some(default)) => {
                        Prop::String(rels::keep_stated_kind(default, target).to_string())
                    }
                    (Some(target), _) => target.clone(),
                    // A reference to a relationship the part lacks, or one to a file the
                    // package lacks, names nothing a deck can write: it is left out.
                    (None, _) => {
                        self.problem(format_args!("{path}/@{qname}: no relationship {raw}"));
                        continue;
                    }
                }
            } else {
                value(f.value, raw)
            };
            reading.node.props.insert(prop_name(f.field), prop);
        }
    }

    /// Reads a text among an element's children.
    #[inline(never)]
    fn text(&mut self, reading: &mut Reading<'_>, text: &str, path: &Path<'_>) {
        if reading.ty.fields.iter().any(|f| f.kind == FieldKind::Text) {
            let text = Child::Text(text.to_string());
            reading.order.push(Slot::Child(text));
        } else if !text.trim().is_empty() {
            self.problem(format_args!("{path}/text()"));
        }
    }

    /// Reads an `mc:AlternateContent` among an element's children.
    fn alternate(&mut self, reading: &mut Reading<'_>, e: &Element, path: &Path<'_>) {
        let alternate = self.alternate_content(reading.ty, e, path);
        // An extension transition in the alternate content PowerPoint saves it in reads as
        // the transition prop the writer writes it from.
        let fold = self.registry.product().writing.fold_alternate;
        if let Some((name, prop)) = fold(reading.ty, &alternate) {
            reading.node.props.insert(name, prop);
            return;
        }
        let filled = self.fields_filled(reading.ty, &alternate);
        reading.alternated.extend(filled);
        reading.order.push(Slot::Child(Child::from(alternate)));
    }

    /// Reads the element `c`, among an element's `content` at `path`, into the entry of the
    /// field that takes it.
    fn child(
        &mut self,
        reading: &mut Reading<'_>,
        content: &[Content],
        c: &Element,
        path: &Path<'_>,
    ) {
        let extensions = Some(self.registry.product().extensions);
        let Some((i, variant)) = typed_target(extensions, reading.ty, c) else {
            self.keep(reading, content, c, path);
            return;
        };
        let f = &reading.ty.fields[i];
        let (element, value_ty, value_attr) = match (variant, f.choice) {
            (Some(j), Some(choice)) => {
                let v = choice().variants[j];
                (v.element(extensions), v.value, v.value_attr)
            }
            _ => (f.element, f.value, f.value_attr),
        };
        let entry = match element {
            Some(element) => {
                let child = self.node(&element(), &c.attrs, &c.content, path);
                if child.children.is_empty() {
                    Entry::Value(as_prop(child))
                } else {
                    Entry::Node(child)
                }
            }
            // `typed_target` let only a readable simple element through.
            None => Entry::Value(value(
                value_ty,
                &c.simple_value(value_attr).unwrap_or_else(|| c.text()),
            )),
        };
        reading.entries.entry(i).or_default().push((variant, entry));
        reading.order.push(Slot::Entry(i));
    }

    /// Keeps the element `c`, among an element's `content` at `path`, as written, before the
    /// next element a field takes.
    #[inline(never)]
    fn keep(
        &mut self,
        reading: &mut Reading<'_>,
        content: &[Content],
        c: &Element,
        path: &Path<'_>,
    ) {
        let extensions = Some(self.registry.product().extensions);
        let known = reading.upcoming.take().filter(|(at, _)| *at > path.at);
        let (at, before) = known.unwrap_or_else(|| {
            content
                .iter()
                .enumerate()
                .skip(path.at + 1)
                .find_map(|(at, next)| match next {
                    Content::Element(x) if typed_target(extensions, reading.ty, x).is_some() => {
                        Some((at, Some(x.name.clone())))
                    }
                    _ => None,
                })
                .unwrap_or((content.len(), None))
        });
        let file = format!("preserved/{}.xml", self.next_preserved);
        self.next_preserved += 1;
        self.preserved.push(PreservedFile {
            path: file.clone(),
            xml: serialize(c),
            parent: reading.ty.ct.to_string(),
        });
        let mut kept = Node::new(PRESERVED).prop("src", Prop::String(file));
        if let Some(before) = &before {
            kept.props
                .insert("before".into(), Prop::String(before.clone()));
        }
        reading.upcoming = Some((at, before));
        reading.order.push(Slot::Child(Child::from(kept)));
    }

    /// The node of an element whose attributes and children are read.
    #[inline(never)]
    fn finish(&mut self, reading: &mut Reading<'_>, path: &Path<'_>) -> Node {
        let ty = reading.ty;
        let mut node = mem::replace(&mut reading.node, Node::new(""));
        let entries = mem::take(&mut reading.entries);
        let mut order = mem::take(&mut reading.order);
        let alternated = mem::take(&mut reading.alternated);
        let extensions = Some(self.registry.product().extensions);
        let names = prop_names(ty);
        let variant_name = |i: usize, j: usize| {
            names.iter().find_map(|(n, t)| match t {
                Target::Variant(fi, fj) if *fi == i && *fj == j => Some(n.clone()),
                _ => None,
            })
        };
        // The child nodes of the fields written as child nodes, one place per entry.
        let mut placed: BTreeMap<usize, VecDeque<Option<Child>>> = BTreeMap::new();
        for (i, list) in entries {
            let f: &FieldBinding = &ty.fields[i];
            let target_of = |variant: Option<usize>| match variant {
                Some(j) => Target::Variant(i, j),
                None => Target::Field(i),
            };
            let element_of = |variant: Option<usize>| match (variant, f.choice) {
                (Some(j), Some(choice)) => choice().variants[j].element(extensions),
                _ => f.element,
            };
            // A field alternate content also fills is written as child nodes, so the
            // alternate content keeps its place among them, when each entry can be one.
            let as_nodes = list.iter().any(|(_, e)| matches!(e, Entry::Node(_)))
                || (alternated.contains(&i)
                    && list.iter().all(|(variant, _)| {
                        self.component(element_of(*variant))
                            .is_some_and(|component| {
                                child_target(self.registry, ty, &component)
                                    == Ok(target_of(*variant))
                            })
                    }));
            if as_nodes {
                let places = placed.entry(i).or_default();
                // Child nodes keep their order; the writer fills the field by component.
                for (variant, entry) in list {
                    let element = element_of(variant);
                    // A variant sharing its type with the one a child node fills is
                    // written as its prop, which cannot stand among child nodes; a child
                    // node several fields could take is left for the writer to report.
                    let component = self.component(element).filter(|component| {
                        child_target(self.registry, ty, component)
                            .map_or(true, |t| t == target_of(variant))
                    });
                    places.push_back(match (entry, component) {
                        (Entry::Node(n), Some(_)) => Some(Child::from(n)),
                        (Entry::Value(v), Some(component)) => {
                            Some(Child::from(as_node(component, v)))
                        }
                        _ => None,
                    });
                    match (places.back(), element) {
                        (Some(Some(_)), _) => {}
                        (_, Some(_)) => self.problem(format_args!(
                            "{path}/{}: an element no child node writes, among child nodes",
                            variant
                                .and_then(|j| f.choice.map(|c| c().variants[j].xml))
                                .unwrap_or(f.xml)
                        )),
                        (_, None) => self.problem(format_args!(
                            "{path}/{}: a simple value among child nodes",
                            f.xml
                        )),
                    }
                }
                continue;
            }
            let values: Vec<(Option<usize>, Prop)> = list
                .into_iter()
                .filter_map(|(v, e)| match e {
                    Entry::Value(p) => Some((v, p)),
                    Entry::Node(_) => None,
                })
                .collect();
            match (f.kind, f.many) {
                (FieldKind::Choice, true) => {
                    let first = values.first().and_then(|(v, _)| *v);
                    if values.iter().all(|(v, _)| *v == first) {
                        if let Some(name) = first.and_then(|j| variant_name(i, j)) {
                            node.props.insert(
                                name,
                                Prop::List(values.into_iter().map(|(_, p)| p).collect()),
                            );
                        }
                    } else {
                        let ordered = values
                            .into_iter()
                            .filter_map(|(v, p)| {
                                let name = v.and_then(|j| variant_name(i, j))?;
                                Some(Prop::Object(BTreeMap::from([(name, p)])))
                            })
                            .collect();
                        node.props.insert(prop_name(f.field), Prop::List(ordered));
                    }
                }
                (FieldKind::Choice, false) => {
                    for (v, p) in values {
                        if let Some(name) = v.and_then(|j| variant_name(i, j)) {
                            node.props.insert(name, p);
                        }
                    }
                }
                (_, true) => {
                    node.props.insert(
                        prop_name(f.field),
                        Prop::List(values.into_iter().map(|(_, p)| p).collect()),
                    );
                }
                (_, false) => {
                    if let Some((_, p)) = values.into_iter().next() {
                        node.props.insert(prop_name(f.field), p);
                    }
                }
            }
        }
        self.pad_schema_order(ty, &node, &placed, &mut order, path);
        for slot in order {
            match slot {
                Slot::Child(c) => node.children.push(c),
                Slot::Entry(i) => {
                    if let Some(Some(c)) = placed.get_mut(&i).and_then(VecDeque::pop_front) {
                        node.children.push(c);
                    }
                }
            }
        }
        node
    }

    /// Child nodes several single fields of `ty` take (`m:num` and `m:den`) fill those
    /// fields in schema order only when they are as many as the fields no prop fills. A
    /// field of such a group the source leaves out is written as an empty child node in
    /// its place, so the nodes beside it keep their fields; the element it adds is
    /// reported.
    fn pad_schema_order(
        &mut self,
        ty: &TypeBinding,
        node: &Node,
        placed: &BTreeMap<usize, VecDeque<Option<Child>>>,
        order: &mut Vec<Slot>,
        path: &Path<'_>,
    ) {
        let has_node = |i: &usize| placed.get(i).is_some_and(|p| p.iter().any(Option::is_some));
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        for i in placed.keys().filter(|i| has_node(i)) {
            let Some(component) = self.component(ty.fields[*i].element) else {
                continue;
            };
            if groups.iter().any(|(c, _)| *c == component) {
                continue;
            }
            if let Some(fields) = schema_order_fields(self.registry, ty, &component) {
                groups.push((component, fields));
            }
        }
        for (component, fields) in groups {
            for &i in &fields {
                let f = &ty.fields[i];
                if has_node(&i) || node.props.contains_key(&prop_name(f.field)) {
                    continue;
                }
                // Before the first entry of a later field of the group, else at the end.
                let at = order
                    .iter()
                    .position(|s| matches!(s, Slot::Entry(j) if fields.contains(j) && *j > i))
                    .unwrap_or(order.len());
                order.insert(at, Slot::Child(Child::from(Node::new(component.clone()))));
                self.problem(format_args!(
                    "{path}/{}: left out of the source, written empty so the {component} \
                     beside it keeps its place",
                    f.xml
                ));
            }
        }
    }

    /// The fields of `ty` the branches of an `AlternateContent` node fill, by their props
    /// and their child nodes.
    fn fields_filled(&self, ty: &TypeBinding, alternate: &Node) -> Vec<usize> {
        let names = prop_names(ty);
        let mut out = Vec::new();
        for branch in &alternate.children {
            let Child::Node(b) = branch else { continue };
            for name in b.props.keys() {
                if let Some((_, Target::Field(i) | Target::Variant(i, _))) =
                    names.iter().find(|(n, _)| n == name)
                {
                    out.push(*i);
                }
            }
            for c in &b.children {
                if let Child::Node(n) = c
                    && let Ok(Target::Field(i) | Target::Variant(i, _)) =
                        child_target(self.registry, ty, &n.component)
                {
                    out.push(i);
                }
            }
        }
        out
    }
}

impl NodeReader<'_> {
    /// The `mc:AlternateContent` `e` inside an element of type `ty`: a `Choice` node for each
    /// `mc:Choice`, with its `requires`, and a `Fallback` node for `mc:Fallback`, each holding
    /// the props and children of `ty`'s fields its branch writes.
    fn alternate_content(&mut self, ty: &TypeBinding, e: &Element, path: &Path<'_>) -> Node {
        let mut out = Node::new(ALTERNATE_CONTENT);
        for (at, content) in e.content.iter().enumerate() {
            let Content::Element(branch) = content else {
                continue;
            };
            let mut node = match branch.name.as_str() {
                "mc:Choice" => {
                    let mut choice = Node::new(CHOICE);
                    if let Some((_, r)) = branch.attrs.iter().find(|(k, _)| k == "Requires") {
                        choice
                            .props
                            .insert("requires".into(), Prop::String(r.clone()));
                        if let Some(ns) = alternate::undeclared_namespaces(r, &branch.attrs) {
                            choice.props.insert("namespaces".into(), ns);
                        }
                    }
                    choice
                }
                "mc:Fallback" => Node::new(FALLBACK),
                other => {
                    self.problem(format_args!("{path}/{other}"));
                    continue;
                }
            };
            // A branch holds elements of the fields of the element around.
            let here = Path {
                parent: Some(path),
                name: &branch.name,
                at,
            };
            let inner = self.node(ty, &[], &branch.content, &here);
            node.props.extend(inner.props);
            node.children = inner.children;
            out.children.push(Child::from(node));
        }
        out
    }
}
