//! A [`Definition`] evaluated at a size: its paths, its text rectangle and its
//! connection sites.

use std::collections::BTreeMap;

use super::formula::{
    ArcSegment, arc_segments, builtin_variables, evaluate_formula, resolve_value,
};
use super::{Cmd, Definition, PathFill, preset};

/// One command of an evaluated path, in the units of the box it was evaluated in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCommand {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    QuadTo {
        control: (f64, f64),
        end: (f64, f64),
    },
    CubicTo {
        control1: (f64, f64),
        control2: (f64, f64),
        end: (f64, f64),
    },
    /// An elliptical arc from the pen, as SVG states one.
    ArcTo(ArcSegment),
    Close,
}

/// One command of a path with its operands resolved, in the path's own units: an arc keeps
/// its radii and angles (60,000ths of a degree) as the definition states them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Resolved {
    Move(f64, f64),
    Line(f64, f64),
    Quad([f64; 4]),
    Cubic([f64; 6]),
    Arc {
        wr: f64,
        hr: f64,
        start: f64,
        swing: f64,
    },
    Close,
}

/// One path with its operands resolved ([`Definition::resolved_paths`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResolvedPath {
    /// `@w` and `@h`, `0` when the path is written in the shape's own units.
    pub w: f64,
    pub h: f64,
    pub fill: PathFill,
    pub stroke: bool,
    pub commands: Vec<Resolved>,
}

/// One evaluated path.
#[derive(Debug, Clone, PartialEq)]
pub struct GeometryPath {
    pub commands: Vec<PathCommand>,
    pub fill: PathFill,
    pub stroke: bool,
    pub extrusion_ok: bool,
}

/// One connection site: where a connector may attach and the angle it leaves at, in
/// 60,000ths of a degree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConnectionSite {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}

/// The rectangle text is laid out in, as its edges in the box's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl TextRect {
    /// How far each side lies inside a `w` by `h` box: left, top, right, bottom.
    pub fn insets(&self, w: f64, h: f64) -> (f64, f64, f64, f64) {
        (self.left, self.top, w - self.right, h - self.bottom)
    }
}

impl Definition {
    /// The adjust values the definition declares, with their defaults, in its order.
    pub fn adjust_defaults(&self) -> Vec<(&str, f64)> {
        let vars = builtin_variables(0.0, 0.0);
        self.av
            .iter()
            .map(|(n, f)| (n.as_str(), evaluate_formula(f, &vars)))
            .collect()
    }

    /// Every guide's value at `w` by `h`, `adjust` standing in for the defaults it names.
    pub(super) fn guides(
        &self,
        w: f64,
        h: f64,
        adjust: &BTreeMap<String, f64>,
    ) -> BTreeMap<String, f64> {
        let mut vars = builtin_variables(w, h);
        for (name, fmla) in &self.av {
            let value = match adjust.get(name) {
                Some(v) if v.is_finite() => *v,
                _ => evaluate_formula(fmla, &vars),
            };
            vars.insert(name.clone(), value);
        }
        let rule = COLLAPSED_CHORD_RULES
            .iter()
            .find(|rule| rule.preset == self.name);
        for (name, fmla) in &self.gd {
            let mut value = evaluate_formula(fmla, &vars);
            if let Some(point) = rule.and_then(|r| r.point_for(name, &vars)) {
                value = point;
            }
            vars.insert(name.clone(), value);
        }
        vars
    }

    /// The text rectangle at `w` by `h`; the whole box for a definition that states
    /// none.
    pub fn text_rect(&self, w: f64, h: f64, adjust: &BTreeMap<String, f64>) -> TextRect {
        let Some(rect) = &self.rect else {
            return TextRect {
                left: 0.0,
                top: 0.0,
                right: w,
                bottom: h,
            };
        };
        let vars = self.guides(w, h, adjust);
        let v = |t: &str| finite(resolve_value(t, &vars));
        TextRect {
            left: v(&rect[0]),
            top: v(&rect[1]),
            right: v(&rect[2]),
            bottom: v(&rect[3]),
        }
    }

    /// The connection sites at `w` by `h`, in the order the definition lists them,
    /// which is the index `a:stCxn@idx` and `a:endCxn@idx` name.
    pub fn connection_sites(
        &self,
        w: f64,
        h: f64,
        adjust: &BTreeMap<String, f64>,
    ) -> Vec<ConnectionSite> {
        let vars = self.guides(w, h, adjust);
        let v = |t: &str| finite(resolve_value(t, &vars));
        self.cxn
            .iter()
            .map(|(x, y, ang)| ConnectionSite {
                x: v(x),
                y: v(y),
                angle: v(ang),
            })
            .collect()
    }

