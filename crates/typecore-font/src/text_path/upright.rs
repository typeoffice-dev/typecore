//! SVG paths and outlines of upright characters.

use super::*;

/// One character drawn standing upright in a vertical line.
#[derive(Debug, Clone, PartialEq)]
pub struct UprightGlyph {
    /// The glyph's outline as SVG path data, its vertical form where the
    /// face has one, centred on the `centre_x` it was asked for on the
    /// baseline `y`.
    pub path: String,
    /// How wide the drawn glyph is, in px: its horizontal advance.
    pub width_px: f64,
    /// How far the line steps past it, in px: its vertical advance.
    pub advance_px: f64,
    /// Where the top of the cell the glyph stands in lies, in the path's
    /// own coordinates: its vertical origin, which is its outline's top
    /// plus its `vmtx` top side bearing above the baseline the path was
    /// drawn on. `None` where the face has no `vmtx`, and the caller
    /// centres the glyph in its cell instead.
    ///
    /// A vertical form is placed by it: Microsoft YaHei draws the
    /// vertical `。` (`uniFE12`) with its top 769 of 2048 units below
    /// the cell's top, so it stands in the upper right of its cell, where
    /// `PowerPoint` draws it; centring the outline's em on the cell put
    /// the dot above the cell, against the character before it.
    pub cell_top_y: Option<f64>,
}

/// One character standing upright in a vertical line, as path commands:
/// what [`UprightGlyph`] holds as path data.
#[derive(Debug, Clone, PartialEq)]
pub struct UprightOutline {
    /// The glyph's outline in px with `y` growing down, placed as
    /// [`UprightGlyph::path`] is.
    pub commands: Vec<OutlineCommand>,
    /// As [`UprightGlyph::width_px`].
    pub width_px: f64,
    /// As [`UprightGlyph::advance_px`].
    pub advance_px: f64,
    /// As [`UprightGlyph::cell_top_y`].
    pub cell_top_y: Option<f64>,
}

/// `ch` standing upright in a vertical line, drawn as it would lie on a
/// horizontal baseline `y` with its horizontal advance centred on
/// `centre_x`, so that a caller turns it back against the line's own
/// rotation about that centre.
///
/// The glyph is the face's vertical form (`vert`, `vrt2`) where it has
/// one: a corner bracket turned to open downward, a full stop in the
/// top right corner of its cell. The advance is the `vmtx` entry, which
/// is what a vertical line steps by; the width is the horizontal
/// advance the outline occupies. A character the face lacks draws
/// `.notdef` at that glyph's own advances.
#[allow(clippy::similar_names)]
#[must_use]
pub fn upright_char_to_svg_path(
    face: &FontFace,
    ch: char,
    centre_x: f64,
    y: f64,
    font_size_pt: f64,
    decimal_places: u8,
) -> Option<UprightGlyph> {
    let outline = upright_char_outline(face, ch, centre_x, y, font_size_pt)?;
    Some(UprightGlyph {
        path: outline_to_svg_path(&outline.commands, decimal_places),
        width_px: outline.width_px,
        advance_px: outline.advance_px,
        cell_top_y: outline.cell_top_y,
    })
}

/// `ch` standing upright in a vertical line as path commands, placed as
/// [`upright_char_to_svg_path`] places it; `None` for a face whose em is
/// zero units.
#[allow(clippy::similar_names)]
#[must_use]
pub fn upright_char_outline(
    face: &FontFace,
    ch: char,
    centre_x: f64,
    y: f64,
    font_size_pt: f64,
) -> Option<UprightOutline> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let font_size_px = font_size_pt * (96.0 / 72.0);
    let scale = font_size_px / upem;
    let mut buf = [0_u8; 4];
    let glyph = *shape(face, ch.encode_utf8(&mut buf), ShapeOptions::upright()).first()?;
    let inner = face.face();
    let width_units = inner
        .glyph_hor_advance(glyph.glyph)
        .map_or(face.missing_glyph_advance(), f64::from);
    let width_px = width_units * scale;
    let mut builder = OutlineCollector::new();
    builder.set_origin(centre_x - width_px / 2.0, y, scale);
    let bbox = inner.outline_glyph(glyph.glyph, &mut builder);
    // The vertical origin is the outline's top plus its top side bearing;
    // a glyph with no outline has its top at the baseline.
    let baseline = y;
    let cell_top_y = inner.glyph_ver_side_bearing(glyph.glyph).map(|tsb| {
        let top = bbox.map_or(0, |b| b.y_max);
        baseline - (f64::from(top) + f64::from(tsb)) * scale
    });
    Some(UprightOutline {
        commands: builder.commands,
        width_px,
        advance_px: f64::from(glyph.y_advance) * scale,
        cell_top_y,
    })
}
