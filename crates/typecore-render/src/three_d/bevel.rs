//! A bevel seen straight on, drawn as PowerPoint lights it: a band inside
//! the outline whose colour across its width follows the preset's profile
//! under the rig.
//!
//! Each edge of the flattened outline gets the strip between the edge
//! and the outline inset by the bevel's width, mitred at the corners as
//! PowerPoint's own bevels are, and a gradient running inward across the
//! strip. The gradient's colours are the lit colour of the bevel's
//! surface at each sampled distance from the edge; the surface leans
//! outward along the edge's own normal by the angle the preset's slope
//! gives there, so the same profile reads light on an edge facing the
//! light and dark on one facing away.

use typecore_color::ResolvedColor;
use typecore_draw::{
    Affine, Clip, DrawError, Fill, FillRule, Group, Item, LinearGradient, Paint, Path, PathBuilder,
    PathItem, Point, Spread, Stroke,
};

use super::body::{Line, facing, normals};
use super::relief::Relief;
use super::slope::Shades;
use crate::polygons::{Polygon, path_of};

/// The longest a corner's mitre may run, as a multiple of the bevel's
/// width: a sharper corner is cut short rather than spiking inward.
const MITRE_LIMIT: f64 = 4.0;

/// The width of the stroke each strip is outlined with in its own paint,
/// which closes the anti-aliased seams between neighbouring strips.
pub(super) const SEAM: f64 = 0.5;

/// What drawing a bevel needs besides the outline.
pub(crate) struct BevelLight<'a> {
    /// The bevel's surface and what lights it.
    pub relief: Relief<'a>,
    /// The colour the bevel's surface is lit from.
    pub colour: ResolvedColor,
    /// The shape's line, opaque, painted on the surface from the outline inward.
    pub line: Option<&'a Line>,
}

/// What a bevel draws: its strips, and the part of the face inside it.
pub(crate) struct Band {
    /// The strips, cut to the face.
    pub item: Item,
    /// The outline inset by the bevel's width: where the flat face shows.
    pub inner: Path,
}

/// The bevel's strips over `polygons`, cut to `clip` (the face), so a
/// strip's seam stroke stays inside the shape; `None` for a bevel of no
/// width. A translucent material's strips are unoutlined, since a seam
/// stroke over a strip's own paint would double its opacity there.
pub(crate) fn bevel(
    polygons: &[Polygon],
    light: &BevelLight<'_>,
    clip: &Clip,
) -> Result<Option<Band>, DrawError> {
    let width = light.relief.width();
    if width <= 0.0 || polygons.is_empty() {
        return Ok(None);
    }
    let seams = !light.relief.lighting.translucent();
    let mut shades = Shades::new(light, width);
    let mut inner = Vec::new();
    let mut strips = Vec::new();
    for (index, poly) in polygons.iter().enumerate() {
        let (outward, inset) = inset_of(poly, facing(polygons, index), width);
        let count = poly.len();
        for i in 0..count {
            let j = (i + 1) % count;
            let (ox, oy) = outward[i];
            let (mx, my) = (
                f64::midpoint(poly[i].0, poly[j].0),
                f64::midpoint(poly[i].1, poly[j].1),
            );
            let paint = Paint::Linear(Box::new(LinearGradient {
                start: Point::new(mx, my),
                end: Point::new(mx - ox * width, my - oy * width),
                stops: shades.of((ox, oy))?,
                spread: Spread::Pad,
                transform: Affine::IDENTITY,
            }));
            let mut b = PathBuilder::new();
            b.move_to(poly[i].0, poly[i].1)
                .line_to(poly[j].0, poly[j].1)
                .line_to(inset[j].0, inset[j].1)
                .line_to(inset[i].0, inset[i].1)
                .close();
            let mut strip = PathItem::filled(
                b.finish()?,
                Fill {
                    paint: paint.clone(),
                    rule: FillRule::NonZero,
                },
            );
            if seams {
                strip.stroke = Some(Stroke::new(paint, SEAM)?);
            }
            strips.push(Item::Path(strip));
        }
        inner.push(inset);
    }
    let Some(inner) = path_of(&inner)? else {
        return Ok(None);
    };
    let mut group = Group::new(strips);
    group.clip = Some(clip.clone());
    Ok(Some(Band {
        item: Item::Group(group),
        inner,
    }))
}

/// The unit normal of each edge of `poly` out of the solid, `sign` as
/// [`facing`] gives it, and its corners moved into the solid by `width`,
/// mitred and cut short at [`MITRE_LIMIT`].
pub(crate) fn inset_of(poly: &Polygon, sign: f64, width: f64) -> (Vec<(f64, f64)>, Polygon) {
    let count = poly.len();
    let outward = normals(poly, sign);
    let inset = (0..count)
        .map(|i| {
            let (o1, o2) = (outward[(i + count - 1) % count], outward[i]);
            let (n1, n2) = ((-o1.0, -o1.1), (-o2.0, -o2.1));
            let denom = (1.0 + n1.0 * n2.0 + n1.1 * n2.1).max(1e-6);
            let (mut mx, mut my) = ((n1.0 + n2.0) / denom, (n1.1 + n2.1) / denom);
            let len = libm::hypot(mx, my);
            if len > MITRE_LIMIT {
                mx *= MITRE_LIMIT / len;
                my *= MITRE_LIMIT / len;
            }
            (poly[i].0 + mx * width, poly[i].1 + my * width)
        })
        .collect();
    (outward, inset)
}

/// `colour` with its alpha dropped.
pub(crate) fn opaque(colour: ResolvedColor) -> ResolvedColor {
    ResolvedColor::opaque(colour.rgb)
}
