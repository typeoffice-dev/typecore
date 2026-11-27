//! What paints a run's glyphs and its lines: the fill, the outline, the
//! underline's own colour (SlideGlance 1's `build_path_attrs`,
//! `should_synthesize_bold` and `underline_color`).

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{DrawError, Fill, FillRule, Paint, Stroke};
use slideglance_font::FontFace;
use typecore_text::applied::{RunPaint, TextFill};

/// The colour glyphs draw in when no stage of their run states a fill:
/// PowerPoint draws them opaque `000000`, whatever the theme's `dk1` and
/// the colour map hold (`testing/powerpoint-probes`, color-readings).
pub(crate) const UNSTATED: ResolvedColor = ResolvedColor {
    rgb: Rgb { r: 0, g: 0, b: 0 },
    alpha: 1.0,
};

/// The colour a run's glyphs are filled with where no gradient, pattern or
/// picture is laid over them; `None` for `a:noFill`, for a group fill and
/// for a picture fill that paints nothing, which PowerPoint draws as nothing
/// (`super::fill`).
///
/// A gradient run's colour is its first stop's and a pattern run's its
/// foreground's, which is what a line, a bullet or an underline following
/// the text takes where the fill is not laid over the line.
pub(crate) fn text_color(paint: &RunPaint<'_>) -> Option<ResolvedColor> {
    match &paint.fill {
        None => Some(UNSTATED),
        Some(TextFill::None | TextFill::Group | TextFill::Picture(_)) => None,
        Some(TextFill::Solid(color)) => Some(*color),
        Some(TextFill::Gradient { stops, .. }) => {
            Some(stops.first().map_or(UNSTATED, |stop| stop.color))
        }
        Some(TextFill::Pattern { foreground, .. }) => Some(foreground.unwrap_or(UNSTATED)),
    }
}

/// The outline a run states round its glyphs (`a:rPr/a:ln` with a solid
/// fill), at its whole stated width: PowerPoint for Mac 16.113 drew a 1 pt
/// outline round white 40 pt glyphs as a full 1.3 px line.
pub(crate) fn outline(paint: &RunPaint<'_>) -> Result<Option<Stroke>, DrawError> {
    let Some(line) = &paint.outline else {
        return Ok(None);
    };
    let Some(TextFill::Solid(color)) = &line.fill else {
        return Ok(None);
    };
    let width = crate::units::px(line.width);
    if width <= 0.0 {
        return Ok(None);
    }
    Stroke::new(Paint::Solid(*color), width).map(Some)
}

/// Whether a run's glyphs drawn in `face` are widened as PowerPoint widens
/// a bold run whose face is lighter than bold: the run asks for bold and
/// the face draws below weight 700 (a variable face pinned to 700 draws
/// bold already).
pub(crate) fn synthesizes_bold(bold: bool, face: &FontFace) -> bool {
    bold && face.effective_weight() < 700
}

/// The stroke that widens a synthesized bold glyph: its fill's paint, 1.5 %
/// of the size wide, drawn under the fill so the fill covers its inner
/// half.
pub(crate) fn bold_stroke(paint: Paint, size_px: f64) -> Result<Stroke, DrawError> {
    Stroke::new(paint, size_px * 0.015)
}

/// The colour an underline is drawn in where it states one of its own: a
/// solid `a:uLn`, or a solid `a:uFill`. A gradient or a picture underline
/// keeps the text's colour.
pub(crate) fn underline_color(paint: &RunPaint<'_>) -> Option<ResolvedColor> {
    if let Some(line) = &paint.underline_line
        && let Some(TextFill::Solid(color)) = &line.fill
    {
        return Some(*color);
    }
    match &paint.underline_fill {
        Some(TextFill::Solid(color)) => Some(*color),
        _ => None,
    }
}

/// `color` as a fill.
pub(crate) fn solid(color: ResolvedColor) -> Fill {
    Fill {
        paint: Paint::Solid(color),
        rule: FillRule::NonZero,
    }
}

#[cfg(test)]
mod tests {
    use slideglance_color::{ResolvedColor, Rgb};

    use super::UNSTATED;

    /// Text no stage gives a fill is drawn opaque black, whatever the theme's `dk1` holds
    /// (`testing/powerpoint-probes`, color-readings).
    #[test]
    fn the_colour_of_text_no_stage_fills_is_opaque_black() {
        assert_eq!(UNSTATED, ResolvedColor::opaque(Rgb::new(0, 0, 0)));
    }
}
