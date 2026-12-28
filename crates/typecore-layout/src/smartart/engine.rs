//! Constraints, rules and the driver that sizes and places the layout tree.
//!
//! A constraint holds either a value (`val`) or a factor (`fact`, 1 when absent) times the
//! value of the constraint it refers to (`refType` on `refFor`, `refForName`,
//! `refPtType`); `op="gte"` and `op="lte"` make it a bound the value is clamped to
//! (ECMA-376 Part 1 §21.4.2). A layout node's list is
//! evaluated in document order when the node is laid out, against the node's laid-out size,
//! and each child's own list (`for="self"`) after its parent's.
//!
//! The driver places a node's children with its algorithm; when they overflow the node, its
//! rules move their constraints toward their targets in document order and
//! then the children are scaled by the shared search ([`super::search`]).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use typecore_model::schema::{
    dgm::AlgorithmType as A, dgm::BoolOperator, dgm::ConstraintRelationship as R,
    dgm::ConstraintType as C, dgm::ElementType, dgm::ParameterId,
};

use super::model::Model;
use super::place::{number, param};
use super::tree::{Constr, Tree};

use super::tx::{TextFit, TextNeed};

/// EMU in a millimetre: a constraint's own value for a length is in millimetres.
pub(crate) const EMU_PER_MM: f64 = 36_000.0;
/// EMU in a point: a font size is in points.
pub(crate) const EMU_PER_PT: f64 = 12_700.0;
/// The most text measurements one diagram asks for; past it a text group takes its floor
/// and no node grows to its text.
pub(crate) const MAX_FIT_TRIALS: usize = 10_000;
/// The work one diagram may spend on the whole of its layout, in nodes touched: each node a
/// constraint list is evaluated for, a walk reaches, or a placement visits costs one, so a
/// font step costs the subtree it lays out again. A step repeats a whole subtree, so a
/// count of steps alone would let nodes times steps run away; once the work is spent no
/// rule steps further in the diagram and its sizes stay as they are. The most any built-in
/// layout of PowerPoint 16.114 spends, laid out from the built-in definitions, is 91842
/// (`list1`, 33 nodes); the budget is over 20 times that.
const MAX_RULE_WORK: usize = 2_000_000;
/// The work after which a value read again by reference is no longer worked out: each
/// reference asks the nodes it refers through, so a crafted chain multiplies at every level,
/// and the rules' budget above is not what ends it. Four times the rules' budget.
const MAX_REF_WORK: usize = 4 * MAX_RULE_WORK;
/// The cost past which nothing is laid out any more and the diagram is not drawn: the lists
/// themselves multiply, each of many constraints reaching each of many nodes, before any rule
/// steps. Twenty-five times the rules' budget. It counts the work and, beside it, what the
/// layout goes over without touching a node ([`Engine::weigh`]).
const MAX_WORK: usize = 25 * MAX_RULE_WORK;
/// The most bytes the nodes' states take, by the values they hold: each of many constraint types
/// set on each of many nodes, and a subtree laid out to be read put aside meanwhile.
const MAX_HELD: usize = 128 << 20;
/// What one value of a node's state takes, its share of the table's empty places included.
const VALUE_BYTES: usize = 64;
/// The bytes of a name compared with a node's, or gone over in a parameter, that count as one
/// node touched.
pub(crate) const NAME_BYTES: usize = 64;
/// The entries of a list looked through for one of a kind that count as one node touched.
const SCANNED: usize = 8;
/// The tolerance every fit test compares with.
pub(crate) const EPS: f64 = 1e-9;

/// What a constraint type measures.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// Millimetres: sizes, places and spaces.
    Length,
    /// Points: the text margins.
    Margin,
    /// Points, held as the number: font sizes.
    Font,
    Factor,
}

pub(crate) fn unit(k: &C) -> Unit {
    match k {
        C::PrimFontSz | C::SecFontSz => Unit::Font,
        C::LMarg | C::RMarg | C::TMarg | C::BMarg => Unit::Margin,
        C::AlignOff | C::PyraAcctRatio | C::HArH | C::WArH => Unit::Factor,
        _ => Unit::Length,
    }
}

/// What measuring one text node costs against the diagram's work budget, in nodes touched.
const TEXT_WORK: usize = 20;

/// How many sizes in a row a font rule steps through without the overflow changing before it
/// gives up.
const FONT_STALL: usize = 8;

/// The height, in EMU, a text node starts at when no constraint gives it one: 100 mm.
const TEXT_HEIGHT: f64 = 3_600_000.0;

/// EMU in one of a unit's own numbers; a font size and a factor are held as the number.
fn emu_per(u: Unit) -> f64 {
    match u {
        Unit::Length => EMU_PER_MM,
        Unit::Margin => EMU_PER_PT,
        Unit::Font | Unit::Factor => 1.0,
    }
}

/// A constraint's own number `v` as the value the engine holds for `k`.
pub(crate) fn from_number(v: f64, k: &C) -> f64 {
    v * emu_per(unit(k))
}

/// `v` measured as `from` read as `to`. PowerPoint holds each value as a number in its own
/// unit and a reference carries the number across: a height of 0.82 times a 31 pt font is
/// 25.42 mm, and a margin of 0.1 times a 53.25 mm width is 5.325 pt (measurement
/// `testing/powerpoint-probes/smartart-algorithms`, built-in `list1`: text 915120 EMU
/// tall for 31 pt; `numberedtitlecardlist`: inset 67624 for a box 1916906 wide; a margin
/// of 13 written as 165100).
pub(crate) fn convert(v: f64, from: &C, to: &C) -> f64 {
    v / emu_per(unit(from)) * emu_per(unit(to))
}

/// The spacing constraints the shared search scales with the children (snake `sp`, cycle
/// `sibSp` and `sp`, hierChild `sibSp` and `secSibSp`, hierRoot `sp`).
/// Whether `k` is one of the free variables a layout names for its own use (`userA` to `userZ`).
fn user_variable(k: &C) -> bool {
    format!("{k:?}").starts_with("User")
}

fn spacing(k: &C) -> bool {
    matches!(
        k,
        C::Sp | C::SibSp | C::SecSibSp | C::BegPad | C::EndPad | C::Diam
    )
}

/// What a text measurement is asked: a hash of the paragraphs, the room's width and height as
/// bits, and whether the block is measured as a grown node's. The key holds no text, so what
/// the cache keeps does not grow with it: at most [`MAX_FIT_TRIALS`] entries of this size.
type MeasureKey = (u64, u64, u64, bool);

/// The box a text node's rules gave it: width and height.
pub(crate) type Extent = (f64, f64);

/// The key of a text node's sequenced rules: node, width, height and start size, as bits.
pub(crate) type SequenceKey = (usize, u64, u64, u64);

const _: () = assert!(std::mem::size_of::<MeasureKey>() <= 32);

/// The most text, in bytes, one measurement may be asked about; past it the diagram records
/// that its rules were cut short (the same note as an exhausted work budget) and the text
/// is not measured. PowerPoint's own limit is not known; a text node of this size has no
/// layout a person could read.
pub(crate) const MAX_MEASURED_TEXT: usize = 200_000;

/// The most text nodes one `op="equ"` on a height ties together; past it the heights stay as
/// each node's own text makes them and the diagram records that its rules were cut short.
const MAX_TIED_HEIGHTS: usize = 256;

/// Bytes of text one unit of the work budget pays for in a measurement.
pub(crate) const TEXT_BYTES_PER_WORK: usize = 16;

/// What setting one paragraph costs beside its text, in bytes of text.
const PARAGRAPH_WORK: usize = 64;

/// What comparing with `name`, or looking it up, costs in nodes touched.
pub(crate) fn name_cost(name: &str) -> usize {
    1 + name.len() / NAME_BYTES
}

/// A node's state as the driver lays it out.
#[derive(Debug, Clone)]
pub(crate) struct Laid {
    /// Values the lists of its ancestors gave it, before scaling.
    pub assigned: HashMap<C, f64>,
    /// The constraint (owner node, index) that set a value with `op="equ"`.
    pub groups: HashMap<C, (usize, usize)>,
    pub lower: HashMap<C, f64>,
    /// A length held at least a factor of another length of the same node (`op="gte"` against
    /// the node's own other side): the length, the one it reads and the factor.
    pub shaped: Vec<(C, C, f64)>,
    pub upper: HashMap<C, f64>,
    /// The lowest value a rule lets a constraint reach.
    pub floor: HashMap<C, f64>,
    /// The values the rules of an ancestor moved, standing over what its list writes when it
    /// is evaluated again, before scaling.
    pub ruled: HashMap<C, f64>,
    /// The factors the search scales its width and height by, and its spacing.
    pub scale: (f64, f64),
    pub space_scale: f64,
    /// Its box from its parent's top left, in EMU, and its rotation in degrees.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rot: f64,
    /// The size its constraints give it before any scaling.
    pub unscaled: (f64, f64),
    /// Where a parent's connector meets it along its flow, 0 for its centre.
    pub offset: f64,
    /// Set when its cross size was cut to the room of a `lin` parent.
    pub clamp: Option<(bool, f64)>,
    /// The adjust values its algorithm sets, as fractions (a pyramid level's slant).
    pub adj: Vec<f64>,
    /// A rotation its algorithm sets, in degrees, kept through later placements.
    pub turn: f64,
    /// Where a parent centred on its children meets it along its flow (a hierChild line).
    pub ch_centre: Option<f64>,
    /// Values its algorithm fixes, over anything its lists give it (a pyramid's levels).
    pub fixed: HashMap<C, f64>,
    /// The sizes a constraint of `INF` leaves to what the node holds (`w`, `h`).
    pub open: (bool, bool),
    /// The node whose list wrote each value in `assigned`.
    pub by: HashMap<C, usize>,
    /// The node a font size is capped by, by `op="lte"` against that node's size, and the
    /// factor of it: the cap is that factor of the size the node ends up with, not of the
    /// value its constraint started from.
    pub caps: HashMap<C, (usize, f64)>,
    /// The constraint (owner, index) that gave each value in `assigned` by reference to
    /// another node's value, which is read again whenever the value is: the node referred to
    /// may have been scaled since (built-in `hierarchy4`: `userH`, the height the second row
    /// takes from the first row's box).
    pub refs: HashMap<C, (usize, usize)>,
    /// The factors this node's own search scaled what its list wrote by: width, height and
    /// spacing.
    pub child_scale: (f64, f64, f64),
    /// The most values it has been counted for against [`MAX_HELD`].
    counted: usize,
}

