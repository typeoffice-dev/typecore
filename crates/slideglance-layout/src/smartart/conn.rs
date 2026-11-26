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
//! The routing follows ECMA-376 Part 1 §21.4.2; the curved connector of a ring is measured
//! on the built-in `cycle1`, and the other constants wait for measurement.

use typecore_model::schema::{
    dgm::AlgorithmType as A, dgm::AxisType as X, dgm::ConstraintType as C, dgm::ParameterId as P,
};

use std::collections::HashMap;

use super::engine::{EPS, Engine, convert};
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
    /// The preset a curved two-dimensional connector is drawn as (`blockArc` or the
    /// `circularArrow` family), whose box is its route circle's.
    pub preset: Option<String>,
    /// The distance between the two points a line joins, which `connDist` reads.
    pub dist: Option<f64>,
}

/// The width PowerPoint gives the box of a straight vertical or horizontal line, which
/// would otherwise have none (measurement `testing/powerpoint-probes/smartart-algorithms`,
/// `hier-small-hang`).
const LINE_BOX: f64 = 91_440.0;

/// A two-dimensional connector's height against its length when no constraint sets it.
const DEFAULT_THICKNESS: f64 = 0.6;

/// How far an arc arrow whose one head sits at its start turns both its angles, radians
/// (PowerPoint 16.114 measured: 206265 sixty-thousandths of a degree on every ring).
const START_TURN: f64 = 0.06;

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
    let at = e.tree.nodes.iter().enumerate().position(|(i, n)| {
        n.point == p
            && e.kind(i) != Some(A::Conn)
            && if name.is_empty() {
                n.shape.as_ref().is_some_and(|s| s.preset.is_some())
            } else {
                n.name == name
            }
    });
    // A node named for the connector that no layout node of the point carries is the one
    // of that name wherever it stands (built-in `cycle8`: `dummy1b`, a mark made under the
    // first node, is the end of the connector that follows it).
    at.or_else(|| {
        (!name.is_empty())
            .then(|| {
                e.tree
                    .nodes
                    .iter()
                    .enumerate()
                    .position(|(i, n)| n.name == name && e.kind(i) != Some(A::Conn))
            })
            .flatten()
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

fn sq(v: f64) -> f64 {
    v * v
}

/// A node's absolute box: left, top, width, height.
type Rect4 = (f64, f64, f64, f64);

/// The circle the members of the ring `ring` stand on: the one through three of them, the
/// first, one a third of the way and one two thirds of the way along (a partial arc has its
/// centre off its box). `None` with fewer than three members or members on no circle.
fn ring_circle(e: &Engine<'_, '_, '_, '_>, ring: usize) -> Option<((f64, f64), f64)> {
    // The first node of a ring that puts one in its middle (`ctrShpMap="fNode"`) is not on it.
    let skip = usize::from(param(e, ring, P::CtrShpMap, "none") == "fNode");
    let members: Vec<(f64, f64)> = e.tree.nodes[ring]
        .children
        .iter()
        .filter(|k| e.kind(**k) != Some(A::Conn))
        .skip(skip)
        .filter(|k| e.st[**k].w > 0.0 || e.st[**k].h > 0.0)
        .map(|k| {
            let (x, y) = e.origin(*k);
            (x + e.st[*k].w / 2.0, y + e.st[*k].h / 2.0)
        })
        .collect();
    if members.len() < 3 {
        let (rx, ry) = e.origin(ring);
        let centre = (rx + e.st[ring].w / 2.0, ry + e.st[ring].h / 2.0);
        let first = members.first()?;
        return Some((
            centre,
            (sq(first.0 - centre.0) + sq(first.1 - centre.1)).sqrt(),
        ));
    }
    let n = members.len();
    let (p, q, r) = (members[0], members[n / 3], members[2 * n / 3]);
    let d = 2.0 * (p.0 * (q.1 - r.1) + q.0 * (r.1 - p.1) + r.0 * (p.1 - q.1));
    if d.abs() < EPS {
        return None;
    }
    let (pp, qq, rr) = (sq(p.0) + sq(p.1), sq(q.0) + sq(q.1), sq(r.0) + sq(r.1));
    let ux = (pp * (q.1 - r.1) + qq * (r.1 - p.1) + rr * (p.1 - q.1)) / d;
    let uy = (pp * (r.0 - q.0) + qq * (p.0 - r.0) + rr * (q.0 - p.0)) / d;
    Some(((ux, uy), (sq(p.0 - ux) + sq(p.1 - uy)).sqrt()))
}

/// What [`ring_arc`] decides: the preset, its adjust values as fractions of 100000, and the
/// square box's left, top and side.
struct RingArc {
    preset: String,
    adjust: Vec<f64>,
    left: f64,
    top: f64,
    side: f64,
}

/// The arc of a curved two-dimensional connector between two nodes of a ring: its preset,
/// the preset's adjust values as fractions of 100000, and its box (measured on the built-in
/// `cycle1`): the route is the
/// ring circle from where it leaves the first node's outline to where it enters the
/// second's, the thickness 0.6 of the connector's height, the head as wide as that height
/// and half as long, and the box the circle's plus half the thickness and the head's width.
fn ring_arc(
    e: &Engine<'_, '_, '_, '_>,
    c: usize,
    ring: usize,
    nodes: (usize, usize),
    boxes: (Rect4, Rect4),
) -> Option<RingArc> {
    let (sb, db) = boxes;
    let node_c = |b: Rect4| (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
    let (sc, dc) = (node_c(sb), node_c(db));
    let (centre, radius) = ring_circle(e, ring)?;
    if radius <= EPS
        || ((sq(sc.0 - centre.0) + sq(sc.1 - centre.1)).sqrt() - radius).abs() > 1.0
        || ((sq(dc.0 - centre.0) + sq(dc.1 - centre.1)).sqrt() - radius).abs() > 1.0
    {
        return None;
    }
    let angle = |p: (f64, f64)| libm::atan2(p.1 - centre.1, p.0 - centre.0);
    // Points named by `begPts` and `endPts` other than `radial` are where the arc starts and
    // ends, their angles about the ring's centre (built-in `verticalcurvedlist`: the centres
    // of two marks a quarter turn apart); `radial` ends it on the nodes' outlines.
    let named = |k: P| {
        let t = param(e, c, k, "radial");
        t.split_whitespace()
            .next()
            .filter(|n| !matches!(*n, "radial" | "auto"))
            .map(str::to_string)
    };
    if let (Some(bn), Some(en)) = (named(P::BegPts), named(P::EndPts))
        && let (Some(pa), Some(pb)) = (point_of(sb, &bn), point_of(db, &en))
    {
        let turn = |t: f64| t.rem_euclid(std::f64::consts::TAU);
        return arc_shape(
            e,
            c,
            centre,
            radius,
            (turn(angle(pa)), turn(angle(pb))),
            (0.0, 0.0),
            Route::default(),
        );
    }
    let inside = |b: Rect4, round: bool, t: f64| {
        let (x, y) = (
            centre.0 + radius * libm::cos(t) - b.0 - b.2 / 2.0,
            centre.1 + radius * libm::sin(t) - b.1 - b.3 / 2.0,
        );
        if round {
            sq(x / (b.2 / 2.0)) + sq(y / (b.3 / 2.0)) <= 1.0
        } else {
            x.abs() <= b.2 / 2.0 && y.abs() <= b.3 / 2.0
        }
    };
    // The angle past which the circle leaves (`dir` 1) or has not yet entered (`dir` -1) a node.
    let edge = |b: Rect4, round: bool, dir: f64| {
        let from = angle(node_c(b));
        let (mut lo, mut hi) = (0.0, std::f64::consts::PI);
        for _ in 0..80 {
            let mid = (lo + hi) / 2.0;
            if inside(b, round, from + dir * mid) {
                lo = mid
            } else {
                hi = mid
            }
        }
        from + dir * lo
    };
    let turn = |a: f64| a.rem_euclid(std::f64::consts::TAU);
    let a = turn(edge(sb, is_round(e, nodes.0), 1.0));
    let b = turn(edge(db, is_round(e, nodes.1), -1.0));
    let route = Route {
        long: param(e, c, P::ConnRout, "stra") == "longCurve",
        ring: true,
    };
    arc_shape(e, c, centre, radius, (a, b), (0.0, 0.0), route)
}

/// The arc of a curved two-dimensional connector between the marks of two nodes that are not
/// on a ring: the circle of the connector's `diam` through the two marks (the top left of
/// each), the one that runs clockwise from the first to the second in under half a turn
/// (built-in `cycle8`: wedge arrows between marks made on a pie's circle).
fn chord_arc(e: &Engine<'_, '_, '_, '_>, c: usize, boxes: (Rect4, Rect4)) -> Option<RingArc> {
    let v = e.values(c);
    let diam = v.get(&C::Diam).copied().filter(|d| *d > EPS)?;
    let radius = diam / 2.0;
    let first = |k: P, default: &str| {
        param(e, c, k, default)
            .split_whitespace()
            .next()
            .unwrap_or(default)
            .to_string()
    };
    let at = |b: Rect4, name: &str| point_of(b, name).unwrap_or((b.0, b.1));
    let (a, b) = (
        at(boxes.0, &first(P::BegPts, "tL")),
        at(boxes.1, &first(P::EndPts, "tL")),
    );
    // `curve` is the arc of under half a turn; `longCurve` runs on clockwise whatever its
    // length.
    let long = param(e, c, P::ConnRout, "stra") == "longCurve";
    let (mx, my) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let d = (sq(b.0 - a.0) + sq(b.1 - a.1)).sqrt();
    if d <= EPS || d > diam + EPS {
        return None;
    }
    let h = (sq(radius) - sq(d / 2.0)).max(0.0).sqrt();
    let (ux, uy) = ((b.0 - a.0) / d, (b.1 - a.1) / d);
    let turn = |t: f64| t.rem_euclid(std::f64::consts::TAU);
    // The circle whose centre lies to the left of the way from the first mark to the second,
    // so that the clockwise arc between them is the short one.
    let centre = (mx - uy * h, my + ux * h);
    let angle = |p: (f64, f64)| libm::atan2(p.1 - centre.1, p.0 - centre.0);
    let (ta, tb) = (turn(angle(a)), turn(angle(b)));
    let sweep = (tb - ta).rem_euclid(std::f64::consts::TAU);
    if !long && sweep > std::f64::consts::PI + 1e-9 {
        return None;
    }
    arc_shape(
        e,
        c,
        centre,
        radius,
        (ta, tb),
        (0.0, 0.0),
        Route { long, ring: false },
    )
}

/// The route an arc arrow takes: the long kind (`longCurve`), and whether it runs between two
/// nodes of a ring.
#[derive(Clone, Copy, Default)]
struct Route {
    long: bool,
    ring: bool,
}

/// The preset, adjust values and box of the arc of `radius` about `centre` from angle `a` to
/// angle `b` (radians clockwise from the positive x axis) with the box `shift` before the
/// centre.
fn arc_shape(
    e: &Engine<'_, '_, '_, '_>,
    c: usize,
    centre: (f64, f64),
    radius: f64,
    (a, b): (f64, f64),
    shift: (f64, f64),
    route: Route,
) -> Option<RingArc> {
    let Route {
        long,
        ring: on_ring,
    } = route;
    let turn = |t: f64| t.rem_euclid(std::f64::consts::TAU);
    let sweep = (b - a).rem_euclid(std::f64::consts::TAU);
    let v = e.values(c);
    let head_w = v.get(&C::H).copied()?;
    let thick = head_w * DEFAULT_THICKNESS;
    let diam = radius * 2.0;
    let beg_arrow = param(e, c, P::BegSty, "noArr") == "arr";
    let end_arrow = param(e, c, P::EndSty, "arr") != "noArr";
    let units = 60_000.0 * 180.0 / std::f64::consts::PI;
    let deg = |t: f64| (t * units + 0.5).floor() / 100_000.0;
    if !beg_arrow && !end_arrow {
        let side = diam + thick / 2.0;
        return Some(RingArc {
            preset: "blockArc".to_string(),
            adjust: vec![deg(a), deg(b), thick / side],
            left: centre.0 - shift.0 - side / 2.0,
            top: centre.1 - shift.1 - side / 2.0,
            side,
        });
    }
    let head_len = (head_w / 2.0).min(radius * sweep);
    let side = diam + thick / 2.0 + head_w;
    let head = turn(2.0 * libm::asin(head_len / diam));
    // Two heads leave a head's length of the arc at each end. One head turns the arrow left
    // when the route is the long kind xor the head sits at the start; on a ring a head at the
    // start also turns both of the arrow's angles by `START_TURN`, back for the left arrow and
    // on for the other (PowerPoint 16.114 measured on rings of three and
    // five nodes with each head and route, `smartart-algorithms` readings-consts `ring-*`).
    let start_turn = if beg_arrow && on_ring {
        START_TURN
    } else {
        0.0
    };
    let (preset, tip, tail) = if beg_arrow && end_arrow {
        ("leftRightCircularArrow", turn(b - head), turn(a + head))
    } else if long != beg_arrow {
        (
            "leftCircularArrow",
            turn(a + head - start_turn),
            turn(b - start_turn),
        )
    } else {
        (
            "circularArrow",
            turn(b - head + start_turn),
            turn(a + start_turn),
        )
    };
    Some(RingArc {
        preset: preset.to_string(),
        adjust: vec![
            (thick / side * 100_000.0 + 0.5).floor() / 100_000.0,
            deg(head),
            deg(tip),
            deg(tail),
            ((head_w / side * 100_000.0 - thick / side * 50_000.0) + 0.5).floor() / 100_000.0,
        ],
        left: centre.0 - shift.0 - side / 2.0,
        top: centre.1 - shift.1 - side / 2.0,
        side,
    })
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
        // A two-dimensional connector that names the nodes it joins is routed between them
        // even in a flow, not kept to its slot (built-in `numbereddotshorizontal`: the bar
        // between two numbered circles).
        let joins_named = !one
            && !param(e, c, P::SrcNode, "").is_empty()
            && !param(e, c, P::DstNode, "").is_empty();
        if !joins_named
            && parent.is_some_and(|p| e.in_flow(p) && !(one && e.kind(p) == Some(A::Snake)))
        {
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
            if !one {
                e.st[c].adj = arrow_adjust(&v);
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
        // A connector that stands on the document point joins the nodes its `srcNode` and
        // `dstNode` name (built-in `verticalcurvedlist`: the arc between two marks).
        let found = ends(e, c)
            .and_then(|(s, d)| Some((drawn(e, s, &src_name)?, drawn(e, d, &dst_name)?)))
            .or_else(|| {
                (!src_name.is_empty() && !dst_name.is_empty()).then(|| {
                    let by = |name: &str| {
                        e.tree
                            .nodes
                            .iter()
                            .enumerate()
                            .position(|(i, n)| n.name == name && e.kind(i) != Some(A::Conn))
                    };
                    Some((by(&src_name)?, by(&dst_name)?))
                })?
            });
        // Marks of one name that every node makes (`numCircle` of each item): the connector
        // between two nodes joins the one before it to the one after it, in the tree's order,
        // not the first mark of that name twice (built-in `numbereddotshorizontal`).
        let found = found.map(|(s, d)| {
            if s != d || src_name != dst_name || src_name.is_empty() {
                return (s, d);
            }
            let marks: Vec<usize> = (0..e.tree.nodes.len())
                .filter(|i| e.tree.nodes[*i].name == src_name && e.kind(*i) != Some(A::Conn))
                .collect();
            let before = marks.iter().rev().find(|i| **i < c).copied();
            let after = marks.iter().find(|i| **i > c).copied();
            match (before, after) {
                (Some(b), Some(a)) => (b, a),
                _ => (s, d),
            }
        });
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
        // Marks at one place still have an arc through them (built-in `cycle8`: the arrow
        // round a single wedge runs from the top left to the top right of one mark).
        let marked = matches!(param(e, c, P::ConnRout, "stra"), "curve" | "longCurve")
            && !parent.is_some_and(|p| e.kind(p) == Some(A::Cycle))
            && !src_name.is_empty();
        if dist <= EPS && !marked {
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
            // The first point of a list that faces the other node (built-in `bprocess3`:
            // `midR bCtr` leaves a node by its right side when the next is to the right and
            // by its bottom when the next is a row down and to the left).
            let facing = |list: &str, leaving: bool| {
                let toward = |point: &str| {
                    let sign = if leaving { 1.0 } else { -1.0 };
                    match point {
                        "midR" => dx * sign > EPS,
                        "midL" => dx * sign < -EPS,
                        "bCtr" | "bL" | "bR" => dy * sign > EPS,
                        "tCtr" | "tL" | "tR" => dy * sign < -EPS,
                        _ => true,
                    }
                };
                let mut words = list.split_whitespace();
                let first = words.next().unwrap_or("auto");
                let chosen = std::iter::once(first)
                    .chain(words)
                    .find(|w| toward(w))
                    .unwrap_or(first);
                chosen.to_string()
            };
            let (bn, en) = (facing(&beg_pt, true), facing(&end_pt, false));
            let b = point_of(sb, &bn).or(point_of(sb, auto_beg)).unwrap_or(sc);
            let t = point_of(db, &en).or(point_of(db, auto_end)).unwrap_or(dc);
            let exit = if point_of(sb, &bn).is_some() {
                bn.as_str()
            } else {
                auto_beg
            };
            let route = param(e, c, P::ConnRout, "stra").to_string();
            // `begPad` moves the line's start out of the node it leaves and `endPad` stops it
            // short of the node it reaches, along the way the line leaves (measurement,
            // built-in `bprocess3`: a pad of -0.05 starts the line 1800 EMU inside the node,
            // one of 0.9 ends it 32400 EMU short); the bend stays halfway between the points.
            let (centre_b, centre_t) = (b, t);
            let (ex, ey) = match exit {
                "bCtr" | "bL" | "bR" => (0.0, 1.0),
                "tCtr" | "tL" | "tR" => (0.0, -1.0),
                "midL" => (-1.0, 0.0),
                _ => (1.0, 0.0),
            };
            let pads = e.values(c);
            let (beg_pad, end_pad) = (
                pads.get(&C::BegPad).copied().unwrap_or(0.0),
                pads.get(&C::EndPad).copied().unwrap_or(0.0),
            );
            let b = (b.0 + ex * beg_pad, b.1 + ey * beg_pad);
            let t = (t.0 - ex * end_pad, t.1 - ey * end_pad);
            routed[c].dist = Some(
                ((centre_t.0 - centre_b.0) * (centre_t.0 - centre_b.0)
                    + (centre_t.1 - centre_b.1) * (centre_t.1 - centre_b.1))
                    .sqrt(),
            );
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
                            let mid = (((centre_b.1 + centre_t.1) / 2.0) - oy).floor();
                            vec![
                                PathCmd::Move(p0.0, p0.1),
                                PathCmd::Line(p0.0, mid),
                                PathCmd::Line(p3.0, mid),
                                PathCmd::Line(p3.0, p3.1),
                            ]
                        } else {
                            let mid = (((centre_b.0 + centre_t.0) / 2.0) - ox).floor();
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
            if let Some(dist) = routed[c].dist {
                e.relay_text(c, dist);
            }
            continue;
        }
        if matches!(param(e, c, P::ConnRout, "stra"), "curve" | "longCurve")
            && parent.is_some_and(|p| e.kind(p) == Some(A::Cycle))
            && let Some(done) = ring_arc(e, c, parent.unwrap_or(0), (s, d), (sb, db))
        {
            routed[c].preset = Some(done.preset);
            e.st[c].adj = done.adjust;
            e.st[c].w = done.side;
            e.st[c].h = done.side;
            e.st[c].x = done.left - px;
            e.st[c].y = done.top - py;
            e.st[c].rot = 0.0;
            continue;
        }
        if marked && let Some(done) = chord_arc(e, c, (sb, db)) {
            routed[c].preset = Some(done.preset);
            e.st[c].adj = done.adjust;
            e.st[c].w = done.side;
            e.st[c].h = done.side;
            e.st[c].x = done.left - px;
            e.st[c].y = done.top - py;
            e.st[c].rot = 0.0;
            continue;
        }
        let ts = reach(sb.2, sb.3, ux, uy, is_round(e, s));
        let td = reach(db.2, db.3, ux, uy, is_round(e, d));
        let gap = (dist - ts - td).max(0.0);
        let v = e.values(c);
        let (sx, sy) = e.st[c].scale;
        // A connector with no head at either end is a plain bar as long as the gap and as
        // thick as `stemThick` (built-in `numbereddotshorizontal`).
        let bar = !routed[c].head && !routed[c].tail;
        let length = if bar {
            gap
        } else {
            v.get(&C::W).map(|w| (w * sx).min(gap)).unwrap_or(gap)
        };
        let thick = match (bar, v.get(&C::StemThick), v.get(&C::H)) {
            (true, Some(t), _) => *t * sy,
            (_, _, Some(h)) => *h * sy,
            _ => length * DEFAULT_THICKNESS,
        };
        if bar {
            routed[c].preset = Some("rect".to_string());
        }
        let mid = ts + gap / 2.0;
        let (cx, cy) = (sc.0 + ux * mid, sc.1 + uy * mid);
        let adjust = arrow_adjust(&v);
        let s = &mut e.st[c];
        s.w = length;
        s.h = thick;
        s.x = cx - length / 2.0 - px;
        s.y = cy - thick / 2.0 - py;
        s.rot = libm::atan2(uy, ux).to_degrees();
        s.adj = adjust;
    }
}

/// The adjust values of an arrow a connector draws, as fractions: its stem is 0.6 of its head's
/// width and the head 0.5 as long as it is wide unless `stemThick`, `wArH` and `hArH` say
/// otherwise (measurement `conn-lin-2D`, built-in `process2`, `lprocess1`: `stemThick` over
/// `hArH`, and `wArH` over `hArH`).
fn arrow_adjust(v: &HashMap<C, f64>) -> Vec<f64> {
    let head = v.get(&C::HArH).copied().filter(|h| *h > 0.0);
    // `stemThick` is a length and the two others factors: the numbers are compared.
    let ratio = |k: C, default: f64| match (v.get(&k), head) {
        (Some(x), Some(h)) => (convert(*x, &k, &C::HArH) / h).clamp(0.0, 1.0),
        _ => default,
    };
    vec![ratio(C::StemThick, 0.6), ratio(C::WArH, 0.5)]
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
