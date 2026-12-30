//! `tx`: the text a node shows, and the one size the nodes of an `op="equ"` group share.
//!
//! A node shows the points its `presOf` reaches: the first at the primary size
//! (`primFontSz`), the ones under it a level deeper at the secondary size (`secFontSz`,
//! else 0.78 of the primary rounded to a whole point) with a bullet's margin per level.
//! A group's size starts at its constraint and comes down a point at a time to its rule's
//! value until every node's text fits. A run that states its own size keeps it and leaves
//! the group.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use typecore_model::geometry::preset;
use typecore_model::schema::{
    dgm::AlgorithmType as A, dgm::BoolOperator, dgm::ConstraintRelationship as R,
    dgm::ConstraintType as C, dgm::ParameterId as P,
};

use super::Rect;
use super::engine::{EMU_PER_PT, EPS, Engine, TEXT_BYTES_PER_WORK, from_number, rule_target};
use super::place::{number, param};
use super::tree::Constr;
use crate::Frame;

/// A sub-item's size against its node's text size, before rounding to a whole point.
const SUB_ITEM: f64 = 0.78;
/// A `tx` node with no font-size constraint (an arrow) is set at this size, in points.
const DEFAULT_PT: f64 = 36.0;
/// A text margin with no constraint, as a share of the text size.
const DEFAULT_MARGIN: f64 = 0.56;
/// The sizes a run may state (`ST_TextFontSize`, ECMA-376 Part 1 §20.1.10.72), in points:
/// a font-size constraint or rule outside them is taken at the nearer end.
const MIN_PT: f64 = 1.0;
const MAX_PT: f64 = 4000.0;
/// How far a size held at most at another node's follows the sizes that one is held at in turn:
/// past it the sizes are taken as if nothing held them. A definition holds a text at the size of
/// the text over it, one step.
const MAX_CAPS: usize = 64;

/// `pt` within the sizes a run may state; a value that is no number takes `default`.
fn run_size(pt: f64, default: f64) -> f64 {
    if pt.is_finite() {
        pt.clamp(MIN_PT, MAX_PT)
    } else {
        default
    }
}

/// How a paragraph is aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Align {
    L,
    #[default]
    Ctr,
    R,
}

/// One paragraph of a shape's text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Paragraph {
    /// 0 for the node's own text, 1 for the points under it, and so on.
    pub level: usize,
    /// In hundredths of a point.
    pub size: u32,
    pub text: String,
    /// The left margin, in EMU; the first line hangs back by as much (a bullet's room).
    pub margin: i64,
    pub align: Align,
    pub bullet: bool,
    /// Line spacing and the space after, in thousandths of a percent of the size.
    pub line: u32,
    pub after: u32,
}

/// A node's paragraphs and the room its text has, in EMU, insets taken off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextFit<'a> {
    pub paragraphs: &'a [Paragraph],
    pub width: f64,
    pub height: f64,
    /// Measures the block a node grows to: from the first paragraph's space before to the
    /// last one's space after, not to the last line's descent.
    pub grow: bool,
}

/// What measuring a [`TextFit`] answers: whether the paragraphs fit its rectangle, and the
/// height, in EMU, their lines take in its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextNeed {
    pub fits: bool,
    pub height: f64,
}

impl TextNeed {
    /// An answer that knows only whether the paragraphs fit.
    pub fn fitting(fits: bool) -> Self {
        TextNeed { fits, height: 0.0 }
    }
}

/// Where a shape's text hangs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    T,
    #[default]
    Ctr,
    B,
}

/// The text of one node.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Text {
    pub paragraphs: Vec<Paragraph>,
    /// Left, top, right and bottom insets, in EMU.
    pub insets: [i64; 4],
    pub anchor: Anchor,
}

/// The text a connector draws when no text node holds its words: one empty paragraph at the
/// default size, centred, inside the default inset (built-in `numbereddotshorizontal`).
pub(crate) fn empty_text() -> Text {
    Text {
        paragraphs: vec![Paragraph {
            level: 0,
            size: hundredths(DEFAULT_PT),
            text: String::new(),
            margin: 0,
            align: Align::Ctr,
            bullet: false,
            line: 90_000,
            after: 35_000,
        }],
        insets: [22_860; 4],
        anchor: Anchor::Ctr,
    }
}

/// The left margin of a bullet `size_pt` points tall, as PowerPoint sets it: a step of
/// 4.5 pt for each band of sizes it was read in (10 pt and under, 12 to 15, 16 to 19,
/// 20 to 27, and 28 up). 11 pt was not read and is taken with the band below it.
fn bullet_margin(size_pt: f64) -> f64 {
    let steps = match size_pt {
        s if s <= 11.0 => 1.0,
        s if s <= 15.0 => 2.0,
        s if s <= 19.0 => 3.0,
        s if s <= 27.0 => 4.0,
        _ => 5.0,
    };
    steps * 4.5 * EMU_PER_PT
}

fn hundredths(pt: f64) -> u32 {
    (pt * 100.0).round().max(0.0) as u32
}

