//! Contours turned into `kurbo` paths and back, and contours framed by the box bounding their
//! curves, for the answers that make a new shape from a path (shape merge, a freeform).

use kurbo::{BezPath, PathEl, Shape};

use super::PathFill;
use super::points::{Contour, EditPart, EditPath, Point, Segment, lerp, same};

/// `contours` as one path, every contour closed as a fill closes it.
pub(super) fn closed_bez(contours: &[Contour]) -> BezPath {
    let mut p = BezPath::new();
    for c in contours {
        if c.segments.is_empty() {
            continue;
        }
        append(&mut p, c);
        let end = c.segments.last().map_or(c.start, Segment::end);
        if !same(end, c.start) {
            p.line_to(pt(c.start));
        }
        p.close_path();
    }
    p
}

/// `contours` as one path, each closed only where it is closed.
fn bez(contours: &[Contour]) -> BezPath {
    let mut p = BezPath::new();
    for c in contours {
        append(&mut p, c);
        if c.closed {
            p.close_path();
        }
    }
    p
}

fn append(p: &mut BezPath, c: &Contour) {
    p.move_to(pt(c.start));
    for seg in &c.segments {
        match *seg {
            Segment::Line { end } => p.line_to(pt(end)),
            Segment::Curve {
                control1,
                control2,
                end,
            } => p.curve_to(pt(control1), pt(control2), pt(end)),
        }
    }
}

fn pt(q: Point) -> kurbo::Point {
    kurbo::Point::new(q.0, q.1)
}

/// The contours of `path`: a quadratic raised to the cubic that draws it, a closed contour
/// ending on its start.
pub(super) fn contours_of(path: &BezPath) -> Vec<Contour> {
    let mut out = Vec::new();
    let mut current: Option<Contour> = None;
    let at = |p: kurbo::Point| (p.x, p.y);
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                if let Some(c) = current.take() {
                    out.push(c);
                }
                current = Some(Contour {
                    start: at(p),
                    segments: Vec::new(),
                    kinds: Vec::new(),
                    closed: false,
                });
            }
            PathEl::LineTo(p) => {
                if let Some(c) = current.as_mut() {
                    c.segments.push(Segment::Line { end: at(p) });
                }
            }
            PathEl::QuadTo(q, p) => {
                if let Some(c) = current.as_mut() {
                    let from = c.segments.last().map_or(c.start, Segment::end);
                    let (q, e) = (at(q), at(p));
                    c.segments.push(Segment::Curve {
                        control1: lerp(from, q, 2.0 / 3.0),
                        control2: lerp(e, q, 2.0 / 3.0),
                        end: e,
                    });
                }
            }
            PathEl::CurveTo(c1, c2, p) => {
                if let Some(c) = current.as_mut() {
                    c.segments.push(Segment::Curve {
                        control1: at(c1),
                        control2: at(c2),
                        end: at(p),
                    });
                }
            }
            PathEl::ClosePath => {
                if let Some(mut c) = current.take() {
                    let end = c.segments.last().map_or(c.start, Segment::end);
                    if !same(end, c.start) {
                        c.segments.push(Segment::Line { end: c.start });
                    } else if let Some(last) = c.segments.last_mut() {
                        *last.end_mut() = c.start;
                    }
                    c.closed = true;
                    out.push(c);
                }
            }
        }
    }
    if let Some(c) = current.take() {
        out.push(c);
    }
    out
}

/// `contours` framed: the corner of the box bounding their curves (not their handles), and one
/// path of them against that box, `fill` and `stroke` as stated, every vertex's kind read from
/// its handles; `None` for contours drawing nothing.
pub(super) fn framed(
    contours: Vec<Contour>,
    fill: PathFill,
    stroke: bool,
) -> Option<(Point, EditPath)> {
    let contours: Vec<Contour> = contours
        .into_iter()
        .filter(|c| !c.segments.is_empty())
        .collect();
    if contours.is_empty() {
        return None;
    }
    let b = bez(&contours).bounding_box();
    let (x, y) = (b.min_x(), b.min_y());
    let shift = |p: Point| (p.0 - x, p.1 - y);
    let contours = contours
        .iter()
        .map(|c| {
            let mut c = moved(c, &shift);
            c.infer_kinds();
            c
        })
        .collect();
    Some((
        (x, y),
        EditPath {
            width: b.width(),
            height: b.height(),
            parts: vec![EditPart {
                contours,
                fill,
                stroke,
                extrusion_ok: true,
            }],
        },
    ))
}

impl EditPath {
    /// The path framed anew after its points were edited: the corner of the box bounding its
    /// curves (not their handles) in the path's own units, and the path moved to stand against
    /// that box, sized to it, every vertex keeping its kind. PowerPoint 16.114 fits a shape's
    /// frame to its path this way once a vertex is dragged past the frame or in from its edge
    /// (`testing/powerpoint-probes/shape-editing`). `None` for a path drawing nothing.
    #[must_use]
    pub fn refit(&self) -> Option<(Point, EditPath)> {
        let all: Vec<Contour> = self
            .parts
            .iter()
            .flat_map(|p| p.contours.iter().cloned())
            .collect();
        if all.iter().all(|c| c.segments.is_empty()) {
            return None;
        }
        let b = bez(&all).bounding_box();
        let (x, y) = (b.min_x(), b.min_y());
        let shift = |p: Point| (p.0 - x, p.1 - y);
        let parts = self
            .parts
            .iter()
            .map(|part| EditPart {
                contours: part.contours.iter().map(|c| moved(c, &shift)).collect(),
                ..part.clone()
            })
            .collect();
        Some((
            (x, y),
            EditPath {
                width: b.width(),
                height: b.height(),
                parts,
            },
        ))
    }
}

/// `c` with every point mapped by `f`, its kinds kept.
fn moved(c: &Contour, f: &impl Fn(Point) -> Point) -> Contour {
    Contour {
        start: f(c.start),
        segments: c
            .segments
            .iter()
            .map(|seg| match *seg {
                Segment::Line { end } => Segment::Line { end: f(end) },
                Segment::Curve {
                    control1,
                    control2,
                    end,
                } => Segment::Curve {
                    control1: f(control1),
                    control2: f(control2),
                    end: f(end),
                },
            })
            .collect(),
        kinds: c.kinds.clone(),
        closed: c.closed,
    }
}