impl Laid {
    /// How many values the state holds.
    fn values(&self) -> usize {
        [
            self.assigned.len(),
            self.groups.len(),
            self.lower.len(),
            self.shaped.len(),
            self.upper.len(),
            self.floor.len(),
            self.ruled.len(),
            self.fixed.len(),
            self.by.len(),
            self.caps.len(),
            self.refs.len(),
            self.adj.len(),
        ]
        .into_iter()
        .sum()
    }
}

impl Default for Laid {
    fn default() -> Self {
        Laid {
            assigned: HashMap::new(),
            groups: HashMap::new(),
            lower: HashMap::new(),
            shaped: Vec::new(),
            upper: HashMap::new(),
            floor: HashMap::new(),
            ruled: HashMap::new(),
            scale: (1.0, 1.0),
            space_scale: 1.0,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            rot: 0.0,
            unscaled: (0.0, 0.0),
            offset: 0.0,
            clamp: None,
            adj: Vec::new(),
            turn: 0.0,
            fixed: HashMap::new(),
            ch_centre: None,
            open: (false, false),
            by: HashMap::new(),
            caps: HashMap::new(),
            refs: HashMap::new(),
            child_scale: (1.0, 1.0, 1.0),
            counted: 0,
        }
    }
}

/// The layout in progress.
pub(crate) struct Engine<'t, 'm, 'a, 'f> {
    pub tree: &'t Tree,
    pub model: &'m Model<'a>,
    pub st: Vec<Laid>,
    /// Measures a node's paragraphs in a text rectangle.
    measure: RefCell<&'f mut dyn FnMut(&TextFit<'_>) -> TextNeed>,
    /// Text measurements asked for so far, against [`MAX_FIT_TRIALS`].
    trials: Cell<usize>,
    /// What each measurement answered, by paragraphs, width, height and whether it measures
    /// a grown block: the rules ask for the same text in the same room again and again.
    measured: RefCell<HashMap<MeasureKey, TextNeed>>,
    /// Nodes touched so far, against [`MAX_RULE_WORK`].
    work: Cell<usize>,
    /// The work and what was gone over beside it, against [`MAX_WORK`]. A count of its own,
    /// since the work ends the rules' steps and with them says what sizes a diagram takes.
    cost: Cell<usize>,
    /// The bytes the nodes' states take, against [`MAX_HELD`].
    held: Cell<usize>,
    /// Set when a rule stopped stepping because the work was spent.
    cut: Cell<bool>,
    /// How deep values read again by reference are being worked out.
    depth: Cell<usize>,
    /// The heights text nodes took from their own rules, by node, width, height and font
    /// size they started from: the rules measure the text again for each.
    sequenced: RefCell<HashMap<SequenceKey, Extent>>,
    /// Set while the children of a node are sized again with the heights tied by `op="equ"`.
    equalising: Cell<bool>,
    /// Set while a bound (`lte`, `gte`) a list writes is evaluated.
    listed_read: Cell<bool>,
    /// Set once any list ties text heights with `op="equ"`.
    ties_heights: Cell<bool>,
    /// The tallest grown height of each group of tied text nodes, found once while the
    /// children are sized again with the heights tied.
    tallest: RefCell<HashMap<(usize, usize), f64>>,
    /// Set while a fitted node places its children for good: a spacing read from a child's
    /// size then reads the size the child was laid out at.
    laid_space: Cell<bool>,
}

