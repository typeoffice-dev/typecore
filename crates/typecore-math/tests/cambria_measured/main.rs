//! Equations set in Cambria Math against what PowerPoint drew with it.
//!
//! Every figure here was measured in PowerPoint 16 for Mac, in PDF
//! exports of top-anchored boxes with no inset: glyph origins read from
//! the PDF and ink read from the page at 8 px per pt. The harness that
//! finds Cambria and ignores a trial where it is absent is `cambria-trials`.

use ttf_parser::{Face, GlyphId};
pub(crate) use typecore_cambria_trials::{
    Check, Failed, close, column, d, frac, math_index, nary, o_math, r, rad, sup,
};
use typecore_math::typeset::{Drawable, Glyph, MathFace, TypesetOptions, typeset_omml_with};

mod fences_and_letters;
mod large_operators_and_scripts;
mod set;
mod wrap;
use fences_and_letters::*;
use large_operators_and_scripts::*;
use set::*;
use wrap::*;

/// The size most figures were measured at.
const SIZE: f64 = 20.0;

// One line per case in the table below; its length is the number of cases.
#[allow(clippy::too_many_lines)]
fn checks() -> Vec<Check> {
    vec![
        (
            "a_fence_takes_the_variant_powerpoint_takes",
            a_fence_takes_the_variant_powerpoint_takes,
        ),
        ("a_fence_scales_with_the_size", a_fence_scales_with_the_size),
        (
            "a_closing_fence_stands_off_by_the_italic_correction",
            a_closing_fence_stands_off_by_the_italic_correction,
        ),
        (
            "a_fence_is_centred_on_the_axis",
            a_fence_is_centred_on_the_axis,
        ),
        (
            "an_italic_letter_takes_its_correction_before_an_operator_and_at_the_end",
            an_italic_letter_takes_its_correction_before_an_operator_and_at_the_end,
        ),
        (
            "a_fraction_and_a_radical_end_at_their_last_letters_correction",
            a_fraction_and_a_radical_end_at_their_last_letters_correction,
        ),
        (
            "a_sum_starts_its_box_and_stands_its_operand_a_thin_space_off",
            a_sum_starts_its_box_and_stands_its_operand_a_thin_space_off,
        ),
        (
            "a_sum_with_limits_beside_it_sets_the_operand_where_they_end",
            a_sum_with_limits_beside_it_sets_the_operand_where_they_end,
        ),
        (
            "a_display_integral_takes_the_variant_after_the_minimum",
            a_display_integral_takes_the_variant_after_the_minimum,
        ),
        (
            "a_display_integral_places_its_limits_by_its_italic_correction",
            a_display_integral_places_its_limits_by_its_italic_correction,
        ),
        (
            "a_display_sum_sets_its_limits_beside_it_at_its_advance",
            a_display_sum_sets_its_limits_beside_it_at_its_advance,
        ),
        (
            "a_display_radical_sign_keeps_the_gap_below_its_radicand",
            a_display_radical_sign_keeps_the_gap_below_its_radicand,
        ),
        (
            "a_glyph_is_drawn_at_the_whole_point_its_level_rounds_to",
            a_glyph_is_drawn_at_the_whole_point_its_level_rounds_to,
        ),
        (
            "a_text_nary_sign_and_limits_sit_where_powerpoint_draws_them",
            a_text_nary_sign_and_limits_sit_where_powerpoint_draws_them,
        ),
        (
            "a_superscript_rises_by_the_shift_up_alone",
            a_superscript_rises_by_the_shift_up_alone,
        ),
        (
            "a_subscript_drops_by_the_shift_down_alone",
            a_subscript_drops_by_the_shift_down_alone,
        ),
        (
            "a_long_equation_breaks_and_steps_where_powerpoint_set_it",
            a_long_equation_breaks_and_steps_where_powerpoint_set_it,
        ),
        (
            "a_broken_equation_s_lines_stand_as_far_apart_as_powerpoint_set_them",
            a_broken_equation_s_lines_stand_as_far_apart_as_powerpoint_set_them,
        ),
    ]
}

fn main() {
    typecore_cambria_trials::run(checks());
}
