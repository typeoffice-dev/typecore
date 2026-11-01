//! `lin` (SmartArt.framework `CLinearFlow`, REA ev_81ed5a1b, ev_c24614b2, ev_6322d4bd):
//! the children end to end along `linDir` in data order, reversed for `fromR` and
//! `fromB`, with no gap of its own (gaps are space and transition nodes), aligned across by
//! `nodeVertAlign` or `nodeHorzAlign`.

use slideglance_model::schema::dgm::{AlgorithmType as A, ParameterId as P};

use super::engine::{EPS, Engine};
use super::place::param;

pub(crate) fn horizontal(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    matches!(param(e, n, P::LinDir, "fromL"), "fromL" | "fromR")
}

/// The rotation a connector in the flow takes to point along `linDir`, in degrees.
pub(crate) fn turn(e: &Engine<'_, '_, '_, '_>, n: usize) -> f64 {
    match param(e, n, P::LinDir, "fromL") {
        "fromR" => 180.0,
        "fromT" => 90.0,
        "fromB" => 270.0,
        _ => 0.0,
    }
}

pub(crate) fn place(e: &mut Engine<'_, '_, '_, '_>, n: usize) -> bool {
    let across_h = horizontal(e, n);
    let reversed = matches!(param(e, n, P::LinDir, "fromL"), "fromR" | "fromB");
    let align = if across_h {
        match param(e, n, P::NodeVertAlign, "mid") {
            "t" => 0,
            "b" => 2,
            _ => 1,
        }
    } else {
        match param(e, n, P::NodeHorzAlign, "ctr") {
            "l" => 0,
            "r" => 2,
            _ => 1,
        }
    };
    let mut children = e.tree.nodes[n].children.clone();
    if reversed {
        children.reverse();
    }
    let size = |e: &Engine<'_, '_, '_, '_>, c: usize| {
        if across_h {
            (e.st[c].w, e.st[c].h)
        } else {
            (e.st[c].h, e.st[c].w)
        }
    };
    let widest = children.iter().map(|c| size(e, *c).1).fold(0.0, f64::max);
    let turn = turn(e, n);
    let mut at = 0.0;
    let mut centre: Option<f64> = None;
    for c in children {
        let (along, across) = size(e, c);
        let cross = match align {
            0 => 0.0,
            2 => widest - across,
            _ => {
                let mid = *centre.get_or_insert(across / 2.0);
                mid - across / 2.0
            }
        };
        if align == 1 {
            centre = Some(cross + across / 2.0);
        }
        let (x, y) = if across_h { (at, cross) } else { (cross, at) };
        e.st[c].x = x;
        e.st[c].y = y;
        if e.kind(c) == Some(A::Conn) {
            e.st[c].rot = turn;
        }
        at += along;
    }
    true
}

/// Cuts each child's cross size to the room of `n` before the search, as a `lin` with
/// `fallback="1D"` does (ev_6322d4bd); the cut holds for the placement after it.
pub(crate) fn clamp_cross(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) {
    if e.kind(n) != Some(A::Lin) {
        return;
    }
    let across_h = horizontal(e, n);
    let room = if across_h { h } else { w };
    for c in e.tree.nodes[n].children.clone() {
        let (cw, ch) = e.size_of(c, w, h);
        let over = if across_h { ch } else { cw };
        if over > room + EPS {
            e.st[c].clamp = Some((across_h, room));
        }
    }
}
