//! `conn`: the connectors between nodes, routed once every node is placed.
//!
//! A connector stands for a transition point: a parent transition joins its connection's
//! source and destination, a sibling transition the node it follows and the next sibling
//! node (the first again after the last). `srcNode` and `dstNode` name the layout nodes
//! of those points it joins; without them it joins the first drawn node of each point.
//! A two-dimensional connector (`dim="2D"`) is its shape laid along the line between the
//! two nodes, in the gap between their outlines; a one-dimensional one is a line from
//! `begPts` to `endPts` routed by `connRout`. A connector in a `lin` or `snake` flow keeps
//! the place the flow gave it.
//!
//! SmartArt.framework's `CConnectorAlgorithm` was located (REA ev_89c8f408) but its
//! routing was not read; the rules here follow ECMA-376 Part 1 §21.4.2 and their
//! constants wait for measurement.

use slideglance_model::schema::dgm::{
    AlgorithmType as A, AxisType as X, ConstraintType as C, ParameterId as P,
};

use super::engine::{EPS, Engine};
use super::model::Kind;
use super::place::param;

/// How a one-dimensional connector is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Straight,
    Bent,
    Curved,
}

/// What routing decided for a connector node.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Routed {
    /// A line rather than a shape.
    pub line: bool,
    pub route: Route,
    pub flip_h: bool,
    pub flip_v: bool,
    pub head: bool,
    pub tail: bool,
}

/// A two-dimensional connector's height against its length when no constraint sets it.
const DEFAULT_THICKNESS: f64 = 0.6;

/// The points a connector node joins.
fn ends(e: &Engine<'_, '_, '_>, c: usize) -> Option<(usize, usize)> {
    let m = e.model;
    let p = e.tree.nodes[c].point;
    let parent = m.parent(p)?;
    match m.kind(p) {
        Kind::ParTrans => {
            // The node whose connection this transition belongs to follows it.
            let dest = m.axis(p, &X::FollowSib, None).into_iter().next()?;
            Some((parent, dest))
        }
        Kind::SibTrans => {
            let before = m
                .axis(p, &X::PrecedSib, None)
                .into_iter()
                .rev()
                .find(|q| matches!(m.kind(*q), Kind::Node | Kind::Asst))?;
            let nodes: Vec<usize> = m.node_children(parent).collect();
            let i = nodes.iter().position(|q| *q == before)?;
            let next = *nodes.get(i + 1).or(nodes.first())?;
            Some((before, next))
        }
        _ => None,
    }
}

/// The drawn layout node for point `p`, named `name` when one is given.
fn drawn(e: &Engine<'_, '_, '_>, p: usize, name: &str) -> Option<usize> {
    e.tree.nodes.iter().enumerate().position(|(i, n)| {
        n.point == p
            && e.kind(i) != Some(A::Conn)
            && if name.is_empty() {
                n.shape.as_ref().is_some_and(|s| s.preset.is_some())
            } else {
                n.name == name
            }
    })
}

/// A named point of a box (`ST_ConnectorPoint`), or `None` for `auto`.
fn point_of(b: (f64, f64, f64, f64), name: &str) -> Option<(f64, f64)> {
    let (x, y, w, h) = b;
    Some(match name {
        "bCtr" => (x + w / 2.0, y + h),
        "tCtr" => (x + w / 2.0, y),
        "midL" => (x, y + h / 2.0),
        "midR" => (x + w, y + h / 2.0),
        "ctr" => (x + w / 2.0, y + h / 2.0),
        "bL" => (x, y + h),
        "bR" => (x + w, y + h),
        "tL" => (x, y),
        "tR" => (x + w, y),
        _ => return None,
    })
}

/// How far from the centre of a box `w` by `h` its outline is along `(ux, uy)`.
fn reach(w: f64, h: f64, ux: f64, uy: f64, round: bool) -> f64 {
    let (a, b) = (w / 2.0, h / 2.0);
    if a <= EPS || b <= EPS {
        return 0.0;
    }
    if round {
        let (p, q) = (ux / a, uy / b);
        1.0 / (p * p + q * q).sqrt()
    } else {
        let tx = if ux.abs() > EPS {
            a / ux.abs()
        } else {
            f64::INFINITY
        };
        let ty = if uy.abs() > EPS {
            b / uy.abs()
        } else {
            f64::INFINITY
        };
        tx.min(ty)
    }
}

fn is_round(e: &Engine<'_, '_, '_>, n: usize) -> bool {
    e.tree.nodes[n]
        .shape
        .as_ref()
        .and_then(|s| s.preset.as_deref())
        .is_some_and(|p| matches!(p, "ellipse" | "circle" | "donut" | "pie" | "blockArc"))
}