/// The adjust values of the shape node `n` draws as `preset_name`, by guide name in the
/// preset's own units: its definition's (`dgm:adj`, 1-based, as fractions), then those
/// its algorithm sets. The text rectangle follows them (built-in `balance1`: a rounded
/// rectangle with `adj` 0.1 sets its text 0.1 x 0.29289 of its short side in).
pub(crate) fn adjusts(
    e: &Engine<'_, '_, '_, '_>,
    n: usize,
    preset_name: &str,
) -> BTreeMap<String, f64> {
    let names: Vec<String> = preset(preset_name)
        .map(|d| d.adjusts().map(|(n, _)| n.to_string()).collect())
        .unwrap_or_default();
    let mut by_index: BTreeMap<usize, f64> = BTreeMap::new();
    if let Some(def) = &e.tree.nodes[n].shape {
        e.scan(def.adj.len());
        for (idx, val) in &def.adj {
            if (1..=names.len() as i64).contains(idx) {
                by_index.insert(*idx as usize - 1, (val * 100_000.0).round());
            }
        }
    }
    for (i, a) in e.st[n].adj.iter().enumerate() {
        by_index.insert(i, (a * 100_000.0).round());
    }
    by_index
        .into_iter()
        .filter_map(|(i, v)| Some((names.get(i)?.clone(), v)))
        .collect()
}

/// The rectangle `preset_name`'s text is laid out in, for a shape at `rect` with `adjust`.
pub(crate) fn text_rect(preset_name: &str, rect: Rect, adjust: &BTreeMap<String, f64>) -> Rect {
    let Some(definition) = preset(preset_name) else {
        return rect;
    };
    let t = definition.text_rect(rect.cx, rect.cy, adjust);
    Rect {
        x: rect.x + t.left,
        y: rect.y + t.top,
        cx: t.right - t.left,
        cy: t.bottom - t.top,
    }
}

/// The text rectangle as PowerPoint writes it (`dsp:txXfrm`): taken in the shape's
/// whole-EMU box, each side's inset rounded to whole EMU.
pub(crate) fn text_frame(preset_name: &str, frame: Frame, adjust: &BTreeMap<String, f64>) -> Frame {
    let Some(definition) = preset(preset_name) else {
        return frame;
    };
    let (w, h) = (frame.cx as f64, frame.cy as f64);
    let t = definition.text_rect(w, h, adjust);
    let (l, top, r, b) = t.insets(w, h);
    let [l, top, r, b] = [l, top, r, b].map(|v| v.max(0.0).round() as i64);
    Frame {
        x: frame.x + l,
        y: frame.y + top,
        cx: frame.cx - l - r,
        cy: frame.cy - top - b,
    }
}

/// What one node's text needs before its size is chosen.
struct Node<'m> {
    id: usize,
    /// The font constraint the fit moves: `primFontSz`, or `secFontSz` when the primary
    /// size refers to it.
    var: C,
    /// The paragraphs of the points it shows, each with its point's level, and the bytes of
    /// their text.
    lines: Vec<(usize, &'m str, Option<u32>)>,
    bytes: usize,
    preset: String,
    group: Option<(usize, usize)>,
    start: f64,
    floor: f64,
    fixed: Option<f64>,
}

/// The paragraphs of `node` with its fitted size at `size_pt`.
///
/// A paragraph at `level` (under the first point shown) is a bullet paragraph from the
/// level `stBulletLvl` names on (1-based, 2 by default, so a node's own text is plain and
/// the points under it are bullets; measurement `testing/powerpoint-probes/smartart-algorithms`,
/// `text-bullet1`): it is set at the secondary size, written one level deeper per level
/// past that point, with a bullet's margin per written level, and its node's text hangs
/// from the top and aligns as `shpTxLTRAlignCh` says.
fn paragraphs(e: &Engine<'_, '_, '_, '_>, node: &Node<'_>, size_pt: f64) -> Vec<Paragraph> {
    let n = node.id;
    e.weigh(node.lines.len() + node.bytes / TEXT_BYTES_PER_WORK);
    let v = e.values_with(n, &[(node.var.clone(), size_pt)]);
    let prim = v.get(&C::PrimFontSz).copied().unwrap_or(size_pt);
    let sec = v
        .get(&C::SecFontSz)
        .copied()
        .unwrap_or_else(|| (prim * SUB_ITEM).round());
    let bullets = e
        .tree
        .var(n, typecore_model::schema::dgm::VariableType::BulEnabled)
        == "true";
    let first = first_bullet(e, n);
    let align = |s: &str| match s {
        "l" => Align::L,
        "r" => Align::R,
        _ => Align::Ctr,
    };
    let (par_align, ch_align) = (
        align(param(e, n, P::ParTxLTRAlign, "ctr")),
        align(param(e, n, P::ShpTxLTRAlignCh, "l")),
    );
    let pct = |id: P, default: f64| (number(e, n, id, default) * 1000.0).round() as u32;
    let (line_par, after_par) = (pct(P::LnSpPar, 90.0), pct(P::LnSpAfParP, 35.0));
    let (line_ch, after_ch) = (pct(P::LnSpCh, 90.0), pct(P::LnSpAfChP, 15.0));
    let children = has_bullets(node, first);
    let mut out: Vec<Paragraph> = node
        .lines
        .iter()
        .map(|(level, text, own)| {
            let deep = *level + 1 >= first;
            let written = if deep { *level + 2 - first } else { *level };
            let pt = if deep { sec } else { prim };
            let size = own.unwrap_or_else(|| hundredths(pt));
            let (line, after) = if deep {
                (line_ch, after_ch)
            } else {
                (line_par, after_par)
            };
            Paragraph {
                level: written,
                size,
                text: (*text).to_string(),
                margin: if deep {
                    (bullet_margin(f64::from(size) / 100.0) * written as f64).round() as i64
                } else {
                    0
                },
                align: if children { ch_align } else { par_align },
                bullet: deep && bullets,
                line,
                after,
            }
        })
        .collect();
    if out.is_empty() {
        out.push(Paragraph {
            level: 0,
            size: hundredths(prim),
            text: String::new(),
            margin: 0,
            align: par_align,
            bullet: false,
            line: line_par,
            after: after_par,
        });
    }
    out
}

