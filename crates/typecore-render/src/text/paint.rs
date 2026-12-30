//! What paints a run's glyphs and its lines: the fill, the outline, the
//! underline's own colour (SlideGlance 1's `build_path_attrs`,
//! `should_synthesize_bold` and `underline_color`).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Coverage, DrawError, Fill, FillRule, LineJoin, Paint, Stroke};
use typecore_font::FontFace;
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
        Some(TextFill::None | TextFill::Group | TextFill::Picture { .. }) => None,
        Some(TextFill::Solid(color)) => Some(*color),
        Some(TextFill::Gradient { stops, .. }) => {
            Some(stops.first().map_or(UNSTATED, |stop| stop.color))
        }
        Some(TextFill::Pattern { foreground, .. }) => Some(foreground.unwrap_or(UNSTATED)),
    }
}

/// The outline a run states round its glyphs (`a:rPr/a:ln` with a solid
/// fill), its corners round and its width the stated one, which a backend
/// draws in whole units of its target, at least one, however thin
/// ([`Coverage::Eighths`]; `testing/powerpoint-probes/text-outline-width`).
pub(crate) fn outline(paint: &RunPaint<'_>) -> Result<Option<Stroke>, DrawError> {
    let Some(line) = &paint.outline else {
        return Ok(None);
    };
    let Some(TextFill::Solid(color)) = &line.fill else {
        return Ok(None);
    };
    // A width below zero is none a file may state.
    if line.width < 0 {
        return Ok(None);
    }
    let mut stroke = Stroke::new(Paint::Solid(*color), crate::units::px(line.width))?;
    stroke.join = LineJoin::Round;
    stroke.coverage = Coverage::Eighths;
    Ok(Some(stroke))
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
    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{Coverage, LineJoin};
    use typecore_model::schema::a;
    use typecore_text::applied::{RunPaint, TextFill, TextLine};

    use super::{UNSTATED, outline};

    /// The width in px of the line round letters stated `emu` wide; `None` where none is drawn.
    fn drawn_width(emu: i64) -> Option<f64> {
        let line = a::LineProperties::default();
        let paint = RunPaint {
            outline: Some(TextLine {
                line: &line,
                width: emu,
                fill: Some(TextFill::Solid(UNSTATED)),
            }),
            ..RunPaint::default()
        };
        outline(&paint).expect("valid").map(|stroke| {
            assert_eq!(stroke.join, LineJoin::Round);
            assert_eq!(stroke.coverage, Coverage::Eighths);
            stroke.width()
        })
    }

    /// A line however thin is handed on at the width it states, for the backend to draw in whole
    /// units of its target, its corners round (`testing/powerpoint-probes/text-outline-width`).
    #[test]
    fn a_line_round_letters_is_kept_however_thin() {
        for (emu, px) in [
            (0, 0.0),
            (1, 1.0 / 9_525.0),
            (500, 500.0 / 9_525.0),
            (9_525, 1.0),
        ] {
            assert_eq!(drawn_width(emu), Some(px), "{emu}");
        }
        assert_eq!(drawn_width(-1), None);
    }

    /// Text no stage gives a fill is drawn opaque black, whatever the theme's `dk1` holds
    /// (`testing/powerpoint-probes`, color-readings).
    #[test]
    fn the_colour_of_text_no_stage_fills_is_opaque_black() {
        assert_eq!(UNSTATED, ResolvedColor::opaque(Rgb::new(0, 0, 0)));
    }
}
