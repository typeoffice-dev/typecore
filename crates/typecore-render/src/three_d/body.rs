//! The outline of a shape's solid.
//!
//! PowerPoint raises a shape together with its line: the solid ends at the
//! line's outer side, half the line outside the edge for a centred line and
//! at the edge itself for a line aligned inside (PowerPoint 16.114, a
//! rectangle, an ellipse and a round rectangle under lines of 0.75 to
//! 12 pt). The bevel, the extrusion's sides and the contour start there,
//! and the line is paint on the raised surface, lit by its slope. The
//! solid's outer corners are sharp whatever join the line states, and a
//! dashed or double line is drawn whole and single.
//!
//! A shape with a line and no fill is raised as its line alone: a ring
//! with the face open, both its edges bevelled and walled. The fill of
//! another reaches [`BENEATH`] past its edge, which a clear line shows.

use typecore_color::{ResolvedColor, Rgb};

use crate::polygons::{Polygon, contains, signed_area2};
use crate::spec::OutlineSpec;
use crate::spec::line::{Compound, DashStyle, Join, LineFill};

/// How far the fill of a raised shape reaches past its edge under a line,
/// in px: 1 pt, measured under half clear lines of 1.5 to 12 pt in
/// PowerPoint 16.114.
pub(super) const BENEATH: f64 = 4.0 / 3.0;

/// The longest a corner of the solid may be, as a multiple of the line's
/// width, where the line states no limit.
const MITER_LIMIT: f64 = 8.0;

/// The line of a raised shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// How wide it is drawn, in px.
    pub width: f64,
    /// How far it reaches outside the shape's edge.
    pub outside: f64,
    /// The colour its surface is lit from.
    pub colour: ResolvedColor,
    /// The longest a corner may be, as a multiple of the width.
    pub miter_limit: f64,
    /// Whether the shape has a fill below the line.
    pub filled: bool,
}

impl Line {
    /// The line `outline` draws on a raised shape, `scale` times as wide as
    /// stated, about the shape's edge or inside it, over a fill where the
    /// shape is `filled`; `None` for a line of no width. A gradient is read
    /// by its first stop, as a gradient fill is.
    pub fn of(outline: &OutlineSpec, scale: f64, filled: bool) -> Option<Self> {
        let width = outline.width * scale;
        if width.is_nan() || width <= 0.0 || !width.is_finite() {
            return None;
        }
        let colour = match &outline.fill {
            LineFill::Solid(colour) => *colour,
            LineFill::Gradient(gradient) => gradient.stops.first()?.color,
            LineFill::Pattern(pattern) => pattern.foreground,
        };
        Some(Self {
            width,
            outside: outline.outside(scale),
            colour,
            miter_limit: outline.miter_limit.unwrap_or(MITER_LIMIT),
            filled,
        })
    }

    /// Whether what lies below the line shows through it.
    pub fn is_clear(&self) -> bool {
        self.colour.alpha < 1.0
    }

    /// How far the shape's fill reaches past its edge under the line.
    pub fn beneath(&self) -> f64 {
        self.outside.min(BENEATH)
    }

    /// How far past the shape's box its fill is laid out: a picture filling a shape of 200 by
    /// 140 px was stretched over 202.7 by 142.7 px under lines of 1 and 4.5 pt and under one of
    /// 9 pt inside the edge in PowerPoint 16.114.
    pub fn laid_past(&self) -> f64 {
        if self.filled { BENEATH } else { 0.0 }
    }

    /// How wide the part of the line outside the fill is, from its outer
    /// side.
    pub fn bare(&self) -> f64 {
        if self.filled {
            self.outside - self.beneath()
        } else {
            self.width
        }
    }

    /// The line's colour over a surface of `under`: a line half clear shows
    /// the fill below it.
    pub fn over(&self, under: ResolvedColor) -> ResolvedColor {
        let alpha = self.colour.alpha;
        let mix = |line: u8, under: u8| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                (f64::from(line) * alpha + f64::from(under) * (1.0 - alpha))
                    .round()
                    .clamp(0.0, 255.0) as u8
            }
        };
        let (l, u) = (self.colour.rgb, under.rgb);
        ResolvedColor::opaque(Rgb::new(mix(l.r, u.r), mix(l.g, u.g), mix(l.b, u.b)))
    }
}