/// Routes every connector of the tree, filling `routed` by node.
pub(crate) fn route(e: &mut Engine<'_, '_, '_>, routed: &mut [Routed]) {
    #[allow(clippy::needless_range_loop)]
    for c in 0..e.tree.nodes.len() {
        if e.kind(c) != Some(A::Conn) {
            continue;
        }
        let parent = e.tree.nodes[c].parent;
        let dim = param(e, c, P::Dim, "2D").to_string();
        let beg_sty = param(e, c, P::BegSty, "noArr").to_string();
        let end_sty = param(e, c, P::EndSty, "arr").to_string();
        let one = dim == "1D" || e.tree.nodes[c].shape.as_ref().is_some_and(|s| s.conn);
        routed[c].head = beg_sty == "arr";
        routed[c].tail = end_sty != "noArr";
        if parent.is_some_and(|p| e.in_flow(p)) && !one {
            continue;
        }
        let src_name = param(e, c, P::SrcNode, "").to_string();
        let dst_name = param(e, c, P::DstNode, "").to_string();
        let found =
            ends(e, c).and_then(|(s, d)| Some((drawn(e, s, &src_name)?, drawn(e, d, &dst_name)?)));
        let Some((s, d)) = found else {
            e.st[c].w = 0.0;
            e.st[c].h = 0.0;
            continue;
        };
        let abs = |e: &Engine<'_, '_, '_>, n: usize| {
            let (x, y) = e.origin(n);
            (x, y, e.st[n].w, e.st[n].h)
        };
        let (sb, db) = (abs(e, s), abs(e, d));
        let (sc, dc) = (
            (sb.0 + sb.2 / 2.0, sb.1 + sb.3 / 2.0),
            (db.0 + db.2 / 2.0, db.1 + db.3 / 2.0),
        );
        let (dx, dy) = (dc.0 - sc.0, dc.1 - sc.1);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= EPS {
            e.st[c].w = 0.0;
            e.st[c].h = 0.0;
            continue;
        }
        let (ux, uy) = (dx / dist, dy / dist);
        let (px, py) = parent.map(|p| e.origin(p)).unwrap_or((0.0, 0.0));
        if one {
            let vertical = dy.abs() >= dx.abs();
            let beg_pt = param(e, c, P::BegPts, "auto").to_string();
            let end_pt = param(e, c, P::EndPts, "auto").to_string();
            let auto_beg = if vertical {
                if dy > 0.0 { "bCtr" } else { "tCtr" }
            } else if dx > 0.0 {
                "midR"
            } else {
                "midL"
            };
            let auto_end = match auto_beg {
                "bCtr" => "tCtr",
                "tCtr" => "bCtr",
                "midR" => "midL",
                _ => "midR",
            };
            let first = |list: &str| list.split_whitespace().next().unwrap_or("auto").to_string();
            let b = point_of(sb, &first(&beg_pt))
                .or(point_of(sb, auto_beg))
                .unwrap_or(sc);
            let t = point_of(db, &first(&end_pt))
                .or(point_of(db, auto_end))
                .unwrap_or(dc);
            let route = match param(e, c, P::ConnRout, "stra") {
                "bend" => Route::Bent,
                "curve" | "longCurve" => Route::Curved,
                _ => Route::Straight,
            };
            let (lx, ly) = (t.0 - b.0, t.1 - b.1);
            let (cx, cy) = ((b.0 + t.0) / 2.0, (b.1 + t.1) / 2.0);
            // An elbow leaving a top or bottom point runs down first.
            let exit = point_of(sb, &first(&beg_pt)).map_or(vertical, |_| {
                matches!(
                    first(&beg_pt).as_str(),
                    "tCtr" | "bCtr" | "tL" | "tR" | "bL" | "bR"
                )
            });
            let turned = route != Route::Straight && exit;
            let (w, h) = if turned {
                (ly.abs(), lx.abs())
            } else {
                (lx.abs(), ly.abs())
            };
            let s = &mut e.st[c];
            s.w = w;
            s.h = h;
            s.x = cx - w / 2.0 - px;
            s.y = cy - h / 2.0 - py;
            if turned {
                // A vertical elbow is the horizontal one turned a quarter clockwise.
                s.rot = 90.0;
                routed[c].flip_h = ly < 0.0;
                routed[c].flip_v = lx > 0.0;
            } else {
                s.rot = 0.0;
                routed[c].flip_h = lx < 0.0;
                routed[c].flip_v = ly < 0.0;
            }
            routed[c].line = true;
            routed[c].route = route;
            continue;
        }
        let ts = reach(sb.2, sb.3, ux, uy, is_round(e, s));
        let td = reach(db.2, db.3, ux, uy, is_round(e, d));
        let gap = (dist - ts - td).max(0.0);
        let v = e.values(c);
        let (sx, sy) = e.st[c].scale;
        let length = v.get(&C::W).map(|w| (w * sx).min(gap)).unwrap_or(gap);
        let thick = v
            .get(&C::H)
            .map(|h| h * sy)
            .unwrap_or(length * DEFAULT_THICKNESS);
        let mid = ts + gap / 2.0;
        let (cx, cy) = (sc.0 + ux * mid, sc.1 + uy * mid);
        let s = &mut e.st[c];
        s.w = length;
        s.h = thick;
        s.x = cx - length / 2.0 - px;
        s.y = cy - thick / 2.0 - py;
        s.rot = libm::atan2(uy, ux).to_degrees();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_is_reached_on_a_box_or_an_ellipse() {
        assert_eq!(reach(4.0, 2.0, 1.0, 0.0, false), 2.0);
        assert_eq!(reach(4.0, 2.0, 0.0, 1.0, false), 1.0);
        let r = std::f64::consts::FRAC_1_SQRT_2;
        assert!((reach(2.0, 2.0, r, r, true) - 1.0).abs() < 1e-12);
        assert_eq!(point_of((0.0, 0.0, 4.0, 2.0), "bCtr"), Some((2.0, 2.0)));
        assert_eq!(point_of((0.0, 0.0, 4.0, 2.0), "auto"), None);
    }
}