impl<'t, 'm, 'a, 'f> Engine<'t, 'm, 'a, 'f> {
    pub fn new(
        tree: &'t Tree,
        model: &'m Model<'a>,
        measure: &'f mut dyn FnMut(&TextFit<'_>) -> TextNeed,
    ) -> Self {
        Engine {
            tree,
            model,
            st: vec![Laid::default(); tree.nodes.len()],
            measure: RefCell::new(measure),
            trials: Cell::new(0),
            measured: RefCell::new(HashMap::new()),
            work: Cell::new(0),
            cost: Cell::new(0),
            held: Cell::new(tree.nodes.len() * size_of::<Laid>()),
            cut: Cell::new(false),
            depth: Cell::new(0),
            sequenced: RefCell::new(HashMap::new()),
            equalising: Cell::new(false),
            listed_read: Cell::new(false),
            ties_heights: Cell::new(false),
            tallest: RefCell::new(HashMap::new()),
            laid_space: Cell::new(false),
        }
    }

    /// Measures `fit`, or `None` once the diagram has asked for [`MAX_FIT_TRIALS`]
    /// measurements: a definition whose text groups count down from the largest sizes
    /// would otherwise measure its text thousands of times.
    pub fn measure(&self, fit: &TextFit<'_>) -> Option<TextNeed> {
        let bytes: usize = fit.paragraphs.iter().map(|p| p.text.len()).sum();
        // Asking goes over the text, whether its answer is kept or not.
        self.weigh(1 + fit.paragraphs.len() + bytes / TEXT_BYTES_PER_WORK);
        if self.given_up() {
            return None;
        }
        if bytes > MAX_MEASURED_TEXT {
            self.cut.set(true);
            return None;
        }
        let mut hasher = DefaultHasher::new();
        fit.paragraphs.hash(&mut hasher);
        let key = (
            hasher.finish(),
            fit.width.to_bits(),
            fit.height.to_bits(),
            fit.grow,
        );
        if let Some(need) = self.measured.borrow().get(&key) {
            return Some(*need);
        }
        let n = self.trials.get();
        if n >= MAX_FIT_TRIALS {
            return None;
        }
        self.trials.set(n + 1);
        // A long text costs more than a short one against the diagram's work, and setting it
        // more than going over it.
        self.charge(bytes / TEXT_BYTES_PER_WORK);
        self.weigh(bytes + fit.paragraphs.len() * PARAGRAPH_WORK);
        let need = (self.measure.borrow_mut())(fit);
        self.measured.borrow_mut().insert(key, need);
        Some(need)
    }

    /// The width and height `run` gives a text node for the box and start size `key` names (node,
    /// width, height and size, as bits), kept for the next time the same is asked for; as many
    /// are kept as the text is measured times.
    pub fn sequenced(&self, key: SequenceKey, run: impl FnOnce() -> Extent) -> Extent {
        if let Some(v) = self.sequenced.borrow().get(&key) {
            return *v;
        }
        let v = run();
        let mut kept = self.sequenced.borrow_mut();
        if kept.len() < MAX_FIT_TRIALS {
            kept.insert(key, v);
        }
        v
    }

    /// Whether `c` holds nothing but spaces, or nothing at all.
    pub fn holds_only_spaces(&self, c: usize) -> bool {
        self.scan(self.tree.nodes[c].children.len());
        // A space that draws a shape is a node (built-in `hprocess7`: the triangle between two
        // items, an `sp` node in a column of spaces).
        self.tree.nodes[c].children.iter().all(|k| {
            self.kind(*k) == Some(A::Sp)
                && !self.tree.nodes[*k]
                    .shape
                    .as_ref()
                    .is_some_and(|d| d.preset.is_some() && !d.hide_geom)
        })
    }

    /// The work spent so far, in nodes touched.
    pub fn work(&self) -> usize {
        self.work.get()
    }

    /// Counts `nodes` touched against the diagram's work budget.
    pub fn charge(&self, nodes: usize) {
        self.work.set(self.work.get().saturating_add(nodes));
        self.weigh(nodes);
    }

    /// Counts what costs as much as touching `nodes` nodes and touches none: values, names and
    /// texts gone over. It ends the layout ([`Engine::given_up`]) and no rule before it.
    pub fn weigh(&self, nodes: usize) {
        self.cost.set(self.cost.get().saturating_add(nodes));
    }

    /// Counts a list of `len` entries looked through for one of a kind.
    pub fn scan(&self, len: usize) {
        self.weigh(1 + len / SCANNED);
    }

    /// Counts a step of the layout that may take further ones under it; true when it must take
    /// none: a step repeats the ones under it, so each asks before it begins.
    fn ended(&self) -> bool {
        self.weigh(1);
        self.given_up()
    }

    /// Counts `bytes` more of the nodes' states.
    fn hold(&self, bytes: usize) {
        self.held.set(self.held.get().saturating_add(bytes));
    }

    /// Counts what the values of `n` take beyond the most it was counted for.
    fn count_values(&mut self, n: usize) {
        let s = &mut self.st[n];
        let now = s.values();
        if now > s.counted {
            let more = now - s.counted;
            s.counted = now;
            self.hold(more * VALUE_BYTES);
        }
    }

    /// Records that the diagram's rules were cut short.
    pub fn cut_short(&self) {
        self.cut.set(true);
    }

    /// Whether the diagram has spent [`MAX_RULE_WORK`]: its rules step no further. A rule
    /// that finds the work spent records that it was cut short ([`Engine::cut`]).
    fn spent(&self) -> bool {
        let spent = self.work.get() >= MAX_RULE_WORK;
        if spent {
            self.cut.set(true);
        }
        spent
    }

    /// Whether values read again by reference have spent their share: [`MAX_REF_WORK`] of
    /// the diagram's work, which no built-in layout comes near. A diagram that reaches it
    /// records that its rules were cut short.
    fn refs_spent(&self) -> bool {
        let spent = self.work.get() >= MAX_REF_WORK;
        if spent {
            self.cut.set(true);
        }
        spent
    }

    /// Whether the diagram has spent [`MAX_WORK`] or holds more than [`MAX_HELD`]: what is laid
    /// out from there on is empty, and the diagram has no layout.
    pub fn given_up(&self) -> bool {
        self.cost.get() > MAX_WORK || self.held.get() > MAX_HELD
    }

    /// Whether a rule stopped stepping because the diagram's work was spent.
    pub fn cut(&self) -> bool {
        self.cut.get()
    }

    pub fn kind(&self, n: usize) -> Option<A> {
        self.tree.nodes[n].kind()
    }

    /// Whether `n` is named `name` and stands for a point of type `t`: the first point it
    /// shows, else the one the walk stood on (built-in `balance1`: boxes made outside any
    /// `forEach` that show children take the font a constraint for `ptType="node"` sets).
    fn matches(&self, n: usize, name: &Option<String>, t: &ElementType) -> bool {
        let node = &self.tree.nodes[n];
        let point = node.shown.first().map_or(node.point, |(p, _)| *p);
        self.model.is(point, t) && name.as_ref().is_none_or(|want| *want == node.name)
    }

    fn descendants(&self, n: usize, out: &mut Vec<usize>) {
        for c in &self.tree.nodes[n].children {
            out.push(*c);
            self.descendants(*c, out);
        }
    }

    /// The nodes a constraint written on `owner` for `rel` reaches.
    fn targets(&self, owner: usize, rel: &R, name: &Option<String>, t: &ElementType) -> Vec<usize> {
        self.charge(1);
        if self.given_up() {
            return Vec::new();
        }
        let compared = name.as_deref().map_or(1, name_cost);
        match rel {
            R::SelfValue => vec![owner],
            R::Ch => {
                self.charge(
                    self.tree.nodes[owner]
                        .children
                        .len()
                        .saturating_mul(compared),
                );
                self.tree.nodes[owner]
                    .children
                    .iter()
                    .copied()
                    .filter(|c| self.matches(*c, name, t))
                    .collect()
            }
            R::Des => {
                let mut all = Vec::new();
                self.descendants(owner, &mut all);
                self.charge(all.len().saturating_mul(compared));
                all.retain(|c| self.matches(*c, name, t));
                all
            }
            R::Unknown(_) => Vec::new(),
        }
    }

    /// A value of `n` as constraints read it: the values its owner holds so far, or what
    /// the lists gave `n`.
    fn read(&self, n: usize, k: &C, owner: usize, own: &HashMap<C, f64>) -> Option<f64> {
        if n == owner {
            return own.get(k).copied();
        }
        if (*k == C::W || *k == C::H)
            && super::tx::unbounded(self, n, k)
            && !self.tree.nodes[n].children.is_empty()
        {
            let size = if *k == C::W {
                self.st[n].w
            } else {
                self.st[n].h
            };
            if size > 0.0 {
                return Some(size);
            }
        }
        // A bound a list writes against another node's height reads it as the list wrote it,
        // before the bound the node's own constraints put on its box (built-in `process3`: the
        // shape behind a heading is held to 1.5 times the height its list gave the heading,
        // not to 1.5 times the 0.4 of its width its box is held to).
        let bounded = || {
            let list = &self.tree.nodes[n].constraints;
            self.scan(list.len());
            list.iter()
                .any(|c| c.kind == C::H && c.op == BoolOperator::Lte && c.for_ == R::SelfValue)
        };
        if *k == C::H
            && self.listed_read.get()
            && bounded()
            && let Some(x) = self.st[n].assigned.get(k)
        {
            return Some(self.st[n].ruled.get(k).copied().unwrap_or(*x) * self.st[n].scale.1);
        }
        let v = self.values(n);
        v.get(k).copied().or_else(|| edge(&v, k))
    }

    /// The value constraint `c` written on `owner` gives, `own` holding the values `owner`
    /// has so far, and whether it was read from a node no point made.
    fn evaluate(&self, owner: usize, c: &Constr, own: &HashMap<C, f64>) -> Option<f64> {
        self.evaluate_at(owner, c, own, 0).map(|(v, _)| v)
    }

    fn evaluate_at(
        &self,
        owner: usize,
        c: &Constr,
        own: &HashMap<C, f64>,
        depth: usize,
    ) -> Option<(f64, bool)> {
        if c.ref_kind != C::None {
            let source = self
                .targets(owner, &c.ref_for, &c.ref_for_name, &c.ref_pt_type)
                .first()
                .copied();
            let (r, virtual_) = match source {
                Some(source) => (
                    self.read(source, &c.ref_kind, owner, own)
                        .or_else(|| unconstrained(&c.ref_kind, own))?,
                    false,
                ),
                // A name no node of the walk took is still read through the constraints the
                // owner writes for it (measurement `choose-5`: a space between nodes that
                // `step` left out still sets the snake's `sp`).
                None => (self.declared(owner, c, own, depth)?, true),
            };
            return Some((
                c.fact.unwrap_or(1.0) * convert(r, &c.ref_kind, &c.kind),
                virtual_,
            ));
        }
        // A value the constraint does not write is 0 (`CT_Constraint@val` defaults to 0;
        // built-in `textcardshortline`: `<constr type="lMarg"/>` sets no margin), except
        // that an `op="equ"` without one only ties its targets into a group.
        let v = match c.val {
            Some(v) => v,
            None if c.op == BoolOperator::Equ || c.unbounded => return None,
            None => 0.0,
        };
        Some((from_number(v, &c.kind), false))
    }

    /// The value the list of `owner` declares for `c`'s reference when no node carries it.
    fn declared(
        &self,
        owner: usize,
        c: &Constr,
        own: &HashMap<C, f64>,
        depth: usize,
    ) -> Option<f64> {
        if depth > 8 || c.ref_for == R::SelfValue {
            return None;
        }
        let list = &self.tree.nodes[owner].constraints;
        let compared = c.ref_for_name.as_deref().map_or(1, name_cost);
        self.charge(list.len().saturating_mul(compared));
        if self.given_up() {
            return None;
        }
        let d = list.iter().rev().find(|d| {
            d.kind == c.ref_kind && d.for_ == c.ref_for && d.for_name == c.ref_for_name
        })?;
        self.evaluate_at(owner, d, own, depth + 1).map(|(v, _)| v)
    }

    /// The smallest value `n`'s own `lte` constraints on `k` allow, from the values it holds.
    pub fn own_upper(&self, n: usize, k: &C) -> Option<f64> {
        let mut view = self.values(n);
        let s = &self.st[n];
        if s.w > 0.0 || s.h > 0.0 {
            view.entry(C::W).or_insert(s.w);
            view.entry(C::H).or_insert(s.h);
        }
        self.tree.nodes[n]
            .constraints
            .iter()
            .filter(|c| c.for_ == R::SelfValue && c.kind == *k && c.op == BoolOperator::Lte)
            .filter_map(|c| self.evaluate(n, c, &view))
            .reduce(f64::min)
    }

    /// A value of `n`: what its ancestors' lists gave it, scaled, then its own list, then
    /// clamped to its bounds.
    pub fn values(&self, n: usize) -> HashMap<C, f64> {
        self.values_with(n, &[])
    }

    /// [`Engine::values`] with `overrides` set before its own list is evaluated.
    pub fn values_with(&self, n: usize, overrides: &[(C, f64)]) -> HashMap<C, f64> {
        self.charge(1 + self.tree.nodes[n].constraints.len());
        if self.given_up() {
            return HashMap::new();
        }
        let s = &self.st[n];
        self.weigh(s.values());
        let parent = self.tree.nodes[n].parent;
        let mut v: HashMap<C, f64> = s
            .assigned
            .iter()
            .map(|(k, x)| (k, s.ruled.get(k).unwrap_or(x)))
            .chain(s.ruled.iter().filter(|(k, _)| !s.assigned.contains_key(*k)))
            .map(|(k, x)| {
                // A value a list wrote for a node below its children follows the search of
                // the node whose list wrote it.
                let (sx, sy, sp) = match s.by.get(k) {
                    Some(w) if Some(*w) != parent && self.kind(*w) == Some(A::Lin) => {
                        let (wx, wy, wp) = self.st[*w].child_scale;
                        (wx * s.scale.0, wy, wp * s.space_scale)
                    }
                    _ => (s.scale.0, s.scale.1, s.space_scale),
                };
                let f = match k {
                    C::W => sx,
                    C::H => s.scale.1,
                    k if spacing(k) => sp,
                    _ => 1.0,
                };
                let _ = sy;
                (k.clone(), x * f)
            })
            .collect();
        if !s.refs.is_empty() && self.depth.get() < 8 && !self.refs_spent() {
            self.depth.set(self.depth.get() + 1);
            for (k, (owner, i)) in &s.refs {
                let c = &self.tree.nodes[*owner].constraints[*i];
                let mut own = self.values(*owner);
                if self.st[*owner].w > 0.0 || self.st[*owner].h > 0.0 {
                    own.insert(C::W, self.st[*owner].w);
                    own.insert(C::H, self.st[*owner].h);
                }
                if let Some(x) = self.evaluate(*owner, c, &own) {
                    v.insert(k.clone(), x);
                }
            }
            self.depth.set(self.depth.get() - 1);
        }
        for (k, x) in overrides {
            v.insert(k.clone(), *x);
        }
        // What the node's own constraints read: its values, and its laid-out box for a width
        // or height no list gave it.
        let mut view = v.clone();
        if s.w > 0.0 || s.h > 0.0 {
            view.entry(C::W).or_insert(s.w);
            view.entry(C::H).or_insert(s.h);
        }
        for c in &self.tree.nodes[n].constraints {
            if c.for_ != R::SelfValue
                || c.kind == C::None
                || overrides.iter().any(|(k, _)| *k == c.kind)
            {
                continue;
            }
            // A value an ancestor's list gives stands over the node's own (built-in
            // `hlist1`: the items' own 65 pt follows the heading's fitted 31 pt and the
            // heading's own `h` of 0 the 0.8 of its font its column gives it).
            if s.assigned.contains_key(&c.kind) {
                // A bound it writes against a size of its own binds once that size is laid
                // out (built-in `hlist1`: a heading held to 0.4 of its width).
                let bounds = matches!(c.op, BoolOperator::Gte | BoolOperator::Lte)
                    && (c.ref_for != R::SelfValue || view.contains_key(&c.ref_kind));
                if !bounds {
                    continue;
                }
            }
            if let Some((mut x, virtual_)) = self.evaluate_at(n, c, &view, 0) {
                // A spacing read from a node no point made shrinks with the nodes the
                // search scales, as a real one would.
                if virtual_ && spacing(&c.kind) {
                    x *= s.space_scale;
                }
                // A length the search scales, taken from one of the node's own lengths it
                // leaves alone, is scaled with its axis: a vertical `lin`'s arrow as tall as
                // its width shrinks with the flow (measurement `lin-fromT`).
                let axis = |k: &C| match k {
                    C::W => Some(s.scale.0),
                    C::H => Some(s.scale.1),
                    _ => None,
                };
                if c.ref_for == R::SelfValue
                    && let (Some(to), Some(from)) = (axis(&c.kind), axis(&c.ref_kind))
                    && from == 1.0
                {
                    x *= to;
                }
                // A length taken from a user length a list gave as a value, which the search
                // does not scale, is scaled with its axis too: a text node 0.1 of a `userW` and
                // its sibling in a flow from the left both shrink with the flow (measured in
                // PowerPoint 16.114, `readings-fitx2` `over-pair-fromL`). A user length read by
                // reference from a laid-out box is scaled already.
                if c.ref_for == R::SelfValue
                    && user_variable(&c.ref_kind)
                    && !s.refs.contains_key(&c.ref_kind)
                    && let Some(to) = axis(&c.kind)
                {
                    x *= to;
                }
                bound(&mut v, c, x);
                bound(&mut view, c, x);
            }
        }
        for (k, x) in &s.fixed {
            v.insert(k.clone(), *x);
        }
        for (k, lo) in &s.lower {
            if let Some(x) = v.get_mut(k) {
                *x = x.max(*lo);
            }
        }
        for (k, hi) in &s.upper {
            if let Some(x) = v.get_mut(k) {
                *x = x.min(*hi);
            }
        }
        v
    }

    /// Evaluates the list of `owner`, laid out `w` by `h`, into its children and
    /// descendants.
    fn resolve(&mut self, owner: usize, w: f64, h: f64) {
        if self.ended() {
            return;
        }
        let mut own = self.values(owner);
        own.insert(C::W, w);
        own.insert(C::H, h);
        let tree = self.tree;
        let list = &tree.nodes[owner].constraints;
        // A constraint may read a value the list sets after it (measurement `hier-two-roots`:
        // a `sibSp` from the boxes' width, written before that width), so the list is
        // evaluated twice and the second reading stands.
        for pass in 0..2 {
            // The node's own values that read what the list gave its children are worked out
            // again for the second reading (built-in `arrow2`: `userA` from a child's height).
            if pass == 1 {
                own = self.values(owner);
                own.insert(C::W, w);
                own.insert(C::H, h);
            }
            for (i, c) in list.iter().enumerate() {
                if c.for_ == R::SelfValue || c.kind == C::None {
                    continue;
                }
                if self.given_up() {
                    return;
                }
                if c.unbounded && matches!(c.kind, C::W | C::H) {
                    for t in self.targets(owner, &c.for_, &c.for_name, &c.pt_type) {
                        let open = &mut self.st[t].open;
                        if c.kind == C::W {
                            open.0 = true;
                        } else {
                            open.1 = true;
                        }
                    }
                    continue;
                }
                self.listed_read
                    .set(matches!(c.op, BoolOperator::Lte | BoolOperator::Gte));
                let evaluated = self.evaluate(owner, c, &own);
                self.listed_read.set(false);
                if c.op == BoolOperator::Equ && c.kind == C::H {
                    self.ties_heights.set(true);
                }
                let Some(x) = evaluated else {
                    // An `op="equ"` without a value still ties its targets into one group.
                    if c.op == BoolOperator::Equ {
                        for t in self.targets(owner, &c.for_, &c.for_name, &c.pt_type) {
                            self.st[t].groups.insert(c.kind.clone(), (owner, i));
                            self.count_values(t);
                        }
                    }
                    continue;
                };
                // An `op="equ"` that reads the same constraint of another node joins that node's
                // group (built-in `opposingideas`: the second child text takes the first's size).
                let joined = (c.op == BoolOperator::Equ && c.ref_kind == c.kind)
                    .then(|| {
                        self.targets(owner, &c.ref_for, &c.ref_for_name, &c.ref_pt_type)
                            .first()
                            .and_then(|r| self.st[*r].groups.get(&c.kind).copied())
                    })
                    .flatten();
                let lte_source = (c.op == BoolOperator::Lte
                    && c.ref_kind == c.kind
                    && unit(&c.kind) == Unit::Font)
                    .then(|| {
                        self.targets(owner, &c.ref_for, &c.ref_for_name, &c.ref_pt_type)
                            .first()
                            .copied()
                    })
                    .flatten();
                let ref_source = (c.op == BoolOperator::Gte
                    && matches!((&c.kind, &c.ref_kind), (C::W, C::H) | (C::H, C::W)))
                .then(|| {
                    self.targets(owner, &c.ref_for, &c.ref_for_name, &c.ref_pt_type)
                        .first()
                        .copied()
                })
                .flatten();
                for t in self.targets(owner, &c.for_, &c.for_name, &c.pt_type) {
                    self.scan(self.st[t].shaped.len());
                    let s = &mut self.st[t];
                    if ref_source == Some(t) {
                        let shaped = (c.kind.clone(), c.ref_kind.clone(), c.fact.unwrap_or(1.0));
                        if !s.shaped.contains(&shaped) {
                            s.shaped.push(shaped);
                        }
                    }
                    if c.op == BoolOperator::None
                        && ((c.ref_kind == C::H && c.ref_for != R::SelfValue && c.kind == C::UserH)
                            || (spacing(&c.ref_kind) && user_variable(&c.kind)))
                    {
                        s.refs.insert(c.kind.clone(), (owner, i));
                    } else {
                        s.refs.remove(&c.kind);
                    }
                    if !matches!(c.op, BoolOperator::Gte | BoolOperator::Lte)
                        || !s.assigned.contains_key(&c.kind)
                    {
                        s.by.insert(c.kind.clone(), owner);
                    }
                    bound(&mut s.assigned, c, x);
                    match c.op {
                        BoolOperator::Gte => {
                            s.lower.insert(c.kind.clone(), x);
                        }
                        BoolOperator::Lte => {
                            s.upper.insert(c.kind.clone(), x);
                            if let Some(r) = lte_source {
                                s.caps.insert(c.kind.clone(), (r, c.fact.unwrap_or(1.0)));
                            }
                        }
                        BoolOperator::Equ => {
                            s.groups
                                .insert(c.kind.clone(), joined.unwrap_or((owner, i)));
                        }
                        BoolOperator::None if unit(&c.kind) == Unit::Font => {
                            s.groups.insert(c.kind.clone(), (owner, i));
                        }
                        _ => {}
                    }
                    self.count_values(t);
                }
            }
        }
        for r in &tree.nodes[owner].rules {
            if self.given_up() {
                return;
            }
            for t in self.targets(owner, &r.for_, &r.for_name, &r.pt_type) {
                let current = self.values(t).get(&r.kind).copied();
                if let Some(target) = rule_target(r, current) {
                    let f = self.st[t].floor.entry(r.kind.clone()).or_insert(target);
                    *f = f.min(target);
                    self.count_values(t);
                }
            }
        }
    }

    /// Whether `n` takes its size from what it holds rather than from its constraints.
    pub fn auto_sized(&self, n: usize) -> bool {
        // The root's box is the frame.
        if self.tree.nodes[n].parent.is_none() {
            return false;
        }
        match self.kind(n) {
            Some(A::HierRoot | A::HierChild) => {
                let v = self.values(n);
                !(v.contains_key(&C::W) && v.contains_key(&C::H))
            }
            // A composite given one side takes its owner's other side (`balance1`: the
            // parents' row given only a height spans the scale's width).
            Some(A::Composite) => {
                let v = self.values(n);
                !(v.contains_key(&C::W) || v.contains_key(&C::H))
            }
            _ => false,
        }
    }

    /// The size of child `c` of a node `pw` by `ph` before it is placed.
    pub fn size_of(&self, c: usize, pw: f64, ph: f64) -> (f64, f64) {
        let (w, h) = self.own_size_of(c, pw, ph);
        (w, self.equal_height(c, h))
    }

    /// The height of `c`, grown to `h`, taken up to the tallest of the text nodes its `op="equ"`
    /// on `h` ties it to, each grown in its own box (built-in `hlist1`: the items' boxes of all
    /// columns stand as tall as the tallest).
    fn equal_height(&self, c: usize, h: f64) -> f64 {
        if !self.equalising.get()
            || self.kind(c) != Some(A::Tx)
            || !super::tx::unbounded(self, c, &C::H)
        {
            return h;
        }
        let Some(group) = self.st[c].groups.get(&C::H).copied() else {
            return h;
        };
        // The tallest of a group is found once while the children are sized again.
        if let Some(tallest) = self.tallest.borrow().get(&group) {
            return h.max(*tallest);
        }
        if self.spent() {
            return h;
        }
        self.charge(self.tree.nodes.len());
        let members: Vec<usize> = (0..self.tree.nodes.len())
            .filter(|m| {
                self.kind(*m) == Some(A::Tx)
                    && self.st[*m].groups.get(&C::H) == Some(&group)
                    && super::tx::unbounded(self, *m, &C::H)
            })
            .collect();
        // A group past the bound is left to each node's own text.
        if members.len() > MAX_TIED_HEIGHTS {
            self.cut.set(true);
            self.tallest.borrow_mut().insert(group, 0.0);
            return h;
        }
        let mut tallest: f64 = 0.0;
        for m in members {
            if self.spent() {
                break;
            }
            // A node whose list has not been evaluated yet has no height of its own to
            // compare.
            if let Some((_, mh)) = self.member_box(m) {
                tallest = tallest.max(mh);
            }
        }
        self.tallest.borrow_mut().insert(group, tallest);
        h.max(tallest)
    }

    /// The box the constraints give `n` before it grows, worked down from the laid-out box
    /// of its first ancestor that has one.
    fn box_of(&self, n: usize, depth: usize) -> Option<(f64, f64)> {
        self.charge(1);
        if depth > 16 {
            return None;
        }
        let Some(parent) = self.tree.nodes[n].parent else {
            let s = &self.st[n];
            return (s.w > 0.0 && s.h > 0.0).then_some((s.w, s.h));
        };
        let (pw, ph) = self.box_of(parent, depth + 1)?;
        Some(self.own_size_of(n, pw, ph))
    }

    /// The box of the text node `m` grown to its text, its height read from the list that
    /// gives it one even when that list has not been evaluated for it yet.
    fn member_box(&self, m: usize) -> Option<(f64, f64)> {
        self.charge(1);
        let parent = self.tree.nodes[m].parent?;
        let (pw, ph) = self.box_of(parent, 0)?;
        let declared = if self.values(m).contains_key(&C::H) {
            None
        } else {
            Some(self.declared_height(m, 0)?)
        };
        Some(self.own_size_with(m, pw, ph, declared))
    }

    /// The height the list of an ancestor of `m` writes for it.
    fn declared_height(&self, m: usize, depth: usize) -> Option<f64> {
        let mut out = None;
        let mut owner = self.tree.nodes[m].parent;
        let mut chain = Vec::new();
        while let Some(o) = owner {
            chain.push(o);
            owner = self.tree.nodes[o].parent;
        }
        for o in chain.into_iter().rev() {
            self.charge(1 + self.tree.nodes[o].constraints.len());
            for c in &self.tree.nodes[o].constraints {
                if self.given_up() {
                    return out;
                }
                if c.kind != C::H
                    || c.for_ == R::SelfValue
                    || c.op != BoolOperator::None
                    || !self
                        .targets(o, &c.for_, &c.for_name, &c.pt_type)
                        .contains(&m)
                {
                    continue;
                }
                let (w, h) = if depth > 8 {
                    return out;
                } else {
                    self.box_of(o, depth + 1).unwrap_or((0.0, 0.0))
                };
                let mut own = self.values(o);
                own.insert(C::W, w);
                own.insert(C::H, h);
                if let Some(x) = self.evaluate(o, c, &own) {
                    out = Some(x);
                }
            }
        }
        out
    }

    fn own_size_of(&self, c: usize, pw: f64, ph: f64) -> (f64, f64) {
        self.own_size_with(c, pw, ph, None)
    }

    /// [`Engine::own_size_of`] with `declared` as the height when the lists evaluated so far
    /// gave `c` none.
    fn own_size_with(&self, c: usize, pw: f64, ph: f64, declared: Option<f64>) -> (f64, f64) {
        // A node whose algorithm lays out children it does not have takes no room
        // (built-in `equation2`: the row of equation terms is empty for one point and the
        // last node stands alone in the middle).
        let lays_out = matches!(
            self.kind(c),
            Some(A::Lin | A::Snake | A::Cycle | A::HierChild | A::HierRoot | A::Pyra)
        );
        // A node that lays out nothing but spaces takes no room either (built-in
        // `accentedpicture`: a row holding only a space does not hold the picture off the
        // middle of its composite).
        if lays_out && self.holds_only_spaces(c) {
            return (0.0, 0.0);
        }
        let v = self.values(c);
        // A space in a flow takes no room unless its constraints give it some; elsewhere it
        // fills its owner's box like any other child (`balance1`: `dummyMaxCanvas` in a
        // composite; `hexagoncluster`: an accent hexagon under an `sp`).
        let in_flow = self.tree.nodes[c].parent.is_some_and(|p| {
            matches!(
                self.kind(p),
                Some(A::Lin | A::Snake | A::HierChild | A::HierRoot | A::Cycle)
            )
        });
        // A space that draws a shape (built-in `linedlist`: the rules between items) is
        // sized like any other node.
        let draws = self.tree.nodes[c]
            .shape
            .as_ref()
            .is_some_and(|s| s.preset.is_some() && !s.hide_geom);
        let space = self.kind(c) == Some(A::Sp) && in_flow && !draws;
        // A child no constraint sizes takes its parent's box, shrunk with the others when
        // the search scales them (built-in `hierarchy4`: a row of second-level columns as
        // tall as the column holding it shrinks with the heading above it).
        let (sx, sy) = self.st[c].scale;
        let w = v
            .get(&C::W)
            .copied()
            .unwrap_or(if space { 0.0 } else { pw * sx });
        // A text node in a flow that no constraint gives a height starts 100 mm tall and grows from there
        // (measurement `testing/powerpoint-probes/smartart-algorithms`, `readings-grow`).
        let own_h = if self.kind(c) == Some(A::Tx) && in_flow {
            TEXT_HEIGHT * sy
        } else {
            ph * sy
        };
        let h = v
            .get(&C::H)
            .copied()
            .or(declared)
            .unwrap_or(if space { 0.0 } else { own_h });
        // A space may be negative: the next node in the flow overlaps the one before
        // (built-in `list1`: the items' box starts 0.41 of the heading's font size above the
        // heading's foot).
        let (mut w, mut h) = if self.kind(c) == Some(A::Sp) {
            (w, h)
        } else {
            (w.max(0.0), h.max(0.0))
        };
        if let Some((horizontal, room)) = self.st[c].clamp {
            if horizontal {
                h = h.min(room);
            } else {
                w = w.min(room);
            }
        }
        // A length held at least a factor of the node's other side that its room cannot
        // reach lowers the other side instead (built-in `circularpicturecallout`: a width of at
        // least twice the height, in a frame less than twice as wide as tall, takes the height
        // down to half the width).
        self.scan(self.st[c].shaped.len());
        for (kind, read, fact) in &self.st[c].shaped {
            if *fact <= 0.0 {
                continue;
            }
            match (kind, read) {
                (C::W, C::H) => {
                    let room = pw * sx;
                    if room > 0.0 && w > room {
                        w = room;
                    }
                    if w > 0.0 && w < fact * h {
                        h = w / fact;
                    }
                }
                (C::H, C::W) => {
                    let room = ph * sy;
                    if room > 0.0 && h > room {
                        h = room;
                    }
                    if h > 0.0 && h < fact * w {
                        w = h / fact;
                    }
                }
                _ => {}
            }
        }
        // A composite with `ar` takes the largest box of that aspect as its own size
        // (built-in `bendingpicturecaption`: the pictures' cells stand 1.31 wide for 1 tall
        // and the row's spacing is still a tenth of the width the constraints gave them).
        let (w, h) = self.aspect_box(c, w, h);
        // A text node grows at the size the search has not scaled, and the search then scales
        // what it grew to: the node's text keeps its size and need not fit the scaled box
        // (measured in PowerPoint 16.114: a node that must grow past its frame is drawn as tall
        // as the frame, its text at the size it was set, `smartart-algorithms` readings-consts
        // `growcap-*`).
        if sx > 0.0 && sy > 0.0 && (sx < 1.0 || sy < 1.0) && self.kind(c) == Some(A::Tx) {
            let (gw, gh) = super::tx::grown_box(self, c, w / sx, h / sy);
            return (gw * sx, gh * sy);
        }
        super::tx::grown_box(self, c, w, h)
    }

    /// Sets the scale of the children of `n`, and of everything under a child that sizes
    /// itself from what it holds: the nodes placed with them. A child with a box of its own
    /// lays its children out later in the scaled box.
    pub fn scale_under(&mut self, n: usize, sx: f64, sy: f64, space: f64) {
        self.st[n].space_scale = space;
        self.st[n].child_scale = (sx, sy, space);
        let tree = self.tree;
        for &c in &tree.nodes[n].children {
            if self.ended() {
                return;
            }
            self.st[c].scale = (sx, sy);
            self.st[c].space_scale = space;
            if self.auto_sized(c) {
                self.scale_under(c, sx, sy, space);
            }
        }
    }

    /// A spacing constraint of `n` as the search has scaled it. Once the children are
    /// fitted, one read from a child's width or height reads the size that child was laid
    /// out at, while the search reads the scaled constraint (built-in
    /// `bendingpicturecaption`: rows of picture cells 1.31 wide for 1 tall stand a tenth of
    /// the cells' width apart, the width their aspect leaves them).
    pub fn space(&self, n: usize, k: C) -> f64 {
        let own = self.laid_space.get().then_some(()).and_then(|()| {
            self.tree.nodes[n].constraints.iter().rev().find(|c| {
                c.kind == k
                    && c.for_ == R::SelfValue
                    && c.ref_for == R::Ch
                    && matches!(c.ref_kind, C::W | C::H)
            })
        });
        if let Some(c) = own
            && let Some(child) = self
                .targets(n, &c.ref_for, &c.ref_for_name, &c.ref_pt_type)
                .into_iter()
                .find(|t| self.st[*t].w > 0.0 || self.st[*t].h > 0.0)
        {
            let size = if c.ref_kind == C::W {
                self.st[child].w
            } else {
                self.st[child].h
            };
            return c.fact.unwrap_or(1.0) * size;
        }
        self.values(n).get(&k).copied().unwrap_or(0.0)
    }

    /// Lays out `n` in a box `w` by `h` (the root at the frame), and everything under it.
    pub fn lay_out(&mut self, n: usize, w: f64, h: f64) {
        self.charge(1);
        if self.given_up() {
            return;
        }
        self.st[n].w = w;
        self.st[n].h = h;
        if self.auto_sized(n) {
            self.resize(n, w, h);
            self.arrange(n, w, h);
        } else {
            self.lay_fixed(n, w, h);
        }
        self.finish(n);
    }

    /// The box a node `w` by `h` lays its children out in: a composite with `ar` set takes
    /// the largest box of that width over height inside it (measurement `composite-ar-wide`,
    /// `balance1`: `ar="1"` in a 3 to 2 frame
    /// lays the scale out on a square).
    fn aspect_box(&self, n: usize, w: f64, h: f64) -> (f64, f64) {
        let ar = match self.kind(n) {
            Some(A::Composite) => number(self, n, ParameterId::Ar, 0.0).abs(),
            _ => 0.0,
        };
        if ar > EPS && w > 0.0 && h > 0.0 {
            let bw = w.min(h * ar);
            (bw, bw / ar)
        } else {
            (w, h)
        }
    }

    /// Resolves the list of a node whose box is `w` by `h`, sizes its children and fits them
    /// in its box, centred in it when its aspect box is smaller.
    fn lay_fixed(&mut self, n: usize, w: f64, h: f64) {
        if self.ended() {
            return;
        }
        let (bw, bh) = self.aspect_box(n, w, h);
        self.resize(n, bw, bh);
        self.fit(n, bw, bh);
        let (dx, dy) = ((w - bw) / 2.0, (h - bh) / 2.0);
        if dx != 0.0 || dy != 0.0 {
            let tree = self.tree;
            for c in &tree.nodes[n].children {
                self.st[*c].x += dx;
                self.st[*c].y += dy;
            }
        }
    }

    /// Lays out the children of `n` that size themselves from their constraints, now that
    /// the children's boxes are final.
    fn finish(&mut self, n: usize) {
        if self.ended() {
            return;
        }
        // Text nodes tied on their height stand as tall as the tallest of them, so the lists
        // that size them are all evaluated before any is laid out.
        let tied = !self.equalising.get() && !self.spent() && self.holds_equal_heights(n);
        if tied {
            self.resolve_below(n);
            self.tallest.borrow_mut().clear();
            self.equalising.set(true);
        }
        self.finish_children(n);
        if tied {
            self.equalising.set(false);
        }
    }

    /// Evaluates the list of every node under `n` that has one and a box of its own.
    fn resolve_below(&mut self, n: usize) {
        let tree = self.tree;
        for &c in &tree.nodes[n].children {
            if self.ended() {
                return;
            }
            if self.auto_sized(c) || self.tree.nodes[c].children.is_empty() {
                continue;
            }
            let (w, h) = (self.st[c].w, self.st[c].h);
            if w > 0.0 || h > 0.0 {
                self.resolve(c, w, h);
            }
            self.resolve_below(c);
        }
    }

    fn finish_children(&mut self, n: usize) {
        let tree = self.tree;
        for &c in &tree.nodes[n].children {
            if self.ended() {
                return;
            }
            if self.auto_sized(c) {
                self.finish(c);
            } else {
                let (w, h) = (self.st[c].w, self.st[c].h);
                self.lay_fixed(c, w, h);
                self.finish(c);
            }
        }
    }

    /// Places the children of `n` once, sizing each first; true when the algorithm placed
    /// them all, and once the layout has ended. A child that sizes itself is laid out first,
    /// bottom up.
    pub fn arrange(&mut self, n: usize, w: f64, h: f64) -> bool {
        if self.ended() {
            return true;
        }
        self.size_children(n, w, h);
        // Text nodes `op="equ"` ties on their height stand as tall as the tallest, which is
        // known once every one of them has been sized: the children are sized again with that
        // (built-in `hlist1`: the items' boxes of all columns).
        if !self.equalising.get() && !self.spent() && self.holds_equal_heights(n) {
            self.tallest.borrow_mut().clear();
            self.equalising.set(true);
            self.size_children(n, w, h);
            self.equalising.set(false);
        }
        let ok = super::place::place(self, n, w, h);
        if self.auto_sized(n) {
            let (bw, bh) = self.normalise(n);
            self.st[n].w = bw;
            self.st[n].h = bh;
        }
        ok
    }

    /// Whether a text node under `n` that may grow has an `op="equ"` on its height tying it to
    /// another.
    fn holds_equal_heights(&self, n: usize) -> bool {
        if !self.ties_heights.get() {
            return false;
        }
        let mut all = Vec::new();
        self.descendants(n, &mut all);
        self.charge(all.len());
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        for d in all {
            if self.kind(d) != Some(A::Tx) || !super::tx::unbounded(self, d, &C::H) {
                continue;
            }
            if let Some(g) = self.st[d].groups.get(&C::H)
                && !seen.insert(*g)
            {
                return true;
            }
        }
        false
    }

    /// Sizes the children of `n` before they are placed. A child that sizes itself is laid
    /// out first, bottom up.
    fn size_children(&mut self, n: usize, w: f64, h: f64) {
        let tree = self.tree;
        let children = &tree.nodes[n].children;
        self.charge(1 + children.len());
        for c in children {
            if self.ended() {
                return;
            }
            if self.auto_sized(*c) {
                self.resolve(*c, 0.0, 0.0);
                self.arrange(*c, 0.0, 0.0);
                let (bw, bh) = self.normalise(*c);
                self.st[*c].w = bw;
                self.st[*c].h = bh;
            } else {
                let (mut cw, mut ch) = self.size_of(*c, w, h);
                // A composite its rule lets grow is as tall as what it holds (built-in
                // `hlist1`: the column holding a heading and its grown items), and a node a
                // constraint of `INF` sizes takes the size of what it holds (`list1`: the
                // heading row as tall as its heading).
                let grows =
                    self.kind(*c) == Some(A::Composite) && super::tx::unbounded(self, *c, &C::H);
                let (mut open_w, mut open_h) = self.st[*c].open;
                let holds = !self.tree.nodes[*c].children.is_empty();
                // A node whose own rule leaves a size to what it holds is as large as its
                // content there, and a `lin` takes the union of its box and its content
                // along the axis it does not shrink.
                let (mut union_w, mut union_h) = (false, false);
                if holds {
                    open_w |= super::tx::unbounded(self, *c, &C::W);
                    open_h |= super::tx::unbounded(self, *c, &C::H);
                    if self.kind(*c) == Some(A::Lin) {
                        let (fx, fy) = super::place::scalable(self, *c);
                        union_w = !fx;
                        union_h = !fy;
                    }
                }
                if holds && (grows || open_w || open_h || union_w || union_h) {
                    self.settle_open(*c, cw, ch);
                    self.resize(*c, cw, ch);
                    self.arrange(*c, cw, ch);
                    if let Some((x0, y0, x1, y1)) = self.extent(*c) {
                        if open_h {
                            ch = y1 - y0;
                        } else if grows || union_h {
                            ch = ch.max(y1);
                        }
                        if open_w {
                            cw = x1 - x0;
                        } else if union_w {
                            cw = cw.max(x1);
                        }
                    }
                }
                self.st[*c].w = cw;
                self.st[*c].h = ch;
                self.st[*c].x = 0.0;
                self.st[*c].y = 0.0;
                self.st[*c].rot = 0.0;
            }
        }
    }

    /// Lays out the children of `c` that leave a size to what they hold, so that a constraint
    /// reading that size finds the content's (`hierarchy4`: a text box at least as wide as
    /// the row of boxes beside it).
    fn settle_open(&mut self, c: usize, w: f64, h: f64) {
        let tree = self.tree;
        for &g in &tree.nodes[c].children {
            if self.ended() {
                return;
            }
            let ow = super::tx::unbounded(self, g, &C::W);
            let oh = super::tx::unbounded(self, g, &C::H);
            if (!ow && !oh) || self.tree.nodes[g].children.is_empty() || self.auto_sized(g) {
                continue;
            }
            let (gw, gh) = self.size_of(g, w, h);
            self.settle_open(g, gw, gh);
            self.resize(g, gw, gh);
            self.arrange(g, gw, gh);
            if let Some((x0, y0, x1, y1)) = self.extent(g) {
                if ow {
                    self.st[g].w = x1 - x0;
                }
                if oh {
                    self.st[g].h = y1 - y0;
                }
            }
        }
    }

    /// The box the children of `n` take, from its top left.
    pub fn extent(&self, n: usize) -> Option<(f64, f64, f64, f64)> {
        self.extent_of(n, false)
    }

    /// [`Engine::extent`], the room the spaces keep counted when `spaces` is set.
    fn extent_of(&self, n: usize, spaces: bool) -> Option<(f64, f64, f64, f64)> {
        self.charge(self.tree.nodes[n].children.len());
        let mut out: Option<(f64, f64, f64, f64)> = None;
        for c in &self.tree.nodes[n].children {
            if (self.kind(*c) == Some(A::Conn) && !self.in_flow(n))
                || (self.kind(*c) == Some(A::Sp) && !spaces)
            {
                continue;
            }
            let s = &self.st[*c];
            if s.w <= 0.0 && s.h <= 0.0 {
                continue;
            }
            let b = (s.x, s.y, s.x + s.w, s.y + s.h);
            out = Some(match out {
                None => b,
                Some(o) => (o.0.min(b.0), o.1.min(b.1), o.2.max(b.2), o.3.max(b.3)),
            });
        }
        out
    }

    /// Whether the algorithm of `n` places connector children in its flow.
    pub fn in_flow(&self, n: usize) -> bool {
        matches!(self.kind(n), Some(A::Lin | A::Snake))
    }

    /// Moves the children of a node that sizes itself so their box starts at its top left,
    /// and returns the box's size.
    fn normalise(&mut self, n: usize) -> (f64, f64) {
        let Some((x0, y0, x1, y1)) = self.extent(n) else {
            return (0.0, 0.0);
        };
        let tree = self.tree;
        for &c in &tree.nodes[n].children {
            self.st[c].x -= x0;
            self.st[c].y -= y0;
        }
        let horizontal = self.horizontal_flow(n);
        if let Some(c) = self.st[n].ch_centre.as_mut() {
            *c -= if horizontal { x0 } else { y0 };
        }
        if self.st[n].offset != 0.0 {
            self.st[n].offset -= match self.kind(n) {
                Some(A::HierChild) if self.horizontal_flow(n) => x0,
                _ => 0.0,
            };
        }
        (x1 - x0, y1 - y0)
    }

    fn horizontal_flow(&self, n: usize) -> bool {
        let p = self.tree.nodes[n].alg.as_ref();
        !matches!(
            p.and_then(|a| a.param(typecore_model::schema::dgm::ParameterId::LinDir)),
            Some("fromT" | "fromB")
        )
    }

    /// How far the children of `n` reach past its box `w` by `h`, along the axes asked for.
    fn overflow(&self, n: usize, w: f64, h: f64, on_x: bool, on_y: bool) -> f64 {
        let Some((x0, y0, x1, y1)) = self.extent(n) else {
            return 0.0;
        };
        let past = |used: f64, room: f64| (used - room).max(0.0);
        let x = if on_x { past(x1 - x0, w) } else { 0.0 };
        let y = if on_y { past(y1 - y0, h) } else { 0.0 };
        x + y
    }

    /// Whether the children of `n` fit its box `w` by `h`, the room its spaces keep counted
    /// (measurement `readings-rdes`: a column of a space and a box taller than the room scales
    /// both, though the box alone fits).
    pub fn within(&self, n: usize, w: f64, h: f64) -> bool {
        match self.extent_of(n, true) {
            None => true,
            Some((x0, y0, x1, y1)) => x1 - x0 <= w + EPS && y1 - y0 <= h + EPS,
        }
    }

    /// Places the children of `n` in its box `w` by `h`: whole when they fit, otherwise
    /// after its rules and then the shared search have shrunk them.
    fn fit(&mut self, n: usize, w: f64, h: f64) {
        if self.ended() {
            return;
        }
        match self.kind(n) {
            Some(A::Cycle) => {
                super::cycle::lay_out(self, n, w, h);
                return;
            }
            Some(A::Composite) => {
                super::composite::lay_out(self, n, w, h);
                return;
            }
            Some(A::Pyra) => {
                super::pyra::lay_out(self, n, w, h);
                return;
            }
            None | Some(A::Tx | A::Sp | A::Conn) => {
                self.arrange(n, w, h);
                return;
            }
            _ => {}
        }
        let (rw, rh) = (
            if super::tx::unbounded(self, n, &C::W) {
                f64::INFINITY
            } else {
                w
            },
            if super::tx::unbounded(self, n, &C::H) {
                f64::INFINITY
            } else {
                h
            },
        );
        // A text that fits no line holds the rules in play although the children fit the box.
        if self.arrange(n, w, h)
            && self.within(n, rw, rh)
            && (!self.has_font_rule(n) || self.texts_over(n) == 0)
        {
            self.search_past_text(n, w, h);
            self.place_finally(n, w, h);
            return;
        }
        if self.apply_rules(n, w, h) {
            self.search_past_text(n, w, h);
            self.place_finally(n, w, h);
            return;
        }
        let (fx, fy) = super::place::scalable(self, n);
        if !fx || !fy {
            super::lin::clamp_cross(self, n, w, h);
        }
        let s = super::search(|s| self.scale_probe(n, w, h, s));
        self.scale_axes(n, w, h, s);
        self.search_past_text(n, w, h);
        self.place_finally(n, w, h);
    }

    /// The axes the shared search scales the children of `n` along in its box `w` by `h`: an
    /// axis the flow does not scale, or one the node's own rule leaves open, never binds.
    fn scaled_axes(&self, n: usize, w: f64, h: f64) -> (bool, bool) {
        let (fx, fy) = super::place::scalable(self, n);
        let open_w = super::tx::unbounded(self, n, &C::W) || !w.is_finite();
        let open_h = super::tx::unbounded(self, n, &C::H) || !h.is_finite();
        (fx && !open_w, fy && !open_h)
    }

    /// Scales the children of `n` by `s` along the axes the search scales.
    fn scale_axes(&mut self, n: usize, w: f64, h: f64, s: f64) {
        let (fx, fy) = self.scaled_axes(n, w, h);
        let (sx, sy) = (if fx { s } else { 1.0 }, if fy { s } else { 1.0 });
        self.scale_under(n, sx, sy, s);
    }

    /// One probe of the shared search: whether the children of `n` scaled by `s` fit its box.
    fn scale_probe(&mut self, n: usize, w: f64, h: f64, s: f64) -> bool {
        let (fx, fy) = self.scaled_axes(n, w, h);
        self.scale_axes(n, w, h, s);
        self.arrange(n, w, h)
            && self.within(
                n,
                if fx { w } else { f64::INFINITY },
                if fy { h } else { f64::INFINITY },
            )
    }

    /// Once the children of `n` stand at the scale they were fitted at, a text node among them,
    /// or in a composite among them, that fits at no size its rules allow sends them through
    /// the shared search once more, from that scale down; its probes ask only whether the boxes
    /// fit, so they all pass and the children end at 1023/1024 of that scale (measured in
    /// PowerPoint 16.114, `smartart-algorithms`: a text node whose font fits at no size down to
    /// its rule, `readings-fit` `fit-org-o-10`; a node grown past its frame and scaled into it,
    /// `readings-consts` `growcap-*`; a node without rules, beside a node that fits, in a flow
    /// from the left and inside a composite, `readings-fitx` `over-*`), and once again when
    /// that text's own size rule ended short of it ([`Engine::text_passes`]).
    fn search_past_text(&mut self, n: usize, w: f64, h: f64) {
        if self.kind(n) != Some(A::Lin) {
            return;
        }
        for _ in 0..self.text_passes_under(n) {
            let (bx, by, bs) = self.st[n].child_scale;
            let (fx, fy) = self.scaled_axes(n, w, h);
            let set = |e: &mut Self, k: f64| {
                let (sx, sy) = (if fx { bx * k } else { bx }, if fy { by * k } else { by });
                e.scale_under(n, sx, sy, bs * k);
            };
            let k = super::search(|k| {
                set(self, k);
                self.arrange(n, w, h)
                    && self.within(
                        n,
                        if fx { w } else { f64::INFINITY },
                        if fy { h } else { f64::INFINITY },
                    )
            });
            set(self, k);
        }
    }

    /// How many more times the children of `n` go through the shared search for a text that
    /// fits at no size its rules allow: the most any text child, or text child of a composite
    /// child laid out in the box it holds, asks for ([`Engine::text_passes`]; measurement
    /// `readings-fitx`, `over-nested`: a text inside a composite of the flow leaves the flow
    /// 1023/1024 as tall as one directly in it).
    fn text_passes_under(&mut self, n: usize) -> usize {
        let tree = self.tree;
        let mut passes = 0;
        for &c in &tree.nodes[n].children {
            if self.ended() {
                return passes;
            }
            let asked = match self.kind(c) {
                Some(A::Tx) => self.text_passes(c),
                Some(A::Composite) if !self.auto_sized(c) => {
                    // The composite is laid out only to read its texts: what that lays out
                    // is put back, so the flow's own layout goes on as it stood.
                    let mut under = vec![c];
                    self.descendants(c, &mut under);
                    let values: usize = under.iter().map(|d| self.st[*d].values()).sum();
                    let aside = under.len() * size_of::<Laid>() + values * VALUE_BYTES;
                    self.weigh(aside / VALUE_BYTES + self.tallest.borrow().len());
                    self.hold(aside);
                    if self.given_up() {
                        return passes;
                    }
                    let saved: Vec<Laid> = under.iter().map(|d| self.st[*d].clone()).collect();
                    let tallest = self.tallest.borrow().clone();
                    let (w, h) = (self.st[c].w, self.st[c].h);
                    self.lay_fixed(c, w, h);
                    let texts: Vec<usize> = self.tree.nodes[c]
                        .children
                        .iter()
                        .copied()
                        .filter(|g| self.kind(*g) == Some(A::Tx))
                        .collect();
                    let asked = texts
                        .into_iter()
                        .map(|g| self.text_passes(g))
                        .max()
                        .unwrap_or(0);
                    for (d, mut laid) in under.into_iter().zip(saved) {
                        laid.counted = self.st[d].counted;
                        self.st[d] = laid;
                    }
                    self.held.set(self.held.get().saturating_sub(aside));
                    *self.tallest.borrow_mut() = tallest;
                    asked
                }
                _ => 0,
            };
            passes = passes.max(asked);
            if passes == 2 {
                break;
            }
        }
        passes
    }

    /// How many more times the text node `t`, its own list evaluated in the box it now holds,
    /// sends its flow through the shared search: none when its text fits at some size its rules
    /// allow, two when its own size rule ended short of the text
    /// ([`super::tx::sizes_by_rule`]), one otherwise.
    fn text_passes(&mut self, t: usize) -> usize {
        if self.tree.nodes[t].shown.is_empty() {
            return 0;
        }
        self.charge(TEXT_WORK);
        let (w, h) = (self.st[t].w, self.st[t].h);
        self.resolve(t, w, h);
        if super::tx::fits_at_floor(self, t) {
            0
        } else if super::tx::sizes_by_rule(self, t) {
            2
        } else {
            1
        }
    }

    /// Places the children of `n` as they stand once fitted, its spacing read from the
    /// sizes they were laid out at, and centres them.
    fn place_finally(&mut self, n: usize, w: f64, h: f64) {
        self.laid_space.set(true);
        self.arrange(n, w, h);
        self.laid_space.set(false);
        self.centre(n, w, h);
    }

    /// Moves each rule of `n` toward its target while the children overflow;
    /// true once they fit.
    fn apply_rules(&mut self, n: usize, w: f64, h: f64) -> bool {
        let tree = self.tree;
        for r in &tree.nodes[n].rules {
            if self.spent() || self.ended() {
                return false;
            }
            let targets = self.targets(n, &r.for_, &r.for_name, &r.pt_type);
            // A rule answers the overflow along its own axis: a width or a horizontal place
            // the row's width, a height or a vertical place its height, anything else both
            // (built-in `hlist1`: the columns' width rule leaves a column that is too tall
            // as it is, and the heading's font rule then lowers the text until it fits).
            let (on_x, on_y) = match r.kind {
                C::W | C::L | C::R | C::CtrX | C::LOff | C::ROff | C::CtrXOff | C::WOff => {
                    (true, false)
                }
                C::H | C::T | C::B | C::CtrY | C::TOff | C::BOff | C::CtrYOff | C::HOff => {
                    (false, true)
                }
                _ => (true, true),
            };
            let fits = |e: &mut Self| {
                e.arrange(n, w, h)
                    && e.within(
                        n,
                        if on_x { w } else { f64::INFINITY },
                        if on_y { h } else { f64::INFINITY },
                    )
            };
            let font = unit(&r.kind) == Unit::Font;
            let text_over = |e: &mut Self| if font { e.texts_over(n) } else { 0 };
            if fits(self) && text_over(self) == 0 {
                continue;
            }
            if font {
                // The text algorithm steps a font down a whole point at a time to the rule's
                // value; the constraints that read the
                // font follow it.
                let starts: Vec<(usize, f64)> = targets
                    .iter()
                    .filter_map(|t| Some((*t, self.values(*t).get(&r.kind).copied()?)))
                    .collect();
                let Some(top) = starts.iter().map(|(_, v)| *v).reduce(f64::max) else {
                    continue;
                };
                // Within the sizes a run may state, from the size the node holds.
                let top = top.clamp(1.0, 4000.0);
                let bottom = rule_target(r, Some(top)).unwrap_or(top).max(1.0);
                let mut size = top.floor();
                let mut fitted = false;
                let mut before: Option<f64> = None;
                let mut stalled = 0;
                // Each step lays the subtree out again, so the diagram's work budget ends
                // the stepping, and so do steps that leave the overflow as it was: the
                // font is not what the children's boxes depend on. A grown height keeps its
                // value over a few sizes (the search that sets it moves in steps), so a
                // run of them is waited out.
                while size >= bottom && !self.spent() && !self.given_up() {
                    for (t, _) in &starts {
                        self.st[*t].fixed.insert(r.kind.clone(), size);
                    }
                    self.resize(n, w, h);
                    let in_box = fits(self);
                    let words = text_over(self);
                    if in_box && words == 0 {
                        fitted = true;
                        break;
                    }
                    let over = self.overflow(n, w, h, on_x, on_y);
                    if words == 0 && before.is_some_and(|b| (b - over).abs() <= EPS) {
                        stalled += 1;
                        if stalled >= FONT_STALL {
                            break;
                        }
                    } else {
                        stalled = 0;
                    }
                    before = Some(over);
                    size -= 1.0;
                }
                if !fitted {
                    for (t, _) in &starts {
                        self.st[*t].fixed.remove(&r.kind);
                    }
                    self.resize(n, w, h);
                    continue;
                }
                if self.arrange(n, w, h) && self.within(n, w, h) && self.texts_over(n) == 0 {
                    return true;
                }
                continue;
            }
            let starts: Vec<(usize, f64, f64)> = targets
                .iter()
                .filter_map(|t| {
                    let v0 = self.values(*t).get(&r.kind).copied()?;
                    let to = rule_target(r, Some(v0))?;
                    Some((*t, v0, to))
                })
                .collect();
            if starts.is_empty() {
                continue;
            }
            let set = |e: &mut Self, k: f64| {
                for (t, v0, to) in &starts {
                    e.st[*t].ruled.insert(r.kind.clone(), to + k * (v0 - to));
                    e.st[*t].lower.remove(&r.kind);
                }
                e.resize(n, w, h);
            };
            let k = super::search(|k| {
                set(self, k);
                fits(self)
            });
            set(self, k);
            if self.arrange(n, w, h) && self.within(n, w, h) && self.texts_over(n) == 0 {
                return true;
            }
        }
        // The rules left a text that does not fit, but the children fit the box: the text
        // is sized by its own fit.
        self.arrange(n, w, h) && self.within(n, w, h)
    }

    /// Whether `n` has a rule that lowers a font size.
    fn has_font_rule(&self, n: usize) -> bool {
        let rules = &self.tree.nodes[n].rules;
        self.scan(rules.len());
        rules.iter().any(|r| unit(&r.kind) == Unit::Font)
    }

    /// How many text nodes under `n` do not fit their boxes as the children stand laid out
    /// at the sizes now held.
    fn texts_over(&mut self, n: usize) -> usize {
        if self.ended() {
            return 0;
        }
        self.finish(n);
        let mut all = Vec::new();
        self.descendants(n, &mut all);
        all.retain(|d| self.kind(*d) == Some(A::Tx) && !self.tree.nodes[*d].shown.is_empty());
        // Measuring a text node takes more than touching one.
        self.charge(all.len() * TEXT_WORK);
        all.into_iter()
            .filter(|d| !super::tx::fits_now(self, *d))
            .count()
    }

    /// Lays the text nodes of the connector `c` out again once its line is routed: they size
    /// from the constraints that read `connDist`, the distance between the line's two points
    /// (measurement, built-in `bprocess3`: a `connectorText` 0.05 of it wide), and the
    /// connector centres them in its box.
    pub(crate) fn relay_text(&mut self, c: usize, dist: f64) {
        self.st[c].fixed.insert(C::ConnDist, dist);
        let (w, h) = (self.st[c].w, self.st[c].h);
        self.resolve(c, w, h);
        let tree = self.tree;
        for &t in &tree.nodes[c].children {
            if self.ended() {
                return;
            }
            if self.kind(t) != Some(A::Tx) {
                continue;
            }
            let (tw, th) = self.size_of(t, w, h);
            let s = &mut self.st[t];
            s.w = tw;
            s.h = th;
            s.unscaled = (tw, th);
            s.x = (w - tw) / 2.0;
            s.y = (h - th) / 2.0;
        }
    }

    /// Evaluates the list of `n` again for its box `w` by `h` and sizes its children: what
    /// a rule moved feeds the constraints that read it.
    fn resize(&mut self, n: usize, w: f64, h: f64) {
        self.resolve(n, w, h);
        let tree = self.tree;
        for &c in &tree.nodes[n].children {
            if self.ended() {
                return;
            }
            let (cw, ch) = self.size_of(c, w, h);
            self.st[c].unscaled = (cw, ch);
        }
    }

    /// Centres the box of the children of `n`, spaces included, in its own box (the driver
    /// offsets the placed block; measurement `readings-rdes`: a space before a
    /// box moves the pair, not the box alone, to the middle).
    pub fn centre(&mut self, n: usize, w: f64, h: f64) {
        let Some((x0, y0, x1, y1)) = self.extent_of(n, true) else {
            return;
        };
        // A node its composite gives neither width nor height takes the box of what it holds,
        // so there is nothing to align in (built-in `hierarchy6`: the tree stands in the
        // middle although its flow is aligned to the top).
        let nested = self.tree.nodes[n]
            .parent
            .is_some_and(|p| self.kind(p) == Some(A::Composite))
            && {
                let v = self.values(n);
                !v.contains_key(&C::W) && !v.contains_key(&C::H)
            };
        let (horz, vert) = if nested {
            ("ctr", "mid")
        } else {
            (
                param(self, n, ParameterId::HorzAlign, "ctr"),
                param(self, n, ParameterId::VertAlign, "mid"),
            )
        };
        let dx = match horz {
            "none" => 0.0,
            "l" => -x0,
            "r" => w - x1,
            _ => (w - (x1 - x0)) / 2.0 - x0,
        };
        let dy = match vert {
            "none" => 0.0,
            "t" => -y0,
            "b" => h - y1,
            _ => (h - (y1 - y0)) / 2.0 - y0,
        };
        let tree = self.tree;
        for &c in &tree.nodes[n].children {
            self.st[c].x += dx;
            self.st[c].y += dy;
        }
    }

    /// The absolute top left of `n`.
    pub fn origin(&self, n: usize) -> (f64, f64) {
        let mut x = 0.0;
        let mut y = 0.0;
        let mut at = Some(n);
        while let Some(m) = at {
            x += self.st[m].x;
            y += self.st[m].y;
            at = self.tree.nodes[m].parent;
        }
        (x, y)
    }
}