/// The font constraint a node's fit moves: the one its own font rule lowers (built-in
/// `target3`: the items' box with a rule on `secFontSz`; `numbereddotshorizontal`: the
/// descriptions with `primFontSz` set from `secFontSz` and a rule on `primFontSz`, whose
/// first-level paragraphs step down while the others keep the secondary size); without a
/// rule of its own, `secFontSz` when its primary size refers to it, otherwise `primFontSz`.
fn font_var(e: &Engine<'_, '_, '_, '_>, n: usize) -> C {
    let node = &e.tree.nodes[n];
    e.scan(node.rules.len() + node.constraints.len());
    let rules = |k: C| {
        node.rules
            .iter()
            .any(|r| r.kind == k && r.for_ == R::SelfValue)
    };
    let refers = node
        .constraints
        .iter()
        .any(|c| c.kind == C::PrimFontSz && c.ref_kind == C::SecFontSz);
    match (rules(C::PrimFontSz), rules(C::SecFontSz)) {
        (true, _) => C::PrimFontSz,
        (false, true) => C::SecFontSz,
        (false, false) if refers => C::SecFontSz,
        (false, false) => C::PrimFontSz,
    }
}

/// What the text of the `tx` node `id` needs before its size is chosen; `merged` when
/// its text is laid out on another node's shape.
fn node_of<'m>(e: &Engine<'_, 'm, '_, '_>, id: usize, merged: bool) -> Node<'m> {
    let node = &e.tree.nodes[id];
    let model = e.model;
    let mut lines = Vec::new();
    let mut fixed = None;
    for (p, level) in &node.shown {
        for w in &model.points[*p].text {
            if fixed.is_none() && *level == 0 {
                fixed = w.size.map(|s| f64::from(s) / 100.0);
            }
            lines.push((*level, w.text.as_str(), w.size));
        }
    }
    e.weigh(node.shown.len() + lines.len());
    let var = font_var(e, id);
    let v = e.values(id);
    let start = run_size(v.get(&var).copied().unwrap_or(DEFAULT_PT), DEFAULT_PT);
    let floor = run_size(e.st[id].floor.get(&var).copied().unwrap_or(start), start).min(start);
    // Text merged into another node's shape is laid out in its own whole box
    // (measurement `pyra-acct`).
    let preset = node
        .shape
        .as_ref()
        .and_then(|s| s.preset.clone())
        .filter(|_| !merged || !upright_text(e, id) || !under_pyra(e, id))
        .unwrap_or_else(|| "rect".to_string());
    Node {
        id,
        group: if fixed.is_some() {
            None
        } else {
            e.st[id].groups.get(&var).copied()
        },
        var,
        bytes: lines.iter().map(|(_, text, _)| text.len()).sum(),
        lines,
        preset,
        start,
        floor,
        fixed,
    }
}

/// Whether `n` lies under a node laid out by a `pyra` algorithm, which sets the text of a level in the whole
/// box of the node it merges into (measurement `pyra-acct`), where any other parent leaves the
/// text node its own shape's text rectangle (built-in `vprocess5`: a text node of a rounded
/// rectangle is fitted and written inside the rectangle's text inset).
pub(crate) fn under_pyra(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    let mut at = e.tree.nodes[n].parent;
    while let Some(p) = at {
        if e.kind(p) == Some(A::Pyra) {
            return true;
        }
        at = e.tree.nodes[p].parent;
    }
    false
}

/// Whether the text of `n` stays upright when its shape turns (`autoTxRot="upr"`, the
/// default) rather than turning with it (`grav`, `none`).
pub(crate) fn upright_text(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    param(e, n, P::AutoTxRot, "upr") == "upr"
}

/// How far the text of `n` turns past its shape, turned `degrees`: back by as much where it
/// stays upright, half a turn where gravity (`grav`) keeps it from standing on its head, and
/// not at all where it turns with the shape.
pub(crate) fn text_turn(e: &Engine<'_, '_, '_, '_>, n: usize, degrees: f64) -> f64 {
    let turned = degrees.rem_euclid(360.0);
    if upright_text(e, n) {
        (-turned).rem_euclid(360.0)
    } else if turned > 90.0 && turned < 270.0 && param(e, n, P::AutoTxRot, "upr") == "grav" {
        180.0
    } else {
        0.0
    }
}

/// Whether `n` has a rule letting its `k` grow without bound (`rule type="h" val="INF"`).
pub(crate) fn unbounded(e: &Engine<'_, '_, '_, '_>, n: usize, k: &C) -> bool {
    let rules = &e.tree.nodes[n].rules;
    e.scan(rules.len());
    rules
        .iter()
        .any(|r| r.unbounded && r.kind == *k && r.for_ == R::SelfValue)
}

/// The height a `tx` node `w` wide needs for its text at the size it holds, when its own
/// rule lets its height grow (`rule type="h" val="INF"`); `h` otherwise, and never less.
///
/// PowerPoint's text algorithm sizes the node from its text and bounds a width or height no
/// constraint caps; a rule only lowers what it names, so the INF rule is not what grows the
/// node.
/// Measurement, built-in `hlist1`: the items' box set 1.22 times a 31 pt font tall stands
/// 4424940 EMU, its eight paragraphs and margins.
pub(crate) fn grown_box(e: &Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) -> (f64, f64) {
    if e.kind(n) != Some(A::Tx) || e.tree.nodes[n].shown.is_empty() {
        return (w, h);
    }
    if growing_rule(e, n) {
        return sequence(e, n, w, h);
    }
    if !unbounded(e, n, &C::H) {
        return (w, h);
    }
    let node = node_of(e, n, false);
    let size = node.fixed.unwrap_or(node.start);
    (w, grow_to_text(e, &node, w, h, size))
}

