//! The box of what an element paints flat, in its own box: the camera of its 3D scene looks at the
//! middle of it.
//!
//! PowerPoint 16.114 turned arcs, brackets and connectors under `isometricOffAxis1Right` and
//! `isometricTopUp` about the middle of what they paint, not of the box they are laid out in. A
//! line of one straight stretch counts for more than it paints: for half its width round the point
//! it ends at, or for as long as the triangle is that it ends in
//! (`testing/powerpoint-probes/three-d-kinds`, `lines` and `flats`).

use typecore_draw::{DrawError, Path, PathEl, Point, Rect};
use typecore_model::resolve::DrawingDefaults;

use super::face::strokes_of;
use crate::fill::compound::line_box;
use crate::fill::marker::head_reach_px;
use crate::fill::tight_bounds;
use crate::geometry::{Drawn, Geometry};
use crate::spec::OutlineSpec;
use crate::spec::line::ArrowType;

/// The box of what an element of `geometry` paints flat in a box of `size`: its fill where it
/// `fills`, and `line`, as wide as stated times the scale beside it. `None` for one that paints
/// nothing.
pub(crate) fn painted(
    geometry: &Geometry,
    size: (f64, f64),
    fills: bool,
    line: Option<(&OutlineSpec, f64)>,
    defaults: &DrawingDefaults,
) -> Result<Option<Rect>, DrawError> {
    let drawn = geometry.drawn(size.0, size.1, fills)?;
    let mut boxes: Vec<Rect> = match &drawn {
        _ if !fills => Vec::new(),
        Drawn::Single(path) => vec![tight_bounds(path)],
        Drawn::Layers { fills, .. } => fills.iter().map(|(path, _)| tight_bounds(path)).collect(),
    };
    if let Some((line, scale)) = line {
        let strokes = strokes_of(&drawn);
        if line.inset {
            boxes.extend(strokes.into_iter().map(tight_bounds));
        } else {
            let width = line.width * scale;
            boxes.extend(line_box(line, &strokes, width, defaults)?);
            boxes.extend(straight_end(&strokes).map(|end| round(end, reach(line, width))));
        }
    }
    Ok(boxes.into_iter().reduce(Rect::union))
}

/// How far round the point a straight `line` ends at the camera takes it to reach.
fn reach(line: &OutlineSpec, width: f64) -> f64 {
    line.tail
        .filter(|end| matches!(end.ty, ArrowType::Triangle | ArrowType::Stealth))
        .and_then(|end| head_reach_px(end, width))
        .unwrap_or(width / 2.0)
}

/// The square `by` px round `at`.
fn round(at: Point, by: f64) -> Rect {
    Rect::new(at.x - by, at.y - by, 2.0 * by, 2.0 * by)
}

/// Where a line that is one straight stretch ends.
pub(super) fn straight_end(strokes: &[&Path]) -> Option<Point> {
    let [only] = strokes else {
        return None;
    };
    match only.elements() {
        [PathEl::MoveTo(_), PathEl::LineTo(end)] => Some(*end),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fill::tests::{ROUND_JOINS, opaque};
    use crate::geometry::tests::preset;
    use crate::spec::line::{ArrowEnd, ArrowSize, Compound, DashStyle, LineFill};

    /// A red line `width` px wide that ends in `tail`.
    fn line(width: f64, tail: Option<ArrowType>) -> OutlineSpec {
        OutlineSpec {
            width,
            fill: LineFill::Solid(opaque("C00000")),
            dash: DashStyle::Dash,
            custom_dash: None,
            cap: None,
            join: None,
            miter_limit: None,
            compound: Compound::Single,
            inset: false,
            head: None,
            tail: tail.map(|ty| ArrowEnd {
                ty,
                width: ArrowSize::Med,
                length: ArrowSize::Med,
            }),
        }
    }

    /// The box of the preset `shape` with `line`, 200 by 110 px, from its left side round.
    fn boxed(shape: &str, fills: bool, line: Option<&OutlineSpec>) -> [f64; 4] {
        let geometry = preset(shape);
        let line = line.map(|line| (line, 1.0));
        let found = painted(&geometry, (200.0, 110.0), fills, line, &ROUND_JOINS);
        let found = found.expect("valid").expect("a box");
        [found.x, found.y, found.right(), found.bottom()]
    }

    fn near(got: [f64; 4], want: [f64; 4]) {
        let apart = got.iter().zip(want).map(|(a, b)| (a - b).abs());
        assert!(apart.fold(0.0, f64::max) < 0.2, "{got:?} for {want:?}");
    }

    #[test]
    fn a_straight_line_reaches_round_the_point_it_ends_at() {
        // The corners of the line 20 px wide stand 4.8 and 8.8 px past its ends.
        let want = [-4.8, -8.8, 210.0, 120.0];
        near(boxed("line", false, Some(&line(20.0, None))), want);
        // Three lines round it where it ends in a triangle, which paints less.
        let triangle = line(12.0, Some(ArrowType::Triangle));
        let [.., right, bottom] = boxed("line", false, Some(&triangle));
        near([0.0, 0.0, right, bottom], [0.0, 0.0, 236.0, 146.0]);
    }

    #[test]
    fn a_line_with_a_corner_is_as_large_as_it_paints() {
        let bent = "bentConnector3";
        near(
            boxed(bent, false, Some(&line(12.0, None))),
            [0.0, -6.0, 200.0, 116.0],
        );
    }

    #[test]
    fn a_line_aligned_inside_reaches_no_further_than_its_path() {
        let inside = OutlineSpec {
            inset: true,
            ..line(12.0, None)
        };
        near(boxed("rect", true, Some(&inside)), [0.0, 0.0, 200.0, 110.0]);
        near(
            boxed("rect", true, Some(&line(12.0, None))),
            [-6.0, -6.0, 206.0, 116.0],
        );
    }

    #[test]
    fn a_fill_counts_where_the_element_fills() {
        // The quarter an arc runs through, up to the middle of its box.
        near(boxed("arc", true, None), [100.0, 0.0, 200.0, 55.0]);
        let none = painted(&preset("arc"), (200.0, 110.0), false, None, &ROUND_JOINS);
        assert_eq!(none, Ok(None));
    }
}
