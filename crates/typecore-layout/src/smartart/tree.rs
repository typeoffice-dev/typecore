//! The layout tree: `dgm:layoutDef` walked over the data model (ECMA-376 Part 1 §21.4.2).
//!
//! Every `dgm:layoutNode` the walk reaches makes one node of the tree, tied to the data
//! point the walk stands on there. `dgm:forEach` repeats its content for each point its
//! axes reach, `dgm:choose` takes the first `dgm:if` whose test holds (else
//! `dgm:else`), and the algorithm, shape, `presOf`, constraints, rules and variables met on
//! the way belong to the layout node they are written in.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ptr;

use typecore_model::schema::{a, dgm};
use typecore_ooxml::{Element, Value, write_fragment};

use super::model::{Kind, Model};

/// How deep `forEach` references and nested layout nodes may go before the walk stops: a
/// definition that refers to itself would otherwise never end.
const MAX_DEPTH: usize = 64;
/// The most layout nodes one diagram makes; a definition that reaches more is not drawn.
const MAX_NODES: usize = 50_000;
/// The most definition items one diagram's walk visits, counted over every `forEach` pass
/// and `choose` branch: nested walks multiply, so depth alone does not bound the work.
const MAX_VISITS: usize = 500_000;
/// The most steps an axis list may hold, and the most points one walk may reach.
const MAX_STEPS: usize = 16;
const MAX_REACHED: usize = 10_000;
/// The most points one step of a walk looks at over all the points it steps from.
const MAX_EXAMINED: usize = 1_000_000;
/// The most points all the walks of one diagram look at and reach: each of many nodes showing
/// all of many points multiplies where neither the nodes nor the points of one walk are many.
const MAX_WALKED: usize = 10_000_000;
/// The most bytes one diagram's nodes take of the definition and of the points: every pass over
/// a definition item holds what the item writes and [`ELEMENT_BYTES`] for each of its elements,
/// and every node showing a point that point's text.
const MAX_COPIED: usize = 64 << 20;
/// What an element of the definition takes in memory beside the text it writes, however short
/// it is.
const ELEMENT_BYTES: usize = 320;
const _: () = assert!(size_of::<Constr>() <= ELEMENT_BYTES);

/// A layout node's algorithm and the parameters written for it, as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Alg {
    pub kind: dgm::AlgorithmType,
    pub params: HashMap<dgm::ParameterId, String>,
}

impl Alg {
    pub fn param(&self, id: dgm::ParameterId) -> Option<&str> {
        self.params.get(&id).map(String::as_str)
    }

    /// A parameter read as a number; `inf` and `NaN`, which parse, are refused.
    pub fn number(&self, id: dgm::ParameterId) -> Option<f64> {
        self.param(id)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
    }
}

/// The shape a layout node draws (`dgm:shape`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShapeDef {
    /// The preset (`ST_ShapeType`); `None` draws no geometry.
    pub preset: Option<String>,
    /// `type="conn"`: the connector the `conn` algorithm routes.
    pub conn: bool,
    /// Degrees, clockwise.
    pub rot: f64,
    pub z_order_off: i64,
    pub hide_geom: bool,
    /// Adjust values by index (1-based), as fractions.
    pub adj: Vec<(i64, f64)>,
    /// The fill and line the shape states itself (`dgm1612:spPr` in its extension list,
    /// Office 2016), over those its style label gives.
    pub sp_pr: Option<a::ShapeProperties>,
}

/// A constraint (`dgm:constr`) or a rule (`dgm:rule`) as the resolver reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Constr {
    pub kind: dgm::ConstraintType,
    pub for_: dgm::ConstraintRelationship,
    pub for_name: Option<String>,
    pub pt_type: dgm::ElementType,
    pub ref_kind: dgm::ConstraintType,
    pub ref_for: dgm::ConstraintRelationship,
    pub ref_for_name: Option<String>,
    pub ref_pt_type: dgm::ElementType,
    pub op: dgm::BoolOperator,
    pub val: Option<f64>,
    pub fact: Option<f64>,
    /// Rules only.
    pub max: Option<f64>,
    /// A value of `INF`: a rule lets its node grow without bound on that axis, a
    /// constraint leaves the size to what the node holds.
    pub unbounded: bool,
}

/// The layout variables (`dgm:varLst`) that are set, as written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vars(pub HashMap<dgm::VariableType, String>);

