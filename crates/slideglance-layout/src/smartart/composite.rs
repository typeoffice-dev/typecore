//! `composite` (SmartArt.framework `CCompositeAlgorithm`, REA ev_6aeb1683, ev_e21511a5):
//! every child where its constraints put it (`l`, `t`, `r`, `b`, `ctrX`, `ctrY`, `w`, `h`
//! and their offsets), moved back inside the composite where its far edge passes it; when
//! the children need more than the composite's box they shrink, never grow, each axis by
//! its own factor, or both by the smaller one when `ar` is set.

use slideglance_model::schema::dgm::{ConstraintType as C, ParameterId as P};

use super::engine::{EPS, Engine};
use super::place::number;

pub(crate) fn place(e: &mut Engine<'_, '_, '_>, n: usize, w: f64, h: f64) -> bool {
    for c in e.tree.nodes[n].children.clone() {
        let v = e.values(c);
        let get = |k: C| v.get(&k).copied();
        let off = |k: C| get(k).unwrap_or(0.0);
        let (sx, sy) = e.st[c].scale;
        let (mut cw, mut ch) = (e.st[c].w, e.st[c].h);
        if get(C::W).is_none()
            && let (Some(l), Some(r)) = (get(C::L), get(C::R))
        {
            cw = (r - l) * sx;
        }
        if get(C::H).is_none()
            && let (Some(t), Some(b)) = (get(C::T), get(C::B))
        {
            ch = (b - t) * sy;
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
        let x = if w > 0.0 && x + cw > w + EPS {
            w - cw
        } else {
            x
        };
        let y = if h > 0.0 && y + ch > h + EPS {
            h - ch
        } else {
            y
        };
        let s = &mut e.st[c];
        s.w = cw.max(0.0);
        s.h = ch.max(0.0);
        s.x = x;
        s.y = y;
    }
    true
}

/// Lays out the children of `n` in its box `w` by `h`, shrinking them when they need more.
pub(crate) fn lay_out(e: &mut Engine<'_, '_, '_>, n: usize, w: f64, h: f64) {
    e.scale_under(n, 1.0, 1.0, 1.0);
    e.arrange(n, w, h);
    let Some((x0, y0, x1, y1)) = e.extent(n) else {
        return;
    };
    let need_w = x1 - x0.min(0.0);
    let need_h = y1 - y0.min(0.0);
    let fx = if need_w > EPS {
        (w / need_w).min(1.0)
    } else {
        1.0
    };
    let fy = if need_h > EPS {
        (h / need_h).min(1.0)
    } else {
        1.0
    };
    if fx >= 1.0 && fy >= 1.0 {
        return;
    }
    let (fx, fy) = if number(e, n, P::Ar, 0.0).abs() > EPS {
        let m = fx.min(fy);
        (m, m)
    } else {
        (fx, fy)
    };
    e.scale_under(n, fx, fy, fx.min(fy));
    e.arrange(n, w, h);
}
