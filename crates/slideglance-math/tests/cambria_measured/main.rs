//! Equations set in Cambria Math against what PowerPoint drew with it.
//!
//! Every figure here was measured in PowerPoint 16 for Mac, in PDF
//! exports of top-anchored boxes with no inset: glyph origins read from
//! the PDF and ink read from the page at 8 px per pt. Cambria Math is not
//! redistributable, so the cases look for `Cambria.ttc` in
//! `testing/fixtures/fonts`, then in the font cache (`$SLIDEGLANCE_FONTS`, or
//! `target/fonts` at the workspace root), then where Office or the system
//! installs it. They are `libtest-mimic` trials listed in every build:
//! where the face is absent each is ignored with the reason printed, so a
//! run says how many did not run, and `SLIDEGLANCE_REQUIRE_FONTS` turns
//! the absence into a failure on a runner that is supposed to have it.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use libtest_mimic::{Arguments, Failed, Trial};
use slideglance_math::typeset::{Drawable, Glyph, MathFace, TypesetOptions, typeset_omml_with};
use ttf_parser::{Face, GlyphId};

mod fences_and_letters;
mod large_operators_and_scripts;
mod set;
use fences_and_letters::*;
use large_operators_and_scripts::*;
use set::*;

/// The collection's file name in the repository's folders.
const CAMBRIA: &str = "Cambria.ttc";

/// Where Office and the systems put Cambria.
const PLACES: [&str; 3] = [
    "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts/Cambria.ttc",
    "/Library/Fonts/Cambria.ttc",
    "C:\\Windows\\Fonts\\cambria.ttc",
];

/// The size most figures were measured at.
const SIZE: f64 = 20.0;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every place looked in, in order: the fixtures, the font cache, then Office and the systems.
fn candidates() -> Vec<PathBuf> {
    let cache =
        env::var_os("SLIDEGLANCE_FONTS").map_or_else(|| root().join("target/fonts"), PathBuf::from);
    let mut paths = vec![
        root().join("testing/fixtures/fonts").join(CAMBRIA),
        cache.join(CAMBRIA),
    ];
    paths.extend(PLACES.iter().map(PathBuf::from));
    paths
}

fn cambria() -> Option<Vec<u8>> {
    candidates().iter().find_map(|p| fs::read(p).ok())
}

fn fonts_required() -> bool {
    env::var_os("SLIDEGLANCE_REQUIRE_FONTS").is_some()
}

/// The collection's face that carries a `MATH` table.
fn math_index(bytes: &[u8]) -> u32 {
    (0..4)
        .find(|i| MathFace::new(bytes, *i).is_ok())
        .expect("the collection holds Cambria Math")
}

/// One case, and why it is not run when it is ignored.
struct Case {
    trial: Trial,
    why: Option<String>,
}

// One line per case in the table below; its length is the number of cases.
#[allow(clippy::too_many_lines)]
fn cases() -> Vec<Case> {
    type Check = fn(&[u8]) -> Result<(), Failed>;
    let checks: [(&'static str, Check); 16] = [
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
    ];
    let bytes = cambria();
    let required = fonts_required();
    let absent = bytes.is_none().then(|| {
        format!(
            "Cambria Math is not installed here (looked in {}); these cases compare \
             against PowerPoint's own face",
            candidates()
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    checks
        .into_iter()
        .map(|(name, check)| {
            let bytes = bytes.clone();
            let why = absent.clone();
            let ignored = why.is_some() && !required;
            let trial = Trial::test(name, move || match (&bytes, &why) {
                (Some(bytes), _) => check(bytes),
                (None, Some(why)) if required => Err(format!(
                    "SLIDEGLANCE_REQUIRE_FONTS is set, so this runner was supposed to have the \
                     face. {why}"
                )
                .into()),
                (None, why) => Err(why.clone().unwrap_or_default().into()),
            })
            .with_ignored_flag(ignored);
            Case {
                trial,
                why: ignored.then_some(absent.clone()).flatten(),
            }
        })
        .collect()
}

fn main() {
    let args = Arguments::from_args();
    let cases = cases();
    if !args.list {
        for case in &cases {
            if let Some(why) = case.why.as_deref() {
                println!("{}: ignored: {why}", case.trial.name());
            }
        }
    }
    libtest_mimic::run(&args, cases.into_iter().map(|c| c.trial).collect()).exit();
}