/// Whether the text node `n` holds a rule on its own size that can end short of its text: a
/// rule that moves its width or height toward a factor or a value, or one that lets its height
/// grow up to a bound of its own. A text of such a node that fits at no size sends its flow
/// through the shared search a second time (measured in PowerPoint 16.114: `readings-ruw`
/// `ruw-wf1-*`, `readings-fitx` `over-w2`, `over-wh`, `over-hf`, `readings-fitx2` `over-pair-*`
/// and `over-capped` stand (1023/1024)^2 as tall or as wide, the node's siblings with it; a
/// node with only a font rule, or one that grows without a bound, stands 1023/1024).
pub(crate) fn sizes_by_rule(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    growing_rule(e, n) || (unbounded(e, n, &C::H) && e.own_upper(n, &C::H).is_some())
}

/// Whether `n` has a rule of its own that moves its width or height toward a factor or a
/// value (`rule type="h" fact="1.5"`, `rule type="w" fact="1"`).
fn growing_rule(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    let rules = &e.tree.nodes[n].rules;
    e.scan(rules.len());
    !on_connector(e, n)
        && rules
            .iter()
            .any(|r| matches!(r.kind, C::H | C::W) && r.for_ == R::SelfValue && !r.unbounded)
}

/// Whether `n` is the text of a connector. Its length is known once the connector's ends are
/// placed, after the node is sized, so the rules on its width and height find nothing to move
/// toward (built-in `bprocess3`, `hierarchy2`: the words of a connector keep the box their
/// constraints give while their font steps down to the rule's value).
fn on_connector(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    e.tree.nodes[n]
        .parent
        .is_some_and(|p| e.kind(p) == Some(A::Conn))
}

/// The value a rule of `n` moves its constraint `r.kind` toward from `held`: `val` as it
/// stands, or `fact` times the value the constraint refers to when it is a factor of one
/// (`w` = 0.1 of `userW` and a rule `w` of `fact` 1 reach `userW` itself, measurement
/// `testing/powerpoint-probes/smartart-algorithms/readings-ruw`), and of `held` otherwise.
fn rule_goal(e: &Engine<'_, '_, '_, '_>, n: usize, r: &Constr, held: f64) -> Option<f64> {
    match (r.val, r.fact) {
        (Some(v), _) => Some(from_number(v, &r.kind)),
        (None, Some(f)) => {
            let own = e.tree.nodes[n].constraints.iter().rev().find(|c| {
                c.for_ == R::SelfValue
                    && c.kind == r.kind
                    && c.ref_kind != C::None
                    && c.op == BoolOperator::None
            });
            // The value the constraint refers to, read on the node itself where it names
            // one of the node's own values: a rule before this one may have moved the length
            // off its factor of it (`readings-fitx` `over-w2`: `w` = 0.1 of a 40 mm `userW`,
            // a rule `w` of `fact` 1 and then one of `fact` 1.5 end at 60 mm).
            let referred = own
                .filter(|c| c.ref_for == R::SelfValue)
                .and_then(|c| e.values(n).get(&c.ref_kind).copied());
            let base = match (referred, own) {
                (Some(v), _) if v > 0.0 => v,
                (_, Some(c)) if c.fact.is_some_and(|fact| fact > 0.0) => {
                    held / c.fact.unwrap_or(1.0)
                }
                _ => held,
            };
            Some(f * base)
        }
        _ => None,
    }
}

/// The width and height of the `tx` node `n` once its own rules have run in document order
/// against its text (measurement, built-in `process1`: `primFontSz` to 18, `h` to 1.5 times, `primFontSz` to 5, `h` to `INF`
/// leave text of 18 pt in a box 4.7% taller than its constraints gave it; `readings-ruw`):
/// while the text does not fit the node's box, a font rule steps the size down a whole point
/// at a time to its value, a `w` or `h` rule searches the length between the one it holds and
/// its goal (the shared search, whose last fitting probe is kept; the largest probe is the
/// least change), and an `h` of `INF` grows it to its text. A length a rule left at its goal
/// without the text fitting is searched again once the rules after it have settled the size,
/// so that it ends at the least change that fits at that size. The size the text keeps is
/// chosen again by [`texts`] in the box this gives.
fn sequence(e: &Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) -> (f64, f64) {
    let node = node_of(e, n, false);
    let key = (n, w.to_bits(), h.to_bits(), node.start.to_bits());
    e.sequenced(key, || run_sequence(e, &node, w, h))
}

