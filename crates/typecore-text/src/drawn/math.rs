//! Where a paragraph of equations stands across its line (SlideGlance 1's
//! `paragraph_placement` of `text/math.rs`).

use typecore_font::effective_alignment;
use typecore_font::text_model::{Paragraph, ParagraphAlignment, TextRun};
use typecore_math::Justification;
use typecore_math::typeset::{TypesetOptions, typeset_omml_with};
use typecore_units::Pt;

use crate::math_measurer::{EquationFace, math_markup};
use crate::paragraph_room::run_draws_something;
use crate::text_block::PX_PER_PT;

/// How a paragraph is placed across its line: the alignment its lines are
/// laid out by, and how far left of that a centred line sits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParagraphPlacement {
    pub alignment: Option<ParagraphAlignment>,
    /// How far left of the centred position the line sits, in px.
    pub centre_shift_px: f64,
    /// The alignment that spreads its lines over their column ([`super::spread`]); `None` where
    /// none does, a displayed equation among them.
    pub spread: Option<ParagraphAlignment>,
}

/// The placement of `para`, sized at `default_font_size` under
/// `font_scale`, its equations set in `face`.
///
/// A paragraph holding nothing but equations is a displayed equation, and
/// PowerPoint centres it in the text box whatever `algn` says: an `l`, `r`
/// or `just` paragraph measured the same as centring the equation's width
/// exactly. Under `ctr` it sits left of that by half the math face's space
/// advance at the equation's size (2.2 pt at 20 pt and 4.4 pt at 40 pt in
/// Cambria Math, whose space is 0.22 em), as though a space followed the
/// equation on its line; that space follows the last line, so an equation
/// broken into lines whose first line is the widest by more than a space
/// is centred on its width exactly (`math.pptx` slide 12). An `m:jc` of
/// `left` or `right` puts the paragraph against that edge instead
/// (`math.pptx` slide 14). Every other paragraph keeps its own alignment.
#[must_use]
pub fn paragraph_placement(
    para: &Paragraph,
    face: Option<&EquationFace<'_>>,
    default_font_size: f64,
    font_scale: f64,
) -> ParagraphPlacement {
    let own = effective_alignment(&para.properties);
    let keep = ParagraphPlacement {
        alignment: own,
        centre_shift_px: 0.0,
        spread: para.properties.alignment.filter(|a| a.spreads()),
    };
    let drawn: Vec<&TextRun> = para
        .runs
        .iter()
        .filter(|r| run_draws_something(r))
        .collect();
    let Some(first) = drawn.first() else {
        return keep;
    };
    if !drawn
        .iter()
        .all(|run| math_markup(&run.properties).is_some())
    {
        return keep;
    }
    match typecore_math::paragraph_justification(math_markup(&first.properties).unwrap_or_default())
    {
        Some(Justification::Left) => {
            return ParagraphPlacement {
                alignment: Some(ParagraphAlignment::L),
                centre_shift_px: 0.0,
                spread: None,
            };
        }
        Some(Justification::Right) => {
            return ParagraphPlacement {
                alignment: Some(ParagraphAlignment::R),
                centre_shift_px: 0.0,
                spread: None,
            };
        }
        Some(Justification::Center | Justification::CenterGroup) | None => {}
    }
    let parsed = face.and_then(|f| f.source().face().ok());
    let centre_shift_px = match (own, parsed.as_ref().and_then(|f| f.space_advance_em())) {
        (Some(ParagraphAlignment::Ctr), Some(space)) => {
            let size_pt = first
                .properties
                .font_size
                .map_or(default_font_size, Pt::raw)
                * font_scale;
            // How far the equation's widest line reaches past its last one,
            // which the space after the last line fills first.
            let slack_pt = drawn
                .last()
                .and_then(|run| math_markup(&run.properties).map(|m| (m, &run.properties)))
                .zip(parsed.as_ref())
                .and_then(|((markup, props), face)| {
                    typeset_omml_with(
                        markup,
                        TypesetOptions {
                            font_size_pt: size_pt,
                            max_width_pt: props.math_wrap_width.map(Pt::raw),
                        },
                        face,
                    )
                    .ok()
                })
                .map_or(0.0, |set| (set.width - set.last_line_width).max(0.0));
            (space * size_pt - slack_pt).max(0.0) * PX_PER_PT / 2.0
        }
        _ => 0.0,
    };
    ParagraphPlacement {
        alignment: Some(ParagraphAlignment::Ctr),
        centre_shift_px,
        spread: None,
    }
}
