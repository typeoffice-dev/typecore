//! The vertical extent of a text body, as the renderer lays it out.
//!
//! A text body's height decides where a centred or bottom-anchored block
//! starts, how far normAutofit shrinks it, how tall a table row grows and,
//! through the measurement bundle, how tall a layout engine sizes the box
//! the text is written into. Every one of those reads the height from
//! [`text_block_height`], so a row grown to its text holds that text the
//! way it is drawn, and a block centred in the row starts at the row's
//! top inset.
//!
//! The per-paragraph helpers the height is built from (line spacing,
//! paragraph spacing, the natural line height of a run list) live here as
//! well, since the renderer draws with the same numbers.

use crate::text_wrap::{LineSegment, WrapColumn, run_has_content};
use typecore_font::kinsoku::Kinsoku;
pub use typecore_font::line_metrics::{
    PX_PER_PT, SAME_SHARE, SINGLE_LINE_PITCH_EM, baseline_on_whole_point_pt, default_font_size_of,
    line_ascender_ratio,
};
use typecore_font::text_measurer::{FaceLine, TextMeasurer};
use typecore_font::text_model::{
    Paragraph, ParagraphAlignment, RunProperties, SpacingValue, TextBody, TextRun,
};
use typecore_units::Pt;

/// The line spacing factor when `<a:lnSpc>` is absent (single spacing).
pub const DEFAULT_LINE_SPACING: f64 = 1.0;

/// Where a block's first baseline sits below the block's top, in pt.
///
/// `size_pt` is the first line's font size, `ascender_ratio` the share
/// of it the face's ascent takes in a single-spaced line
/// ([`crate::TextMeasurer::get_ascender_ratio`]), and `spacing` the
/// first paragraph's line spacing factor.
///
/// A block that is not a table cell puts its first baseline the line's
/// whole pitch less the part of it below the baseline
/// ([`below_baseline_pt`]), so its first line is the same box every later
/// line is, whether the block is held at the top, the middle or the foot
/// (`testing/powerpoint-probes/anchored-spacing`). A table cell keeps
/// half of what its spacing adds to the single line above its first
/// baseline, whatever its anchor.
#[must_use]
pub fn first_baseline_offset_pt(
    size_pt: f64,
    ascender_ratio: f64,
    spacing: f64,
    is_table_cell: bool,
) -> f64 {
    let pitch = spacing * size_pt * SINGLE_LINE_PITCH_EM;
    if is_table_cell {
        let change = pitch - size_pt * SINGLE_LINE_PITCH_EM;
        size_pt * ascender_ratio + 0.5 * change
    } else {
        pitch - below_baseline_pt(size_pt, ascender_ratio, pitch)
    }
}

/// A line's pitch in points, the distance from its baseline to the
/// next: the height `<a:spcPts>` names, or `size_pt` (the line's font
/// size) times [`SINGLE_LINE_PITCH_EM`] times the percent. Under
/// `<a:bodyPr compatLnSpc>` the percent multiplies `natural_pt`, the
/// line's height from its faces' own metrics, instead.
#[must_use]
pub fn pitch_pt(
    para: &Paragraph,
    size_pt: f64,
    natural_pt: f64,
    ln_spc_reduction: f64,
    compat_ln_spc: bool,
) -> f64 {
    if compat_ln_spc {
        fixed_line_height_pt(para)
            .unwrap_or_else(|| natural_pt * get_line_spacing(para, ln_spc_reduction))
    } else {
        line_height_pt(para, size_pt, ln_spc_reduction)
    }
}

/// A paragraph's line spacing as a factor: `<a:lnSpc>` is stored as
/// `100,000` × factor, held to the nearest whole percent (a half going
/// up), clamped to a 0.5 minimum, then reduced by
/// `<a:normAutofit @lnSpcReduction>`, which is taken off the percent (150 %
/// less 20 % is 130 %), never below 1 %.
///
/// PowerPoint 16.114 subtracts the reduction from the paragraph's percent: four 18 pt
/// lines at 150 % step 32.64 pt, and 28.0 pt under a 20 % reduction, which
/// is 130 % (`testing/powerpoint-probes/autofit`, `spacing.tsv`).
///
/// PowerPoint 16.113 for Mac lays a stated percent out at the whole
/// percent: fifteen Calibri lines at 24 pt, at every spacing from 95 to
/// 101 % in steps of 0.05 %, stand where 95, 96, ... 101 % put them, 95.5 %
/// as 96 % and 100.5 % as 101 %, and spacings from 99.950 to 99.999 % as
/// 100 % (`testing/powerpoint-probes/text-metrics`, `Line spacing`).
#[must_use]
pub fn get_line_spacing(para: &Paragraph, ln_spc_reduction: f64) -> f64 {
    let spacing = match para.properties.line_spacing {
        Some(value) => {
            let percent = (value / 1000.0 + 0.5).floor();
            (percent / 100.0).max(0.5)
        }
        None => DEFAULT_LINE_SPACING,
    };
    (spacing - ln_spc_reduction).max(MIN_REDUCED_LINE_SPACING)
}