fn run_sequence(e: &Engine<'_, '_, '_, '_>, node: &Node<'_>, w: f64, h: f64) -> (f64, f64) {
    let n = node.id;
    let Some(mut size) = node.fixed.is_none().then_some(node.start.floor()) else {
        return (w, h);
    };
    let fits = |size: f64, w: f64, h: f64| -> bool {
        let ps = paragraphs(e, node, size);
        let (width, height) = room_in(e, node, (w, h), (w, h), size);
        if width <= 0.0 || height <= 0.0 {
            return false;
        }
        e.measure(&TextFit {
            paragraphs: &ps,
            width,
            height,
            grow: false,
        })
        .is_some_and(|need| need.fits)
    };
    let (mut cw, mut ch) = (w, h);
    if fits(size, cw, ch) {
        return (cw, ch);
    }
    // The searches that ended at their goal, to be made again at the size the rules settle.
    let mut at_goal: Vec<(C, f64, f64)> = Vec::new();
    let mut fitted = false;
    for r in e.tree.nodes[n]
        .rules
        .iter()
        .filter(|r| r.for_ == R::SelfValue)
    {
        if e.given_up() {
            return (cw, ch);
        }
        if r.kind == node.var {
            let Some(target) = rule_target(r, Some(size)) else {
                continue;
            };
            let target = run_size(target, MIN_PT);
            while size - 1.0 >= target - EPS && !e.given_up() {
                size -= 1.0;
                if fits(size, cw, ch) {
                    fitted = true;
                    break;
                }
            }
        } else if r.kind == C::H || r.kind == C::W {
            let tall = r.kind == C::H;
            if r.unbounded {
                if tall {
                    return (cw, grow_to_text(e, node, cw, ch, size));
                }
                continue;
            }
            let from = if tall { ch } else { cw };
            let Some(goal) = rule_goal(e, n, r, from) else {
                continue;
            };
            if goal <= from + EPS {
                continue;
            }
            let probe = |k: f64, (w, h): (f64, f64)| {
                let held = goal + k * (from - goal);
                if tall {
                    fits(size, w, held)
                } else {
                    fits(size, held, h)
                }
            };
            let k = super::search_height(|k| probe(k, (cw, ch)));
            // A height no probe fits stays where it was, where a width goes to its goal
            // (measured in PowerPoint 16.114, `readings-fitx` `over-hf` and `over-wh`: a rule
            // `h` of `fact` 1.5 leaves 40 mm and 33 mm as they were; `readings-ruw` and
            // `over-w2`: a rule `w` ends at its goal).
            let held = if tall && k == 0.0 {
                from
            } else {
                goal + k * (from - goal)
            };
            if tall {
                ch = held;
            } else {
                cw = held;
            }
            if fits(size, cw, ch) {
                fitted = true;
            } else {
                at_goal.push((r.kind.clone(), from, goal));
            }
        }
        if fitted {
            break;
        }
    }
    if !fitted {
        return (cw, ch);
    }
    for (kind, from, goal) in at_goal {
        if e.given_up() {
            return (cw, ch);
        }
        let tall = kind == C::H;
        let probe = |held: f64| {
            if tall {
                fits(size, cw, held)
            } else {
                fits(size, held, ch)
            }
        };
        // The length it held fits the settled size when the rules after it did the work.
        let k = if probe(from) {
            1.0
        } else {
            super::search_height(|k| probe(goal + k * (from - goal)))
        };
        let held = goal + k * (from - goal);
        if tall {
            ch = held;
        } else {
            cw = held;
        }
    }
    (cw, ch)
}

/// How many times the interval the growth search ends in is halved.
const GROW_STEPS: usize = 5;

/// The longest length a drawing can state, in EMU (`ST_PositiveCoordinate`, ECMA-376 Part 1
/// DrawingML): a node whose text needs a taller box than any a file can hold keeps its height.
/// The doubling reaches it from one EMU within 45 steps, so a node's growth costs at most about
/// fifty measurements, each counted against the diagram's measurement budget.
const MAX_LENGTH: f64 = 27_273_042_316_900.0;

/// What one height the growth search tries answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grow {
    /// The text fits.
    Fits,
    /// The text needs more height.
    Short,
    /// No height holds the text: a word is wider than the column.
    Never,
}