impl Vars {
    fn read(set: &dgm::LayoutVariablePropertySet) -> Self {
        use dgm::VariableType as V;
        let mut m = HashMap::new();
        let mut put = |k: V, v: Option<String>| {
            if let Some(v) = v {
                m.insert(k, v);
            }
        };
        put(
            V::OrgChart,
            set.org_chart
                .as_ref()
                .map(|v| bool_text(v.val.unwrap_or(false))),
        );
        put(
            V::ChMax,
            set.ch_max.as_ref().map(|v| v.val.unwrap_or(-1).to_string()),
        );
        put(
            V::ChPref,
            set.ch_pref
                .as_ref()
                .map(|v| v.val.unwrap_or(-1).to_string()),
        );
        put(
            V::BulEnabled,
            set.bullet_enabled
                .as_ref()
                .map(|v| bool_text(v.val.unwrap_or(false))),
        );
        put(
            V::Dir,
            set.dir
                .as_ref()
                .map(|v| v.val.clone().map_or("norm".into(), |d| d.format())),
        );
        put(
            V::HierBranch,
            set.hier_branch
                .as_ref()
                .map(|v| v.val.clone().map_or("std".into(), |d| d.format())),
        );
        put(
            V::AnimOne,
            set.anim_one
                .as_ref()
                .map(|v| v.val.clone().map_or("one".into(), |d| d.format())),
        );
        put(
            V::AnimLvl,
            set.anim_lvl
                .as_ref()
                .map(|v| v.val.clone().map_or("none".into(), |d| d.format())),
        );
        put(
            V::ResizeHandles,
            set.resize_handles
                .as_ref()
                .map(|v| v.val.clone().map_or("rel".into(), |d| d.format())),
        );
        Vars(m)
    }

    /// The value a variable takes when nothing sets it (§21.4.5).
    fn default_of(v: &dgm::VariableType) -> &'static str {
        use dgm::VariableType as V;
        match v {
            V::OrgChart | V::BulEnabled => "false",
            V::ChMax | V::ChPref => "-1",
            V::Dir => "norm",
            V::HierBranch => "std",
            V::AnimOne => "one",
            V::AnimLvl | V::None => "none",
            V::ResizeHandles => "rel",
            V::Unknown(_) => "",
        }
    }
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_string()
}

/// One node of the layout tree.
#[derive(Debug, Clone)]
pub struct LNode {
    pub name: String,
    pub style_lbl: Option<String>,
    /// The layout node it moves with (`moveWith`), named.
    pub move_with: Option<String>,
    /// The data point the walk stood on when it made this node.
    pub point: usize,
    pub alg: Option<Alg>,
    pub shape: Option<ShapeDef>,
    /// The points whose text this node shows, each with its level under the first.
    pub shown: Vec<(usize, usize)>,
    pub constraints: Vec<Constr>,
    pub rules: Vec<Constr>,
    pub vars: Vars,
    pub children: Vec<usize>,
    pub parent: Option<usize>,
}

impl LNode {
    pub fn kind(&self) -> Option<dgm::AlgorithmType> {
        self.alg.as_ref().map(|a| a.kind.clone())
    }
}

/// The layout tree; node 0 is the root.
#[derive(Debug, Clone)]
pub struct Tree {
    pub nodes: Vec<LNode>,
}

impl Tree {
    /// A variable of `node`: its own, its ancestors', or the default.
    pub fn var(&self, node: usize, v: dgm::VariableType) -> String {
        let mut at = Some(node);
        while let Some(n) = at {
            if let Some(val) = self.nodes[n].vars.0.get(&v) {
                return val.clone();
            }
            at = self.nodes[n].parent;
        }
        Vars::default_of(&v).to_string()
    }
}