    /// Every path's commands with their guides resolved at `w` by `h`, in the path's own
    /// units and unscaled, each arc as its radii and angles.
    pub(crate) fn resolved_paths(
        &self,
        w: f64,
        h: f64,
        adjust: &BTreeMap<String, f64>,
    ) -> Vec<ResolvedPath> {
        let vars = self.guides(w, h, adjust);
        let v = |t: &str| finite(resolve_value(t, &vars));
        self.paths
            .iter()
            .map(|path| ResolvedPath {
                w: path.w,
                h: path.h,
                fill: path.fill,
                stroke: path.stroke,
                commands: path
                    .cmds
                    .iter()
                    .filter_map(|cmd| {
                        let points =
                            |p: &[String]| -> Vec<f64> { p.iter().map(|t| v(t)).collect() };
                        Some(match cmd {
                            Cmd::Move(x, y) => Resolved::Move(v(x), v(y)),
                            Cmd::Line(x, y) => Resolved::Line(v(x), v(y)),
                            Cmd::Quad(p) => match points(p).as_slice() {
                                [a, b, c, d] => Resolved::Quad([*a, *b, *c, *d]),
                                [.., x, y] => Resolved::Line(*x, *y),
                                _ => return None,
                            },
                            Cmd::Cubic(p) => match points(p).as_slice() {
                                [a, b, c, d, e, f] => Resolved::Cubic([*a, *b, *c, *d, *e, *f]),
                                [.., x, y] => Resolved::Line(*x, *y),
                                _ => return None,
                            },
                            Cmd::Arc(wr, hr, st, sw) => Resolved::Arc {
                                wr: v(wr),
                                hr: v(hr),
                                start: v(st),
                                swing: v(sw),
                            },
                            Cmd::Close => Resolved::Close,
                        })
                    })
                    .collect(),
            })
            .collect()
    }