/// The height a `tx` node `w` wide takes for its text at `size` when its height may grow,
/// never less than `h`.
///
/// PowerPoint searches it: the text is tried at `h`, then at twice `h`, four times, and so
/// on until it fits, and the last interval is bisected five times; the height is the
/// smallest probe that fit (measurement `testing/powerpoint-probes/smartart-algorithms`,
/// `readings-grow2`: every grown height is the start height times a multiple of 1/32 of the
/// interval the first fit lay in). The doubling goes past 3556 mm: a node 890 mm tall that
/// must grow to 320 lines of 31 pt was measured at 4561.25 mm (`readings-consts`,
/// `growcap-890-320`). It stops where the node's own bound does, where no height can hold the
/// text (a word wider than the column, a text the measurement could not set), and before the
/// longest length a drawing states ([`MAX_LENGTH`]).
fn grow_to_text(e: &Engine<'_, '_, '_, '_>, node: &Node<'_>, w: f64, h: f64, size: f64) -> f64 {
    if h < 1.0 {
        return h;
    }
    let ps = paragraphs(e, node, size);
    let adjust = adjusts(e, node.id, &node.preset);
    let [l, top, r, b] = insets(e, node.id, size);
    let fits = |height: f64| -> Option<Grow> {
        let t = text_rect(
            &node.preset,
            Rect {
                x: 0.0,
                y: 0.0,
                cx: w,
                cy: height,
            },
            &adjust,
        );
        let (width, room) = (t.cx - l - r, t.cy - top - b);
        if width <= 0.0 {
            return Some(Grow::Never);
        }
        if room <= 0.0 {
            return Some(Grow::Short);
        }
        e.measure(&TextFit {
            paragraphs: &ps,
            width,
            height: room,
            grow: false,
        })
        // A measurement that knows no height could not set the text at all (as `fits_now`
        // reads it): no height holds it.
        .map(|need| match need {
            TextNeed { fits: true, .. } => Grow::Fits,
            TextNeed { height, .. } if height.is_infinite() || height == 0.0 => Grow::Never,
            _ => Grow::Short,
        })
    };
    let cap = e
        .own_upper(node.id, &C::H)
        .map_or(f64::INFINITY, |c| c.max(h));
    let probe = |scale: f64| -> Option<Grow> {
        let height = h * scale;
        if height > cap {
            return Some(Grow::Short);
        }
        fits(height)
    };
    if !matches!(probe(1.0), Some(Grow::Short | Grow::Never)) {
        return h;
    }
    let (mut lo, mut hi) = (1.0, 2.0);
    loop {
        match probe(hi) {
            Some(Grow::Fits) => break,
            Some(Grow::Short) if h * hi <= cap && h * hi * 2.0 <= MAX_LENGTH => {
                lo = hi;
                hi *= 2.0;
            }
            // A text no height holds (a word wider than the column) grows only toward the
            // node's own bound.
            Some(Grow::Never) if h * hi <= cap && cap.is_finite() => {
                lo = hi;
                hi *= 2.0;
            }
            // Capped by the node's own bound: a text that needs more takes the whole bound
            // (measured in PowerPoint 16.114, `readings-fitx2` `over-capped`: a heading held to
            // 0.4 of its width with far more text than that stands at the bound before the
            // flow's last search steps), one no height holds what the doubling reached.
            Some(Grow::Short) if h * hi > cap => return cap,
            Some(Grow::Never) if h * hi > cap => return (h * lo).min(cap),
            // Without a bound, a text no height holds leaves the node as it was.
            _ => return h,
        }
    }
    for _ in 0..GROW_STEPS {
        let mid = (lo + hi) / 2.0;
        match probe(mid) {
            Some(Grow::Fits) => hi = mid,
            _ => lo = mid,
        }
    }
    (h * hi).min(cap)
}

/// The level (1-based) from which a node's paragraphs are bullets (`stBulletLvl`).
fn first_bullet(e: &Engine<'_, '_, '_, '_>, n: usize) -> usize {
    number(e, n, P::StBulletLvl, 2.0).max(1.0) as usize
}

fn has_bullets(node: &Node<'_>, first: usize) -> bool {
    node.lines.iter().any(|(level, _, _)| *level + 1 >= first)
}

/// The four insets of `n` at `size_pt`: its margin constraints evaluated at that size.
fn insets(e: &Engine<'_, '_, '_, '_>, n: usize, size_pt: f64) -> [f64; 4] {
    insets_from(e, n, size_pt, size_pt)
}

/// The four insets of `n` written at `size_pt`, the size the fit ended at once rounded: a
/// margin that refers to the font size itself is read at `size_pt`, and one that refers to
/// another margin keeps the value that margin had at `fitted`, the size before the rounding
/// (measurement `testing/powerpoint-probes/smartart-algorithms/readings-fitm`: the right
/// margin set from the left one is half the unrounded size, the left one half the rounded).
fn insets_from(e: &Engine<'_, '_, '_, '_>, n: usize, size_pt: f64, fitted: f64) -> [f64; 4] {
    let var = if font_var(e, n) == C::SecFontSz {
        C::SecFontSz
    } else {
        C::PrimFontSz
    };
    let v = e.values_with(n, &[(var.clone(), size_pt)]);
    let before = (fitted != size_pt).then(|| e.values_with(n, &[(var, fitted)]));
    let margins = [C::LMarg, C::TMarg, C::RMarg, C::BMarg];
    e.scan(margins.len() * e.tree.nodes[n].constraints.len());
    let m = |k: C| {
        let refers = e.tree.nodes[n]
            .constraints
            .iter()
            .any(|c| c.for_ == R::SelfValue && c.kind == k && margins.contains(&c.ref_kind));
        let from = match &before {
            Some(b) if refers => b,
            _ => &v,
        };
        from.get(&k)
            .copied()
            .unwrap_or(DEFAULT_MARGIN * size_pt * EMU_PER_PT)
    };
    [m(C::LMarg), m(C::TMarg), m(C::RMarg), m(C::BMarg)]
}

/// The room of `node`'s text at `size_pt`.
fn room(e: &Engine<'_, '_, '_, '_>, node: &Node<'_>, size_pt: f64) -> (f64, f64) {
    let s = &e.st[node.id];
    room_in(e, node, (s.w, s.h), s.unscaled, size_pt)
}

/// The room of `node`'s text at `size_pt` when its box is `size` and its constraints gave
/// it `unscaled`.
fn room_in(
    e: &Engine<'_, '_, '_, '_>,
    node: &Node<'_>,
    size: (f64, f64),
    unscaled: (f64, f64),
    size_pt: f64,
) -> (f64, f64) {
    let adjust = adjusts(e, node.id, &node.preset);
    // A shape the definition turns a quarter turn has its geometry across the box its
    // constraints give, and its text stands upright across the turned text rectangle.
    // Text that turns with the shape (`autoTxRot` `grav` or `none`) runs along the turned
    // geometry (built-in `pieprocess`).
    let quarter = e.tree.nodes[node.id]
        .shape
        .as_ref()
        .is_some_and(|d| (d.rot.rem_euclid(180.0) - 90.0).abs() < 1e-9);
    let stands = quarter && upright_text(e, node.id);
    let upright = |w: f64, h: f64| {
        let (gw, gh) = if quarter { (h, w) } else { (w, h) };
        let t = text_rect(
            &node.preset,
            Rect {
                x: 0.0,
                y: 0.0,
                cx: gw,
                cy: gh,
            },
            &adjust,
        );
        if stands {
            Rect {
                x: 0.0,
                y: 0.0,
                cx: t.cy,
                cy: t.cx,
            }
        } else {
            t
        }
    };
    let mut r = upright(size.0, size.1);
    let (uw, uh) = unscaled;
    let tallest = upright(uw, uh).cy;
    if uw > 0.0 && uh > 0.0 {
        r.cy = r.cy.min(tallest);
    }
    let [l, t, rr, b] = insets(e, node.id, size_pt);
    (r.cx - l - rr, r.cy - t - b)
}

