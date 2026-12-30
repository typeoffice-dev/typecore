//! Advances in px: grid, tracking and snapping.

use super::*;

/// The step between the advances PowerPoint lays glyphs out at, in px:
/// an eighth of a point.
///
/// Measured in PowerPoint 16.113 for Mac from the glyph origins of its PDF
/// export: every advance lands on the nearest eighth of a point (Arial
/// 16 pt: `hmtx` 4.445 pt set at 4.5, 3.555 at 3.5, 8.898 at 8.875;
/// Calibri 16 pt: 8.406 at 8.375, 7.961 at 8.0; Malgun Gothic 12 pt:
/// 6.609 at 6.625, 9.164 at 9.125, 11.402 at 11.375; Yu Gothic,
/// Microsoft YaHei and Microsoft JhengHei 12 pt ideographs at 12.0). A
/// line of Latin summed from exact advances runs about half a percent
/// wider than PowerPoint's and breaks a word earlier.
///
/// A kerned pair's adjustment is added to the snapped advance as it is,
/// off the grid: Calibri 24 pt `ra`, `et` and `at` (kerned -42, -11 and
/// -19 units) step 7.879, 11.864 and 11.287 pt in PowerPoint's export,
/// the snapped 8.375, 12.0 and 11.5 less the exact 0.492, 0.129 and
/// 0.223 (vertical probe, slide 10), and `AVATAR To Te Ty Wa Yo VA LT`
/// lands within 0.08 pt of PowerPoint's glyphs where snapping the kerned
/// advance strays 0.3 pt (kerning probe, slide 1).
pub const ADVANCE_GRID_PX: f64 = 96.0 / 72.0 / 8.0;

/// The steps between the advances a text lays its glyphs out at, which
/// its measurer is told
/// ([`PairedTextMeasurer::with_advance_grid`](crate::PairedTextMeasurer::with_advance_grid)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AdvanceGrid {
    /// Eighths of a point ([`ADVANCE_GRID_PX`]): the text of shapes.
    #[default]
    Eighths,
    /// 200ths of a point: the text of charts and of diagrams.
    ///
    /// Measured in PowerPoint 16.114 for Mac from the glyph origins of its
    /// PDF export: the data labels `North · Q1 · 18` and `Product A, Q1, 12`
    /// in 10 pt Calibri step every letter by its own advance to the nearest
    /// 200th of a point (`N` 6.455, `o` 5.275, `1` 5.07) and end within
    /// 0.001 pt of their sum, 0.06 to 0.2 from that of the eighths, and the
    /// plot areas beside such labels stand by the same sums.
    ///
    /// The words of a diagram's drawing stand the same way: 198 lines of
    /// Arial, Century Schoolbook and Times New Roman from 8 to 43 pt end
    /// within 0.05 pt of the sums of their own advances and up to 0.49 from
    /// those of the eighths.
    TwoHundredths,
}

impl AdvanceGrid {
    /// The step, in px.
    #[must_use]
    pub fn step_px(self) -> f64 {
        match self {
            Self::Eighths => ADVANCE_GRID_PX,
            Self::TwoHundredths => 96.0 / 72.0 / 200.0,
        }
    }

    /// `px` on the nearest step: where PowerPoint puts an advance of that
    /// width.
    #[must_use]
    pub fn snap_px(self, px: f64) -> f64 {
        let step = self.step_px();
        (px / step).round() * step
    }

    /// A glyph's advance as PowerPoint lays it out: `glyph`'s own advance
    /// at `scale` px per font unit on the nearest step, and its kerning
    /// ([`ShapedGlyph::kerning`]) added exactly. Every path that measures
    /// or places glyphs along a line (wrapping, per-character boxes,
    /// path-mode outlines, the PDF text layer) steps the pen by this, so
    /// none can disagree.
    #[must_use]
    pub fn glyph_advance_px(self, glyph: &ShapedGlyph, scale: f64) -> f64 {
        let kerning = f64::from(glyph.kerning) * scale;
        self.snap_px(f64::from(glyph.x_advance) * scale - kerning) + kerning
    }
}

/// [`AdvanceGrid::glyph_advance_px`] in the text of a shape.
#[must_use]
pub fn glyph_advance_px(glyph: &ShapedGlyph, scale: f64) -> f64 {
    AdvanceGrid::Eighths.glyph_advance_px(glyph, scale)
}

/// How far `<a:rPr @spc>` moves the pen past a character whose own
/// advance is `advance_px`, for a run tracked by `tracking_px` per
/// character: the tracking, except that the character's whole step never
/// goes below zero. PowerPoint 16.113 for Mac, `WiWiW` in Calibri 40 pt:
/// at `spc="-1000"` each `W` (35.6 pt) steps 25.6 and each `i` (9.16 pt)
/// steps 0, so `i` and the `W` after it start at one x; at `-4000` and
/// below every character starts where the first did. The step is taken
/// once per cluster, from the advance of the cluster's glyphs together,
/// by every path that places or measures tracked text.
#[must_use]
pub fn tracking_step_px(advance_px: f64, tracking_px: f64) -> f64 {
    tracking_px.max(-advance_px)
}

/// A character's advance with its tracking ([`tracking_step_px`]): never
/// below zero.
#[must_use]
pub fn tracked_advance_px(advance_px: f64, tracking_px: f64) -> f64 {
    advance_px + tracking_step_px(advance_px, tracking_px)
}

/// `px` on the nearest step of [`ADVANCE_GRID_PX`]: where PowerPoint puts
/// an advance of that width in the text of a shape.
#[must_use]
pub fn snap_advance_px(px: f64) -> f64 {
    AdvanceGrid::Eighths.snap_px(px)
}

/// The width of `text` shaped in `face` at `font_size_pt`, in px: its
/// glyphs' advances, each laid out as [`glyph_advance_px`] lays it.
#[must_use]
pub fn shaped_advance_px(
    face: &FontFace,
    text: &str,
    options: ShapeOptions,
    font_size_pt: f64,
) -> f64 {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return 0.0;
    }
    let scale = font_size_pt * (96.0 / 72.0) / upem;
    shape(face, text, options)
        .iter()
        .map(|glyph| glyph_advance_px(glyph, scale))
        .sum()
}

/// The advance of `text` in `face`, in font units: the sum of its
/// shaped glyphs' advances.
#[must_use]
pub fn shaped_advance(face: &FontFace, text: &str, options: ShapeOptions) -> i64 {
    shape(face, text, options)
        .iter()
        .map(|g| i64::from(g.x_advance))
        .sum()
}

/// How far a vertical line advances past `text` standing upright in
/// `face`, in font units: the sum of its glyphs' vertical advances.
#[must_use]
pub fn upright_advance(face: &FontFace, text: &str) -> i64 {
    shape(face, text, ShapeOptions::upright())
        .iter()
        .map(|g| i64::from(g.y_advance))
        .sum()
}

/// Whether a run in `script` is shaped with its optional ligatures off.
///
/// PowerPoint draws Latin, Greek and Cyrillic text without the `liga`
/// and `clig` substitutions: measured in PowerPoint 16.113 for Mac,
/// `fit tt ffi office attitude` set in Calibri, Cambria, Candara, Aptos
/// and eighteen other faces comes out one glyph per character, while
/// the shaper's defaults turn `ti`, `tt` and `ffi` into single glyphs.
/// Scripts whose joining forms depend on those features (Arabic,
/// the Indic scripts) keep the shaper's defaults.
pub(super) fn optional_ligatures_off(script: rustybuzz::Script) -> bool {
    script == script::LATIN || script == script::GREEK || script == script::CYRILLIC
}
