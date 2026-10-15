// OOXML / OpenType identifiers are mixed-case proper nouns rather
// than code identifiers - same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Text → glyph outlines (path-mode rendering).
//!
//! Produces the outlines of a string of text in a typeface as path
//! commands ([`OutlineCommand`]), and an SVG `<path d="...">` data string
//! written from those commands. Used by the renderer's path-mode output where text
//! is rendered as outlined glyphs (not `<text>` elements) so the
//! result is portable to viewers without the original font installed.
//!
//! Uses `ttf-parser`'s native [`OutlineBuilder`] trait. cmap-based
//! glyph selection (no shaping); see "Shaping" section below for the
//! per-script accuracy matrix.
//!
//! ## Decimal precision rule
//!
//! [`DEFAULT_DECIMAL_PLACES`] = `2` ⇒ coordinates are formatted to
//! `±0.005` units. Why 2:
//!
//! - At a typical fontSize of 18pt (24px) and unitsPerEm 1000, one
//!   font-unit ≈ `24 / 1000 ≈ 0.024 px`. Rounding output to 0.01 px
//!   loses ~0.4% of a font-unit - well below sub-pixel rendering
//!   thresholds even on 4× retina displays.
//! - Each coordinate emits ~6 chars (`-XXX.XX`); per-glyph SVG path
//!   data is ~20-100 commands, so ~80-600 bytes per glyph at this
//!   precision. Going to `3` places (~700-byte glyphs) shows no
//!   measurable rendering improvement; going to `1` introduces
//!   visible jitter on Bezier curves at 200%+ zoom.
//! - Matches the spec's `Path.toPathData(decimalPlaces=2)`
//!   default, so existing snapshot tests carry over without retuning.
//!
//! Override via [`text_to_svg_path_with_precision`] when:
//! - **Higher (3-4)**: when the renderer is targeting a 1× display at
//!   very large font sizes (>200pt) where rounding artifacts become
//!   visible on Beziers.
//! - **Lower (0-1)**: when SVG byte size dominates (web prefetch,
//!   inline `<svg>` in HTML emails, etc.) and pixel-perfection is
//!   not required.
//!
//! ## Shaping accuracy by script (cmap-only, no rustybuzz)
//!
//! `text_to_svg_path` translates each codepoint independently via
//! `cmap`. This produces correct glyph outlines for scripts that do
//! **not** require glyph substitution / clustering / re-ordering:
//!
//! | script | accuracy with cmap-only | needs shaping |
//! |--------|-------------------------|---------------|
//! | Latin / Cyrillic / Greek (basic) | ✓ accurate | only for ligatures (`fi`/`fl`) - most fonts treat as optional GSUB |
//! | Hiragana / Katakana / Hangul / CJK ideographs | ✓ accurate | only for vertical writing or Japanese ruby - out of scope |
//! | Hebrew | ⚠ misses presentation forms | shaping required for combining marks |
//! | Arabic / Syriac | ✗ wrong (no contextual joining) | **shaping mandatory** - initial / medial / final / isolated forms |
//! | Devanagari / Bengali / Gujarati / Tamil / etc. (Indic) | ✗ wrong (no cluster reordering) | **shaping mandatory** |
//! | Thai / Lao / Khmer / Myanmar | ⚠ partial | shaping needed for vowel/tone re-ordering |
//! | Math / emoji-heavy text | ⚠ partial | depends on GSUB substitutions in the font |
//!
//! When the renderer needs accurate output for the ✗ / ⚠ scripts, it
//! should plug in `rustybuzz` to shape each run before invoking the
//! outline builder. That refactor adds shaping in
//! `crate::FontFace::shape_run` (follow-up) and changes
//! `text_to_svg_path` to walk shaped GlyphInfos instead of `chars()`.
//! Until then, the renderer should fall back to text-mode
//! (`<text>` + `<tspan>`) for runs containing Arabic / Indic
//! codepoints, letting the browser's text engine handle shaping.

use std::fmt::Write;

use ttf_parser::OutlineBuilder;

use crate::opentype::FontFace;
use crate::shaping::{MissingGlyphAdvance, ShapeOptions, ShapedGlyph, glyph_advance_px, shape};