/// Where the choice of a text node's size stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Open,
    /// Its group's size is being chosen.
    Choosing,
    Chosen,
}

/// The text nodes of a diagram while their sizes are chosen.
struct Fitting<'n, 'm> {
    nodes: &'n [Node<'m>],
    /// Each one's place in `nodes`, by its place in the tree.
    at: HashMap<usize, usize>,
    /// The places in `nodes` of the nodes of each group, in order.
    groups: HashMap<(usize, usize), Vec<usize>>,
    state: Vec<Choice>,
    /// The sizes chosen, by place in the tree, whole and before rounding.
    sizes: HashMap<usize, f64>,
    reals: HashMap<usize, f64>,
}

impl<'n, 'm> Fitting<'n, 'm> {
    fn of(nodes: &'n [Node<'m>]) -> Self {
        let mut groups: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (i, node) in nodes.iter().enumerate() {
            if let Some(g) = node.group {
                groups.entry(g).or_default().push(i);
            }
        }
        Fitting {
            nodes,
            at: nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect(),
            groups,
            state: vec![Choice::Open; nodes.len()],
            sizes: HashMap::new(),
            reals: HashMap::new(),
        }
    }

    /// The nodes of the group of node `i` from it on, or it alone without a group.
    fn members(&self, i: usize) -> Vec<usize> {
        match self.nodes[i].group.and_then(|g| self.groups.get(&g)) {
            Some(all) => all[all.partition_point(|j| *j < i)..].to_vec(),
            None => vec![i],
        }
    }
}

/// Chooses the text size of the group node `i` belongs to, after the groups of the nodes its
/// size is capped by (`op="lte"` against their size: built-in `pieprocess`, a child text no
/// larger than the size its parent text was fitted to), `depth` such steps from the first and
/// at most [`MAX_CAPS`].
fn fit_group(e: &Engine<'_, '_, '_, '_>, f: &mut Fitting<'_, '_>, i: usize, depth: usize) {
    if f.state[i] != Choice::Open {
        return;
    }
    let nodes = f.nodes;
    let members = f.members(i);
    e.weigh(members.len());
    for m in &members {
        f.state[*m] = Choice::Choosing;
    }
    if let Some(size) = nodes[i].fixed {
        f.sizes.insert(nodes[i].id, size);
        f.reals.insert(nodes[i].id, size);
        for m in &members {
            f.state[*m] = Choice::Chosen;
        }
        return;
    }
    // The sizes of the nodes this group is capped by come first.
    let mut cap = f64::MAX;
    for m in &members {
        let Some((r, fact)) = e.st[nodes[*m].id].caps.get(&nodes[*m].var) else {
            continue;
        };
        if let Some(j) = f.at.get(r).copied()
            && f.state[j] != Choice::Choosing
        {
            if depth < MAX_CAPS {
                fit_group(e, f, j, depth + 1);
            } else if f.state[j] == Choice::Open {
                e.cut_short();
            }
            if let Some(size) = f.sizes.get(r) {
                cap = cap.min(fact * size);
            }
        }
    }
    let start = members
        .iter()
        .map(|m| nodes[*m].start)
        .fold(f64::MIN, f64::max)
        .min(cap);
    let floor = members
        .iter()
        .map(|m| nodes[*m].floor)
        .fold(f64::MAX, f64::min);
    let all_fit = |size: f64| -> Option<bool> {
        let mut spent = false;
        let all = members.iter().all(|m| {
            let node = &nodes[*m];
            let ps = paragraphs(e, node, size);
            let (width, height) = room(e, node, size);
            let need = e.measure(&TextFit {
                paragraphs: &ps,
                width,
                height,
                grow: false,
            });
            spent |= need.is_none();
            need.is_some_and(|n| n.fits)
        });
        (!spent).then_some(all)
    };
    // A countdown from the largest whole size: it ends at the largest size that fits however
    // the fit moves with the size (`smartart_fit_probe`: Arial with Yu Gothic, Malgun Gothic or
    // Meiryo measures a smaller size as not fitting where a larger one fits), and the start and
    // the floor lie within the sizes a run states, so it ends within 4000 steps, and all
    // groups within the engine's measurement budget.
    let mut size = start.floor();
    let mut spent = false;
    while size > floor {
        match all_fit(size) {
            None => {
                spent = true;
                break;
            }
            Some(true) => break,
            Some(false) => size -= 1.0,
        }
    }
    let real = if spent {
        floor
    } else if size >= start.floor() {
        start
    } else {
        unrounded_fit(start, floor, size)
    };
    let size = if spent { floor } else { size };
    let size = size.max(floor.min(start));
    for m in members {
        f.sizes.insert(nodes[m].id, size);
        f.reals.insert(nodes[m].id, real);
        f.state[m] = Choice::Chosen;
    }
}

