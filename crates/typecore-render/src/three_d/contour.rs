//! The contour of a solid (`a:sp3d @contourW`).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DrawError, Item, Paint, Path, PathItem, Stroke};

use super::bevel;
use super::outline::{Cut, Outline};
use super::spec::ThreeD;
use crate::polygons;

/// The contour of a face seen straight on, along the outline of its solid, which `cut` holds.
pub(super) fn contour_of(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    cut: &Cut,
) -> Result<Vec<Item>, DrawError> {
    if !outline.reaches_out() {
        return contour(three_d, outline.strokes);
    }
    match polygons::path_of(&cut.strokes)? {
        Some(path) => contour(three_d, &[&path]),
        None => Ok(Vec::new()),
    }
}

/// The contour: each stroked path of the geometry stroked at the contour's
/// width in its colour (black where it names none), unfilled.
pub(super) fn contour(three_d: &ThreeD, strokes: &[&Path]) -> Result<Vec<Item>, DrawError> {
    let width = three_d.shape.contour_width;
    if width <= 0.0 {
        return Ok(Vec::new());
    }
    let colour = three_d
        .shape
        .contour_color
        .map_or_else(|| ResolvedColor::opaque(Rgb::new(0, 0, 0)), bevel::opaque);
    strokes
        .iter()
        .map(|path| {
            Ok(Item::Path(PathItem::stroked(
                (*path).clone(),
                Stroke::new(Paint::Solid(colour), width)?,
            )))
        })
        .collect()
}
