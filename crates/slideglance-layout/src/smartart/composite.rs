//! `composite` (SmartArt.framework `CCompositeAlgorithm`, REA ev_6aeb1683, ev_e21511a5):
//! every child where its constraints put it (`l`, `t`, `r`, `b`, `ctrX`, `ctrY`, `w`, `h`
//! and their offsets), moved back inside the composite where its far edge passes it; when
//! the children need more than the composite's box they shrink, never grow, each axis by
//! its own factor, or both by the smaller one when `ar` is set.

use slideglance_model::schema::dgm::{AlgorithmType as A, ConstraintType as C, ParameterId as P};

use super::engine::{EPS, Engine};
use super::place::{number, param};

/// Where the constraints of child `c` put it, before it is moved back inside: its left,
/// top, width and height.
fn spot(e: &Engine<'_, '_, '_, '_>, c: usize) -> (f64, f64, f64, f64) {
    let v = e.values(c);
    let get = |k: C| v.get(&k).copied();
    let off = |k: C| get(k).unwrap_or(0.0);
    let (sx, sy) = e.st[c].scale;
    let (mut cw, mut ch) = (e.st[c].w, e.st[c].h);
    if get(C::W).is_none()
        && let (Some(l), Some(r)) = (get(C::L), get(C::R))
    {
        cw = (r + off(C::ROff) - l - off(C::LOff)) * sx;
    }
    if get(C::H).is_none()
        && let (Some(t), Some(b)) = (get(C::T), get(C::B))
    {
        ch = (b + off(C::BOff) - t - off(C::TOff)) * sy;
    }
    cw += off(C::WOff);
    ch += off(C::HOff);
    let x = if let Some(l) = get(C::L) {
        l + off(C::LOff)
    } else if let Some(cx) = get(C::CtrX) {
        cx + off(C::CtrXOff) - cw / 2.0
    } else if let Some(r) = get(C::R) {
        r + off(C::ROff) - cw
    } else {
        0.0
    };
    let y = if let Some(t) = get(C::T) {
        t + off(C::TOff)
    } else if let Some(cy) = get(C::CtrY) {
        cy + off(C::CtrYOff) - ch / 2.0
    } else if let Some(b) = get(C::B) {
        b + off(C::BOff) - ch
    } else {
        0.0
    };
    // A position the search scales with the children: the box they are placed in shrinks
    // with them.
    if matches!(
        e.kind(c),
        Some(A::Lin | A::Snake | A::Cycle | A::HierChild | A::HierRoot | A::Pyra)
    ) && e.holds_only_spaces(c)
    {
        return (x * sx, y * sy, 0.0, 0.0);
    }
    (x * sx, y * sy, cw.max(0.0), ch.max(0.0))
}

pub(crate) fn place(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) -> bool {
    // A composite its rule lets grow keeps a child below its box where it is: the box grows
    // to it instead.
    let grows = super::tx::unbounded(e, n, &C::H);
    for c in e.tree.nodes[n].children.clone() {
        let (x, y, cw, ch) = spot(e, c);
        let x = if w > 0.0 && x + cw > w + EPS {
            w - cw
        } else {
            x
        };
        let y = if h > 0.0 && y + ch > h + EPS && !grows {
            h - ch
        } else {
            y
        };
        let s = &mut e.st[c];
        s.w = cw;
        s.h = ch;
        s.x = x;
        s.y = y;
    }
    true
}

/// The box the children of `n` take where their constraints put them, before any is moved
/// back inside (SmartArt.framework 0x201aa0, REA ev_6aeb1683).
fn wanted(e: &Engine<'_, '_, '_, '_>, n: usize) -> Option<(f64, f64, f64, f64)> {
    let mut out: Option<(f64, f64, f64, f64)> = None;
    for c in e.tree.nodes[n].children.clone() {
        if e.kind(c) == Some(A::Sp) {
            continue;
        }
        let (x, y, cw, ch) = spot(e, c);
        if cw <= 0.0 && ch <= 0.0 {
            continue;
        }
        let b = (x, y, x + cw, y + ch);
        out = Some(match out {
            None => b,
            Some(o) => (o.0.min(b.0), o.1.min(b.1), o.2.max(b.2), o.3.max(b.3)),
        });
    }
    out
}

/// The box the children of `n` take as placed, every child with a size counted.
fn placed(e: &Engine<'_, '_, '_, '_>, n: usize) -> Option<(f64, f64, f64, f64)> {
    let mut out: Option<(f64, f64, f64, f64)> = None;
    for c in &e.tree.nodes[n].children {
        let s = &e.st[*c];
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

/// Lays out the children of `n` in its box `w` by `h`, shrinking them when they need more:
/// each axis by the room over what the children want, or both by the smaller in a room of
/// aspect `ar` when it is set, and the children centred in the box (measurement
/// `testing/powerpoint-probes/smartart-algorithms`, `composite-fixed`, `composite-ar`).
pub(crate) fn lay_out(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) {
    e.scale_under(n, 1.0, 1.0, 1.0);
    e.arrange(n, w, h);
    let Some((x0, y0, x1, y1)) = wanted(e, n) else {
        return;
    };
    let need_w = x1 - x0.min(0.0);
    let need_h = y1 - y0.min(0.0);
    // With `ar` set the box is already of that aspect (`Engine::aspect_box`), and both
    // axes shrink by the smaller factor.
    let ar = number(e, n, P::Ar, 0.0).abs();
    let (room_w, room_h) = (w, h);
    let fx = if need_w > room_w + EPS {
        room_w / need_w
    } else {
        1.0
    };
    let fy = if need_h > room_h + EPS {
        room_h / need_h
    } else {
        1.0
    };
    if fx < 1.0 || fy < 1.0 {
        let (fx, fy) = if ar > EPS {
            let m = fx.min(fy);
            (m, m)
        } else {
            (fx, fy)
        };
        e.scale_under(n, fx, fy, fx.min(fy));
        e.arrange(n, w, h);
    }
    // Aligned in the box as `horzAlign` and `vertAlign` say, the centre by default, shrunk
    // or not, by the box of every child, spaces included (`accentedpicture`: a picture
    // narrower than the box stands in its middle; `balance1`'s `dummyMaxCanvas` spans the
    // box so nothing moves).
    let Some((x0, y0, x1, y1)) = placed(e, n) else {
        return;
    };
    let dx = match param(e, n, P::HorzAlign, "ctr") {
        "none" => 0.0,
        "l" => -x0,
        "r" => w - x1,
        _ => (w - (x1 - x0)) / 2.0 - x0,
    };
    let dy = match param(e, n, P::VertAlign, "mid") {
        "none" => 0.0,
        "t" => -y0,
        "b" => h - y1,
        _ => (h - (y1 - y0)) / 2.0 - y0,
    };
    for c in e.tree.nodes[n].children.clone() {
        e.st[c].x += dx;
        e.st[c].y += dy;
    }
}