/// The size before rounding at which PowerPoint's search for the fitting size of a group of
/// texts ends, given the whole size `size` below `start` the texts are written at.
///
/// PowerPoint tries the texts at `start`, then halves the interval down to `floor` until it is a
/// point wide, each probe measured at its size rounded to a whole point, and keeps the largest
/// probe that fit (measurement `testing/powerpoint-probes/smartart-algorithms/readings-fitm`:
/// every right margin set from a left one that follows the font is half such a size, on the
/// grid of a sixty-fourth of the interval from 5 to 65 pt). When the fit does not move
/// against the size, that is the largest grid point that rounds to `size` or less.
fn unrounded_fit(start: f64, floor: f64, size: f64) -> f64 {
    if start - floor <= 1.0 {
        return floor;
    }
    let mut steps = 0;
    let mut width = start - floor;
    while width > 1.0 {
        width /= 2.0;
        steps += 1;
    }
    let cells = f64::from(1u32 << steps);
    let cell = (start - floor) / cells;
    let last = (((size + 0.5 - floor) / cell).ceil() - 1.0).clamp(0.0, cells - 1.0);
    floor + cell * last
}

/// Whether the text of the `tx` node `n` fits its box at the size its constraints give it
/// now: every word within the column and the lines within the text rectangle.
pub(crate) fn fits_now(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    let node = node_of(e, n, false);
    let size = node.fixed.unwrap_or(node.start);
    let (width, height) = room(e, &node, size);
    if width <= 0.0 || height <= 0.0 {
        return false;
    }
    let ps = paragraphs(e, &node, size);
    e.measure(&TextFit {
        paragraphs: &ps,
        width,
        height,
        grow: false,
    })
    // A measurement that knows no height could not set the text at all: it is no overflow
    // the rules could move.
    .is_none_or(|need| need.fits || need.height == 0.0)
}

/// Whether the text of the `tx` node `n` fits its box at the least size its rules allow (the
/// size a run states, else its font rule's value, else the size its constraints give it).
/// A node that shows no character (the empty paragraph of a transition point) has nothing to
/// fit (`smartart-algorithms` readings `lin-*`: the arrows' empty text at 36 pt in boxes
/// shorter than its line leaves the row as it was).
pub(crate) fn fits_at_floor(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    let node = node_of(e, n, false);
    if node.lines.iter().all(|(_, text, _)| text.is_empty()) {
        return true;
    }
    let size = node.fixed.unwrap_or(node.floor);
    // The room goes to the measurement as the size choice hands it over, a room of none
    // included, so both read a text alike.
    let (width, height) = room(e, &node, size);
    let ps = paragraphs(e, &node, size);
    e.measure(&TextFit {
        paragraphs: &ps,
        width,
        height,
        grow: false,
    })
    // A measurement the budget refused is no overflow.
    .is_none_or(|need| need.fits)
}

/// The text of every `tx` node, by node, its size chosen by `fits`.
///
/// A node's text is fitted no taller than the text rectangle of a node at the size its
/// constraints give it before the search scales it: PowerPoint 16.114 fits a node grown
/// narrower than it is tall in that rectangle's height, not its own
/// (`testing/powerpoint-probes/smartart-lines`, `fit-readings.json`).
pub(crate) fn texts(e: &Engine<'_, '_, '_, '_>, merged: &BTreeSet<usize>) -> HashMap<usize, Text> {
    let mut nodes = Vec::new();
    for id in 0..e.tree.nodes.len() {
        if e.kind(id) != Some(A::Tx) {
            continue;
        }
        nodes.push(node_of(e, id, merged.contains(&id)));
    }
    let mut fitting = Fitting::of(&nodes);
    for i in 0..nodes.len() {
        fit_group(e, &mut fitting, i, 0);
    }
    let Fitting { sizes, reals, .. } = fitting;
    let mut out = HashMap::new();
    for node in &nodes {
        if e.given_up() {
            break;
        }
        let size = sizes.get(&node.id).copied().unwrap_or(node.start);
        let anchor = |s: &str| match s {
            "t" => Anchor::T,
            "b" => Anchor::B,
            _ => Anchor::Ctr,
        };
        let a = if has_bullets(node, first_bullet(e, node.id)) {
            anchor(param(e, node.id, P::TxAnchorVertCh, "t"))
        } else {
            anchor(param(e, node.id, P::TxAnchorVert, "mid"))
        };
        out.insert(
            node.id,
            Text {
                paragraphs: paragraphs(e, node, size),
                insets: insets_from(
                    e,
                    node.id,
                    size,
                    reals.get(&node.id).copied().unwrap_or(size),
                )
                .map(|v| v.round() as i64),
                anchor: a,
            },
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_past_what_a_run_states_is_taken_at_the_end() {
        assert_eq!(run_size(1e300, DEFAULT_PT), MAX_PT);
        assert_eq!(run_size(f64::INFINITY, DEFAULT_PT), DEFAULT_PT);
        assert_eq!(run_size(f64::NAN, DEFAULT_PT), DEFAULT_PT);
        assert_eq!(run_size(-5.0, DEFAULT_PT), MIN_PT);
        assert_eq!(run_size(65.0, DEFAULT_PT), 65.0);
    }

    #[test]
    fn a_bullet_steps_in_by_its_band() {
        assert_eq!(bullet_margin(51.0), 285_750.0);
        assert_eq!(bullet_margin(12.0), 114_300.0);
        assert_eq!(bullet_margin(9.0), 57_150.0);
    }
}
