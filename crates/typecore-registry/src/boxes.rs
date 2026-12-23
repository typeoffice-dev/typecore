//! `Box` containers taken out of a part's shapes, and the part's layout tree built beside
//! them.
//!
//! A `Box` is not written: its children go into the shape tree in its place, or into one
//! group when the `Box` says `group`. Every element inside a `Box`, and every top-level
//! element carrying item props, becomes a leaf of the part's layout tree, its item props
//! taken off before it is written. The part's root is the tree's root and takes the
//! container props the part inherits. An element with `frame` keeps it and stays out of
//! the tree; giving one both `frame` and item props, or putting one with `frame` in a
//! `Box`, is refused.

use std::collections::BTreeMap;

use typecore_layout::{LayoutNode, NodeKind};

use crate::authored::AuthoredNumbers;
use crate::diagnostic::{Code, Diagnostic, Site};
use crate::layout::{
    BOX, Element, ElementKind, PlanKey, PlanNode, PlanStyle, is_container_prop, is_item_prop,
};
use crate::node::{Child, Node, Prop, Source};
use crate::profile::{Profile, Profiles};
use crate::units::{bare_reads_as, number};

type Plan = PlanNode;

/// Whether a layout prop's value is a length (`LayoutLength`), where a bare number is EMU.
pub fn takes_length(name: &str) -> bool {
    crate::layout::ts_type(name).contains("LayoutLength") && !name.starts_with("grid")
}

/// Reads a `Box`'s `area` off its node (`true` when the `Box` stands in another), reporting
/// what is wrong with it into the findings: the area it names, when it names one.
pub type TakeArea<A> = dyn Fn(&mut Node, bool, &mut Vec<Diagnostic>) -> Option<A>;

/// What a product's part tells the walk: which components write a shape-tree element, the
/// component a `Box` written as a group becomes, how a `Box`'s `area` is read, and which
/// children of the part fill a field of the part itself rather than standing in its shape
/// tree.
pub struct BoxRules<'r, A> {
    /// The shape-tree element a component writes, if it writes one: what a `Box` lays out.
    pub element_kind: &'r dyn Fn(&str) -> Option<ElementKind>,
    /// The component a `Box` that says `group` is written as.
    pub group: &'r str,
    /// Takes a `Box`'s `area` off its props (`in_box` when the `Box` stands in another),
    /// reporting what is wrong with it: the area it names, when it names one.
    pub take_area: &'r TakeArea<A>,
    /// Whether a child of the part fills a field of the part itself.
    pub own: &'r dyn Fn(&Node) -> bool,
}

/// A part's shapes with its `Box`es taken out, and its layout tree when anything in the
/// part is laid out.
pub struct Expansion<A> {
    pub shapes: Vec<Child>,
    pub root: Option<Plan>,
    /// Where each `Box` was written.
    pub boxes: BTreeMap<PlanKey, Site>,
    /// Where each `Box` written as a group is in the shape tree.
    pub groups: BTreeMap<PlanKey, Vec<usize>>,
    /// The area each `Box` with an `area` takes.
    pub areas: BTreeMap<PlanKey, A>,
    pub findings: Vec<Diagnostic>,
}

/// Takes the `Box`es out of `shapes`, a part whose root has `root_style`, by the product's
/// `rules`. `profiles` are the modules' lint profiles, `None` for a build that runs no lint
/// rule; `authored_numbers` the numbers each authored element states, the only ones the unit
/// rule reports.
pub fn expand<A>(
    rules: &BoxRules<'_, A>,
    profiles: Option<&Profiles>,
    authored_numbers: &AuthoredNumbers,
    root_source: Option<&Source>,
    root_style: PlanStyle,
    shapes: Vec<Child>,
) -> Expansion<A> {
    let mut walk = Walk {
        rules,
        profiles,
        authored_numbers,
        findings: Vec::new(),
        keys: Vec::new(),
        boxes: BTreeMap::new(),
        groups: BTreeMap::new(),
        areas: BTreeMap::new(),
    };
    let mut out = Vec::new();
    let mut next = 0;
    let plans = walk.children(shapes, &[], &mut next, &[], false, &mut out);
    let mut root = (!plans.is_empty()).then(|| {
        LayoutNode::container(
            PlanKey {
                source: root_source.cloned(),
                key: None,
                path: Vec::new(),
            },
            root_style,
            plans,
        )
    });
    if let Some(root) = root.as_mut() {
        walk.resolve_anchors(root);
    }
    Expansion {
        shapes: out,
        root,
        boxes: walk.boxes,
        groups: walk.groups,
        areas: walk.areas,
        findings: walk.findings,
    }
}

