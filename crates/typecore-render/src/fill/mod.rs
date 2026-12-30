//! Fills, outlines and arrowheads as display list paints, strokes and paths
//! (SlideGlance 1's `fill/`).
//!
//! A fill is painted onto one path of a shape's geometry. Where SVG laid a
//! paint over the painted element's own box (`objectBoundingBox`), the box
//! here is that path's tight bounds, so the same fill paints the same
//! pixels.

pub mod compound;
pub mod gradient;
pub mod marker;
pub mod outline;
pub mod pattern;
pub mod picture;
pub mod rect_path;
pub mod stops;
pub mod tile;

use typecore_draw::kurbo::Shape as _;
use typecore_draw::{Affine, DisplayList, ImageFormat, Paint, Path, Rect};

use crate::error::RenderError;
use crate::spec::fill::UNREAD_PICTURE;
use crate::spec::{FillSpec, GradientKind};

/// Where a fill is painted: the shape's box, its turn, and the map from its
/// space to the page.
#[derive(Clone, Copy, Debug, Default)]
pub struct Placement {
    /// The shape's box `w` by `h` in px at the origin of its space; `None` for a path that is
    /// the whole of its shape, whose box is the path's own wherever that stands.
    pub size: Option<(f64, f64)>,
    /// The shape's turn in degrees; a fill that stays upright
    /// (`rotWithShape="0"`) is laid against the turned frame.
    pub rotation: f64,
    /// The map from the shape's space to page pixels, where the caller
    /// knows it: a pattern fill lays its tiles against the page.
    pub to_page: Option<Affine>,
    /// The box in px a tiled picture is aligned in, where it is not the shape's own: the
    /// tiles of a table's cells run on from the table's.
    pub tiled_in: Option<Rect>,
}

impl Placement {
    /// The turned frame `(rotation, w, h)` an upright fill is laid against;
    /// `None` for an unturned shape or an unknown box.
    fn frame(&self) -> Option<(f64, f64, f64)> {
        let (w, h) = self.size?;
        (self.rotation != 0.0).then_some((self.rotation, w, h))
    }
}

/// What a feature the renderer does not draw yet left out of an element.
pub type Notes = Vec<&'static str>;

/// The tight box of `path`: SVG's bounding box of the element, which a paint
/// stated in `objectBoundingBox` units is laid over.
pub fn tight_bounds(path: &Path) -> Rect {
    let b = path.to_kurbo().bounding_box();
    Rect::new(b.x0, b.y0, b.x1 - b.x0, b.y1 - b.y0)
}

/// `paint` moved with the shape it fills by `by`.
pub(crate) fn moved(mut paint: Paint, by: Affine) -> Paint {
    match &mut paint {
        Paint::Solid(_) => {}
        Paint::Linear(g) => g.transform = by.then(g.transform),
        Paint::Radial(g) => g.transform = by.then(g.transform),
        Paint::Pattern(p) => p.transform = by.then(p.transform),
    }
    paint
}

/// The paint `fill` puts on `path`; `None` for a fill that paints nothing.
pub fn paint(
    fill: &FillSpec,
    path: &Path,
    placement: Placement,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Option<Paint>, RenderError> {
    let bbox = tight_bounds(path);
    let laid = matches!(fill, FillSpec::Gradient(_) | FillSpec::Picture(_));
    if placement.size.is_some() || !laid {
        return paint_in(fill, bbox, placement, list, notes);
    }
    let own = Rect::new(0.0, 0.0, bbox.width, bbox.height);
    let placement = Placement {
        size: Some((bbox.width, bbox.height)),
        ..placement
    };
    let paint = paint_in(fill, own, placement, list, notes)?;
    Ok(paint.map(|paint| moved(paint, Affine::translate(bbox.x, bbox.y))))
}

/// The paint `fill` puts on a path whose tight box is `bbox`.
fn paint_in(
    fill: &FillSpec,
    bbox: Rect,
    placement: Placement,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Option<Paint>, RenderError> {
    match fill {
        FillSpec::None => Ok(None),
        // A shape's picture fill whose file no reader recognises paints nothing; a picture
        // element draws it as a box (`crate::picture`).
        FillSpec::Picture(p) if p.data.image.format == ImageFormat::Unread => {
            notes.push(UNREAD_PICTURE);
            Ok(None)
        }
        FillSpec::Solid(color) => Ok(Some(Paint::Solid(*color))),
        FillSpec::Gradient(g) => {
            let upright = placement.frame().filter(|_| !g.rotate_with_shape);
            Ok(match (g.tile_rect, upright) {
                (Some(tile), _) if g.kind == GradientKind::Linear => {
                    gradient::reflected_linear(g, tile, upright, placement.size, bbox)?
                }
                (Some(_), _) => gradient::tiled_gradient(g, upright, bbox)?,
                (None, Some((rotation, w, h))) => gradient::upright_gradient(g, rotation, w, h)?,
                (None, None) => gradient::gradient_paint(g, bbox, placement.size)?,
            })
        }
        FillSpec::Pattern(p) => Ok(Some(pattern::pattern_paint(p, placement.to_page)?)),
        FillSpec::Picture(p) => picture::picture_paint(p, bbox, placement, list, notes),
    }
}

#[cfg(test)]
pub mod tests;
