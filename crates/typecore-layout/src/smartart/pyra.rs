//! `pyra`: the
//! levels stacked in a triangle whose base is the box's width less the accent band
//! (`pyraAcctRatio`), each level as tall as its share of the box, and the accents beside
//! each level's slanted edge on the side `pyraAcctPos` names.
//!
//! A level is the child the algorithm's `pyraLvlNode` names, or that node inside each child
//! (a composite per level, holding the level, its accent background `pyraAcctBkgdNode` and
//! its accent text `pyraAcctTxNode`); the algorithm then fixes those nodes' boxes in their
//! composite, whose other children follow them by their constraints.

use typecore_model::schema::{dgm::ConstraintType as C, dgm::ParameterId as P};

use super::engine::{EPS, Engine, name_cost};
use super::place::param;

/// One level of the pyramid: the node it lays out in (the level's composite, or the level
/// itself), the level, and its accent background and text.
struct Row {
    item: usize,
    level: usize,
    back: Option<usize>,
    text: Option<usize>,
}

fn named(e: &Engine<'_, '_, '_, '_>, n: usize, name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    let children = &e.tree.nodes[n].children;
    e.weigh(children.len().saturating_mul(name_cost(name)));
    children
        .iter()
        .copied()
        .find(|c| e.tree.nodes[*c].name == name)
}

/// The levels of `n`, in order.
fn rows(e: &Engine<'_, '_, '_, '_>, n: usize) -> Vec<Row> {
    let level = param(e, n, P::PyraLvlNode, "").to_string();
    let back = param(e, n, P::PyraAcctBkgdNode, "").to_string();
    let text = param(e, n, P::PyraAcctTxNode, "").to_string();
    let children = &e.tree.nodes[n].children;
    let compared = name_cost(&level) + name_cost(&back) + name_cost(&text);
    e.weigh(children.len().saturating_mul(compared));
    if e.given_up() {
        return Vec::new();
    }
    // Levels inside a composite per level.
    let nested: Vec<Row> = children
        .iter()
        .filter_map(|c| {
            Some(Row {
                item: *c,
                level: named(e, *c, &level)?,
                back: named(e, *c, &back),
                text: named(e, *c, &text),
            })
        })
        .collect();
    if !nested.is_empty() {
        return nested;
    }
    let is = |c: usize, name: &str| !name.is_empty() && e.tree.nodes[c].name == name;
    let pick =
        |name: &str| -> Vec<usize> { children.iter().copied().filter(|c| is(*c, name)).collect() };
    let (backs, texts) = (pick(&back), pick(&text));
    children
        .iter()
        .copied()
        .filter(|c| {
            let name = &e.tree.nodes[*c].name;
            (level.is_empty() && !is(*c, &back) && !is(*c, &text)) || *name == level
        })
        .enumerate()
        .map(|(i, c)| Row {
            item: c,
            level: c,
            back: backs.get(i).copied(),
            text: texts.get(i).copied(),
        })
        .collect()
}