/// An edge, centre or side of a box its values give only through the others (`target1`: a
/// callout line ends at the left of a text placed by its right edge and width).
fn edge(v: &HashMap<C, f64>, k: &C) -> Option<f64> {
    let g = |k: C| v.get(&k).copied();
    // A size read for its edges is the box's, with the offset the node's list adds to it
    // (built-in `target3`: the text above a smaller ring ends at the ring's top, which its
    // `hOff` has moved).
    let axis = |lo: C, mid: C, hi: C, size: C, off: C| -> [Option<f64>; 4] {
        let (l, c, r) = (g(lo), g(mid), g(hi));
        let w = g(size).map(|w| w + g(off.clone()).unwrap_or(0.0));
        let w = w.or(match (l, c, r) {
            (Some(l), _, Some(r)) => Some(r - l),
            (Some(l), Some(c), _) => Some(2.0 * (c - l)),
            (_, Some(c), Some(r)) => Some(2.0 * (r - c)),
            _ => None,
        });
        let l = l.or(match (c, r, w) {
            (Some(c), _, Some(w)) => Some(c - w / 2.0),
            (_, Some(r), Some(w)) => Some(r - w),
            _ => None,
        });
        let c = c.or(l.zip(w).map(|(l, w)| l + w / 2.0));
        let r = r.or(l.zip(w).map(|(l, w)| l + w));
        [l, c, r, w]
    };
    match k {
        C::L => axis(C::L, C::CtrX, C::R, C::W, C::WOff)[0],
        C::CtrX => axis(C::L, C::CtrX, C::R, C::W, C::WOff)[1],
        C::R => axis(C::L, C::CtrX, C::R, C::W, C::WOff)[2],
        C::W => axis(C::L, C::CtrX, C::R, C::W, C::WOff)[3],
        C::T => axis(C::T, C::CtrY, C::B, C::H, C::HOff)[0],
        C::CtrY => axis(C::T, C::CtrY, C::B, C::H, C::HOff)[1],
        C::B => axis(C::T, C::CtrY, C::B, C::H, C::HOff)[2],
        C::H => axis(C::T, C::CtrY, C::B, C::H, C::HOff)[3],
        _ => None,
    }
}