/// `outline` as a raised shape draws it: whole and single, its corners
/// sharp. PowerPoint 16.114 drew a dashed and a double line of 6 pt on a
/// bevelled rectangle as it drew a plain one. The stripes of a compound line
/// that is `ended` stay apart, each a bar of its own
/// (`testing/powerpoint-probes/three-d-kinds`, `lines` and `flats`).
pub(crate) fn whole(outline: &OutlineSpec, ended: bool) -> OutlineSpec {
    OutlineSpec {
        dash: DashStyle::Solid,
        custom_dash: None,
        compound: if ended {
            outline.compound
        } else {
            Compound::Single
        },
        join: Some(Join::Miter),
        miter_limit: Some(outline.miter_limit.unwrap_or(MITER_LIMIT)),
        ..outline.clone()
    }
}

/// `1` for an outline whose edges face out of the solid on the left of
/// their run on the page, `-1` for one whose edges face the other way: an
/// outline inside an odd number of others bounds a hole, and its edges
/// face into it.
pub(crate) fn facing(polygons: &[Polygon], index: usize) -> f64 {
    let poly = &polygons[index];
    let around = poly.first().map_or(0, |&p| {
        polygons
            .iter()
            .enumerate()
            .filter(|&(j, other)| j != index && contains(other, p))
            .count()
    });
    let outward = if signed_area2(poly) >= 0.0 { 1.0 } else { -1.0 };
    if around.is_multiple_of(2) {
        outward
    } else {
        -outward
    }
}

/// `polygons`, each run so that [`facing`] gives `1`: a hole runs the other
/// way round than what it is cut from.
pub(crate) fn oriented(mut polygons: Vec<Polygon>) -> Vec<Polygon> {
    let backward: Vec<bool> = (0..polygons.len())
        .map(|k| facing(&polygons, k) < 0.0)
        .collect();
    for (poly, backward) in polygons.iter_mut().zip(backward) {
        if backward {
            poly.reverse();
        }
    }
    polygons
}

/// The unit normal of each edge of `poly` out of the solid, `sign` as
/// [`facing`] gives it.
pub(crate) fn normals(poly: &Polygon, sign: f64) -> Vec<(f64, f64)> {
    (0..poly.len())
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = libm::hypot(dx, dy).max(f64::EPSILON);
            (sign * dy / len, -sign * dx / len)
        })
        .collect()
}

/// `polygons` moved out of the solid to the outer side of `line`; those of
/// a shape without a fill with the line's inner side, which bounds the
/// open face.
pub(crate) fn solid(polygons: &[Polygon], line: &Line) -> Vec<Polygon> {
    let mut out = grown(polygons, line.outside, line);
    if !line.filled {
        let inner = grown(polygons, line.outside - line.width, line);
        // Against the outer side's run, so that the ring is open under
        // either fill rule.
        out.extend(inner.into_iter().map(|mut poly| {
            poly.reverse();
            poly
        }));
    }
    out
}

/// `polygons` moved out of the solid by `by`, or into it where that is
/// negative, their corners left sharp up to `line`'s limit.
pub(crate) fn grown(polygons: &[Polygon], by: f64, line: &Line) -> Vec<Polygon> {
    if by == 0.0 {
        return polygons.to_vec();
    }
    (0..polygons.len())
        .map(|k| moved(&polygons[k], facing(polygons, k), by, line.miter_limit))
        .collect()
}