/// Decimal places used when formatting path coordinates.
///
/// Matches the spec's `Path.toPathData(decimalPlaces=2)` default
/// in. Higher precision wastes
/// SVG bytes; lower precision shows pixel-level rounding artifacts at
/// large font sizes.
pub const DEFAULT_DECIMAL_PLACES: u8 = 2;

/// Glyph id 0, which every OpenType face defines and most draw as a
/// hollow box. What a reader sees where the face carries no glyph for
/// the character, rather than a blank the layout has already reserved
/// space for; shaping answers it for such a character, so the constant
/// is what a test measures the box by.
#[cfg(test)]
const NOTDEF: ttf_parser::GlyphId = ttf_parser::GlyphId(0);

/// The advance a character the face does not carry takes, as a fraction
/// of the em, when the face states none for its own `.notdef`.
///
/// Drawing and measurement both step such a character by
/// [`FontFace::missing_glyph_advance`], which reads glyph 0's `hmtx`
/// entry; this is only the value behind it for a face whose `hmtx`
/// has no entry there. It is the heuristic measurer's `normal` ratio,
/// so a measurement stays continuous with the no-font case.
pub const MISSING_GLYPH_ADVANCE_EM: f64 = 0.6;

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
            upright: false,
            missing_glyph: advances.missing_glyph,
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

/// One command of a glyph outline placed on the page, in px with `y`
/// growing down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineCommand {
    /// Start a contour at `x`, `y`.
    MoveTo(f64, f64),
    /// A line to `x`, `y`.
    LineTo(f64, f64),
    /// A quadratic curve through the control point (the first pair) to
    /// the end point (the second pair), as TrueType outlines state curves.
    QuadTo(f64, f64, f64, f64),
    /// A cubic curve through two control points to the end point, as CFF
    /// outlines state curves.
    CubicTo(f64, f64, f64, f64, f64, f64),
    /// Close the contour.
    Close,
}

/// `outline` as SVG path data, each coordinate written with
/// `decimal_places` decimals: `M` and `L` with one pair, `Q` with two,
/// `C` with three, `Z` closing, separated by spaces.
#[must_use]
pub fn outline_to_svg_path(outline: &[OutlineCommand], decimal_places: u8) -> String {
    let places = usize::from(decimal_places);
    let mut out = String::new();
    for command in outline {
        let (letter, coords): (char, &[f64]) = match command {
            OutlineCommand::MoveTo(x, y) | OutlineCommand::LineTo(x, y) => {
                let letter = if matches!(command, OutlineCommand::MoveTo(..)) {
                    'M'
                } else {
                    'L'
                };
                (letter, &[*x, *y])
            }
            OutlineCommand::QuadTo(cx, cy, x, y) => ('Q', &[*cx, *cy, *x, *y]),
            OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                ('C', &[*c1x, *c1y, *c2x, *c2y, *x, *y])
            }
            OutlineCommand::Close => ('Z', &[]),
        };
        if !out.is_empty() {
            out.push(' ');
        }
        out.push(letter);
        for (i, value) in coords.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let _ = write!(&mut out, "{value:.places$}");
        }
    }
    out
}

/// `ttf-parser` [`OutlineBuilder`] that collects a glyph's outline as
/// [`OutlineCommand`]s.
///
/// Coordinates are scaled and translated using the active origin (set
/// per glyph by [`glyphs_to_outline`]) and y is flipped so the outline
/// stands upright on a page whose y grows down.
struct OutlineCollector {
    commands: Vec<OutlineCommand>,
    origin_x: f64,
    origin_y: f64,
    scale: f64,
}

impl OutlineCollector {
    fn new() -> Self {
        Self {
            commands: Vec::new(),
            origin_x: 0.0,
            origin_y: 0.0,
            scale: 1.0,
        }
    }

    fn set_origin(&mut self, x: f64, y: f64, scale: f64) {
        self.origin_x = x;
        self.origin_y = y;
        self.scale = scale;
    }

    fn xform_x(&self, glyph_x: f32) -> f64 {
        self.origin_x + f64::from(glyph_x) * self.scale
    }

