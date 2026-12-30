//! The extrusion's sides and the face's projected outline, in the shape's
//! own coordinates.

use typecore_color::ResolvedColor;
use typecore_draw::{
    Clip, DrawError, EdgeMode, Fill, FillRule, Group, Item, LineJoin, Paint, Path, PathBuilder,
    PathItem, Stroke,
};

use super::body;
use super::camera::Projection;
use super::light::Lighting;
use crate::polygons::{Polygon, path_of};

/// The width of the stroke each side is outlined with in its own colour,
/// which closes the seams between neighbouring sides.
const SEAM: f64 = 0.5;

/// What an extrusion is drawn from.
pub(crate) struct Extrusion<'a> {
    pub polygons: &'a [Polygon],
    pub projection: &'a Projection,
    pub lighting: &'a Lighting,
    pub colour: ResolvedColor,
    /// Whether the sides facing away show through the front of an opaque
    /// material.
    pub seen_through: bool,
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
    let mut far_sides: Vec<(bool, f64, Item)> = Vec::new();
    for (k, poly) in e.polygons.iter().enumerate() {
        // A side faces out of the solid: out of an outline, and into a hole
        // an outline holds.
        let sign = body::facing(e.polygons, k);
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
            // One seen edge on has no area on the page, only a seam.
            let away = e.seen_through && e.projection.faces_viewer_at(normal.map(|v: f64| -v), mid);
            if !facing && !e.lighting.translucent() && !away {
                continue;
            }
            // A side of a translucent material seen from inside is lit as the
            // surface facing the eye; one of an opaque material seen through
            // a clear line keeps the light on its outer face (PowerPoint
            // 16.114).
            let lit_normal = if facing || !e.lighting.translucent() {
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
            let colour = Paint::Solid(ResolvedColor {
                alpha: shade.alpha,
                ..shade.apply(e.colour)
            });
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
            if !shade.is_translucent() {
                let mut stroke = Stroke::new(colour, SEAM)?;
                stroke.join = LineJoin::Round;
                side.stroke = Some(stroke);
            }
            let list = if facing || e.lighting.translucent() {
                &mut sides
            } else {
                &mut far_sides
            };
            list.push((facing, e.projection.nearness(mid), Item::Path(side)));
        }
    }
    // The far sides of an opaque material are seen through the front alone:
    // cut to it, their seams do not run past the solid.
    let front = projected_path(e.polygons, e.projection, e.near, e.width, e.height)?;
    if let Some(front) = front.filter(|_| !far_sides.is_empty()) {
        let mut group = Group::new(painted(far_sides));
        group.clip = Some(Clip {
            path: front,
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        });
        sides.push((false, f64::NEG_INFINITY, Item::Group(group)));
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
    let shown: Vec<Polygon> = polygons
        .iter()
        .map(|poly| {
            poly.iter()
                .map(|p| {
                    let (x, y) = projection.project([p.0 - cx, p.1 - cy, plane]);
                    (x + cx, y + cy)
                })
                .collect()
        })
        .collect();
    path_of(&shown)
}