/// The least line spacing a `lnSpcReduction` brings a percent down to: 1 %.
pub const MIN_REDUCED_LINE_SPACING: f64 = 0.01;

/// How far below its baseline a line's box reaches, in pt.
///
/// PowerPoint stacks lines as boxes: each is its pitch (`pitch_pt`)
/// tall, and a baseline steps to the next by the part of its own box
/// below it plus the part of the next box above the next baseline. The
/// part below is one of two figures, in shares of the size: the single
/// line's descent `d` (`SINGLE_LINE_PITCH_EM` less `ascender_ratio`, the
/// face's descent share of the single pitch), or the spaced figure, a
/// quarter of the box and never less than `d` plus a quarter of what the
/// spacing adds to the single pitch. At or below single spacing the
/// smaller of the two is taken. Above it the box keeps `d` while `d` is
/// at least a quarter of the box, and takes the spaced figure once the
/// box outgrows four times `d`, so a face with a deep descent keeps all
/// the added leading above its first line up to a spacing that depends
/// on the face, and then drops back.
///
/// Measured in PowerPoint 16.113 for Mac on one-line boxes held at the
/// top, `H` at 100 pt, spacing 50 % to 300 % in steps of 10 %, in
/// Calibri, Arial, Meiryo, Gautami, Tunga, Dubai, Myanmar Text,
/// Kartika and Segoe Print (descent shares 0.23 to 0.56 of the size):
/// every first baseline within the 0.01 of the size the export rounds
/// to. Gautami's (d 0.561) steps 0.12 of the size per 10 % up to 180 %
/// (1.599) and drops to 1.450 at 190 %, where a quarter of the box
/// (0.57) first exceeds d; Calibri's (d 0.265) is 0.9 of the spacing
/// from 110 % up and at 50 % to 90 %. Paragraphs of 32, 28 and 20 pt in
/// Calibri step 35.04 and 25.92 pt at single spacing, 30.96 and 24.0 at
/// 90 % and 59.04 and 44.88 at 150 % with a 20 % space before.
#[must_use]
pub fn below_baseline_pt(size_pt: f64, ascender_ratio: f64, pitch_pt: f64) -> f64 {
    if size_pt <= 0.0 {
        return 0.0;
    }
    let single = size_pt * SINGLE_LINE_PITCH_EM;
    let descent = size_pt * (SINGLE_LINE_PITCH_EM - ascender_ratio);
    let quarter = 0.25 * pitch_pt;
    let spaced = quarter.max(descent + 0.25 * (pitch_pt - single));
    if pitch_pt <= single {
        descent.min(spaced)
    } else if descent >= quarter {
        descent
    } else {
        spaced
    }
}

/// The ascender ratio a line of `segments` sets its baseline with, the
/// line ended by `mark` (its [`line_mark`]), or `fallback` when the line is
/// empty or its first segment names no face.
///
/// The line takes its share from a set of faces
/// ([`line_ascender_ratio`]): every face its segments draw something in
/// ([`TextMeasurer::drawn_ascender_shares`], spaces and line breaks left
/// out, since no face draws them) and the Latin face of the mark ending
/// it. A line on which nothing is drawn and no mark names a face takes
/// its first segment's families' ratio.
#[must_use]
pub fn segment_ascender_ratio<S: SegmentLike>(
    segments: &[S],
    mark: Option<&RunProperties>,
    fallback: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    let Some(first) = segments.first() else {
        return fallback;
    };
    let props = first.properties();
    if !names_a_face(props) {
        return fallback;
    }
    marked_ascender_ratio(&drawn_shares(segments, measurer), mark, props, measurer)
}

/// The share of every face `segments` draw something in
/// ([`TextMeasurer::drawn_ascender_shares`]), spaces and line breaks left
/// out.
pub(crate) fn drawn_shares<S: SegmentLike>(
    segments: &[S],
    measurer: &dyn TextMeasurer,
) -> Vec<f64> {
    let mut shares = Vec::new();
    for segment in segments {
        let p = segment.properties();
        if !names_a_face(p) {
            continue;
        }
        let drawn: String = segment
            .text()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if !drawn.is_empty() {
            shares.extend(measurer.drawn_ascender_shares(&drawn, p));
        }
    }
    shares
}

