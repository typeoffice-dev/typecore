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

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use slideglance_ooxml::{
    ChoiceBinding, FieldBinding, FieldKind, TypeBinding, attribute_value, reference_text,
};
use typecore_model::relationship::Relationship;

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
}

impl<'r> NodeReader<'r> {
    pub fn new(registry: &'r Registry, rels: &'r BTreeMap<String, Prop>) -> Self {
        NodeReader {
            registry,
            rels,
            problems: Vec::new(),
            preserved: Vec::new(),
            next_preserved: 1,
        }
    }

    fn component(&self, f: Option<fn() -> TypeBinding>) -> Option<String> {
        f.map(|e| self.registry.component_name(e().ct))
    }

    /// The node an element of type `ty` is written from.
    fn node(&mut self, ty: &TypeBinding, e: &Element, path: &str) -> Node {
        let extensions = Some(self.registry.product().extensions);
        let mut node = Node::new(self.registry.component_name(ty.ct));
        if let Some(prop) = compatibility::read(&e.attrs) {
            node.props
                .insert(compatibility::MARKUP_COMPATIBILITY.into(), prop);
        }
        for (qname, raw) in &e.attrs {
            // Namespace declarations, and what the package writer sets from the deck's
            // structure, are no props; the markup compatibility attributes are one.
            if qname.starts_with("xmlns")
                || self
                    .registry
                    .product()
                    .package_writer_sets
                    .contains(&(ty.ct, qname.as_str()))
                || compatibility::is_attribute(&e.attrs, qname)
            {
                continue;
            }
            let Some(f) = ty
                .fields
                .iter()
                .find(|f| f.kind == FieldKind::Attribute && f.xml == qname)
            else {
                self.problems.push(format!("{path}/@{qname}"));
                continue;
            };
            if qname.starts_with("r:") && self.registry.rel_kind(ty.ct, qname).is_none() {
                self.problems.push(format!(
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
                        self.problems
                            .push(format!("{path}/@{qname}: no relationship {raw}"));
                        continue;
                    }
                }
            } else {
                value(f.value, raw)
            };
            node.props.insert(prop_name(f.field), prop);
        }
        let has_text = ty.fields.iter().any(|f| f.kind == FieldKind::Text);
        // Each child element, by the field it fills and the variant it takes.
        let mut entries: BTreeMap<usize, Vec<(Option<usize>, Entry)>> = BTreeMap::new();
        // The children in document order: a child as read, or the next entry of a field,
        // which is a child node when its field is written as child nodes.
        let mut order: Vec<Slot> = Vec::new();
        // The fields the branches of alternate content fill.
        let mut alternated: Vec<usize> = Vec::new();
        for (n, content) in e.content.iter().enumerate() {
            match content {
                Content::Text(t) if has_text => order.push(Slot::Child(Child::Text(t.clone()))),
                Content::Text(t) if t.trim().is_empty() => {}
                Content::Text(_) => self.problems.push(format!("{path}/text()")),
                Content::Element(c) if c.name == "mc:AlternateContent" => {
                    let alternate =
                        self.alternate_content(ty, e, c, &format!("{path}/{}[{n}]", c.name));
                    // An extension transition in the alternate content PowerPoint saves it
                    // in reads as the transition prop the writer writes it from.
                    if let Some((name, prop)) =
                        (self.registry.product().writing.fold_alternate)(ty, &alternate)
                    {
                        node.props.insert(name, prop);
                        continue;
                    }
                    alternated.extend(self.fields_filled(ty, &alternate));
                    order.push(Slot::Child(Child::from(alternate)));
                }
                Content::Element(c) => {
                    let here = format!("{path}/{}[{n}]", c.name);
                    let Some((i, variant)) = typed_target(extensions, ty, c) else {
                        // Kept as written, before the next element a field takes.
                        let before = e.content[n + 1..].iter().find_map(|next| match next {
                            Content::Element(x) if typed_target(extensions, ty, x).is_some() => {
                                Some(x.name.clone())
                            }
                            _ => None,
                        });
                        let file = format!("preserved/{}.xml", self.next_preserved);
                        self.next_preserved += 1;
                        self.preserved.push(PreservedFile {
                            path: file.clone(),
                            xml: serialize(c),
                            parent: ty.ct.to_string(),
                        });
                        let mut kept = Node::new(PRESERVED).prop("src", Prop::String(file));
                        if let Some(before) = before {
                            kept.props.insert("before".into(), Prop::String(before));
                        }
                        order.push(Slot::Child(Child::from(kept)));
                        continue;
                    };
                    let f = &ty.fields[i];
                    let (element, value_ty, value_attr) = match (variant, f.choice) {
                        (Some(j), Some(choice)) => {
                            let v = choice().variants[j];
                            (v.element(extensions), v.value, v.value_attr)
                        }
                        _ => (f.element, f.value, f.value_attr),
                    };
                    let entry = match element {
                        Some(element) => {
                            let child = self.node(&element(), c, &here);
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
                    entries.entry(i).or_default().push((variant, entry));
                    order.push(Slot::Entry(i));
                }
            }
        }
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
                        (_, Some(_)) => self.problems.push(format!(
                            "{path}/{}: an element no child node writes, among child nodes",
                            variant
                                .and_then(|j| f.choice.map(|c| c().variants[j].xml))
                                .unwrap_or(f.xml)
                        )),
                        (_, None) => self.problems.push(format!(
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
        path: &str,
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
                self.problems.push(format!(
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
    /// `mc:AlternateContent` inside an element `parent` of type `ty`: a `Choice` node for
    /// each `mc:Choice`, with its `requires`, and a `Fallback` node for `mc:Fallback`, each
    /// holding the props and children of `ty`'s fields its branch writes.
    fn alternate_content(
        &mut self,
        ty: &TypeBinding,
        parent: &Element,
        e: &Element,
        path: &str,
    ) -> Node {
        let mut out = Node::new(ALTERNATE_CONTENT);
        for (n, content) in e.content.iter().enumerate() {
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
                    self.problems.push(format!("{path}/{other}"));
                    continue;
                }
            };
            // A branch holds elements of the parent's fields.
            let body = Element {
                name: parent.name.clone(),
                attrs: Vec::new(),
                content: branch.content.clone(),
            };
            let inner = self.node(ty, &body, &format!("{path}/{}[{n}]", branch.name));
            node.props.extend(inner.props);
            node.children = inner.children;
            out.children.push(Child::from(node));
        }
        out
    }
}