fn moved(poly: &Polygon, sign: f64, by: f64, miter_limit: f64) -> Polygon {
    let normals = normals(poly, sign);
    let count = poly.len();
    let mut out = Vec::with_capacity(count);
    for (i, &(x, y)) in poly.iter().enumerate() {
        let (n1, n2) = (normals[(i + count - 1) % count], normals[i]);
        let dot = n1.0 * n2.0 + n1.1 * n2.1;
        let bends_out = sign * (n1.0 * n2.1 - n1.1 * n2.0) * by > 0.0;
        // The mitre's length over the line's width is one over the cosine
        // of half the turn.
        let half = f64::midpoint(1.0, dot).max(0.0).sqrt();
        if bends_out && half * miter_limit < 1.0 {
            out.push((x + n1.0 * by, y + n1.1 * by));
            out.push((x + n2.0 * by, y + n2.1 * by));
        } else {
            let scale = by / (1.0 + dot).max(1e-6);
            out.push((x + (n1.0 + n2.0) * scale, y + (n1.1 + n2.1) * scale));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of 8 px about the edge of a filled shape.
    fn line() -> Line {
        Line {
            width: 8.0,
            outside: 4.0,
            colour: ResolvedColor::opaque(Rgb::new(0, 0, 0)),
            miter_limit: 8.0,
            filled: true,
        }
    }

    fn square(from: f64, to: f64) -> Polygon {
        vec![(from, from), (to, from), (to, to), (from, to)]
    }

    fn backwards(mut poly: Polygon) -> Polygon {
        poly.reverse();
        poly
    }

    fn same(got: &Polygon, want: &Polygon) -> bool {
        got.len() == want.len()
            && got
                .iter()
                .zip(want)
                .all(|(a, b)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9)
    }

    #[test]
    fn a_solid_ends_at_the_outer_side_of_its_line_with_sharp_corners() {
        let out = solid(&[square(10.0, 50.0)], &line());
        assert!(same(&out[0], &square(6.0, 54.0)), "{out:?}");
        let out = solid(&[backwards(square(10.0, 50.0))], &line());
        assert!(same(&out[0], &backwards(square(6.0, 54.0))), "{out:?}");
    }

    #[test]
    fn a_line_aligned_inside_leaves_the_solid_at_the_edge() {
        let inside = Line {
            outside: 0.0,
            ..line()
        };
        assert_eq!(
            solid(&[square(10.0, 50.0)], &inside),
            vec![square(10.0, 50.0)]
        );
    }

    #[test]
    fn a_hole_closes_by_the_line_around_it_whichever_way_it_runs() {
        for turn in [|p| p, backwards] {
            let out = solid(&[square(10.0, 50.0), turn(square(20.0, 40.0))], &line());
            assert!(same(&out[1], &turn(square(24.0, 36.0))), "{out:?}");
        }
    }

    #[test]
    fn a_corner_past_the_limit_is_cut_and_one_bending_in_stays_sharp() {
        let blunt = Line {
            miter_limit: 1.2,
            ..line()
        };
        let corner = vec![
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 20.0),
            (40.0, 20.0),
            (40.0, 40.0),
            (0.0, 40.0),
        ];
        let out = solid(&[corner], &blunt);
        assert_eq!(out[0].len(), 11, "{out:?}");
        assert!(
            out[0]
                .iter()
                .any(|p| (p.0 - 24.0).abs() < 1e-9 && (p.1 - 16.0).abs() < 1e-9)
        );
    }

    #[test]
    fn a_shape_without_a_fill_is_raised_as_its_line_alone() {
        let open = Line {
            filled: false,
            ..line()
        };
        let out = solid(&[square(10.0, 50.0)], &open);
        assert_eq!(out.len(), 2);
        assert!(same(&out[0], &square(6.0, 54.0)), "{out:?}");
        assert!(same(&out[1], &backwards(square(14.0, 46.0))), "{out:?}");
        assert!((open.bare() - 8.0).abs() < 1e-9);
    }

    #[test]
    fn the_fill_reaches_a_point_past_the_edge_under_the_line() {
        assert!((line().bare() - (4.0 - 4.0 / 3.0)).abs() < 1e-9);
        let thin = Line {
            width: 2.0,
            outside: 1.0,
            ..line()
        };
        assert!(thin.bare().abs() < 1e-9);
    }
}
