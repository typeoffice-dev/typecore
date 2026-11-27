//! Preset pattern fills (`a:pattFill`): an eight by eight bitmap of
//! foreground and background cells, tiled across the shape. The bitmaps in
//! [`PRESETS`] are PowerPoint's own, read cell by cell from the tiling
//! patterns of the PDF it saves for a slide filled with every preset in
//! black on white. Each cell is one point square, so a tile is eight points
//! (the PDF states `/XStep 64` under a matrix of `0.125`).

use slideglance_color::ResolvedColor;
use slideglance_draw::{
    Affine, DrawError, EdgeMode, Fill, FillRule, Group, Item, Paint, Path, PathItem, Pattern, Rect,
};

use crate::spec::PatternSpec;
use crate::transform::quantized;

/// One cell in pixels: a point at 96 pixels to the inch.
const CELL_PX: f64 = 4.0 / 3.0;

/// Every `ST_PresetPatternVal` and its bitmap, top row first, the most
/// significant bit the leftmost cell. A set bit is foreground.
const PRESETS: [(&str, [u8; 8]); 54] = [
    ("pct5", [0x80, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00]),
    ("pct10", [0x80, 0x00, 0x08, 0x00, 0x80, 0x00, 0x08, 0x00]),
    ("pct20", [0x88, 0x00, 0x22, 0x00, 0x88, 0x00, 0x22, 0x00]),
    ("pct25", [0x88, 0x22, 0x88, 0x22, 0x88, 0x22, 0x88, 0x22]),
    ("pct30", [0xAA, 0x44, 0xAA, 0x11, 0xAA, 0x44, 0xAA, 0x11]),
    ("pct40", [0xAA, 0x55, 0xAA, 0x51, 0xAA, 0x55, 0xAA, 0x15]),
    ("pct50", [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55]),
    ("pct60", [0xEE, 0x55, 0xBB, 0x55, 0xEE, 0x55, 0xBB, 0x55]),
    ("pct70", [0x77, 0xDD, 0x77, 0xDD, 0x77, 0xDD, 0x77, 0xDD]),
    ("pct75", [0x77, 0xFF, 0xDD, 0xFF, 0x77, 0xFF, 0xDD, 0xFF]),
    ("pct80", [0xEF, 0xFF, 0xFE, 0xFF, 0xEF, 0xFF, 0xFE, 0xFF]),
    ("pct90", [0xFF, 0xFF, 0xFF, 0xF7, 0xFF, 0xFF, 0xFF, 0x7F]),
    ("horz", [0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
    ("vert", [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80]),
    ("ltHorz", [0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00]),
    ("ltVert", [0x88, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88]),
    ("dkHorz", [0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00]),
    ("dkVert", [0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC]),
    ("narHorz", [0xFF, 0x00, 0xFF, 0x00, 0xFF, 0x00, 0xFF, 0x00]),
    ("narVert", [0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55]),
    ("dashHorz", [0xF0, 0x00, 0x00, 0x00, 0x0F, 0x00, 0x00, 0x00]),
    ("dashVert", [0x80, 0x80, 0x80, 0x80, 0x08, 0x08, 0x08, 0x08]),
    ("cross", [0xFF, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80]),
    ("dnDiag", [0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01]),
    ("upDiag", [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80]),
    ("ltDnDiag", [0x88, 0x44, 0x22, 0x11, 0x88, 0x44, 0x22, 0x11]),
    ("ltUpDiag", [0x11, 0x22, 0x44, 0x88, 0x11, 0x22, 0x44, 0x88]),
    ("dkDnDiag", [0xCC, 0x66, 0x33, 0x99, 0xCC, 0x66, 0x33, 0x99]),
    ("dkUpDiag", [0x33, 0x66, 0xCC, 0x99, 0x33, 0x66, 0xCC, 0x99]),
    ("wdDnDiag", [0xC1, 0xE0, 0x70, 0x38, 0x1C, 0x0E, 0x07, 0x83]),
    ("wdUpDiag", [0x83, 0x07, 0x0E, 0x1C, 0x38, 0x70, 0xE0, 0xC1]),
    (
        "dashDnDiag",
        [0x00, 0x00, 0x88, 0x44, 0x22, 0x11, 0x00, 0x00],
    ),
    (
        "dashUpDiag",
        [0x00, 0x00, 0x11, 0x22, 0x44, 0x88, 0x00, 0x00],
    ),
    (
        "diagCross",
        [0x81, 0x42, 0x24, 0x18, 0x18, 0x24, 0x42, 0x81],
    ),
    ("smCheck", [0x99, 0x66, 0x66, 0x99, 0x99, 0x66, 0x66, 0x99]),
    ("lgCheck", [0xF0, 0xF0, 0xF0, 0xF0, 0x0F, 0x0F, 0x0F, 0x0F]),
    ("smGrid", [0xFF, 0x88, 0x88, 0x88, 0xFF, 0x88, 0x88, 0x88]),
    ("lgGrid", [0xFF, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80]),
    ("dotGrid", [0xAA, 0x00, 0x80, 0x00, 0x80, 0x00, 0x80, 0x00]),
    (
        "smConfetti",
        [0x80, 0x08, 0x40, 0x02, 0x10, 0x01, 0x20, 0x04],
    ),
    (
        "lgConfetti",
        [0xB1, 0x30, 0x03, 0x1B, 0xD8, 0xC0, 0x0C, 0x8D],
    ),
    (
        "horzBrick",
        [0xFF, 0x80, 0x80, 0x80, 0xFF, 0x08, 0x08, 0x08],
    ),
    (
        "diagBrick",
        [0x01, 0x02, 0x04, 0x08, 0x18, 0x24, 0x42, 0x81],
    ),
    (
        "solidDmnd",
        [0x10, 0x38, 0x7C, 0xFE, 0x7C, 0x38, 0x10, 0x00],
    ),
    ("openDmnd", [0x82, 0x44, 0x28, 0x10, 0x28, 0x44, 0x82, 0x01]),
    ("dotDmnd", [0x80, 0x00, 0x22, 0x00, 0x08, 0x00, 0x22, 0x00]),
    ("plaid", [0xAA, 0x55, 0xAA, 0x55, 0xF0, 0xF0, 0xF0, 0xF0]),
    ("sphere", [0x77, 0x89, 0x8F, 0x8F, 0x77, 0x98, 0xF8, 0xF8]),
    ("weave", [0x88, 0x54, 0x22, 0x45, 0x88, 0x14, 0x22, 0x51]),
    ("divot", [0x00, 0x10, 0x08, 0x10, 0x00, 0x80, 0x01, 0x80]),
    ("shingle", [0x03, 0x84, 0x48, 0x30, 0x0C, 0x02, 0x01, 0x01]),
    ("wave", [0x00, 0x18, 0x25, 0xC0, 0x00, 0x18, 0x25, 0xC0]),
    ("trellis", [0xFF, 0x66, 0xFF, 0x99, 0xFF, 0x66, 0xFF, 0x99]),
    ("zigZag", [0x81, 0x42, 0x24, 0x18, 0x81, 0x42, 0x24, 0x18]),
];

/// The presets PowerPoint draws with the cells beside each foreground cell
/// mixed half way to the foreground: in the PDF it saves, the tile of
/// `dnDiag`, `upDiag` and `diagCross` holds three tones (the two colours and
/// their midpoint) where the other 51 hold two. The midpoint cells are the
/// ones to the left and right of a set cell, wrapping at the tile's edge,
/// that are not set themselves.
const SOFT_PRESETS: [&str; 3] = ["dnDiag", "upDiag", "diagCross"];

/// The cells of `bits` that carry the half-foreground midpoint, in the
/// layout of the bitmap's rows, for a preset in [`SOFT_PRESETS`].
fn soft_cells(preset: &str, bits: [u8; 8]) -> [u8; 8] {
    if !SOFT_PRESETS.contains(&preset) {
        return [0; 8];
    }
    bits.map(|row| (row.rotate_left(1) | row.rotate_right(1)) & !row)
}

/// The bitmap of `preset`, or `None` for a name the schema does not have.
pub fn preset_bitmap(preset: &str) -> Option<[u8; 8]> {
    PRESETS
        .iter()
        .find(|(name, _)| *name == preset)
        .map(|&(_, bits)| bits)
}

fn solid(color: ResolvedColor) -> Fill {
    Fill {
        paint: Paint::Solid(color),
        rule: FillRule::NonZero,
    }
}

/// A cell rectangle of the tile, `width` cells wide, drawn with crisp edges.
fn cell(x: usize, y: usize, width: usize, color: ResolvedColor) -> Result<Item, DrawError> {
    let mut item = PathItem::filled(
        Path::rect(Rect::new(x as f64, y as f64, width as f64, 1.0))?,
        solid(color),
    );
    item.edges = EdgeMode::Crisp;
    Ok(Item::Path(item))
}

/// The paint of a pattern fill.
///
/// PowerPoint lays the tiles against the slide: measured in the PDF it
/// saves, a shape at (75 pt, 77 pt) tiles from (72 pt, 72 pt), a shape
/// turned 30 degrees tiles upright from a multiple of 8 pt, and a shape
/// inside a group scaled two to one keeps one-point cells on the same grid.
/// `to_page` maps the element's space to slide pixels, and the pattern is
/// placed through its inverse so the tiles land on that grid whatever the
/// shape's move, turn, flip or group scale. `None` tiles from the element's
/// own origin, for a caller that does not know where the element sits.
pub fn pattern_paint(fill: &PatternSpec, to_page: Option<Affine>) -> Result<Paint, DrawError> {
    let fg = fill.foreground;
    let Some(bits) = preset_bitmap(&fill.preset) else {
        // A preset outside the schema has no bitmap; its foreground colour
        // alone is the nearest thing to what it names.
        return Ok(Paint::Solid(fg));
    };
    let mut cells = Vec::new();
    let soft = soft_cells(&fill.preset, bits);
    let half = ResolvedColor {
        alpha: fg.alpha * 0.5,
        ..fg
    };
    for (y, (row, soft_row)) in bits.iter().zip(soft).enumerate() {
        for x in 0..8 {
            if soft_row & (0x80 >> x) != 0 {
                cells.push(cell(x, y, 1, half)?);
            }
        }
        // Each horizontal run of foreground cells is one rectangle.
        let mut x = 0;
        while x < 8 {
            if row & (0x80 >> x) == 0 {
                x += 1;
                continue;
            }
            let start = x;
            while x < 8 && row & (0x80 >> x) != 0 {
                x += 1;
            }
            cells.push(cell(start, y, x - start, fg)?);
        }
    }
    // One tile holds three bitmaps each way: 24 cells are 32 pixels, a whole
    // number, so a rasteriser has no fractional tile edge to blend into a
    // seam between tiles.
    let mut tile = vec![Item::Path(PathItem::filled(
        Path::rect(Rect::new(0.0, 0.0, 24.0, 24.0))?,
        solid(fill.background),
    ))];
    for oy in [0.0, 8.0, 16.0] {
        for ox in [0.0, 8.0, 16.0] {
            let mut group = Group::new(cells.clone());
            group.transform = Affine::translate(ox, oy);
            tile.push(Item::Group(group));
        }
    }
    let cells_to_page = Affine::scale(CELL_PX, CELL_PX);
    let placement = match to_page.and_then(Affine::inverse) {
        Some(from_page) => quantized(from_page.then(cells_to_page)),
        None => cells_to_page,
    };
    let pattern = Pattern::new(Rect::new(0.0, 0.0, 24.0, 24.0), placement, tile)?;
    Ok(Paint::Pattern(Box::new(pattern)))
}

#[cfg(test)]
mod tests;
