//! Patterns as coloured tiling patterns: one cell drawn by the same walk
//! as a page, placed by the pattern's transform and its tile.

use pdf_writer::types::{PaintType, TilingType};
use pdf_writer::{Filter, Finish, Rect, Ref};
use typecore_draw::{Affine, DisplayList, Pattern};

use crate::draw::{Walk, hidden, render_items};
use crate::error::PageError;
use crate::page::{Canvas, pdf_matrix};
use crate::writer::deflate;

/// Write `pattern` as a tiling pattern for a fill painted under `at` on a
/// canvas whose default space is `base` away.
///
/// The cell's items are in the pattern's own space, their origin at the
/// tile's top-left corner, so the pattern's matrix carries the cell to its
/// tile and then through the pattern's transform, the fill's transform and
/// the canvas base.
pub(crate) fn write_pattern(
    pattern: &Pattern,
    scope: &DisplayList,
    at: Affine,
    base: Affine,
    walk: &mut Walk<'_, '_>,
) -> Result<Ref, PageError> {
    let mut cell = Canvas::new(Affine::IDENTITY);
    let placed = at.then(pattern.transform);
    let (across, down) = placed.axis_scales();
    let around = walk.unit;
    walk.unit = around * across.max(down);
    let drawn = hidden(walk, |walk| {
        render_items(&pattern.items, scope, Affine::IDENTITY, &mut cell, walk)
    });
    walk.unit = around;
    drawn?;
    let tile = pattern.tile();
    let matrix = base.then(placed).then(Affine::translate(tile.x, tile.y));
    let deflated = deflate(&cell.take_content());
    let id = walk.writer.alloc();
    let mut tiling = walk.writer.pdf.tiling_pattern(id, &deflated);
    let (w, h) = (tile.width as f32, tile.height as f32);
    tiling
        .paint_type(PaintType::Colored)
        .tiling_type(TilingType::ConstantSpacing)
        .bbox(Rect::new(0.0, 0.0, w, h))
        .x_step(w)
        .y_step(h)
        .matrix(pdf_matrix(matrix));
    tiling.filter(Filter::FlateDecode);
    cell.write_resources(tiling.resources());
    tiling.finish();
    Ok(id)
}