struct Walk<'r, A> {
    rules: &'r BoxRules<'r, A>,
    profiles: Option<&'r Profiles>,
    authored_numbers: &'r AuthoredNumbers,
    findings: Vec<Diagnostic>,
    /// Every laid-out node's JSX key, for anchors.
    keys: Vec<(String, PlanKey)>,
    boxes: BTreeMap<PlanKey, Site>,
    groups: BTreeMap<PlanKey, Vec<usize>>,
    areas: BTreeMap<PlanKey, A>,
}

impl<A> Walk<'_, A> {
    fn finding(&mut self, code: Code, site: impl Into<Site>, message: String) {
        self.report(Diagnostic::new(code, message).at(site));
    }

    fn report(&mut self, diagnostic: Diagnostic) {
        self.findings.push(diagnostic);
    }

    /// The shape-tree element a component writes, if it writes one.
    fn element_kind(&self, component: &str) -> Option<ElementKind> {
        (self.rules.element_kind)(component)
    }

    /// Splits a node's layout props off, applying them to a style. `container` says
    /// whether container props are taken too.
    fn take_style(
        &mut self,
        node: &mut Node,
        container: bool,
    ) -> (PlanStyle, bool, Option<String>) {
        let mut style = PlanStyle::default();
        let mut stated = false;
        let mut anchor = None;
        let names: Vec<String> = node
            .props
            .keys()
            .filter(|k| is_item_prop(k) || (container && is_container_prop(k)))
            .cloned()
            .collect();
        for name in names {
            let Some(value) = node.props.remove(&name) else {
                continue;
            };
            stated = true;
            if name == "anchor" {
                match value {
                    Prop::String(s) => anchor = Some(s),
                    _ => self.report(
                        Diagnostic::new(Code::ValueInvalid, "anchor is the key of another element")
                            .prop("anchor")
                            .at(&*node),
                    ),
                }
                continue;
            }
            self.check_unit(node, &name, &value);
            if let Err(e) = style.set(&name, value) {
                self.report(
                    Diagnostic::new(Code::ValueInvalid, e)
                        .prop(name.as_str())
                        .at(&*node),
                );
            }
        }
        (style, stated, anchor)
    }

    /// `unit-missing` for a bare number other than 0 given to a layout prop that takes a
    /// length, in a module checked as authored: the number is read as EMU.
    fn check_unit(&mut self, node: &Node, name: &str, value: &Prop) {
        let Prop::Number(n) = value else {
            return;
        };
        let authored = self.profiles.and_then(|p| p.at(node.source.as_ref()));
        let stated = self.authored_numbers.states(node.source.as_ref(), *n);
        if *n == 0.0 || authored != Some(Profile::Authored) || !stated || !takes_length(name) {
            return;
        }
        let Some(reads_as) = bare_reads_as("units::Emu", *n) else {
            return;
        };
        let bare = number(*n);
        self.report(
            Diagnostic::new(
                Code::UnitMissing,
                format!(
                    "{name}: the bare number {bare} is read as EMU, {reads_as}; write the \
                     length with its unit"
                ),
            )
            .prop(name)
            .actual(bare)
            .expected([reads_as])
            .at(node),
        );
    }

    /// Walks `input`, writing what goes into the shape tree to `out` at `location` from
    /// index `next`, and answering the layout nodes made, each at `path` plus its place.
    #[allow(clippy::too_many_arguments)]
    fn children(
        &mut self,
        input: Vec<Child>,
        location: &[usize],
        next: &mut usize,
        path: &[usize],
        in_box: bool,
        out: &mut Vec<Child>,
    ) -> Vec<Plan> {
        let mut plans = Vec::new();
        for child in input {
            let mut node = match child {
                Child::Text(t) => {
                    if in_box && !t.trim().is_empty() {
                        self.report(
                            Diagnostic::new(
                                Code::TextNotAllowed,
                                format!("a Box holds elements, not text: {t:?}"),
                            )
                            .actual(t.as_str()),
                        );
                    }
                    if !in_box {
                        out.push(Child::Text(t));
                    }
                    continue;
                }
                Child::Node(n) => n.into_inner(),
            };
            let mut at = path.to_vec();
            at.push(plans.len());
            if node.component == BOX {
                let area = (self.rules.take_area)(&mut node, in_box, &mut self.findings);
                let (style, _, anchor) = self.take_style(&mut node, true);
                let group = match node.props.remove("group") {
                    Some(Prop::Bool(b)) => b,
                    None => false,
                    Some(_) => {
                        self.report(
                            Diagnostic::new(Code::ValueInvalid, "group is true or false")
                                .prop("group")
                                .expected(["true", "false"])
                                .at(&node),
                        );
                        false
                    }
                };
                for name in node.props.keys() {
                    self.findings.push(
                        Diagnostic::new(Code::PropUnknown, format!("Box has no prop {name}"))
                            .prop(name.as_str())
                            .at(&node),
                    );
                }
                let key = self.plan_key(&node, at.clone());
                self.boxes.insert(key.clone(), Site::from(&node));
                if let Some(area) = area {
                    self.areas.insert(key.clone(), area);
                }
                let kids = if group {
                    let mut here = location.to_vec();
                    here.push(*next);
                    *next += 1;
                    // The group is the `Box` drawn: it stands where the `Box` was written.
                    let mut g = Node {
                        key: node.key.clone(),
                        source: node.source.clone(),
                        call_stack: node.call_stack.clone(),
                        path: node.path.clone(),
                        map_items: node.map_items.clone(),
                        ..Node::new(self.rules.group)
                    };
                    let mut inner = 0;
                    let kids = self.children(
                        node.children.into_vec(),
                        &here,
                        &mut inner,
                        &at,
                        true,
                        &mut g.children,
                    );
                    out.push(Child::from(g));
                    self.groups.insert(key.clone(), here);
                    kids
                } else {
                    self.children(node.children.into_vec(), location, next, &at, true, out)
                };
                let mut plan = LayoutNode::container(key, style, kids);
                plan.anchor = anchor.map(|a| self.pending_anchor(a));
                plans.push(plan);
                continue;
            }
            let Some(kind) = self.element_kind(&node.component) else {
                if in_box {
                    self.finding(
                        Code::ChildNotAllowed,
                        &node,
                        format!("a Box holds shape-tree elements, not a {}", node.component),
                    );
                    continue;
                }
                // Preserved XML is not a shape-tree entry of its own, nor is what fills a
                // field of the part itself (its transition); alternate content is one,
                // whichever branch is read.
                if node.component != "Preserved"
                    && !(location.is_empty() && (self.rules.own)(&node))
                {
                    *next += 1;
                }
                out.push(Child::from(node));
                continue;
            };
            let (style, stated, anchor) = self.take_style(&mut node, false);
            let mut here = location.to_vec();
            here.push(*next);
            *next += 1;
            let laid_out = in_box || stated;
            if laid_out && node.props.contains_key("frame") {
                self.report(
                    Diagnostic::new(
                        Code::FrameInBox,
                        "an element laid out by a Box or by item props takes no frame",
                    )
                    .prop("frame")
                    .at(&node),
                );
            }
            if laid_out {
                let key = self.plan_key(&node, at);
                let mut plan = LayoutNode::leaf(
                    key,
                    style,
                    Element {
                        location: here,
                        kind,
                    },
                );
                plan.anchor = anchor.map(|a| self.pending_anchor(a));
                plans.push(plan);
            }
            out.push(Child::from(node));
        }
        plans
    }

    fn plan_key(&mut self, node: &Node, path: Vec<usize>) -> PlanKey {
        let key = PlanKey {
            source: node.source.clone(),
            key: node.key.clone(),
            path,
        };
        if let Some(k) = &node.key {
            if self.keys.iter().any(|(other, _)| other == k) {
                self.report(
                    Diagnostic::new(
                        Code::KeyDuplicate,
                        format!("two laid-out elements in one part have the key {k:?}"),
                    )
                    .actual(k.as_str())
                    .at(node),
                );
            }
            self.keys.push((k.clone(), key.clone()));
        }
        key
    }

    /// An anchor is resolved once every key of the part is known; until then it holds the
    /// JSX key in a key with no path.
    fn pending_anchor(&self, jsx_key: String) -> PlanKey {
        PlanKey {
            source: None,
            key: Some(jsx_key),
            path: Vec::new(),
        }
    }

    fn resolve_anchors(&mut self, node: &mut Plan) {
        if let Some(pending) = node.anchor.take() {
            let wanted = pending.key.unwrap_or_default();
            match self.keys.iter().find(|(k, _)| *k == wanted) {
                Some((_, key)) => node.anchor = Some(key.clone()),
                None => {
                    let source = node.key.source.clone();
                    let mut keys: Vec<String> = self.keys.iter().map(|(k, _)| k.clone()).collect();
                    keys.sort();
                    self.report(
                        Diagnostic::new(
                            Code::ReferenceDangling,
                            format!("anchor {wanted:?} names no laid-out element of this part"),
                        )
                        .prop("anchor")
                        .actual(wanted.as_str())
                        .expected(keys)
                        .at(source),
                    );
                }
            }
        }
        if let NodeKind::Container(children) = &mut node.kind {
            for child in children {
                self.resolve_anchors(child);
            }
        }
    }
}
