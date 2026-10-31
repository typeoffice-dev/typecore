//! SVG paths and outlines of horizontal text.

use super::*;

/// Builds an SVG `path d` string for `text` rendered at `x, y` using
/// `font_size_pt`.
///
/// `(x, y)` is the baseline-anchor point of the first glyph in pixels.
/// The function advances horizontally using the typeface's `hmtx`
/// table; missing glyphs (no cmap entry) skip without advancing,
/// matching opentype.js's behavior.
///
/// Returns an empty string when `text` is empty or every glyph is
/// missing.
#[must_use]
pub fn text_to_svg_path(face: &FontFace, text: &str, x: f64, y: f64, font_size_pt: f64) -> String {
    text_to_svg_path_with_precision(face, text, x, y, font_size_pt, DEFAULT_DECIMAL_PLACES)
}

/// Like [`text_to_svg_path`] but with explicit decimal precision.
#[allow(clippy::similar_names)] // font_size_pt vs font_size_px is the
// standard pt→px conversion idiom.
#[must_use]
pub fn text_to_svg_path_with_precision(
    face: &FontFace,
    text: &str,
    x: f64,
    y: f64,
    font_size_pt: f64,
    decimal_places: u8,
) -> String {
    text_to_svg_path_kerned(
        face,
        text,
        x,
        y,
        font_size_pt,
        decimal_places,
        GlyphAdvances {
            kern: false,
            ..GlyphAdvances::default()
        },
    )
}
/// How a glyph run's advances are adjusted as it is laid out.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct GlyphAdvances {
    /// Apply the font's kern-table pair adjustments.
    pub kern: bool,
    /// Pixels `<a:rPr @spc>` adds after every glyph. Negative tightens.
    pub tracking_px: f64,
    /// How far a character the face lacks steps.
    pub missing_glyph: MissingGlyphAdvance,
}

/// Like [`text_to_svg_path_with_precision`] but optionally applies kern-table
/// pair adjustments between consecutive glyphs.
///
/// When `apply_kern` is `true`, each resolved glyph pair `(prev, cur)` is
/// looked up in the font's kern Format 0 horizontal subtables and the
/// adjustment (in font units) is added to `cursor_x` before the current
/// glyph is drawn. Missing glyphs (`continue`) do not update `prev_gid` so
/// the next resolved glyph still pairs against the last successfully drawn
/// one.
#[allow(clippy::similar_names)]
#[must_use]
pub fn text_to_svg_path_kerned(
    face: &FontFace,
    text: &str,
    x: f64,
    y: f64,
    font_size_pt: f64,
    decimal_places: u8,
    advances: GlyphAdvances,
) -> String {
    outline_to_svg_path(
        &text_to_outline(face, text, x, y, font_size_pt, advances),
        decimal_places,
    )
}

/// The outlines of `text` shaped in `face`, laid down from the pen at `x`
/// on the baseline `y` at `font_size_pt`, as path commands in px with `y`
/// growing down: what [`text_to_svg_path_kerned`] writes as path data, for
/// a caller that moves the points (a warp bending outlines onto a curve).
///
/// Empty when `text` is empty.
#[must_use]
pub fn text_to_outline(
    face: &FontFace,
    text: &str,
    x: f64,
    y: f64,
    font_size_pt: f64,
    advances: GlyphAdvances,
) -> Vec<OutlineCommand> {
    if text.is_empty() {
        return Vec::new();
    }
    // The glyphs the face's own tables give for this text, in drawing
    // order: ligatures, contextual forms, marks placed over their bases,
    // kerning when the run asks for it. A character the face lacks is
    // glyph 0, `.notdef`, at that glyph's own advance, which is what the
    // measurer reserved for it.
    let glyphs = shape(
        face,
        text,
        ShapeOptions {
            kern: advances.kern,
            missing_glyph: advances.missing_glyph,
            ..ShapeOptions::default()
        },
    );
    glyphs_to_outline(face, &glyphs, x, y, font_size_pt, advances.tracking_px).0
}