/// The ratio of a line whose glyphs are drawn in faces of `drawn` shares,
/// with the Latin face of `mark`; the families of `first`, the line's first
/// segment, where neither gives a face.
fn marked_ascender_ratio(
    drawn: &[f64],
    mark: Option<&RunProperties>,
    first: &RunProperties,
    measurer: &dyn TextMeasurer,
) -> f64 {
    let mark_share = mark
        .and_then(|m| m.font_family.as_deref())
        .map(|family| measurer.get_ascender_ratio(Some(family), None));
    line_ascender_ratio(drawn.iter().copied().chain(mark_share)).unwrap_or_else(|| {
        measurer.get_ascender_ratio(
            first.font_family.as_deref(),
            first.font_family_ea.as_deref(),
        )
    })
}

/// Whether a run names a face of its own.
fn names_a_face(props: &RunProperties) -> bool {
    props.font_family.is_some() || props.font_family_ea.is_some()
}

/// The properties of a paragraph's mark, which ends its last line: its
/// `<a:endParaRPr>`, else its last run's that is not an equation; `None`
/// for a paragraph with neither.
#[must_use]
pub fn paragraph_mark(para: &Paragraph) -> Option<&RunProperties> {
    para.end_para_run_properties.as_ref().or_else(|| {
        para.runs
            .iter()
            .rev()
            .find(|run| run.properties.math.is_none())
            .map(|run| &run.properties)
    })
}

/// The mark that ends the line `k` of `para`'s wrapped `lines`: the
/// paragraph mark on the last line ([`paragraph_mark`]), the `<a:br>`
/// ending a line a break ends (the run holding the break), and `None` on a
/// line that wraps.
#[must_use]
pub fn line_mark<'p>(
    para: &'p Paragraph,
    lines: &[crate::text_wrap::WrappedLine],
    k: usize,
) -> Option<&'p RunProperties> {
    let line = lines.get(k)?;
    match lines.get(k + 1) {
        None => paragraph_mark(para),
        Some(next) => line_break(&para.runs, line, Some(next)),
    }
}

/// The properties of the `<a:br>` that ends `line`, `next` being the line
/// after it: the run between the two that is a line break.
#[must_use]
pub fn line_break<'r>(
    runs: &'r [TextRun],
    line: &crate::text_wrap::WrappedLine,
    next: Option<&crate::text_wrap::WrappedLine>,
) -> Option<&'r RunProperties> {
    let last = line.segments.last()?.source_run;
    let end = next
        .and_then(|next| next.segments.first())
        .map_or(runs.len(), |first| first.source_run + 1);
    runs.get(last + 1..end.min(runs.len()))?
        .iter()
        .find(|run| matches!(run.text.as_str(), "\n" | "\r" | "\u{b}"))
        .map(|run| &run.properties)
}

/// The first line's spacing as a factor of single spacing.
///
/// A paragraph that names an exact `<a:lnSpc><a:spcPts>` height has no
/// factor of its own, so the factor is that height against the single
/// pitch of `size_pt`: the first baseline then reads the same for both
/// forms of line spacing.
#[must_use]
pub fn first_line_spacing_factor(para: &Paragraph, size_pt: f64, ln_spc_reduction: f64) -> f64 {
    if size_pt <= 0.0 {
        return get_line_spacing(para, ln_spc_reduction);
    }
    line_height_pt(para, size_pt, ln_spc_reduction) / (size_pt * SINGLE_LINE_PITCH_EM)
}

/// A line's height in points.
///
/// `<a:lnSpc><a:spcPts>` names the height outright, in hundredths of a
/// point, and nothing scales it by the line's own size. `<a:spcPct>`
/// instead scales `size_pt` by its factor. A paragraph carries one form
/// or the other, and `<a:normAutofit @lnSpcReduction>` reduces only the
/// percent form.
///
/// `size_pt` is the line's font size; the percent form multiplies its
/// single-spaced pitch, [`SINGLE_LINE_PITCH_EM`] of it.
#[must_use]
pub fn line_height_pt(para: &Paragraph, size_pt: f64, ln_spc_reduction: f64) -> f64 {
    fixed_line_height_pt(para).unwrap_or_else(|| {
        size_pt * SINGLE_LINE_PITCH_EM * get_line_spacing(para, ln_spc_reduction)
    })
}

