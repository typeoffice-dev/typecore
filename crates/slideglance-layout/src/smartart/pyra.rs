//! `pyra` (SmartArt.framework `CPyramidAlgorithm`, REA ev_c59d6578, ev_6223a1d2): the
//! levels stacked in a triangle whose base is the box's width less the accent band
//! (`pyraAcctRatio`), each level as tall as its share of the box, and the accents beside
//! each level's slanted edge on the side `pyraAcctPos` names.

use slideglance_model::schema::dgm::{ConstraintType as C, ParameterId as P};

use super::engine::{EPS, Engine};
use super::place::param;

/// The roles of `n`'s children: levels, accent backgrounds and accent texts, in order.
fn roles(e: &Engine<'_, '_, '_>, n: usize) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let level = param(e, n, P::PyraLvlNode, "").to_string();
    let back = param(e, n, P::PyraAcctBkgdNode, "").to_string();
    let text = param(e, n, P::PyraAcctTxNode, "").to_string();
    let mut out = (Vec::new(), Vec::new(), Vec::new());
    for c in &e.tree.nodes[n].children {
        let name = &e.tree.nodes[*c].name;
        if !back.is_empty() && *name == back {
            out.1.push(*c);
        } else if !text.is_empty() && *name == text {
            out.2.push(*c);
        } else if level.is_empty() || *name == level {
            out.0.push(*c);
        }
    }
    out
}

pub(crate) fn place(e: &mut Engine<'_, '_, '_>, n: usize, w: f64, h: f64) -> bool {
    let (levels, backs, texts) = roles(e, n);
    if levels.is_empty() {
        return true;
    }
    let ratio = e.values(n).get(&C::PyraAcctRatio).copied().unwrap_or(0.0);
    let accents = !backs.is_empty() || !texts.is_empty();
    let band = if accents { ratio * w } else { 0.0 };
    let base = w - band;
    let slope = if h > EPS { base / h } else { 0.0 };
    let weights: Vec<f64> = levels.iter().map(|c| e.st[*c].h.max(0.0)).collect();
    let total: f64 = weights.iter().sum();
    let heights: Vec<f64> = if total > EPS {
        weights.iter().map(|x| h * x / total).collect()
    } else {
        vec![h / levels.len() as f64; levels.len()]
    };
    let after = param(e, n, P::PyraAcctPos, "bef") == "aft";
    let stack = param(e, n, P::PyraAcctTxMar, "step") == "stack";
    let from_top = param(e, n, P::LinDir, "fromB") == "fromT";
    let widest_accent = backs
        .iter()
        .chain(&texts)
        .map(|c| e.st[*c].w)
        .fold(0.0, f64::max);
    let centre = if accents {
        let m = base.max(widest_accent);
        if after { m / 2.0 } else { w - m / 2.0 }
    } else {
        w / 2.0
    };
    let mut top = 0.0;
    for (i, c) in levels.iter().enumerate() {
        let lh = heights[i];
        let bottom = top + lh;
        let width = slope * bottom;
        let y = if from_top { h - bottom } else { top };
        let s = &mut e.st[*c];
        s.w = width;
        s.h = lh;
        s.x = centre - width / 2.0;
        s.y = y;
        // The trapezoid's slant follows the triangle: its top is `slope * top` wide.
        let inset = (width - slope * top) / 2.0;
        let short = width.min(lh);
        s.adj = (short > EPS).then(|| inset / short);
        let half_mid = slope * (top + lh / 2.0) / 2.0;
        for list in [&backs, &texts] {
            if let Some(a) = list.get(i) {
                let aw = if stack && std::ptr::eq(list, &texts) {
                    band
                } else {
                    e.st[*a].w
                };
                let ax = if after {
                    centre + half_mid
                } else {
                    centre - half_mid - aw
                };
                let s = &mut e.st[*a];
                s.w = aw;
                s.h = lh;
                s.x = ax;
                s.y = y;
            }
        }
        top = bottom;
    }
    true
}

pub(crate) fn lay_out(e: &mut Engine<'_, '_, '_>, n: usize, w: f64, h: f64) {
    e.scale_under(n, 1.0, 1.0, 1.0);
    e.arrange(n, w, h);
}
