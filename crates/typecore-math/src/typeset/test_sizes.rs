//! The size a typeset glyph was laid out at, for the tests that read a
//! layout's lengths back from its glyphs: each level's exact size (the base
//! size times the face's `ScriptPercentScaleDown` or
//! `ScriptScriptPercentScaleDown`), and of those the one whose advance,
//! rounded as the layout rounds it, is the glyph's.

use super::{Glyph, MathFace, stepped_advance};

/// The exact sizes of the base level, the scripts and the scripts' scripts
/// at `base` pt with `face`, with formulary's fallbacks where the face
/// states no factor.
pub(crate) fn level_sizes(face: &MathFace, base: f64) -> [f64; 3] {
    let (data, index) = face.source();
    let constants = ttf_parser::Face::parse(data, index)
        .ok()
        .and_then(|f| f.tables().math)
        .and_then(|m| m.constants);
    let percent = |v: Option<i16>, fallback: f64| match v {
        Some(v) if v > 0 => f64::from(v) / 100.0,
        _ => fallback,
    };
    [
        base,
        base * percent(constants.map(|c| c.script_percent_scale_down()), 0.71),
        base * percent(
            constants.map(|c| c.script_script_percent_scale_down()),
            0.5041,
        ),
    ]
}

/// The level size of `levels` `glyph` was laid out at: the one whose
/// rounded advance is nearest the glyph's.
pub(crate) fn laid_out_size(face: &MathFace, levels: &[f64; 3], glyph: &Glyph) -> f64 {
    let miss =
        |size: f64| (stepped_advance(face.advance_em(glyph.id) * size) - glyph.advance).abs();
    levels
        .iter()
        .copied()
        .min_by(|a, b| miss(*a).total_cmp(&miss(*b)))
        .unwrap_or(levels[0])
}