/// The outlines of `glyphs`, already shaped in `face`, laid down from
/// the pen at `x` on the baseline `y`, and where the pen ends.
///
/// This is the drawing half of [`text_to_svg_path_kerned`], for a caller
/// that holds the glyphs already: a segment drawn from several faces
/// ([`crate::fallback::FacedSegment`]) draws each piece's own glyphs in
/// its own face, one after another, and the pen's end is where the next
/// piece starts. `tracking_px` is added after every cluster, as
/// `<a:rPr @spc>` asks.
#[allow(clippy::similar_names)]
#[must_use]
pub fn glyphs_to_svg_path(
    face: &FontFace,
    glyphs: &[ShapedGlyph],
    x: f64,
    y: f64,
    font_size_pt: f64,
    decimal_places: u8,
    tracking_px: f64,
) -> (String, f64) {
    let (outline, end) = glyphs_to_outline(face, glyphs, x, y, font_size_pt, tracking_px);
    (outline_to_svg_path(&outline, decimal_places), end)
}

/// The outlines of `glyphs`, already shaped in `face`, as path commands in
/// px with `y` growing down, and where the pen ends: the commands
/// [`glyphs_to_svg_path`] writes as path data.
#[allow(clippy::similar_names)]
#[must_use]
pub fn glyphs_to_outline(
    face: &FontFace,
    glyphs: &[ShapedGlyph],
    x: f64,
    y: f64,
    font_size_pt: f64,
    tracking_px: f64,
) -> (Vec<OutlineCommand>, f64) {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 || glyphs.is_empty() {
        return (Vec::new(), x);
    }
    let font_size_px = font_size_pt * (96.0 / 72.0);
    let scale = font_size_px / upem;

    let inner = face.face();
    let mut builder = OutlineCollector::new();
    let mut cursor_x = x;
    // The advance of the cluster being drawn, for the tracking step that
    // ends it.
    let mut cluster_advance = 0.0;
    for (i, glyph) in glyphs.iter().enumerate() {
        builder.set_origin(
            cursor_x + f64::from(glyph.x_offset) * scale,
            y - f64::from(glyph.y_offset) * scale,
            scale,
        );
        let _bbox = inner.outline_glyph(glyph.glyph, &mut builder);
        let advance = glyph_advance_px(glyph, scale);
        cursor_x += advance;
        cluster_advance += advance;
        // `<a:rPr @spc>` tracks the run: PowerPoint adds the value after
        // every character, and never steps a character back past its own
        // start ([`crate::shaping::tracking_step_px`]). Without it a title
        // set with negative tracking draws wider than PowerPoint draws
        // it, and a right-aligned one then starts in the wrong place. A
        // ligature is one glyph for several characters and takes the
        // value once, at its end.
        let cluster_ends = glyphs
            .get(i + 1)
            .is_none_or(|next| next.cluster != glyph.cluster);
        if cluster_ends {
            cursor_x += crate::shaping::tracking_step_px(cluster_advance, tracking_px);
            cluster_advance = 0.0;
        }
    }

    (builder.commands, cursor_x)
}

/// The outline of the glyph `id` of `face` drawn at `size_px` with its
/// origin at `x` on the baseline `y`, as path commands in px with `y`
/// growing down: what a backend draws a placed glyph from. Empty for a
/// glyph with no outline (a space) and for a face whose em is zero units.
#[must_use]
pub fn glyph_outline(
    face: &FontFace,
    id: u16,
    x: f64,
    y: f64,
    size_px: f64,
) -> Vec<OutlineCommand> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return Vec::new();
    }
    let mut builder = OutlineCollector::new();
    builder.set_origin(x, y, size_px / upem);
    let _bbox = face
        .face()
        .outline_glyph(ttf_parser::GlyphId(id), &mut builder);
    builder.commands
}

/// Whether the glyph `id` of `face` is drawn from a colour image (an `sbix`, `CBDT` or `EBDT`
/// bitmap, an `SVG ` document or a `COLR` layering) rather than from its outline alone: a
/// colour emoji. Such a glyph may have no outline at all.
#[must_use]
pub fn glyph_is_coloured(face: &FontFace, id: u16) -> bool {
    let parsed = face.face();
    let glyph = ttf_parser::GlyphId(id);
    parsed.is_color_glyph(glyph)
        || parsed.glyph_svg_image(glyph).is_some()
        || parsed.glyph_raster_image(glyph, u16::MAX).is_some()
}