/// The height of a paragraph with no words, in points: the one line the
/// renderer draws for it. An exact `<a:spcPts>` height names the line
/// outright; otherwise the line is the paragraph's own size (`size_pt`,
/// its end-of-paragraph size), or the size `fallback_pt` where it has
/// none, at single pitch whatever its `<a:spcPct>`. The layout lays
/// such a paragraph out through this too, so a box grown by blank lines
/// ends where their drawing does.
#[must_use]
pub fn empty_paragraph_line_height_pt(para: &Paragraph, size_pt: f64, fallback_pt: f64) -> f64 {
    let size = if size_pt > 0.0 { size_pt } else { fallback_pt };
    fixed_line_height_pt(para).unwrap_or(size * SINGLE_LINE_PITCH_EM)
}

/// The height `<a:lnSpc><a:spcPts>` names, in points, or `None` for a
/// paragraph that scales its lines by a factor instead.
///
/// `<a:normAutofit @lnSpcReduction>` leaves an exact height as it is:
/// PowerPoint 16.114 reduces only a percent, and four
/// 30 pt lines step 30 pt with and without a 20 % reduction
/// (`testing/powerpoint-probes/autofit`, `spacing.tsv`).
#[must_use]
pub fn fixed_line_height_pt(para: &Paragraph) -> Option<f64> {
    para.properties
        .line_spacing_points
        .map(|points| points.to_points().raw())
}

/// A `<a:spcBef>` / `<a:spcAft>` value in px. `Pts` is in 1/100 of a
/// point; `Pct` is a share, in 1/100,000, of the paragraph's single
/// line pitch ([`SINGLE_LINE_PITCH_EM`] of its font size): measured in
/// PowerPoint 16.113 for Mac, 50 % before a 28 pt and a 20 pt paragraph
/// adds 15.8 and 13.2 pt, where 50 % of the line pitch is 16.8 and 12
/// and 50 % of the size 14 and 10.
///
/// A `Pts` value counts in whole points, a half going up: on the
/// first-line probe PowerPoint 16 for Mac put the second of two 18 pt
/// Calibri paragraphs at the same whole point for 14.17 and 14.4 pt
/// before, one point lower for 14.5 to 15.25 and another for 15.5 and
/// 15.75, which the stated hundredths would have split differently
/// (14.4 a point lower). Measured on `<a:spcBef>`; `<a:spcAft>` is read
/// the same way.
#[must_use]
pub fn resolve_spacing_px(spacing: SpacingValue, font_size_pt: f64) -> f64 {
    match spacing {
        SpacingValue::Pts { value } => {
            let hundredths = f64::from(i32::try_from(value.raw()).unwrap_or(0));
            (hundredths / 100.0 + 0.5).floor() * PX_PER_PT
        }
        SpacingValue::Pct { value } => {
            font_size_pt * SINGLE_LINE_PITCH_EM * (value / 100_000.0) * PX_PER_PT
        }
    }
}

/// An optional paragraph spacing in px, 0 when absent.
#[must_use]
pub fn resolve_spacing_px_opt(spacing: Option<SpacingValue>, font_size_pt: f64) -> f64 {
    spacing.map_or(0.0, |s| resolve_spacing_px(s, font_size_pt))
}

/// The first explicit size of a run that draws in `para`, else its
/// `<a:endParaRPr>` size, else `default_font_size`.
///
/// The size comes back unscaled, the way the deck authored it; every
/// caller applies its own `font_scale` to the result. `font_scale` and
/// `measurer` here are only what a run is asked about when deciding
/// whether it draws at all, which is how a run standing in for an
/// equation is counted even when its `mc:Fallback` is empty. A
/// paragraph that is one such equation then scales its `<a:spcBef>` and
/// `<a:spcAft>` percentages off the size the deck set the equation at,
/// rather than off the body's default.
#[must_use]
pub fn get_paragraph_font_size(
    para: &Paragraph,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    for run in &para.runs {
        if run_has_content(run, default_font_size, font_scale, measurer)
            && let Some(size) = run.properties.font_size
        {
            return size.raw();
        }
    }
    if let Some(end) = &para.end_para_run_properties
        && let Some(size) = end.font_size
    {
        return size.raw();
    }
    default_font_size
}

/// Anything the run properties of a line can be read from: a run, a
/// wrapped segment, or a `(text, properties)` pair.
pub trait SegmentLike {
    /// The segment's run properties.
    fn properties(&self) -> &RunProperties;
    /// The segment's text.
    fn text(&self) -> &str;
}

mod atomic;
mod block_height;
mod face_line;
mod glyphs;
mod line_box;
mod paragraph_lines;
mod placed;

#[cfg(test)]
mod powerpoint_line_box_tests;

#[cfg(test)]
mod line_height_tests;

#[cfg(test)]
mod line_ending_tests;

#[cfg(test)]
mod mixed_line_tests;

pub use atomic::*;
pub use block_height::*;
pub use face_line::*;
pub use glyphs::*;
pub use line_box::*;
use paragraph_lines::*;
pub use placed::*;