/// What a node no constraint sizes or places reads as for `k`: it fills its owner's box
/// from its top left, as a child with no `w` or `h` is laid out (`balance1`: the canvases'
/// height read through an unconstrained `sp` is the composite's); `None` for a value that
/// is not a size or a place.
fn unconstrained(k: &C, own: &HashMap<C, f64>) -> Option<f64> {
    let w = own.get(&C::W).copied().unwrap_or(0.0);
    let h = own.get(&C::H).copied().unwrap_or(0.0);
    Some(match k {
        C::W | C::R => w,
        C::H | C::B => h,
        C::CtrX => w / 2.0,
        C::CtrY => h / 2.0,
        C::L | C::T => 0.0,
        // A value such as a font size no constraint gives is not read as 0: a constraint
        // reading it is left out (built-in `captionedpictures`: captions held at most at
        // the titles' size keep their own when the titles' size is only tied, not set).
        _ => return None,
    })
}

/// Sets `k` of `values` to `x` as the operator of `c` says.
fn bound(values: &mut HashMap<C, f64>, c: &Constr, x: f64) {
    let e = values.entry(c.kind.clone());
    match c.op {
        BoolOperator::Gte => {
            let v = e.or_insert(x);
            *v = v.max(x);
        }
        BoolOperator::Lte => {
            let v = e.or_insert(x);
            *v = v.min(x);
        }
        _ => {
            e.insert_entry(x);
        }
    }
}

