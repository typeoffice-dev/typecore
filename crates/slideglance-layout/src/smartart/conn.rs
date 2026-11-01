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

/// One step of a one-dimensional connector's path, in EMU from its box's top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
    Move(f64, f64),
    Line(f64, f64),
    /// An arc of an ellipse `wr` by `hr` from `start` sweeping `sweep`, degrees clockwise
    /// from the positive x axis.
    Arc {
        wr: f64,
        hr: f64,
        start: f64,
        sweep: f64,
    },
}

/// What routing decided for a connector node.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Routed {
    /// A line rather than a shape.
    pub line: bool,
    pub head: bool,
    pub tail: bool,
    pub path: Option<Vec<PathCmd>>,
}

/// The width PowerPoint gives the box of a straight vertical or horizontal line, which
/// would otherwise have none (measurement `testing/powerpoint-probes/smartart-algorithms`,
/// `hier-small-hang`).
const LINE_BOX: f64 = 91_440.0;

/// A two-dimensional connector's height against its length when no constraint sets it.
const DEFAULT_THICKNESS: f64 = 0.6;

/// The points a connector node joins.
fn ends(e: &Engine<'_, '_, '_, '_>, c: usize) -> Option<(usize, usize)> {
    let m = e.model;
    let p = e.tree.nodes[c].point;
    let parent = m.parent(p)?;
    match m.kind(p) {
        Kind::ParTrans => {
            // The node whose connection this transition belongs to follows it.
            let dest = m.axis(p, &X::FollowSib).into_iter().next()?;
            Some((parent, dest))
        }
        Kind::SibTrans => {
            let before = m
                .axis(p, &X::PrecedSib)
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
fn drawn(e: &Engine<'_, '_, '_, '_>, p: usize, name: &str) -> Option<usize> {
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
pub(crate) fn reach(w: f64, h: f64, ux: f64, uy: f64, round: bool) -> f64 {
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

pub(crate) fn is_round(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    e.tree.nodes[n]
        .shape
        .as_ref()
        .and_then(|s| s.preset.as_deref())
        .is_some_and(|p| matches!(p, "ellipse" | "circle" | "donut" | "pie" | "blockArc"))
}

/// Routes every connector of the tree, filling `routed` by node.
pub(crate) fn route(e: &mut Engine<'_, '_, '_, '_>, routed: &mut [Routed]) {
    #[allow(clippy::needless_range_loop)]
    for c in 0..e.tree.nodes.len() {
        if e.kind(c) != Some(A::Conn) {
            continue;
        }
        let parent = e.tree.nodes[c].parent;
        let dim = param(e, c, P::Dim, "2D").to_string();
        let beg_sty = param(e, c, P::BegSty, "noArr").to_string();
        let end_sty = param(e, c, P::EndSty, "arr").to_string();
        let one = dim == "1D";
        routed[c].head = beg_sty == "arr";
        routed[c].tail = end_sty != "noArr";
        if parent.is_some_and(|p| e.in_flow(p)) {
            // In a flow the connector keeps its slot less its pads (`begPad` and `endPad`,
            // read against the slot's length as `connDist`); a line runs through its middle
            // along the flow (measurement `conn-lin`).
            let turn = parent.map(|p| super::lin::turn(e, p)).unwrap_or(0.0);
            let along_x = turn == 0.0 || turn == 180.0;
            let slot = if along_x { e.st[c].w } else { e.st[c].h };
            let v = e.values_with(c, &[(C::ConnDist, slot)]);
            let (beg, end) = (
                v.get(&C::BegPad).copied().unwrap_or(0.0),
                v.get(&C::EndPad).copied().unwrap_or(0.0),
            );
            let back = turn == 180.0 || turn == 270.0;
            let (lead, trail) = if back { (end, beg) } else { (beg, end) };
            let st = &mut e.st[c];
            if along_x {
                st.x += lead;
                st.w = (st.w - lead - trail).max(0.0);
            } else {
                st.y += lead;
                st.h = (st.h - lead - trail).max(0.0);
            }
            if one {
                let (w, h) = (e.st[c].w, e.st[c].h);
                let (a, b) = match turn as i64 {
                    180 => ((w, h / 2.0), (0.0, h / 2.0)),
                    90 => ((w / 2.0, 0.0), (w / 2.0, h)),
                    270 => ((w / 2.0, h), (w / 2.0, 0.0)),
                    _ => ((0.0, h / 2.0), (w, h / 2.0)),
                };
                e.st[c].rot = 0.0;
                routed[c].line = true;
                routed[c].path = Some(vec![PathCmd::Move(a.0, a.1), PathCmd::Line(b.0, b.1)]);
            }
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
        let abs = |e: &Engine<'_, '_, '_, '_>, n: usize| {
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
            let (bn, en) = (first(&beg_pt), first(&end_pt));
            let b = point_of(sb, &bn).or(point_of(sb, auto_beg)).unwrap_or(sc);
            let t = point_of(db, &en).or(point_of(db, auto_end)).unwrap_or(dc);
            let exit = if point_of(sb, &bn).is_some() {
                bn.as_str()
            } else {
                auto_beg
            };
            let route = param(e, c, P::ConnRout, "stra").to_string();
            let (lx, ly) = (t.0 - b.0, t.1 - b.1);
            let len = (lx * lx + ly * ly).sqrt();
            let (mx, my) = ((b.0 + t.0) / 2.0, (b.1 + t.1) / 2.0);
            let s = &mut e.st[c];
            routed[c].line = true;
            match route.as_str() {
                // A straight line is a level line as long as the two points are apart,
                // turned to run from one to the other (measurement `hier-small-stra`).
                "stra" => {
                    s.w = len;
                    s.h = 0.0;
                    s.x = mx - len / 2.0 - px;
                    s.y = my - py;
                    s.rot = libm::atan2(ly, lx).to_degrees().rem_euclid(360.0);
                    routed[c].path = Some(vec![PathCmd::Move(0.0, 0.0), PathCmd::Line(len, 0.0)]);
                }
                // A curve is the half circle over the two points, clockwise from the first
                // (measurement `hier-small-curve`).
                "curve" | "longCurve" => {
                    let r = len / 2.0;
                    s.w = len;
                    s.h = len;
                    s.x = mx - r - px;
                    s.y = my - r - py;
                    s.rot = 0.0;
                    let start = libm::atan2(b.1 - my, b.0 - mx)
                        .to_degrees()
                        .rem_euclid(360.0);
                    routed[c].path = Some(vec![
                        PathCmd::Move(b.0 - mx + r, b.1 - my + r),
                        PathCmd::Arc {
                            wr: r,
                            hr: r,
                            start,
                            sweep: 180.0,
                        },
                    ]);
                }
                // An elbow leaves the first point the way its point faces and turns halfway;
                // when the second point is not ahead of that way the line runs straight
                // across the box the two points span (measurement `hier-small-lCtrCh`).
                _ => {
                    let down = matches!(exit, "bCtr" | "bL" | "bR");
                    let up = matches!(exit, "tCtr" | "tL" | "tR");
                    let right = exit == "midR";
                    let left = exit == "midL";
                    let ahead = (down && ly > EPS)
                        || (up && ly < -EPS)
                        || (right && lx > EPS)
                        || (left && lx < -EPS);
                    let (x0, y0) = (b.0.min(t.0), b.1.min(t.1));
                    let (mut w, mut h) = (lx.abs(), ly.abs());
                    let (mut ox, mut oy) = (x0, y0);
                    // A box thinner than `LINE_BOX` is widened to it from half of it before
                    // its nearer edge (measurement `hier-deep-lCtrCh`).
                    if w < LINE_BOX {
                        w = LINE_BOX;
                        ox = x0 - LINE_BOX / 2.0;
                    }
                    if h < LINE_BOX {
                        h = LINE_BOX;
                        oy = y0 - LINE_BOX / 2.0;
                    }
                    let local = |p: (f64, f64)| (p.0 - ox, p.1 - oy);
                    let (p0, p3) = (local(b), local(t));
                    let path = if ahead && lx.abs() > EPS && ly.abs() > EPS {
                        if down || up {
                            let mid = (p0.1 + (p3.1 - p0.1) / 2.0).floor();
                            vec![
                                PathCmd::Move(p0.0, p0.1),
                                PathCmd::Line(p0.0, mid),
                                PathCmd::Line(p3.0, mid),
                                PathCmd::Line(p3.0, p3.1),
                            ]
                        } else {
                            let mid = (p0.0 + (p3.0 - p0.0) / 2.0).floor();
                            vec![
                                PathCmd::Move(p0.0, p0.1),
                                PathCmd::Line(mid, p0.1),
                                PathCmd::Line(mid, p3.1),
                                PathCmd::Line(p3.0, p3.1),
                            ]
                        }
                    } else {
                        vec![PathCmd::Move(p0.0, p0.1), PathCmd::Line(p3.0, p3.1)]
                    };
                    s.w = w;
                    s.h = h;
                    s.x = ox - px;
                    s.y = oy - py;
                    s.rot = 0.0;
                    routed[c].path = Some(path);
                }
            }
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
