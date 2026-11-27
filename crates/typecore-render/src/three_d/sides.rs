//! The extrusion's sides and the face's projected outline, in the shape's
//! own coordinates.

use slideglance_color::ResolvedColor;
use slideglance_draw::{
    DrawError, Fill, FillRule, Item, LineJoin, Paint, Path, PathBuilder, PathItem, Stroke,
};

use super::bevel::opaque;
use super::camera::Projection;
use super::light::Lighting;
use crate::polygons::{Polygon, contains, signed_area2};

/// The width of the stroke each side is outlined with in its own colour,
/// which closes the seams between neighbouring sides.
const SEAM: f64 = 0.5;

/// What an extrusion is drawn from.
pub(crate) struct Extrusion<'a> {
    pub polygons: &'a [Polygon],
    pub projection: &'a Projection,
    pub lighting: &'a Lighting,
    pub colour: ResolvedColor,
    /// The depth of the sides' front edge, `z` toward the viewer: the
    /// face's plane, or behind it by a top bevel drawn in depth.
    pub near: f64,
    /// How far back from `near` the sides reach.
    pub depth: f64,
    pub width: f64,
    pub height: f64,
}

/// The extrusion's sides that face the viewer, the farthest painted
/// first: one quadrilateral per outline edge, from the face back by its
/// depth, in the extrusion colour lit by the pair's side row for the
/// side's own direction seen from the eye. An opaque material's sides are
/// opaque, each outlined in its own colour to close the seams. A
/// translucent material's are as translucent as the face, unoutlined,
/// and those facing away are drawn too, seen from inside through the
/// near ones and the face: PowerPoint drew a 1 in `clear` cylinder's far
/// wall through its face from `lat` 40 at the opacity the wall's own
/// turn from the eye gives (0.42 there, the face 0.31 over it), in the
/// extrusion colour, and never its back face.
pub(crate) fn extrusion_sides(e: &Extrusion<'_>) -> Result<Vec<Item>, DrawError> {
    Ok(painted(extrusion_pieces(e)?))
}

/// `pieces` (whether each faces the viewer, how near it is, and its item)
/// in the order they are painted: those seen from inside first, then the
/// farthest first.
pub(crate) fn painted(mut pieces: Vec<(bool, f64, Item)>) -> Vec<Item> {
    pieces.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pieces.into_iter().map(|(_, _, s)| s).collect()
}

/// The sides of [`extrusion_sides`], each with whether it faces the viewer
/// and how near it is, unordered.
pub(crate) fn extrusion_pieces(e: &Extrusion<'_>) -> Result<Vec<(bool, f64, Item)>, DrawError> {
    let (cx, cy) = (e.width / 2.0, e.height / 2.0);
    let mut sides: Vec<(bool, f64, Item)> = Vec::new();
    for (k, poly) in e.polygons.iter().enumerate() {
        // A side faces out of the solid: out of an outline, and into a hole
        // an outline holds (one inside an odd number of others).
        let depth = poly.first().map_or(0, |&p| {
            e.polygons
                .iter()
                .enumerate()
                .filter(|&(j, other)| j != k && contains(other, p))
                .count()
        });
        let outward = if signed_area2(poly) >= 0.0 { 1.0 } else { -1.0 };
        let sign = if depth % 2 == 0 { outward } else { -outward };
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = libm::hypot(dx, dy);
            if len <= f64::EPSILON {
                continue;
            }
            let normal = [sign * dy / len, -sign * dx / len, 0.0];
            let mid = [
                f64::midpoint(a.0, b.0) - cx,
                f64::midpoint(a.1, b.1) - cy,
                e.near - e.depth / 2.0,
            ];
            let facing = e.projection.faces_viewer_at(normal, mid);
            if !facing && !e.lighting.translucent() {
                continue;
            }
            // A side seen from inside is lit as the surface facing the eye.
            let lit_normal = if facing {
                normal
            } else {
                [-normal[0], -normal[1], 0.0]
            };
            let far = e.near - e.depth;
            let corners = [
                [a.0 - cx, a.1 - cy, e.near],
                [b.0 - cx, b.1 - cy, e.near],
                [b.0 - cx, b.1 - cy, far],
                [a.0 - cx, a.1 - cy, far],
            ];
            let view = e.projection.view_at(mid);
            let shade = e.lighting.shade_side(lit_normal, view);
            let colour = Paint::Solid(shade.apply(opaque(e.colour)));
            let mut builder = PathBuilder::new();
            for (k, p) in corners.iter().enumerate() {
                let (x, y) = e.projection.project(*p);
                if k == 0 {
                    builder.move_to(x + cx, y + cy);
                } else {
                    builder.line_to(x + cx, y + cy);
                }
            }
            builder.close();
            let mut side = PathItem::filled(
                builder.finish()?,
                Fill {
                    paint: colour.clone(),
                    rule: FillRule::NonZero,
                },
            );
            if !shade.translucent() {
                let mut stroke = Stroke::new(colour, SEAM)?;
                stroke.join = LineJoin::Round;
                side.stroke = Some(stroke);
            }
            sides.push((facing, e.projection.nearness(mid), Item::Path(side)));
        }
    }
    // The sides seen from inside lie behind every side seen from outside.
    Ok(sides)
}

/// The outline's polygons at depth `plane` as the camera draws them, in
/// the shape's coordinates; `None` for an outline of no polygon.
pub(crate) fn projected_path(
    polygons: &[Polygon],
    projection: &Projection,
    plane: f64,
    width: f64,
    height: f64,
) -> Result<Option<Path>, DrawError> {
    let (cx, cy) = (width / 2.0, height / 2.0);
    let mut builder = PathBuilder::new();
    let mut any = false;
    for poly in polygons {
        for (k, p) in poly.iter().enumerate() {
            let (x, y) = projection.project([p.0 - cx, p.1 - cy, plane]);
            if k == 0 {
                builder.move_to(x + cx, y + cy);
            } else {
                builder.line_to(x + cx, y + cy);
            }
        }
        if !poly.is_empty() {
            builder.close();
            any = true;
        }
    }
    if any {
        builder.finish().map(Some)
    } else {
        Ok(None)
    }
}