/// The content of a layout node, `forEach`, `if` or `else`, in document order.
enum Item<'a> {
    Alg(&'a dgm::Algorithm),
    Shape(&'a dgm::Shape),
    PresOf(&'a dgm::PresentationOf),
    Constr(&'a dgm::Constraints),
    Rules(&'a dgm::Rules),
    Vars(&'a dgm::LayoutVariablePropertySet),
    ForEach(&'a dgm::ForEach),
    Node(&'a dgm::LayoutNode),
    Choose(&'a dgm::Choose),
    /// What makes nothing (`dgm:extLst`), which a pass still goes over.
    Other,
}

macro_rules! items_of {
    ($name:ident, $ty:ty) => {
        fn $name(list: &[$ty]) -> Vec<Item<'_>> {
            use $ty as C;
            list.iter()
                .map(|c| match c {
                    C::Alg(x) => Item::Alg(x),
                    C::Shape(x) => Item::Shape(x),
                    C::PresOf(x) => Item::PresOf(x),
                    C::ConstrLst(x) => Item::Constr(x),
                    C::RuleLst(x) => Item::Rules(x),
                    C::ForEach(x) => Item::ForEach(x),
                    C::LayoutNode(x) => Item::Node(x),
                    C::Choose(x) => Item::Choose(x),
                    #[allow(unreachable_patterns)]
                    _ => Item::Other,
                })
                .collect()
        }
    };
}

items_of!(for_each_items, dgm::ForEachChoiceChoice);
items_of!(when_items, dgm::WhenChoiceChoice);
items_of!(otherwise_items, dgm::OtherwiseChoiceChoice);

fn node_items(list: &[dgm::LayoutNodeChoiceChoice]) -> Vec<Item<'_>> {
    use dgm::LayoutNodeChoiceChoice as C;
    list.iter()
        .map(|c| match c {
            C::Alg(x) => Item::Alg(x),
            C::Shape(x) => Item::Shape(x),
            C::PresOf(x) => Item::PresOf(x),
            C::ConstrLst(x) => Item::Constr(x),
            C::RuleLst(x) => Item::Rules(x),
            C::VarLst(x) => Item::Vars(x),
            C::ForEach(x) => Item::ForEach(x),
            C::LayoutNode(x) => Item::Node(x),
            C::Choose(x) => Item::Choose(x),
            C::ExtLst(_) => Item::Other,
        })
        .collect()
}

/// The entries of a space-separated list attribute a walk's steps read, as `read` takes them.
fn entries<T>(s: Option<&str>, read: impl Fn(&str) -> Option<T>) -> Vec<T> {
    s.map(|s| {
        s.split_whitespace()
            .take(MAX_STEPS)
            .filter_map(read)
            .collect()
    })
    .unwrap_or_default()
}

fn ints(s: Option<&str>) -> Vec<i64> {
    entries(s, |t| t.parse().ok())
}

fn bools(s: Option<&str>) -> Vec<bool> {
    entries(s, |t| Some(matches!(t, "true" | "1")))
}

/// The `i`th entry of a per-step list, the last one standing for the steps after it.
fn nth<T>(list: &[T], i: usize) -> Option<&T> {
    list.get(i).or(list.last())
}

/// An axis walk as `forEach`, `presOf` and `if` write it.
struct Walk<'a> {
    axis: &'a [dgm::AxisType],
    pt_type: &'a [dgm::ElementType],
    st: Vec<i64>,
    cnt: Vec<i64>,
    step: Vec<i64>,
    hide_last: Vec<bool>,
}

impl<'a> Walk<'a> {
    /// `lists` holds the starts, counts, steps and hidden transitions of the steps, as
    /// written; of a walk [`Walk::run`] refuses for its axes they are not read.
    fn new(
        axis: Option<&'a dgm::AxisTypes>,
        pt_type: Option<&'a dgm::ElementTypes>,
        lists: [Option<&str>; 4],
    ) -> Self {
        let axis = axis.map(|a| a.0.as_slice()).unwrap_or_default();
        let [st, cnt, step, hide_last] = if axis.len() > MAX_STEPS {
            [None; 4]
        } else {
            lists
        };
        Walk {
            axis,
            pt_type: pt_type.map(|a| a.0.as_slice()).unwrap_or_default(),
            st: ints(st),
            cnt: ints(cnt),
            step: ints(step),
            hide_last: bools(hide_last),
        }
    }

    /// The points the walk reaches from `from`, each once, in the order first reached; at
    /// most [`MAX_REACHED`] from a step that looks at no more than [`MAX_EXAMINED`], and
    /// none for an axis list longer than [`MAX_STEPS`]. `chMax` and `chPref` bound what may be
    /// added to the data, not what a walk reaches (`squareaccentlist`: four children drawn
    /// under a node with `chMax="0"`).
    ///
    /// The points looked at are counted in `walked`; past [`MAX_WALKED`] of them nothing is
    /// reached any more.
    fn run(&self, model: &Model<'_>, from: usize, walked: &Cell<usize>) -> Vec<usize> {
        let mut here = vec![from];
        if self.axis.is_empty() || self.axis.len() > MAX_STEPS {
            return Vec::new();
        }
        for (i, axis) in self.axis.iter().enumerate() {
            let t = nth(self.pt_type, i).unwrap_or(&dgm::ElementType::All);
            let hide = nth(&self.hide_last, i).copied().unwrap_or(true);
            let mut next = Vec::new();
            let mut reached = HashSet::new();
            let mut examined = 0;
            for at in &here {
                if walked.get() > MAX_WALKED {
                    return Vec::new();
                }
                let along = model.axis(*at, axis);
                examined += along.len();
                walked.set(walked.get() + 1 + along.len());
                let mut found: Vec<usize> = along
                    .into_iter()
                    .filter(|p| model.is(*p, t))
                    .filter(|p| model.kind(*p) != Kind::Pres || *t == dgm::ElementType::Pres)
                    .collect();
                // The last transition is hidden from a step that moves (`hexagoncluster`: a
                // reference over `self` standing on the last sibling transition draws it).
                if hide && *t != dgm::ElementType::Pres && *axis != dgm::AxisType::SelfValue {
                    found.retain(|p| !model.last_transition(*p));
                }
                let picked = select(
                    &found,
                    nth(&self.st, i).copied().unwrap_or(1),
                    nth(&self.cnt, i).copied().unwrap_or(0),
                    nth(&self.step, i).copied().unwrap_or(1),
                );
                next.extend(picked.into_iter().filter(|p| reached.insert(*p)));
                if next.len() >= MAX_REACHED || examined >= MAX_EXAMINED {
                    next.truncate(MAX_REACHED);
                    break;
                }
            }
            here = next;
        }
        here
    }
}

/// The entries of `found` from the 1-based `st` (counted from the end when negative), every
/// `step`th, at most `cnt` of them (all when 0).
fn select(found: &[usize], st: i64, cnt: i64, step: i64) -> Vec<usize> {
    let n = found.len() as i64;
    let start = if st < 0 { n + st } else { (st - 1).max(0) };
    let step = if step == 0 { 1 } else { step };
    let mut out = Vec::new();
    let mut i = start;
    while i >= 0 && i < n {
        out.push(found[i as usize]);
        if cnt > 0 && out.len() as i64 >= cnt {
            break;
        }
        i = i.saturating_add(step);
    }
    out
}

fn relationship(r: Option<dgm::ConstraintRelationship>) -> dgm::ConstraintRelationship {
    r.unwrap_or(dgm::ConstraintRelationship::SelfValue)
}

fn finite(v: Option<typecore_ooxml::value::XsdDouble>) -> Option<f64> {
    v.map(|v| v.0).filter(|v| v.is_finite())
}

/// Whether a constraint or rule of type `t` sets anything: one of a type the schema does not
/// list is read by nothing.
fn sets(t: Option<&dgm::ConstraintType>) -> bool {
    !matches!(t, Some(dgm::ConstraintType::Unknown(_)))
}

/// The type a constraint reads, without the word of one the schema does not list: no node holds
/// a value of it, and every reading would go over the word.
fn read_type(t: Option<&dgm::ConstraintType>) -> dgm::ConstraintType {
    match t {
        None => dgm::ConstraintType::None,
        Some(dgm::ConstraintType::Unknown(_)) => dgm::ConstraintType::Unknown(String::new()),
        Some(t) => t.clone(),
    }
}

fn constr(c: &dgm::Constraint) -> Constr {
    Constr {
        kind: c.type_.clone().unwrap_or(dgm::ConstraintType::None),
        for_: relationship(c.for_.clone()),
        for_name: c.for_name.clone(),
        pt_type: c.pt_type.clone().unwrap_or(dgm::ElementType::All),
        ref_kind: read_type(c.ref_type.as_ref()),
        ref_for: relationship(c.ref_for.clone()),
        ref_for_name: c.ref_for_name.clone(),
        ref_pt_type: c.ref_pt_type.clone().unwrap_or(dgm::ElementType::All),
        op: c.op.clone().unwrap_or(dgm::BoolOperator::None),
        val: finite(c.val),
        fact: finite(c.fact),
        max: None,
        unbounded: c.val.is_some_and(|v| v.0 == f64::INFINITY),
    }
}

fn rule(r: &dgm::NumericRule) -> Constr {
    Constr {
        kind: r.type_.clone().unwrap_or(dgm::ConstraintType::None),
        for_: relationship(r.for_.clone()),
        for_name: r.for_name.clone(),
        pt_type: r.pt_type.clone().unwrap_or(dgm::ElementType::All),
        ref_kind: dgm::ConstraintType::None,
        ref_for: dgm::ConstraintRelationship::SelfValue,
        ref_for_name: None,
        ref_pt_type: dgm::ElementType::All,
        op: dgm::BoolOperator::None,
        val: finite(r.val),
        fact: finite(r.fact),
        max: finite(r.max),
        unbounded: r.val.is_some_and(|v| v.0 == f64::INFINITY),
    }
}

fn shape(s: &dgm::Shape) -> ShapeDef {
    let (preset, conn) = match &s.type_ {
        Some(dgm::LayoutShapeType::ShapeType(t)) => (Some(t.format()), false),
        Some(dgm::LayoutShapeType::OutputShapeType(dgm::OutputShapeType::Conn)) => (None, true),
        _ => (None, false),
    };
    ShapeDef {
        preset,
        conn,
        rot: s.rot.map(|r| r.0).filter(|r| r.is_finite()).unwrap_or(0.0),
        z_order_off: s.z_order_off.unwrap_or(0),
        hide_geom: s.hide_geom.unwrap_or(false),
        adj: s
            .adj_lst
            .as_deref()
            .map(|l| {
                l.adj
                    .iter()
                    .filter_map(|a| Some((a.idx?, a.val?.0)))
                    .collect()
            })
            .unwrap_or_default(),
        sp_pr: s.ext_lst.as_deref().and_then(|l| {
            l.ext.iter().flat_map(|e| &e.content).find_map(|c| match c {
                a::OfficeArtExtensionContentChoice::SpPr8(p) => Some((**p).clone()),
                _ => None,
            })
        }),
    }
}

struct Builder<'m, 'a> {
    model: &'m Model<'a>,
    nodes: Vec<LNode>,
    named: HashMap<String, &'a dgm::ForEach>,
    /// The `forEach` passes under way, each with the point it started from.
    open: Vec<(*const dgm::ForEach, usize)>,
    /// Definition items visited so far.
    visits: usize,
    /// Points its walks looked at so far.
    walked: Cell<usize>,
    /// Bytes its nodes took so far, against [`MAX_COPIED`].
    copied: Cell<usize>,
    /// The bytes each definition item takes ([`MAX_COPIED`]), by its address.
    sizes: RefCell<HashMap<*const (), usize>>,
    /// Set when the walk passed one of the bounds above.
    over: bool,
}

/// Where the walk stands: the point, and its place in the `forEach` that reached it.
#[derive(Clone, Copy)]
struct At {
    point: usize,
    pos: usize,
    cnt: usize,
}

fn collect_named<'a>(items: Vec<Item<'a>>, out: &mut HashMap<String, &'a dgm::ForEach>) {
    for item in items {
        match item {
            Item::ForEach(f) => {
                if let Some(n) = &f.name {
                    out.insert(n.clone(), f);
                }
                collect_named(for_each_items(&f.choice), out);
            }
            Item::Node(n) => collect_named(node_items(&n.choice), out),
            Item::Choose(c) => {
                for w in &c.if_ {
                    collect_named(when_items(&w.choice), out);
                }
                if let Some(e) = &c.else_ {
                    collect_named(otherwise_items(&e.choice), out);
                }
            }
            _ => {}
        }
    }
}

impl<'a> Builder<'_, 'a> {
    /// Counts `bytes` copied.
    fn copy(&self, bytes: usize) {
        self.copied.set(self.copied.get().saturating_add(bytes));
    }

    /// Counts what `item` writes and its elements take as copied.
    fn copy_item<T: Element>(&self, item: &'a T) {
        let bytes = *self
            .sizes
            .borrow_mut()
            .entry(ptr::from_ref(item).cast())
            .or_insert_with(|| {
                let written = write_fragment(item, "item");
                let elements = written.matches('<').count() - written.matches("</").count();
                written.len() + elements * ELEMENT_BYTES
            });
        self.copy(bytes);
    }

    /// The walk of an item that writes `axis`, `pt_type` and `lists` ([`Walk::new`]), the lists
    /// counted as copied.
    fn walk<'w>(
        &self,
        axis: Option<&'w dgm::AxisTypes>,
        pt_type: Option<&'w dgm::ElementTypes>,
        lists: [Option<&str>; 4],
    ) -> Walk<'w> {
        self.copy(lists.iter().flatten().map(|s| s.len()).sum());
        Walk::new(axis, pt_type, lists)
    }

    /// Whether the walk may go on.
    fn within(&mut self) -> bool {
        self.over |= self.visits > MAX_VISITS
            || self.walked.get() > MAX_WALKED
            || self.copied.get() > MAX_COPIED;
        !self.over
    }

    fn layout_node(
        &mut self,
        def: &'a dgm::LayoutNode,
        at: At,
        parent: Option<usize>,
        depth: usize,
    ) -> usize {
        let id = self.nodes.len();
        if id >= MAX_NODES {
            self.over = true;
        }
        // The names it is given, and the names of the points its shape is told by.
        let named = [&def.name, &def.style_lbl, &def.move_with];
        self.copy(named.into_iter().flatten().map(String::len).sum());
        self.copy(self.model.points[at.point].id.len());
        self.nodes.push(LNode {
            name: def.name.clone().unwrap_or_default(),
            style_lbl: def.style_lbl.clone(),
            move_with: def.move_with.clone(),
            point: at.point,
            alg: None,
            shape: None,
            shown: Vec::new(),
            constraints: Vec::new(),
            rules: Vec::new(),
            vars: Vars::default(),
            children: Vec::new(),
            parent,
        });
        if let Some(p) = parent {
            self.nodes[p].children.push(id);
        }
        // The variables PowerPoint keeps on the presentation point override the definition's.
        let items = node_items(&def.choice);
        self.content(items, id, at, depth);
        if !self.within() {
            return id;
        }
        if let Some(p) = self.model.pres_point(at.point, &self.nodes[id].name) {
            let point = &self.model.points[p];
            self.copy(point.id.len());
            if let Some(set) = point.set.and_then(|s| s.pres_layout_vars.as_deref()) {
                self.copy_item(set);
                self.nodes[id].vars.0.extend(Vars::read(set).0);
            }
        }
        id
    }

    fn content(&mut self, items: Vec<Item<'a>>, node: usize, at: At, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        for item in items {
            self.visits += match &item {
                Item::Choose(c) => 1 + c.if_.len(),
                _ => 1,
            };
            if !self.within() {
                return;
            }
            match item {
                Item::Other => {}
                Item::Alg(a) => {
                    self.copy_item(a);
                    if !self.within() {
                        return;
                    }
                    let mut params = HashMap::new();
                    for p in &a.param {
                        if let (Some(t), Some(v)) = (p.type_.clone(), &p.val) {
                            params.insert(t, v.format());
                        }
                    }
                    // The word of a type the schema does not list is not kept: the type is
                    // asked for at every step of the layout.
                    let kind = match &a.type_ {
                        None => dgm::AlgorithmType::Composite,
                        Some(dgm::AlgorithmType::Unknown(_)) => {
                            dgm::AlgorithmType::Unknown(String::new())
                        }
                        Some(t) => t.clone(),
                    };
                    self.nodes[node].alg = Some(Alg { kind, params });
                }
                Item::Shape(s) => {
                    self.copy_item(s);
                    if !self.within() {
                        return;
                    }
                    self.nodes[node].shape = Some(shape(s));
                }
                Item::PresOf(p) => {
                    let walk = self.walk(
                        p.axis.as_ref(),
                        p.pt_type.as_ref(),
                        [
                            p.st.as_deref(),
                            p.cnt.as_deref(),
                            p.step.as_deref(),
                            p.hide_last_trans.as_deref(),
                        ],
                    );
                    let found = walk.run(self.model, at.point, &self.walked);
                    let shown =
                        |p: &usize| self.model.points[*p].text_bytes + size_of::<(usize, usize)>();
                    self.copy(found.iter().map(shown).sum());
                    let top = found
                        .iter()
                        .map(|p| self.model.depth(*p))
                        .min()
                        .unwrap_or(0);
                    self.nodes[node].shown = found
                        .iter()
                        .map(|p| (*p, (self.model.depth(*p) - top).max(0) as usize))
                        .collect();
                }
                Item::Constr(c) => {
                    self.copy_item(c);
                    if !self.within() {
                        return;
                    }
                    let set = |c: &&dgm::Constraint| sets(c.type_.as_ref());
                    let list = c.constr.iter().filter(set).map(constr);
                    self.nodes[node].constraints.extend(list);
                }
                Item::Rules(r) => {
                    self.copy_item(r);
                    if !self.within() {
                        return;
                    }
                    let set = |r: &&dgm::NumericRule| sets(r.type_.as_ref());
                    let list = r.rule.iter().filter(set).map(rule);
                    self.nodes[node].rules.extend(list);
                }
                Item::Vars(v) => {
                    self.copy_item(v);
                    self.nodes[node].vars.0.extend(Vars::read(v).0);
                }
                Item::Node(n) => {
                    self.layout_node(n, at, Some(node), depth + 1);
                }
                Item::ForEach(f) => {
                    self.copy(f.ref_.as_ref().map_or(0, String::len));
                    let f = f
                        .ref_
                        .as_ref()
                        .and_then(|r| self.named.get(r).copied())
                        .unwrap_or(f);
                    let walk = self.walk(
                        f.axis.as_ref(),
                        f.pt_type.as_ref(),
                        [
                            f.st.as_deref(),
                            f.cnt.as_deref(),
                            f.step.as_deref(),
                            f.hide_last_trans.as_deref(),
                        ],
                    );
                    // A pass that comes back to itself on the point it started from (a
                    // reference over `self`) would repeat without end; a reference that walks
                    // on to other points (`ch`, the hierarchy layouts' recursion) is followed.
                    let key = (std::ptr::from_ref(f), at.point);
                    if self.open.contains(&key) {
                        continue;
                    }
                    let found = walk.run(self.model, at.point, &self.walked);
                    let cnt = found.len();
                    self.open.push(key);
                    for (i, p) in found.into_iter().enumerate() {
                        if !self.within() {
                            break;
                        }
                        let here = At {
                            point: p,
                            pos: i + 1,
                            cnt,
                        };
                        self.content(for_each_items(&f.choice), node, here, depth + 1);
                    }
                    self.open.pop();
                }
                Item::Choose(c) => {
                    let picked = c.if_.iter().find(|w| self.holds(w, node, at));
                    if !self.within() {
                        return;
                    }
                    match picked {
                        Some(w) => self.content(when_items(&w.choice), node, at, depth + 1),
                        None => {
                            if let Some(e) = &c.else_ {
                                self.content(otherwise_items(&e.choice), node, at, depth + 1);
                            }
                        }
                    }
                }
            }
        }
    }

    fn var(&self, node: usize, v: &dgm::VariableType, point: usize) -> String {
        if matches!(v, dgm::VariableType::Unknown(_)) {
            return Vars::default_of(v).to_string();
        }
        let name = &self.nodes[node].name;
        self.copy(self.model.points[point].id.len() + name.len());
        if let Some(set) = self
            .model
            .pres_point(point, name)
            .and_then(|p| self.model.points[p].set)
            .and_then(|s| s.pres_layout_vars.as_deref())
        {
            self.copy_item(set);
            if let Some(val) = Vars::read(set).0.remove(v) {
                return val;
            }
        }
        let mut at = Some(node);
        while let Some(n) = at {
            if let Some(val) = self.nodes[n].vars.0.get(v) {
                return val.clone();
            }
            at = self.nodes[n].parent;
        }
        Vars::default_of(v).to_string()
    }

    /// Whether the test of `w` holds where the walk stands.
    fn holds(&self, w: &dgm::When, node: usize, at: At) -> bool {
        let Some(func) = &w.func else {
            return false;
        };
        let want = w.val.as_ref().map(|v| v.format()).unwrap_or_default();
        let op = w.op.as_ref().unwrap_or(&dgm::FunctionOperator::Equ);
        use dgm::FunctionType as F;
        let got: String = match func {
            F::Cnt => {
                let walk = self.walk(
                    w.axis.as_ref(),
                    w.pt_type.as_ref(),
                    [
                        w.st.as_deref(),
                        w.cnt.as_deref(),
                        w.step.as_deref(),
                        w.hide_last_trans.as_deref(),
                    ],
                );
                walk.run(self.model, at.point, &self.walked)
                    .len()
                    .to_string()
            }
            F::Pos => at.pos.to_string(),
            F::RevPos => (at.cnt + 1).saturating_sub(at.pos).to_string(),
            F::PosEven => bool_text(at.pos.is_multiple_of(2)),
            F::PosOdd => bool_text(!at.pos.is_multiple_of(2)),
            F::Depth => self.model.depth(at.point).to_string(),
            // With an axis, how many levels the points its last step reaches lie below the
            // point that step starts from (built-in `target3`: `axis="root des"` asks
            // whether any item has sub-items; `radialcluster`: `axis="des"` from an item,
            // whether its sub-items have sub-items); without one, the levels under the point
            // the walk stands on.
            F::MaxDepth if w.axis.as_ref().is_some_and(|a| !a.0.is_empty()) => {
                let axes = w.axis.as_ref().map(|a| a.0.as_slice()).unwrap_or_default();
                let types = w
                    .pt_type
                    .as_ref()
                    .map(|t| t.0.as_slice())
                    .unwrap_or_default();
                let (last, before) = axes.split_last().expect("a non-empty axis list");
                let bases = if before.is_empty() {
                    vec![at.point]
                } else {
                    Walk {
                        axis: before,
                        pt_type: &types[..types.len().min(before.len())],
                        st: Vec::new(),
                        cnt: Vec::new(),
                        step: Vec::new(),
                        hide_last: Vec::new(),
                    }
                    .run(self.model, at.point, &self.walked)
                };
                let t = nth(types, axes.len() - 1).unwrap_or(&dgm::ElementType::All);
                bases
                    .iter()
                    .take_while(|_| self.walked.get() <= MAX_WALKED)
                    .flat_map(|b| {
                        let from = self.model.depth(*b);
                        let along = self.model.axis(*b, last);
                        self.walked.set(self.walked.get() + 1 + along.len());
                        along
                            .into_iter()
                            .filter(|p| self.model.is(*p, t))
                            .map(move |p| self.model.depth(p) - from)
                            .collect::<Vec<_>>()
                    })
                    .max()
                    .unwrap_or(0)
                    .to_string()
            }
            F::MaxDepth => self.model.max_depth(at.point).to_string(),
            F::Unknown(_) => return false,
            F::Var => {
                let Some(dgm::FunctionArgument::VariableType(v)) = &w.arg else {
                    return false;
                };
                self.var(node, v, at.point)
            }
        };
        self.copy(got.len() + want.len());
        compare(&got, op, &want)
    }
}