/// A box from its pyramid's top left (`x`, `y`, `w`, `h`), with its rotation and adjust
/// values.
#[derive(Clone, Copy)]
struct Placed {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Where every level, accent and accent text of `n` goes in a box `w` by `h`.
fn geometry(e: &Engine<'_, '_, '_, '_>, n: usize, rows: &[Row], w: f64, h: f64) -> Vec<Plan> {
    let ratio = e.values(n).get(&C::PyraAcctRatio).copied().unwrap_or(0.0);
    let accents = rows.iter().any(|r| r.back.is_some() || r.text.is_some())
        || !param(e, n, P::PyraAcctBkgdNode, "").is_empty();
    let band = if accents { ratio * w } else { 0.0 };
    let base = w - band;
    let slope = if h > EPS { base / h } else { 0.0 };
    // Each level's share of the height is its `h` against the others' (equal when none).
    let weights: Vec<f64> = rows
        .iter()
        .map(|r| {
            e.values(r.level)
                .get(&C::H)
                .copied()
                .unwrap_or(0.0)
                .max(0.0)
        })
        .collect();
    let total: f64 = weights.iter().sum();
    let heights: Vec<f64> = if total > EPS {
        weights.iter().map(|x| h * x / total).collect()
    } else {
        vec![h / rows.len().max(1) as f64; rows.len()]
    };
    let after = param(e, n, P::PyraAcctPos, "bef") == "aft";
    let stack = param(e, n, P::PyraAcctTxMar, "step") == "stack";
    let from_top = param(e, n, P::LinDir, "fromB") == "fromT";
    // The pyramid stands at the side away from its accents (measurement
    // `testing/powerpoint-probes/smartart-algorithms`, `pyra-acct-aft`, `pyra-acct-bef`).
    let centre = if accents {
        if after { base / 2.0 } else { w - base / 2.0 }
    } else {
        w / 2.0
    };
    let mut out = Vec::new();
    let mut top = 0.0;
    for lh in heights {
        let bottom = top + lh;
        // The level's narrow and wide edges. The inverted pyramid of `fromT` stacks the
        // levels from the top, the first the widest, each turned half a turn (`pyra-fromT`).
        let (tw, bw) = if from_top {
            (slope * (h - bottom), slope * (h - top))
        } else {
            (slope * top, slope * bottom)
        };
        let y = top;
        let inset = (bw - tw) / 2.0;
        let level = Placed {
            x: centre - bw / 2.0,
            y,
            w: bw,
            h: lh,
        };
        // The background runs from the level's top corner to the box's edge, a trapezoid
        // turned half a turn whose slant follows the level's; the text runs from the level's
        // foot (`step`) or the pyramid's base (`stack`) to the edge.
        let (back, text) = if after {
            let bx = centre + tw / 2.0;
            let tx = centre + if stack { base / 2.0 } else { bw / 2.0 };
            (
                Placed {
                    x: bx,
                    y,
                    w: w - bx,
                    h: lh,
                },
                Placed {
                    x: tx,
                    y,
                    w: w - tx,
                    h: lh,
                },
            )
        } else {
            let bw_ = centre - tw / 2.0;
            let tw_ = centre - if stack { base / 2.0 } else { bw / 2.0 };
            (
                Placed {
                    x: 0.0,
                    y,
                    w: bw_,
                    h: lh,
                },
                Placed {
                    x: 0.0,
                    y,
                    w: tw_,
                    h: lh,
                },
            )
        };
        let slant = |p: &Placed| {
            let short = p.w.min(p.h);
            if short > EPS { inset / short } else { 0.0 }
        };
        out.push(Plan {
            level,
            level_adj: vec![slant(&level)],
            level_turn: if from_top { 180.0 } else { 0.0 },
            back,
            back_adj: if after {
                vec![0.0, slant(&back)]
            } else {
                vec![slant(&back), 0.0]
            },
            text,
        });
        top = bottom;
    }
    out
}

struct Plan {
    level: Placed,
    level_adj: Vec<f64>,
    level_turn: f64,
    back: Placed,
    back_adj: Vec<f64>,
    text: Placed,
}

/// Fixes the box of `node` at `p`, from `origin`, over what its constraints give it.
fn fix(e: &mut Engine<'_, '_, '_, '_>, node: usize, p: Placed, origin: (f64, f64)) {
    let (x, y) = (p.x - origin.0, p.y - origin.1);
    let f = &mut e.st[node].fixed;
    f.insert(C::L, x);
    f.insert(C::T, y);
    f.insert(C::W, p.w);
    f.insert(C::H, p.h);
    f.insert(C::CtrX, x + p.w / 2.0);
    f.insert(C::CtrY, y + p.h / 2.0);
}

/// Places the levels of `n`: each level's composite across the box at its row, or the
/// level, accent and text themselves.
pub(crate) fn place(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) -> bool {
    let rows = rows(e, n);
    let plans = geometry(e, n, &rows, w, h);
    for (r, p) in rows.iter().zip(&plans) {
        let set = |e: &mut Engine<'_, '_, '_, '_>, node: usize, q: Placed| {
            let s = &mut e.st[node];
            s.x = q.x;
            s.y = q.y;
            s.w = q.w;
            s.h = q.h;
        };
        if r.item != r.level {
            set(
                e,
                r.item,
                Placed {
                    x: 0.0,
                    y: p.level.y,
                    w,
                    h: p.level.h,
                },
            );
        } else {
            set(e, r.level, p.level);
            if let Some(b) = r.back {
                set(e, b, p.back);
            }
            if let Some(t) = r.text {
                set(e, t, p.text);
            }
        }
    }
    true
}

/// Lays out the levels of `n` in its box `w` by `h`.
pub(crate) fn lay_out(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) {
    e.scale_under(n, 1.0, 1.0, 1.0);
    let rows = rows(e, n);
    let plans = geometry(e, n, &rows, w, h);
    for (r, p) in rows.iter().zip(&plans) {
        let origin = if r.item != r.level {
            let f = &mut e.st[r.item].fixed;
            f.insert(C::W, w);
            f.insert(C::H, p.level.h);
            (0.0, p.level.y)
        } else {
            (0.0, 0.0)
        };
        if r.item != r.level {
            fix(e, r.level, p.level, origin);
            if let Some(b) = r.back {
                fix(e, b, p.back, origin);
            }
            if let Some(t) = r.text {
                fix(e, t, p.text, origin);
            }
        }
        e.st[r.level].adj.clone_from(&p.level_adj);
        e.st[r.level].turn = p.level_turn;
        if let Some(b) = r.back {
            e.st[b].adj.clone_from(&p.back_adj);
            e.st[b].turn = 180.0;
        }
    }
    e.arrange(n, w, h);
}