    /// The paths at `w` by `h`, every path stretched to the box when it is written
    /// against a size of its own.
    pub fn paths(&self, w: f64, h: f64, adjust: &BTreeMap<String, f64>) -> Vec<GeometryPath> {
        let vars = self.guides(w, h, adjust);
        if let Some(body) = tailless_body(&self.name, &vars, w, h, adjust) {
            return body;
        }
        let v = |t: &str| finite(resolve_value(t, &vars));
        let mut out = Vec::with_capacity(self.paths.len());
        for path in &self.paths {
            let sx = if path.w > 0.0 { w / path.w } else { 1.0 };
            let sy = if path.h > 0.0 { h / path.h } else { 1.0 };
            let at = |x: f64, y: f64| (x * sx, y * sy);
            let mut commands = Vec::with_capacity(path.cmds.len());
            let mut pen = (0.0, 0.0);
            let mut start = (0.0, 0.0);
            let mut drawn: Vec<(f64, f64)> = Vec::new();
            let mut curved = false;
            for cmd in &path.cmds {
                match cmd {
                    Cmd::Move(x, y) => {
                        pen = (v(x), v(y));
                        start = pen;
                        let p = at(pen.0, pen.1);
                        commands.push(PathCommand::MoveTo(p.0, p.1));
                        drawn.push(p);
                    }
                    Cmd::Line(x, y) => {
                        pen = (v(x), v(y));
                        let p = at(pen.0, pen.1);
                        commands.push(PathCommand::LineTo(p.0, p.1));
                        drawn.push(p);
                    }
                    Cmd::Quad(p) | Cmd::Cubic(p) => {
                        let pts: Vec<(f64, f64)> = p
                            .chunks(2)
                            .map(|c| {
                                let (x, y) = (v(&c[0]), v(c.get(1).map_or("0", String::as_str)));
                                pen = (x, y);
                                at(x, y)
                            })
                            .collect();
                        drawn.extend(&pts);
                        commands.push(match (cmd, pts.as_slice()) {
                            (Cmd::Quad(_), [c, e]) => PathCommand::QuadTo {
                                control: *c,
                                end: *e,
                            },
                            (Cmd::Cubic(_), [c1, c2, e]) => PathCommand::CubicTo {
                                control1: *c1,
                                control2: *c2,
                                end: *e,
                            },
                            // A curve with the wrong number of points draws to its last.
                            (_, [.., e]) => PathCommand::LineTo(e.0, e.1),
                            (_, []) => continue,
                        });
                    }
                    Cmd::Arc(wr, hr, st, sw) => {
                        for seg in arc_segments(pen, v(wr), v(hr), v(st), v(sw)) {
                            curved |= seg.rx > 0.0 && seg.ry > 0.0;
                            let end = at(seg.end.0, seg.end.1);
                            commands.push(PathCommand::ArcTo(ArcSegment {
                                rx: seg.rx * sx,
                                ry: seg.ry * sy,
                                large: seg.large,
                                sweep: seg.sweep,
                                end,
                            }));
                            drawn.push(end);
                            pen = seg.end;
                        }
                    }
                    Cmd::Close => {
                        commands.push(PathCommand::Close);
                        pen = start;
                    }
                }
            }
            let closed = path.cmds.iter().any(|c| matches!(c, Cmd::Close));
            if let Some(rect) = flat_box(&drawn, curved, closed) {
                commands = rect;
            }
            out.push(GeometryPath {
                commands,
                fill: path.fill,
                stroke: path.stroke,
                extrusion_ok: path.extrusion_ok,
            });
        }
        out
    }
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// Where PowerPoint puts the intersection of a line and a circle when the two points
/// that define the line coincide.
///
/// `circularArrow` finds where the arrowhead's base line (through its two barbs)
/// crosses the outer and the inner circle. With the head's width `adj5` at 0 the two
/// barbs are one point and the standard's quotients are zero over zero. PowerPoint
/// 16.113 for Mac then draws each intersection at the barbs' own point, which lies on
/// the circle (SlideGlance 1's preset-degenerate.pptx slide 1). The mirrored presets
/// `leftCircularArrow` and `leftRightCircularArrow` draw the centre in PowerPoint
/// (slides 2 and 3), so the rule is the one preset's.
struct CollapsedChordRule {
    preset: &'static str,
    /// The guide whose zero says the chord has no length, and for which of the guides
    /// that divide by it the point stands in: `(target, point)`.
    cases: &'static [(&'static str, &'static [(&'static str, &'static str)])],
}

impl CollapsedChordRule {
    fn point_for(&self, target: &str, vars: &BTreeMap<String, f64>) -> Option<f64> {
        self.cases.iter().find_map(|(divisor, targets)| {
            if vars.get(*divisor).copied() != Some(0.0) {
                return None;
            }
            targets
                .iter()
                .find(|(t, _)| *t == target)
                .and_then(|(_, point)| vars.get(*point).copied())
        })
    }
}

static COLLAPSED_CHORD_RULES: &[CollapsedChordRule] = &[CollapsedChordRule {
    preset: "circularArrow",
    cases: &[
        (
            "q4",
            &[
                ("dxF1", "x2O"),
                ("dxF2", "x2O"),
                ("dyF1", "y2O"),
                ("dyF2", "y2O"),
            ],
        ),
        (
            "v4",
            &[
                ("dxC1", "x2I"),
                ("dxC2", "x2I"),
                ("dyC1", "y2I"),
                ("dyC2", "y2I"),
            ],
        ),
    ],
}];

/// A rectangular wedge callout whose tip lies inside its own box has no wedge:
/// PowerPoint draws `wedgeRectCallout` and `wedgeRoundRectCallout` with the tip at
/// (9, 131) in a 220 by 150 box as the plain rectangle and rounded rectangle, where the
/// standard's paths cut a notch into the left edge (SlideGlance 1's preset-shapes.pptx
/// slide 27). The rounded body keeps the callout's corner, `adj3`, as `roundRect`'s
/// `adj`.
fn tailless_body(
    name: &str,
    vars: &BTreeMap<String, f64>,
    w: f64,
    h: f64,
    adjust: &BTreeMap<String, f64>,
) -> Option<Vec<GeometryPath>> {
    let body = match name {
        "wedgeRectCallout" => "rect",
        "wedgeRoundRectCallout" => "roundRect",
        _ => return None,
    };
    let x = vars.get("xPos").copied()?;
    let y = vars.get("yPos").copied()?;
    if !(x > 0.0 && x < w && y > 0.0 && y < h) {
        return None;
    }
    let mut body_adjust = BTreeMap::new();
    if let Some(corner) = adjust.get("adj3") {
        body_adjust.insert("adj".to_owned(), *corner);
    }
    Some(preset(body)?.paths(w, h, &body_adjust))
}

/// A closed path whose points all lie on one line encloses nothing, and PowerPoint
/// draws such a path as the rectangle bounding it instead: `diagStripe` at `adj`
/// 100,000 runs from one corner to the opposite and back, and PowerPoint fills and
/// outlines the whole box; `cube` at the same value flattens its side to a diagonal and
/// PowerPoint fills the rectangle between its ends (SlideGlance 1's preset-shapes.pptx
/// slides 30 and 31). An open path stays the segment it is, and so does a rectangle
/// with no width or height.
fn flat_box(points: &[(f64, f64)], curved: bool, closed: bool) -> Option<Vec<PathCommand>> {
    let (&first, rest) = points.split_first()?;
    if curved || !closed || rest.is_empty() {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
    for &(x, y) in rest {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let (bw, bh) = (x1 - x0, y1 - y0);
    if bw <= 0.0 || bh <= 0.0 {
        return None;
    }
    let far = rest.iter().copied().fold(first, |best, p| {
        let dist = |q: (f64, f64)| libm::hypot(q.0 - first.0, q.1 - first.1);
        if dist(p) > dist(best) { p } else { best }
    });
    let (ux, uy) = (far.0 - first.0, far.1 - first.1);
    let flat = rest
        .iter()
        .all(|&(x, y)| (ux * (y - first.1) - uy * (x - first.0)).abs() <= 1e-6 * bw * bh);
    flat.then(|| {
        vec![
            PathCommand::MoveTo(x0, y0),
            PathCommand::LineTo(x1, y0),
            PathCommand::LineTo(x1, y1),
            PathCommand::LineTo(x0, y1),
            PathCommand::Close,
        ]
    })
}