/// `got op want`, as numbers when both read as numbers or booleans, otherwise as words.
fn compare(got: &str, op: &dgm::FunctionOperator, want: &str) -> bool {
    let num = |s: &str| match s {
        "true" => Some(1.0),
        "false" => Some(0.0),
        _ => s.parse::<f64>().ok(),
    };
    use dgm::FunctionOperator as O;
    match (num(got), num(want)) {
        (Some(g), Some(v)) => match op {
            O::Equ => g == v,
            O::Neq => g != v,
            O::Gt => g > v,
            O::Lt => g < v,
            O::Gte => g >= v,
            O::Lte => g <= v,
            O::Unknown(_) => false,
        },
        _ => match op {
            O::Equ => got == want,
            O::Neq => got != want,
            _ => false,
        },
    }
}

/// The layout tree `def` makes of `model`, or `None` when the definition has no root or
/// its walk passes [`MAX_NODES`], [`MAX_VISITS`], [`MAX_WALKED`] or [`MAX_COPIED`]: such a diagram keeps the drawing it was
/// read with, and without one it is reported as not drawn.
pub fn build(model: &Model<'_>, def: &dgm::DiagramDefinition) -> Option<Tree> {
    let root = def.layout_node.as_deref()?;
    let mut named = HashMap::new();
    collect_named(vec![Item::Node(root)], &mut named);
    let mut b = Builder {
        model,
        nodes: Vec::new(),
        named,
        open: Vec::new(),
        visits: 0,
        walked: Cell::new(0),
        copied: Cell::new(0),
        sizes: RefCell::new(HashMap::new()),
        over: false,
    };
    b.layout_node(
        root,
        At {
            point: model.doc,
            pos: 1,
            cnt: 1,
        },
        None,
        0,
    );
    b.within().then_some(Tree { nodes: b.nodes })
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::*;

    #[test]
    fn select_counts_from_either_end() {
        let f = [10, 11, 12, 13, 14];
        assert_eq!(select(&f, 1, 0, 1), f.to_vec());
        assert_eq!(select(&f, 2, 2, 1), vec![11, 12]);
        assert_eq!(select(&f, -1, 1, 1), vec![14]);
        assert_eq!(select(&f, 1, 0, 2), vec![10, 12, 14]);
        assert_eq!(select(&f, -1, 0, -1), vec![14, 13, 12, 11, 10]);
    }

    /// A data model of `count` points under the doc point.
    fn fan(count: usize) -> dgm::DataModelRoot {
        let ns = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram""#;
        let points: String = (0..count)
            .map(|i| format!(r#"<dgm:pt modelId="p{i}"/>"#))
            .collect();
        let links: String = (0..count)
            .map(|i| format!(r#"<dgm:cxn modelId="c{i}" srcId="doc" destId="p{i}" srcOrd="{i}"/>"#))
            .collect();
        let xml = format!(
            r#"<dgm:dataModel {ns}><dgm:ptLst><dgm:pt modelId="doc" type="doc"/>{points}</dgm:ptLst><dgm:cxnLst>{links}</dgm:cxnLst></dgm:dataModel>"#
        );
        read_fragment(xml.as_bytes()).unwrap()
    }

    fn walk(axis: &[dgm::AxisType]) -> Walk<'_> {
        Walk {
            axis,
            pt_type: &[],
            st: Vec::new(),
            cnt: Vec::new(),
            step: Vec::new(),
            hide_last: Vec::new(),
        }
    }

    #[test]
    fn a_walk_is_bounded_in_steps_and_in_the_points_it_reaches() {
        use dgm::AxisType as X;
        let data = fan(MAX_REACHED + 500);
        let model = Model::new(&data).unwrap();
        let ch = [X::Ch];
        let walked = Cell::new(0);
        assert_eq!(walk(&ch).run(&model, model.doc, &walked).len(), MAX_REACHED);
        let long = vec![X::SelfValue; MAX_STEPS + 1];
        assert!(walk(&long).run(&model, model.doc, &walked).is_empty());
        let most = vec![X::SelfValue; MAX_STEPS];
        assert_eq!(walk(&most).run(&model, model.doc, &walked), vec![model.doc]);
        // Every point after each point after the doc point: each reached once.
        let small = fan(50);
        let model = Model::new(&small).unwrap();
        let follow = [X::Follow, X::Follow];
        assert_eq!(walk(&follow).run(&model, model.doc, &walked).len(), 49);
        // Past what all walks may look at, one reaches nothing.
        walked.set(MAX_WALKED + 1);
        assert!(walk(&ch).run(&model, model.doc, &walked).is_empty());
    }

    #[test]
    fn tests_compare_numbers_and_words() {
        use dgm::FunctionOperator as O;
        assert!(compare("3", &O::Gte, "2"));
        assert!(compare("true", &O::Equ, "1"));
        assert!(compare("rev", &O::Equ, "rev"));
        assert!(!compare("norm", &O::Gt, "rev"));
    }
}
