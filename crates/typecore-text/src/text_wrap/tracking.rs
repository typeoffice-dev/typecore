//! Character tracking (`a:rPr@spc`) and the advances it gives a run.

use super::*;

/// The width `text` takes in a run with `props`, its `<a:rPr @spc>`
/// tracking included, as the drawer steps it: each character's advance
/// plus the tracking, never below zero ([`slideglance_font::shaping::tracking_step_px`]).
///
/// A run tracked by zero or more, or tightened by less than any of its
/// characters is wide, is its measured width plus [`tracking_px`], the
/// figure a run has always measured at; only a run where some character
/// would step back is summed character by character.
#[must_use]
pub fn tracked_run_width(
    measurer: &dyn TextMeasurer,
    text: &str,
    font_size_pt: f64,
    style: FontStyle,
    props: &RunProperties,
    chain: Option<&str>,
) -> f64 {
    match clamped_char_advances(measurer, text, font_size_pt, style, props, chain) {
        Some(advances) => advances.into_iter().sum(),
        None => {
            measurer.measure_run_width(text, font_size_pt, style, props, chain)
                + tracking_px(text, props)
        }
    }
}

/// Each character's step in a run whose `<a:rPr @spc>` would step some
/// character back past its own start, one entry per character, each
/// never below zero ([`slideglance_font::shaping::tracked_advance_px`]); `None` for
/// a run where no character is held, which a uniform letter spacing
/// draws exactly.
#[must_use]
pub fn clamped_char_advances(
    measurer: &dyn TextMeasurer,
    text: &str,
    font_size_pt: f64,
    style: FontStyle,
    props: &RunProperties,
    chain: Option<&str>,
) -> Option<Vec<f64>> {
    let per_char = char_tracking_px(props);
    if per_char >= 0.0 || text.is_empty() {
        return None;
    }
    let advances = measurer.measure_run_advances(text, font_size_pt, style, props, chain);
    if advances.iter().all(|advance| advance + per_char >= 0.0) {
        return None;
    }
    Some(
        advances
            .into_iter()
            .map(|advance| slideglance_font::shaping::tracked_advance_px(advance, per_char))
            .collect(),
    )
}

/// What a run's `<a:rPr @spc>` adds after each character, in px.
#[must_use]
pub fn char_tracking_px(props: &RunProperties) -> f64 {
    props
        .char_spacing
        .map_or(0.0, |spc| spc.to_points().raw() * (96.0 / 72.0))
}

/// Extra advance a run's `<a:rPr @spc>` adds to `text`, in pixels.
///
/// PowerPoint tracks by adding the value after every character, and the
/// SVG the renderer emits says the same thing with CSS `letter-spacing`.
/// Measuring without it makes a tracked line read as a different width
/// from the one that gets drawn: a negative `spc` on a running head
/// leaves the measured line too long and a positive one too short, and
/// the wrap and the right edge both land somewhere else than PowerPoint
/// puts them.
/// @param text The run's text.
/// @param props The run's properties.
/// @returns Pixels to add to the measured width; zero when untracked.
#[must_use]
pub fn tracking_px(text: &str, props: &RunProperties) -> f64 {
    let Some(spc) = props.char_spacing else {
        return 0.0;
    };
    let pt = spc.to_points().raw();
    if pt == 0.0 {
        return 0.0;
    }
    // Points to CSS pixels at 96 dpi.
    pt * (96.0 / 72.0) * text.chars().count() as f64
}