/// The value a rule moves its constraint toward from `current`: `val`; `fact` times the
/// value before rules ran when `val` is not a number; the constraint held at `max`. A rule
/// only ever lowers.
pub(crate) fn rule_target(r: &Constr, current: Option<f64>) -> Option<f64> {
    let target = match (r.val, r.fact, r.max) {
        (Some(v), _, _) => from_number(v, &r.kind),
        (None, Some(f), _) => f * current?,
        (None, None, Some(m)) => from_number(m, &r.kind),
        _ => return None,
    };
    match current {
        Some(c) if target >= c - EPS => None,
        _ => Some(target),
    }
}

#[cfg(test)]
mod bounds_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(val: Option<f64>, fact: Option<f64>) -> Constr {
        Constr {
            kind: C::W,
            for_: R::SelfValue,
            for_name: None,
            pt_type: ElementType::All,
            ref_kind: C::None,
            ref_for: R::SelfValue,
            ref_for_name: None,
            ref_pt_type: ElementType::All,
            op: BoolOperator::None,
            val,
            fact,
            max: None,
            unbounded: false,
        }
    }

    #[test]
    fn a_rule_only_lowers() {
        assert_eq!(
            rule_target(&rule(Some(10.0), None), Some(720_000.0)),
            Some(360_000.0)
        );
        assert_eq!(rule_target(&rule(Some(30.0), None), Some(720_000.0)), None);
        assert_eq!(rule_target(&rule(None, Some(0.5)), Some(100.0)), Some(50.0));
        assert_eq!(rule_target(&rule(None, None), Some(100.0)), None);
    }

    #[test]
    fn a_number_crosses_units_unchanged() {
        // A 20 pt font as a margin is 20 pt, as a height 20 mm.
        assert_eq!(convert(20.0, &C::PrimFontSz, &C::TMarg), 254_000.0);
        assert_eq!(convert(20.0, &C::PrimFontSz, &C::H), 720_000.0);
        // A 20 mm width as a font is 20 pt, as a margin 20 pt.
        assert_eq!(convert(720_000.0, &C::W, &C::PrimFontSz), 20.0);
        assert_eq!(convert(720_000.0, &C::W, &C::LMarg), 254_000.0);
        // A factor carries its number too: 0.5 as a width is 0.5 mm.
        assert_eq!(convert(0.5, &C::AlignOff, &C::W), 18_000.0);
    }
}