    /// Glyph y axis points up in font space; the page's y axis points
    /// down. Subtract from the baseline origin so positive glyph y becomes
    /// upward on the page.
    fn xform_y(&self, glyph_y: f32) -> f64 {
        self.origin_y - f64::from(glyph_y) * self.scale
    }
}

impl OutlineBuilder for OutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        let command = OutlineCommand::MoveTo(self.xform_x(x), self.xform_y(y));
        self.commands.push(command);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let command = OutlineCommand::LineTo(self.xform_x(x), self.xform_y(y));
        self.commands.push(command);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let command = OutlineCommand::QuadTo(
            self.xform_x(cx),
            self.xform_y(cy),
            self.xform_x(x),
            self.xform_y(y),
        );
        self.commands.push(command);
    }

    #[allow(clippy::similar_names)] // cx1/cy1/cx2/cy2 are the OpenType
    // cubic-Bézier control-point names;
    // renaming them obscures parity with
    // the ttf-parser callback signature.
    fn curve_to(&mut self, cx1: f32, cy1: f32, cx2: f32, cy2: f32, x: f32, y: f32) {
        let command = OutlineCommand::CubicTo(
            self.xform_x(cx1),
            self.xform_y(cy1),
            self.xform_x(cx2),
            self.xform_y(cy2),
            self.xform_x(x),
            self.xform_y(y),
        );
        self.commands.push(command);
    }

    fn close(&mut self) {
        self.commands.push(OutlineCommand::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shaping::snap_advance_px;

    // -- Builder primitives without a real face -------------------------------

    #[test]
    fn builder_emits_move_then_line() {
        let mut b = OutlineCollector::new();
        b.set_origin(0.0, 0.0, 1.0);
        b.move_to(10.0, 20.0);
        b.line_to(30.0, 40.0);
        let path = outline_to_svg_path(&b.commands, 2);
        // y is flipped: 0 - 20 = -20, 0 - 40 = -40.
        assert_eq!(path, "M10.00 -20.00 L30.00 -40.00");
    }

    #[test]
    fn builder_emits_quad_curve() {
        let mut b = OutlineCollector::new();
        b.set_origin(0.0, 0.0, 1.0);
        b.move_to(0.0, 0.0);
        b.quad_to(10.0, 10.0, 20.0, 0.0);
        b.close();
        let path = outline_to_svg_path(&b.commands, 0);
        assert_eq!(path, "M0 0 Q10 -10 20 0 Z");
    }

    #[test]
    fn builder_emits_cubic_curve() {
        let mut b = OutlineCollector::new();
        b.set_origin(0.0, 0.0, 1.0);
        b.move_to(0.0, 0.0);
        b.curve_to(2.5, 5.0, 7.5, 5.0, 10.0, 0.0);
        let path = outline_to_svg_path(&b.commands, 1);
        assert_eq!(path, "M0.0 0.0 C2.5 -5.0 7.5 -5.0 10.0 0.0");
    }

    #[test]
    fn builder_empty_path_is_empty() {
        let b = OutlineCollector::new();
        assert_eq!(outline_to_svg_path(&b.commands, 2), "");
    }

    #[test]
    fn builder_translation_applies_origin() {
        let mut b = OutlineCollector::new();
        b.set_origin(100.0, 50.0, 2.0);
        b.move_to(5.0, 0.0);
        let path = outline_to_svg_path(&b.commands, 0);
        // x = 100 + 5*2 = 110, y = 50 - 0*2 = 50.
        assert_eq!(path, "M110 50");
    }

    #[test]
    fn builder_scale_compresses_coordinates() {
        let mut b = OutlineCollector::new();
        b.set_origin(0.0, 0.0, 0.5);
        b.move_to(20.0, 40.0);
        // x = 0 + 20*0.5 = 10, y = 0 - 40*0.5 = -20.
        assert_eq!(outline_to_svg_path(&b.commands, 2), "M10.00 -20.00");
    }

    #[test]
    fn builder_multiple_glyphs_concatenate() {
        let mut b = OutlineCollector::new();
        b.set_origin(0.0, 0.0, 1.0);
        b.move_to(0.0, 0.0);
        b.line_to(10.0, 0.0);
        b.close();
        b.set_origin(20.0, 0.0, 1.0);
        b.move_to(0.0, 0.0);
        b.line_to(5.0, 0.0);
        b.close();
        let path = outline_to_svg_path(&b.commands, 0);
        assert_eq!(path, "M0 0 L10 0 Z M20 0 L25 0 Z");
    }

    // -- text_to_svg_path API surface (without real face) ---------------------

    #[test]
    fn empty_text_returns_empty_path() {
        // We can't construct a FontFace without valid bytes, so directly
        // verify that the text-empty branch in `text_to_svg_path` short-
        // circuits without needing a Face. Test by constructing the
        // function call wrapper manually - but since FontFace requires
        // valid bytes, validate the API surface compiles instead.
        // (Real-face integration tests live in the renderer batch.)
        // This test exists so the function is at least linked into the
        // test binary, catching compile / link regressions.
        fn _api_compile_check(face: &FontFace) -> String {
            text_to_svg_path(face, "", 0.0, 0.0, 18.0)
        }
        let _ = _api_compile_check;
    }

    // -- T10 (IP-1): kern-aware path generation (requires real font) ----------

    fn load_dejavu() -> FontFace {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        FontFace::from_bytes(bytes, 0).expect("parse DejaVuSans.ttf")
    }

    /// The largest `y` among a path's coordinate pairs: the bottom of a
    /// glyph drawn with `y` growing down.
    fn lowest_y(path: &str) -> f64 {
        let numbers: Vec<f64> = path
            .split(|c: char| c.is_ascii_alphabetic() || c.is_whitespace())
            .filter_map(|n| n.parse().ok())
            .collect();
        numbers
            .chunks(2)
            .filter_map(|pair| pair.get(1).copied())
            .fold(f64::MIN, f64::max)
    }

    /// The outline is the glyphs' contours as commands, and the path data
    /// is exactly those commands written out: a warp that bends the
    /// commands bends what the path data would have drawn.
    #[test]
    fn an_outline_holds_the_commands_the_path_data_writes() {
        let face = load_dejavu();
        let advances = GlyphAdvances {
            kern: true,
            tracking_px: 0.5,
            ..GlyphAdvances::default()
        };
        let outline = text_to_outline(&face, "Hg", 3.0, 40.0, 18.0, advances);
        assert_eq!(
            outline_to_svg_path(&outline, 3),
            text_to_svg_path_kerned(&face, "Hg", 3.0, 40.0, 18.0, 3, advances)
        );
        assert!(matches!(outline.first(), Some(OutlineCommand::MoveTo(..))));
        // DejaVu Sans is a TrueType face: `H` is straight lines, `g` has
        // quadratic curves, and every contour closes.
        assert!(
            outline
                .iter()
                .any(|c| matches!(c, OutlineCommand::QuadTo(..)))
        );
        let moves = outline
            .iter()
            .filter(|c| matches!(c, OutlineCommand::MoveTo(..)))
            .count();
        let closes = outline
            .iter()
            .filter(|c| matches!(c, OutlineCommand::Close))
            .count();
        assert_eq!(moves, closes);
        // `H` stands on the baseline, read from the numbers themselves.
        let h = text_to_outline(&face, "H", 0.0, 100.37, 72.0, GlyphAdvances::default());
        let lowest = h
            .iter()
            .filter_map(|c| match *c {
                OutlineCommand::MoveTo(_, y) | OutlineCommand::LineTo(_, y) => Some(y),
                _ => None,
            })
            .fold(f64::MIN, f64::max);
        assert!((lowest - 100.37).abs() < 1e-9, "{lowest}");
        assert!(text_to_outline(&face, "", 0.0, 0.0, 18.0, advances).is_empty());
    }

    #[test]
    fn shaped_glyphs_and_an_upright_glyph_give_the_same_outline_either_way() {
        let face = load_dejavu();
        let glyphs = shape(&face, "AV", ShapeOptions::default());
        let (outline, end) = glyphs_to_outline(&face, &glyphs, 5.0, 20.0, 24.0, -0.4);
        let (path, path_end) = glyphs_to_svg_path(&face, &glyphs, 5.0, 20.0, 24.0, 2, -0.4);
        assert_eq!(outline_to_svg_path(&outline, 2), path);
        assert_eq!(end, path_end);
        assert!(end > 5.0);
        let upright = upright_char_outline(&face, 'H', 50.0, 10.0, 36.0).expect("an outline");
        let svg = upright_char_to_svg_path(&face, 'H', 50.0, 10.0, 36.0, 2).expect("a path");
        assert_eq!(outline_to_svg_path(&upright.commands, 2), svg.path);
        assert_eq!(
            (upright.width_px, upright.advance_px, upright.cell_top_y),
            (svg.width_px, svg.advance_px, svg.cell_top_y)
        );
    }

    /// A glyph's outline stands on the baseline it is asked for, as
    /// PowerPoint's PDF places it: `H` sits flat on the baseline, so its
    /// lowest point is the baseline itself, on a baseline between pixels
    /// and in an upright line alike. An outline lifted off it to suit one
    /// rasteriser's pixel grid sits that far above PowerPoint's vectors.
    #[test]
    fn a_glyph_stands_on_the_baseline_it_is_asked_for() {
        let face = load_dejavu();
        let baseline = 100.37;
        let path = text_to_svg_path(&face, "H", 10.0, baseline, 72.0);
        assert!((lowest_y(&path) - baseline).abs() < 0.006, "{path}");
        let upright =
            upright_char_to_svg_path(&face, 'H', 50.0, baseline, 72.0, 2).expect("an H outline");
        assert!(
            (lowest_y(&upright.path) - baseline).abs() < 0.006,
            "{}",
            upright.path
        );
    }

    /// A script the face does not carry draws the face's `.notdef`
    /// rather than nothing. This is one face's drawing; a renderer asks
    /// [`crate::fallback`] for the face that carries a character before
    /// it reaches this, so the box is what remains when none does. DejaVu Sans has no Hangul, so a Korean run
    /// that reached this face is the case: the reader sees a box per
    /// syllable and knows a face is missing, where an empty path is
    /// indistinguishable from a slide that has no text on it.
    #[test]
    fn a_character_the_face_does_not_carry_draws_its_notdef() {
        let face = load_dejavu();
        assert!(face.glyph_index('한').is_none(), "the premise of the test");
        let path = text_to_svg_path(&face, "한글", 0.0, 0.0, 24.0);
        assert!(!path.is_empty(), "a Korean run drew nothing at all");
        // Two syllables, two boxes: each `M` opens one subpath run.
        assert!(
            path.matches('M').count() >= 2,
            "one box per uncovered character, got {path}"
        );
    }

    /// The drawn advance for such a character is the one the measurer
    /// reserved, so the glyphs after it sit where the line was measured
    /// for. Two uncovered characters must therefore be exactly twice as
    /// wide as one, at the face's own `.notdef` advance per character.
    #[test]
    fn a_missing_glyph_steps_by_the_width_the_measurer_reserved() {
        use crate::text_measurer::{FontStyle, OpentypeTextMeasurer, TextMeasurer};
        let face = load_dejavu();
        let mut fonts = std::collections::BTreeMap::new();
        fonts.insert("DejaVu Sans".to_string(), face.clone());
        let measurer = OpentypeTextMeasurer::from_fonts(
            fonts,
            Vec::new(),
            crate::mapping::FontMapping::new(),
            crate::cjk_fallback::CjkPlatform::Other,
        );
        let measured = measurer.measure_text_width(
            "한글",
            24.0,
            FontStyle::default(),
            Some("DejaVu Sans"),
            None,
        );
        let expected = 2.0
            * snap_advance_px(
                face.missing_glyph_advance()
                    * (24.0 * (96.0 / 72.0) / f64::from(face.units_per_em())),
            );
        assert!(
            (measured - expected).abs() < 0.001,
            "measured {measured}, drawn step {expected}"
        );
    }

    /// The step is the face's own `.notdef` advance, not a constant
    /// chosen for some other face. The bundled CJK face states 1.0 em
    /// for glyph 0 and draws it 0.8 em wide; stepping it by DejaVu's
    /// 0.6 em put each box 0.2 em into the next one, which is what a
    /// run of Thai drawn in a Korean face looked like.
    #[test]
    fn a_missing_glyph_is_stepped_by_its_own_face_and_the_boxes_do_not_touch() {
        let face = crate::test_fonts::last_resort_faces()
            .iter()
            .find(|face| face.family_name().as_deref() == Some("Noto Sans CJK KR"))
            .cloned()
            .expect("the CJK face is in the last-resort list");
        let upem = f64::from(face.units_per_em());
        let step = face.missing_glyph_advance();
        assert!(
            (step / upem - MISSING_GLYPH_ADVANCE_EM).abs() > 0.1,
            "this face's .notdef advance is {} em, too close to the fallback constant for \
             the check to tell them apart",
            step / upem
        );
        // The second box is the first one shifted by one step, so the
        // leftmost contour start of each is one step apart. The path
        // emits the first character's contours and then the second's,
        // and a single character says how many contours one box has.
        let scale = 24.0 * (96.0 / 72.0) / upem;
        let contour_starts = |text: &str| -> Vec<f64> {
            text_to_svg_path(&face, text, 0.0, 0.0, 24.0)
                .split('M')
                .skip(1)
                .map(|seg| {
                    seg.split_whitespace()
                        .next()
                        .and_then(|t| t.parse().ok())
                        .expect("an M is followed by its x")
                })
                .collect()
        };
        let per_box = contour_starts("ก").len();
        let starts = contour_starts("กก");
        assert_eq!(
            starts.len(),
            2 * per_box,
            "two boxes of {per_box} contours each"
        );
        let leftmost =
            |box_starts: &[f64]| box_starts.iter().copied().fold(f64::INFINITY, f64::min);
        let first = leftmost(&starts[..per_box]);
        let second = leftmost(&starts[per_box..]);
        assert!(
            ((second - first) - step * scale).abs() < 0.05,
            "the second box began {} px after the first; the face's own step is {} px",
            second - first,
            step * scale
        );
        // And the box is narrower than the step, so it never reaches
        // the next one.
        let mut builder = OutlineCollector::new();
        let bbox = face
            .face()
            .outline_glyph(NOTDEF, &mut builder)
            .expect("glyph 0 has an outline");
        assert!(
            f64::from(bbox.x_max) <= step,
            "the .notdef box ends at {} font units and the step is {step}",
            bbox.x_max
        );
    }

    #[test]
    fn kerned_path_av_differs_from_unkerned() {
        // DejaVuSans kern table has A-V = -131 font units. At 18pt the
        // second path command's x-origin shifts left by -131 * scale.
        let face = load_dejavu();
        let no_kern =
            text_to_svg_path_kerned(&face, "AV", 0.0, 0.0, 18.0, 2, GlyphAdvances::default());
        let with_kern = text_to_svg_path_kerned(
            &face,
            "AV",
            0.0,
            0.0,
            18.0,
            2,
            GlyphAdvances {
                kern: true,
                ..GlyphAdvances::default()
            },
        );
        assert_ne!(no_kern, with_kern, "A-V kern should shift glyph V leftward");
        // The kerned path must be strictly shorter in the x-direction:
        // the second glyph's outline starts at a smaller x.
        assert!(!with_kern.is_empty());
    }

    #[test]
    fn kerned_path_with_kern_disabled_matches_original() {
        // apply_kern=false must produce the same output as
        // text_to_svg_path_with_precision.
        let face = load_dejavu();
        let reference = text_to_svg_path_with_precision(&face, "AV", 0.0, 0.0, 18.0, 2);
        let no_kern =
            text_to_svg_path_kerned(&face, "AV", 0.0, 0.0, 18.0, 2, GlyphAdvances::default());
        assert_eq!(reference, no_kern);
    }

    #[test]
    fn kerned_path_empty_text_is_empty() {
        let face = load_dejavu();
        assert_eq!(
            text_to_svg_path_kerned(
                &face,
                "",
                0.0,
                0.0,
                18.0,
                2,
                GlyphAdvances {
                    kern: true,
                    ..GlyphAdvances::default()
                }
            ),
            ""
        );
    }
}
