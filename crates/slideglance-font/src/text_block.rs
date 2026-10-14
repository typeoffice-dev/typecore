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

use crate::decoration::DecorationMetrics;
use crate::kinsoku::Kinsoku;
use crate::text_measurer::TextMeasurer;
use crate::text_model::{Paragraph, RunProperties, SpacingValue, TextBody, TextRun};
use crate::text_wrap::{DEFAULT_FONT_SIZE, LineSegment, WrapColumn, run_has_content};
use slideglance_units::Pt;

/// 96 / 72: the pt to px factor every vertical figure is converted with.
pub const PX_PER_PT: f64 = 96.0 / 72.0;

/// The line spacing factor when `<a:lnSpc>` is absent (single spacing).
pub const DEFAULT_LINE_SPACING: f64 = 1.0;

/// A single-spaced line's pitch as a share of its font size.
///
/// PowerPoint steps one baseline to the next by 1.2 of the font size at
/// `<a:spcPct val="100000"/>`, whatever the face: measured in
/// PowerPoint 16.113 for Mac on 22 faces (Calibri, Arial, Aptos,
/// Malgun Gothic, Yu Gothic, Microsoft YaHei, Microsoft JhengHei,
/// MS Gothic, Meiryo, SimSun, Batang, Gulim among them) at 60 and
/// 100 pt, every pitch is 72.0 and 120.0 pt exactly. A percent scales
/// that pitch: 90 % steps 1.08 of the size, 150 % 1.8, 300 % 3.6.
pub const SINGLE_LINE_PITCH_EM: f64 = 1.2;

/// Where a block's first baseline sits below the block's top, in pt.
///
/// `size_pt` is the first line's font size, `ascender_ratio` the share
/// of it the face's ascent takes in a single-spaced line
/// ([`crate::TextMeasurer::get_ascender_ratio`]), and `spacing` the
/// first paragraph's line spacing factor.
///
/// A block held at the top that is not a table cell puts its first
/// baseline the line's whole pitch less the part of it below the
/// baseline ([`below_baseline_pt`]), so its first line is the same box
/// every later line is. A block held elsewhere, or a table cell, keeps
/// the share of the change that [`first_line_leading_coefficient`]
/// gives it.
#[must_use]
pub fn first_baseline_offset_pt(
    size_pt: f64,
    ascender_ratio: f64,
    spacing: f64,
    is_table_cell: bool,
    anchor_top: bool,
) -> f64 {
    let single = size_pt * ascender_ratio;
    let pitch = spacing * size_pt * SINGLE_LINE_PITCH_EM;
    if anchor_top && !is_table_cell {
        pitch - below_baseline_pt(size_pt, ascender_ratio, pitch)
    } else {
        let change = pitch - size_pt * SINGLE_LINE_PITCH_EM;
        single + change * first_line_leading_coefficient(is_table_cell, anchor_top)
    }
}

/// How far the block's first line sits above where its ascender ratio
/// puts it, in pt, when a line break in another face ends that line; the
/// lines after it keep their places.
///
/// `ascender_ratio` is the share of the size above the baseline in a
/// single-spaced line of the text's face (1.2 of the size split by the
/// face's ascent and descent) and `break_ratio` the same share for the
/// face of the `<a:br>` ending the first line
/// ([`first_line_break_ratio`]). PowerPoint sets that line's baseline
/// from the break's share toward the text's: two thirds of the way when
/// the text's share is the lower, a quarter of the way when it is the
/// higher. Measured in PowerPoint 16.113 for Mac, `Hxg` `<a:br/>` `Hxg`
/// in a top-anchored box with no inset: at 144 pt with a bare break (the
/// default Calibri) over 175 faces PowerPoint ships, 165 within the
/// 0.96 pt the export rounds to (0.002 of the size on average, 0.013 at
/// most); at 100 pt, MS Gothic before a Calibri break at 0.96 of the
/// size and before a Meiryo one at 0.89, Arial at 0.94 and 0.88, Meiryo
/// before a Calibri one at 0.87. The break's size did not matter (18 and
/// 100 pt alike), a break in the text's own face moved nothing, and one
/// line, two paragraphs or a wrapped line moved nothing either. The
/// second baseline sat where the text's share puts it, under centre and
/// bottom anchors as under a top one and at 90 % spacing. Above single
/// spacing in a top-anchored text box nothing lifts.
#[must_use]
pub fn first_line_lift_pt(
    size_pt: f64,
    ascender_ratio: f64,
    break_ratio: Option<f64>,
    spacing: f64,
    is_table_cell: bool,
    anchor_top: bool,
) -> f64 {
    let Some(pivot) = break_ratio else {
        return 0.0;
    };
    if anchor_top && !is_table_cell && spacing > 1.0 {
        return 0.0;
    }
    let slope = if ascender_ratio < pivot {
        2.0 / 3.0
    } else {
        0.25
    };
    let drawn = pivot + (ascender_ratio - pivot) * slope;
    size_pt * (ascender_ratio - drawn)
}

/// The ascender ratio of the face of the line break that ends the first
/// line of `paragraphs`, when a break in a face other than the text's
/// (`ascender_ratio`) ends it; `None` otherwise
/// ([`first_line_lift_pt`]). Only a first paragraph holding such a break
/// is laid out to see whether the break ends its first line, so a body
/// without one costs nothing.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn first_line_break_ratio(
    paragraphs: &[Paragraph],
    ascender_ratio: f64,
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    measurer: &dyn TextMeasurer,
) -> Option<f64> {
    let first = paragraphs.first()?;
    let run = first.runs.iter().find(|run| {
        run.text
            .chars()
            .any(|ch| matches!(ch, '\n' | '\r' | '\u{b}'))
    })?;
    let props = &run.properties;
    if props.font_family.is_none() && props.font_family_ea.is_none() {
        return None;
    }
    let ratio = measurer.get_ascender_ratio(
        props.font_family.as_deref(),
        props.font_family_ea.as_deref(),
    );
    if (ratio - ascender_ratio).abs() < 1e-9 {
        return None;
    }
    let layout = layout_paragraphs_with(
        std::slice::from_ref(first),
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        measurer,
    );
    let line = layout.lines.first()?;
    (line_ending(first, line, layout.lines.get(1)) == LineEnding::Break).then_some(ratio)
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
        fixed_line_height_pt(para, ln_spc_reduction)
            .unwrap_or_else(|| natural_pt * get_line_spacing(para, ln_spc_reduction))
    } else {
        line_height_pt(para, size_pt, ln_spc_reduction)
    }
}

/// How much of a first line's leading sits above its baseline.
///
/// A line taller than its own size holds its first baseline lower by
/// the leading its spacing adds, and how much of that leading lands
/// above the line depends on how the block is held. A frame held at the
/// top takes the whole of it, which is where PowerPoint puts a title's
/// first line; a frame held in the middle or at the bottom takes half,
/// because the leading is split symmetrically once the lines are not
/// against the top edge; and a table cell takes half whatever its
/// anchor.
///
/// `anchor_top` is the caller's own reading of its anchor, so a caller
/// holding a [`BlockAnchor`] and one holding the model's vertical
/// anchor both ask the same question here.
///
/// The cell arm changes an answer only for a cell held at the top and
/// spaced above single, because every other case takes the half
/// already. A cell spaced above single is reachable only from a deck
/// read out of a PPTX: a `<Table>` written in `.sgx` gives every cell
/// single spacing, where the leading is zero and the coefficient
/// multiplies nothing.
#[must_use]
pub fn first_line_leading_coefficient(is_table_cell: bool, anchor_top: bool) -> f64 {
    if anchor_top && !is_table_cell {
        1.0
    } else {
        0.5
    }
}

/// A paragraph's line spacing as a factor: `<a:lnSpc>` is stored as
/// `100,000` × factor, clamped to a 0.5 minimum, then reduced by
/// `<a:normAutofit @lnSpcReduction>`.
#[must_use]
pub fn get_line_spacing(para: &Paragraph, ln_spc_reduction: f64) -> f64 {
    let spacing = match para.properties.line_spacing {
        Some(value) => {
            let factor = value / 100_000.0;
            factor.max(0.5)
        }
        None => DEFAULT_LINE_SPACING,
    };
    spacing * (1.0 - ln_spc_reduction)
}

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

/// Where PowerPoint draws a baseline that the line boxes put `offset_pt`
/// below the top of its block, in pt: on a whole point.
///
/// The offset is first held to the hundredth of a point (half up), the
/// unit PowerPoint states sizes in, and then rounded to the nearest whole
/// point, a half going down the block. The block's top is where the anchor
/// put it and is not itself rounded, so a centred or bottom-anchored block
/// keeps its fraction and every baseline in it lies a whole number of
/// points below that top.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs (which state every
/// position to 0.24 pt): three one-line paragraphs per box in Calibri,
/// Malgun Gothic (`Hang`), Yu Gothic (`Jpan`), Microsoft YaHei (`Hans`)
/// and Microsoft JhengHei (`Hant`) at 10 to 54 pt, at 90 %, 100 % and
/// 150 % spacing and at an exact 20 pt, in boxes whose tops carry a
/// fraction of a point, top-anchored, with Calibri also centred and
/// bottom-anchored: all 924 baselines lie within 0.12 pt of a whole point
/// below the block's top, and every one is the point this rule gives from
/// the unrounded line boxes. Rounding without the hundredths first misses
/// Calibri 11 pt's second line (23.496 pt, drawn at 24); holding the
/// offset to 1/50 or 1/64 of a point instead misses others.
#[must_use]
pub fn baseline_on_whole_point_pt(offset_pt: f64) -> f64 {
    let hundredths = (offset_pt * 100.0 + 0.5).floor() / 100.0;
    (hundredths + 0.5).floor()
}

/// The ascender ratio a line of `segments` sets its baseline with, or
/// `fallback` when the line is empty or its first segment names no face.
///
/// A line of one segment takes that segment's
/// ([`TextMeasurer::drawn_ascender_ratio`]). A line of several takes the
/// ratio of the segment holding its Latin letters (the first segment
/// when none does), moved toward the other segments' ratios as
/// [`mixed_line_ascender_ratio`] moves it: PowerPoint set `Hxg` in Calibri
/// beside a run in Malgun Gothic, Yu Gothic, Microsoft YaHei or Microsoft
/// JhengHei on the same baseline whichever run came first (first-line
/// probe, 12, 24 and 48 pt; CJK equality across the four scripts).
#[must_use]
pub fn segment_ascender_ratio<S: SegmentLike>(
    segments: &[S],
    fallback: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    let Some(first) = segments.first() else {
        return fallback;
    };
    let props = first.properties();
    if props.font_family.is_none() && props.font_family_ea.is_none() {
        return fallback;
    }
    let drawn: Vec<(f64, bool)> = segments
        .iter()
        .filter(|s| {
            let p = s.properties();
            (p.font_family.is_some() || p.font_family_ea.is_some())
                && s.text().chars().any(|c| !c.is_whitespace())
        })
        .map(|s| {
            let latin = s
                .text()
                .chars()
                .any(|c| c.is_alphabetic() && !crate::text_measure::is_cjk_codepoint(u32::from(c)));
            (
                measurer.drawn_ascender_ratio(s.text(), s.properties()),
                latin,
            )
        })
        .collect();
    if drawn.len() < 2 {
        return measurer.drawn_ascender_ratio(first.text(), props);
    }
    let pivot = drawn.iter().position(|&(_, latin)| latin).unwrap_or(0);
    let others = drawn
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != pivot)
        .map(|(_, &(ratio, _))| ratio);
    mixed_line_ascender_ratio(drawn[pivot].0, others)
}

/// The share of a single-spaced line above the baseline for a line drawn
/// in more than one face: `own`, the ratio of the face the run names
/// (the face its Latin letters draw in), moved toward each other face's
/// own ratio among `faces` (`SINGLE_LINE_PITCH_EM × ascent / (ascent +
/// descent)`, each face's single-line extent) by a quarter of the way
/// when that ratio is higher and by two thirds when it is lower, the
/// slopes [`first_line_lift_pt`] measured for a break in another face;
/// `own` where fewer than two faces are drawn
/// ([`TextMeasurer::drawn_ascender_ratio`]).
///
/// Measured in PowerPoint 16 for Mac on the first-line probe deck: one
/// Calibri run holding `Hxg` and Hangul, kana or Han text its face lacks
/// (drawn from Malgun Gothic or Microsoft JhengHei), and `Hxg` in Calibri
/// beside a run in Malgun Gothic, Yu Gothic, Microsoft YaHei or Microsoft
/// JhengHei in either order, at 12, 24 and 48 pt. Calibri's 0.936 moved
/// toward Malgun Gothic's 0.982 gives 0.948, toward Microsoft YaHei's
/// 0.962 0.943 and toward Yu Gothic's 0.918 0.924; each sets every first
/// baseline on the whole point PowerPoint drew it on, where the largest
/// ascent and descent (0.962 with Malgun Gothic) set the 12 and 48 pt
/// lines a point low. The same rule holds for the `한x` boxes in Yu
/// Gothic, Microsoft YaHei and Microsoft JhengHei whose Hangul is drawn in
/// Malgun Gothic ([`TextMeasurer::drawn_ascender_ratio`]). CJK equality:
/// the probe holds a face of each of the four scripts. A line holding
/// faces both above and below `own` takes both moves; no probe has
/// measured that case.
#[must_use]
pub fn drawn_faces_ascender_ratio(own: f64, faces: &[DecorationMetrics]) -> f64 {
    if faces.len() < 2 {
        return own;
    }
    let ratios = faces.iter().filter_map(|face| {
        let extent = face.highlight_above + face.highlight_below;
        let below = face.highlight_below * extent / SINGLE_LINE_PITCH_EM;
        let above = extent - below;
        (above + below > 0.0).then(|| SINGLE_LINE_PITCH_EM * above / (above + below))
    });
    mixed_line_ascender_ratio(own, ratios)
}

/// `own` moved toward the highest of `others` above it by a quarter of
/// the way and toward the lowest below it by two thirds
/// ([`drawn_faces_ascender_ratio`]).
#[must_use]
pub fn mixed_line_ascender_ratio(own: f64, others: impl IntoIterator<Item = f64>) -> f64 {
    let (mut highest, mut lowest) = (own, own);
    for ratio in others {
        highest = highest.max(ratio);
        lowest = lowest.min(ratio);
    }
    own + (highest - own) * 0.25 + (lowest - own) * (2.0 / 3.0)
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
/// or the other, and `<a:normAutofit @lnSpcReduction>` reduces whichever
/// it carries.
///
/// `size_pt` is the line's font size; the percent form multiplies its
/// single-spaced pitch, [`SINGLE_LINE_PITCH_EM`] of it.
#[must_use]
pub fn line_height_pt(para: &Paragraph, size_pt: f64, ln_spc_reduction: f64) -> f64 {
    fixed_line_height_pt(para, ln_spc_reduction).unwrap_or_else(|| {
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
pub fn empty_paragraph_line_height_pt(
    para: &Paragraph,
    size_pt: f64,
    fallback_pt: f64,
    ln_spc_reduction: f64,
) -> f64 {
    let size = if size_pt > 0.0 { size_pt } else { fallback_pt };
    fixed_line_height_pt(para, ln_spc_reduction).unwrap_or(size * SINGLE_LINE_PITCH_EM)
}

/// The height `<a:lnSpc><a:spcPts>` names, in points, or `None` for a
/// paragraph that scales its lines by a factor instead.
#[must_use]
pub fn fixed_line_height_pt(para: &Paragraph, ln_spc_reduction: f64) -> Option<f64> {
    para.properties
        .line_spacing_points
        .map(|points| points.to_points().raw() * (1.0 - ln_spc_reduction))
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

impl SegmentLike for (String, RunProperties) {
    fn properties(&self) -> &RunProperties {
        &self.1
    }
    fn text(&self) -> &str {
        &self.0
    }
}

impl SegmentLike for LineSegment {
    fn properties(&self) -> &RunProperties {
        &self.properties
    }
    fn text(&self) -> &str {
        &self.text
    }
}

impl SegmentLike for TextRun {
    fn properties(&self) -> &RunProperties {
        &self.properties
    }
    fn text(&self) -> &str {
        &self.text
    }
}

/// The largest `font size × line height ratio` over `segments`, in pt;
/// `default_font_size × font_scale × 1.2` when there is none.
///
/// A run that measures itself, an equation for one, is drawn at the
/// height it was laid out at rather than at its font size, so it counts
/// for the taller of the two: a fraction, a summation with limits or a
/// matrix makes its line as tall as it needs, and a short equation never
/// makes its line shorter than the text around it.
#[must_use]
pub fn compute_line_natural_height<S>(
    segments: &[S],
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64
where
    S: SegmentLike,
{
    let mut max_height = 0.0_f64;
    for seg in segments {
        let props = seg.properties();
        let font_size = props.font_size.map_or(default_font_size, Pt::raw) * font_scale;
        let ratio = measurer.get_line_height_ratio(
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        );
        let mut height = font_size * ratio;
        if let Some(own) = measurer.atomic_run_box(props, font_size) {
            height = height.max(own.height() / PX_PER_PT);
        }
        max_height = max_height.max(height);
    }
    if max_height > 0.0 {
        max_height
    } else {
        default_font_size * font_scale * 1.2
    }
}

/// The room PowerPoint leaves between a line's top and the top of an
/// equation on it, in em of the equation's font size.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: boxes
/// of three lines, `H` and an equation twice and then `Hx`, at 10 to 54
/// pt, the equation a fraction `a/b`, a nested fraction `a/(b/c)`, a 2x2
/// matrix bare and in parentheses, and a 3x2 matrix. Each box's first
/// baseline and the steps between its lines bound the room above the
/// equation's ink: 0.139 to 0.150 em for the fractions, 0.136 to 0.147
/// for the 2x2 matrix and 0.142 to 0.144 for the 3x2 one. With this room
/// 8 of those 150 baselines miss PowerPoint's point, each by one, where
/// 0.15 missed 34. The same room sits above an equation on a later line:
/// a line steps to an equation below it by its own descent plus the
/// equation's ascent plus this room. A radical takes it above a box that
/// reaches a little past its rule (`slideglance_math`'s radical boxes).
pub const EQUATION_ROOM_ABOVE_EM: f64 = 0.144;

/// The least ascender ratio a line holding an equation is set with, the
/// share of a single-spaced line above its baseline
/// ([`crate::TextMeasurer::get_ascender_ratio`]).
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs: lines holding a
/// Cambria Math `x`, alone, beside Calibri text or in an `oMathPara`, at
/// 10 to 28 pt, three to a top-anchored box, at 90 % and 100 % spacing,
/// are drawn where a ratio of 0.93889 to 0.93929 puts them and Calibri's
/// own 0.936 does not (24 pt: 23 pt below the top, where 0.936 gives 22).
/// A paragraph mark in Arial (0.9724) sets the line at Arial's ratio, one
/// in Calibri at this one, and naming a face on the equation's run changes
/// nothing. At 120 % the first baseline does not depend on the ratio and
/// the lines agree either way.
pub const EQUATION_LINE_ASCENDER_RATIO: f64 = 0.9391;

/// The text's share of a line below its baseline, in em, where an
/// equation on the line reaches higher above the baseline than the text
/// does, by more than [`EQUATION_SET_LINE_MARGIN_EM`].
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: boxes
/// of three lines, Calibri `H` and an inline square root of `x`, of `b`
/// or a cube root of `x+1` twice and then `Hx`, at 10 to 54 pt. The
/// radical sets each equation line's part above the baseline and reaches
/// less far below it than the text, so each step to the next line is the
/// text's part below plus the radical's above: every one of the 90
/// baselines is the whole point this share puts it at from 0.2548 to
/// 0.2556, where the 0.2609 of an equation line whose text sets both parts
/// ([`EQUATION_LINE_ASCENDER_RATIO`]) misses 15. Lines of `x` alone, whose
/// text sets the part above, step by that 0.2609.
pub const EQUATION_SET_LINE_BELOW_EM: f64 = 0.2552;

/// How far above the text's part above the baseline an equation has to
/// reach, in em of the line's size, before the text's share below it
/// shrinks to [`EQUATION_SET_LINE_BELOW_EM`].
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: `b`
/// squared passes the text's 0.9391 em by 0.0009 em, and its lines, at 10
/// to 54 pt beside Calibri `H` at the same size and at 14 to 31 pt beside
/// `H` at 20 pt, step by the text's own 0.2609 below the baseline: the
/// smaller share set 16 of those 135 baselines a point high. A radical
/// passes it by 0.02 em (the square root of `x`) to 0.13 em and takes the
/// smaller share. Any margin from 0.005 to 0.018 em sets every radical and
/// `b` squared line where this one does.
pub const EQUATION_SET_LINE_MARGIN_EM: f64 = 0.01;

/// The text's share of a line above its baseline, in em of the equation's
/// size, where an equation on the line reaches further below the baseline
/// than a single-spaced line of text at its size does.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: boxes
/// of three lines, Calibri `H` and an inline `y` sub `g` or `y` sub `x`
/// sub 1 twice and then `Hx`, at 10 to 54 pt and at 12.5, 17.5, 22.5,
/// 27.5 and 50 pt. The equation reaches 0.347 and 0.353 em below the
/// baseline and PowerPoint takes that as the line's part below, and the
/// part above as 0.9500 to 0.9510 em, higher than the text's own 0.9391
/// ([`EQUATION_LINE_ASCENDER_RATIO`]), which set 44 of the 90 baselines a
/// point high. With the text at 20 pt and `y` sub `g` at 14 to 31 pt, the
/// part above is the rest of the larger pitch below the equation's depth
/// where that is higher: 18.1 pt at 17 pt, where the text alone takes
/// 18.8.
pub const EQUATION_DEEP_LINE_ABOVE_EM: f64 = 0.9505;

/// What the self-measuring runs on a line (equations) ask of its box, in
/// pt: how far above the baseline, the room above the equation included,
/// and how far below. Both are 0 for a line holding none.
///
/// PowerPoint stacks a line holding an equation as it stacks any line,
/// part above the baseline and part below, and each part is the larger of
/// the text's and the equation's. A fraction at 20 pt followed by a line
/// of text steps 27.95 pt, its descent (8.95) and the text's ascent
/// (19.0); followed by a second fraction it steps 41.04, the same descent
/// and the fraction's ascent with its room.
///
/// The equation's run is also a run of text at its own size: the line
/// takes the single-spaced pitch of the largest equation on it and that
/// size's share below the baseline where they are larger than the text's
/// ([`AtomicLine::line_box_pt`]).
// Every field is a length in pt, and says so as every length here does.
#[allow(clippy::struct_field_names)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AtomicLine {
    /// Above the baseline, [`EQUATION_ROOM_ABOVE_EM`] included, in pt.
    pub above_pt: f64,
    /// Below the baseline, in pt.
    pub below_pt: f64,
    /// The font size of the largest equation on the line, in pt, and 0
    /// on a line holding none.
    pub size_pt: f64,
}

/// The text part of a line holding an equation: how far above the
/// baseline the text reaches, how far below, and the size and pitch that
/// share below was taken at.
struct TextParts {
    above: f64,
    below: f64,
    size: f64,
    pitch: f64,
}

impl AtomicLine {
    /// What the self-measuring runs among `segments` ask of their line.
    #[must_use]
    pub fn of<S>(
        segments: &[S],
        default_font_size: f64,
        font_scale: f64,
        measurer: &dyn TextMeasurer,
    ) -> Self
    where
        S: SegmentLike,
    {
        let mut line = Self::default();
        for seg in segments {
            let props = seg.properties();
            let font_size = props.font_size.map_or(default_font_size, Pt::raw) * font_scale;
            if let Some(own) = measurer.atomic_run_box(props, font_size) {
                line.above_pt = line
                    .above_pt
                    .max(own.ascent / PX_PER_PT + EQUATION_ROOM_ABOVE_EM * font_size);
                line.below_pt = line.below_pt.max(own.descent / PX_PER_PT);
                line.size_pt = line.size_pt.max(font_size);
            }
        }
        line
    }

    /// The ascender ratio the line's text is set with: `ascender_ratio`,
    /// raised to [`EQUATION_LINE_ASCENDER_RATIO`] on a line holding an
    /// equation.
    #[must_use]
    pub fn ascender_ratio(&self, ascender_ratio: f64) -> f64 {
        if self.is_empty() {
            ascender_ratio
        } else {
            ascender_ratio.max(EQUATION_LINE_ASCENDER_RATIO)
        }
    }

    /// Whether the line holds no self-measuring run.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.above_pt <= 0.0 && self.below_pt <= 0.0
    }

    /// The text part of the line, for a line whose text alone would take
    /// `pitch_pt` at `size_pt` in a face of `ascender_ratio`.
    ///
    /// The equation's run counts as a run of text at its own size, set
    /// single-spaced: the line's pitch is the larger of the text's and
    /// that one, its share below the baseline the larger of the text's and
    /// the equation size's, and the rest of the pitch is above. Measured
    /// in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: boxes of
    /// three lines, Calibri `H` at 20 pt and an inline square root of `x`,
    /// `b` squared, a sum from `i` to `n` of `x`, a sum with only its lower
    /// limit, `y` sub `g` and `x` sub 1 at 14 to 31 pt in half points, and
    /// then `Hx`: with the text's line alone 360 of the 630 baselines
    /// were a point or more off PowerPoint's, where an equation from about
    /// 20.5 pt on steps its lines as text of its size does.
    fn text_parts(&self, pitch_pt: f64, size_pt: f64, ascender_ratio: f64) -> TextParts {
        let ratio = self.ascender_ratio(ascender_ratio);
        let below = below_baseline_pt(size_pt, ratio, pitch_pt);
        let own_pitch = SINGLE_LINE_PITCH_EM * self.size_pt;
        let own_below = below_baseline_pt(self.size_pt, ratio, own_pitch);
        let (size, pitch) = if own_pitch > pitch_pt {
            (self.size_pt, own_pitch)
        } else {
            (size_pt, pitch_pt)
        };
        let below = below.max(own_below);
        // An equation reaching further below than its size's share sets
        // the line's part below, and the text keeps the rest of the pitch
        // above, but no less than `EQUATION_DEEP_LINE_ABOVE_EM`.
        let above = if self.below_pt > own_below {
            (pitch - below.max(self.below_pt)).max(EQUATION_DEEP_LINE_ABOVE_EM * self.size_pt)
        } else {
            pitch - below
        };
        TextParts {
            above,
            below,
            size,
            pitch,
        }
    }

    /// The line's box around its baseline, `(above, below)` in pt, for a
    /// line whose text alone would take `pitch_pt` at `size_pt` in a face
    /// of `ascender_ratio`: each part the larger of the text's (the
    /// equation's run counted as text at its own size, [`below_baseline_pt`]
    /// and the rest of the pitch) and the equation's. A line holding an
    /// equation takes the text's ratio no lower than
    /// [`EQUATION_LINE_ASCENDER_RATIO`] ([`AtomicLine::ascender_ratio`]).
    #[must_use]
    pub fn line_box_pt(&self, pitch_pt: f64, size_pt: f64, ascender_ratio: f64) -> (f64, f64) {
        if self.is_empty() {
            let below = below_baseline_pt(size_pt, ascender_ratio, pitch_pt);
            return (pitch_pt - below, below);
        }
        let text = self.text_parts(pitch_pt, size_pt, ascender_ratio);
        // Where the equation sets the part above the baseline by more than
        // the margin, the text's part below it is the smaller share
        // PowerPoint takes then.
        let text_below = if self.above_pt > text.above + EQUATION_SET_LINE_MARGIN_EM * text.size {
            below_baseline_pt(
                text.size,
                SINGLE_LINE_PITCH_EM - EQUATION_SET_LINE_BELOW_EM,
                text.pitch,
            )
        } else {
            text.below
        };
        (text.above.max(self.above_pt), text_below.max(self.below_pt))
    }

    /// Where the block's first baseline sits below its top, in pt, for a
    /// first line holding this line's equations, given where the text
    /// alone puts it (`text_offset_pt`, [`first_baseline_offset_pt`]) and
    /// the text's `pitch_pt`, `size_pt` and `ascender_ratio`.
    ///
    /// The text's offset moves by what the equation's run does to the text
    /// part above the baseline ([`AtomicLine::line_box_pt`]), and the
    /// equation, its room included, drops it further where it reaches
    /// higher. In a top-anchored block that is the line box's part above.
    #[must_use]
    pub fn first_offset_pt(
        &self,
        text_offset_pt: f64,
        pitch_pt: f64,
        size_pt: f64,
        ascender_ratio: f64,
    ) -> f64 {
        if self.is_empty() {
            return text_offset_pt;
        }
        let alone =
            pitch_pt - below_baseline_pt(size_pt, self.ascender_ratio(ascender_ratio), pitch_pt);
        let text = self.text_parts(pitch_pt, size_pt, ascender_ratio);
        (text_offset_pt + text.above - alone).max(self.above_pt)
    }

    /// The line's height in pt: its box's two parts together, which is
    /// `pitch_pt` exactly for a line holding no equation.
    #[must_use]
    pub fn pitch_pt(&self, pitch_pt: f64, size_pt: f64, ascender_ratio: f64) -> f64 {
        if self.is_empty() {
            return pitch_pt;
        }
        let (above, below) = self.line_box_pt(pitch_pt, size_pt, ascender_ratio);
        above + below
    }
}

/// How far the tallest self-measuring run on a line reaches above its
/// baseline, [`EQUATION_ROOM_ABOVE_EM`] included, in pt, and 0 when the
/// line holds none.
///
/// PowerPoint drops a body's first baseline far enough for an equation
/// on the first line to start that room below the top inset.
#[must_use]
pub fn atomic_line_ascent_pt<S>(
    segments: &[S],
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64
where
    S: SegmentLike,
{
    AtomicLine::of(segments, default_font_size, font_scale, measurer).above_pt
}

/// How tall the self-measuring runs on a line make it, in pt: the
/// largest ascent (its room included) and the largest descent, and 0
/// when the line holds none.
///
/// This is a floor on the room the line takes, not a natural height: a
/// paragraph that names its line spacing as a factor of the font size,
/// or as an exact number of points, would otherwise set a tall equation
/// into a line short enough for the equation to reach into its
/// neighbours.
#[must_use]
pub fn atomic_line_extent_pt<S>(
    segments: &[S],
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64
where
    S: SegmentLike,
{
    let line = AtomicLine::of(segments, default_font_size, font_scale, measurer);
    line.above_pt + line.below_pt
}

/// The line height ratio of the first run that names a face; 1.2 when
/// none does.
#[must_use]
pub fn get_default_line_height_ratio(body: &TextBody, measurer: &dyn TextMeasurer) -> f64 {
    default_line_height_ratio_of(&body.paragraphs, measurer)
}

fn default_line_height_ratio_of(paragraphs: &[Paragraph], measurer: &dyn TextMeasurer) -> f64 {
    for para in paragraphs {
        for run in &para.runs {
            if run.properties.font_family.is_some() || run.properties.font_family_ea.is_some() {
                return measurer.get_line_height_ratio(
                    run.properties.font_family.as_deref(),
                    run.properties.font_family_ea.as_deref(),
                );
            }
        }
    }
    1.2
}

/// The size of the first run that names one, in pt; 18 pt when none does.
#[must_use]
pub fn default_font_size_of(paragraphs: &[Paragraph]) -> f64 {
    paragraphs
        .iter()
        .flat_map(|para| para.runs.iter())
        .find_map(|run| run.properties.font_size.map(Pt::raw))
        .unwrap_or(DEFAULT_FONT_SIZE)
}

/// The height of `body`'s paragraphs in px, inside a column of
/// `column.width`: every paragraph's lines at its natural line height
/// times its line spacing, and between two paragraphs the larger of the
/// space after the first and the space before the second.
///
/// A paragraph without words counts one line at its end-of-paragraph
/// size. With `should_wrap` false a paragraph breaks only at `<a:br/>`.
#[must_use]
pub fn text_block_height(
    body: &TextBody,
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    paragraphs_height(
        &body.paragraphs,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        measurer,
    )
}

/// [`text_block_height`] over bare paragraphs, for a caller that has no
/// body around them (a layout engine sizing the box the words go into).
#[must_use]
pub fn paragraphs_height(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    layout_paragraphs(
        paragraphs,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        measurer,
    )
    .height
}

/// The font scale `<a:normAutofit>` draws `paragraphs` at so they fit
/// `available_height` px, starting from `font_scale`: at most five passes
/// of `scale *= available / measured` until the words fit, never below a
/// tenth of where it started.
///
/// The renderer re-fits a shrinking frame by this every time it draws
/// one, and the layout writes the same figure as the frame's `fontScale`,
/// so a file opened elsewhere shows the size drawn here.
#[must_use]
pub fn shrink_to_fit_scale(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    font_scale: f64,
    ln_spc_reduction: f64,
    column: &WrapColumn,
    available_height: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    if available_height <= 0.0 {
        return font_scale;
    }
    let min_scale = font_scale * 0.1;
    let mut scale = font_scale;
    for _ in 0..5 {
        let text_height = paragraphs_height(
            paragraphs,
            default_font_size,
            true,
            column,
            ln_spc_reduction,
            scale,
            measurer,
        );
        if text_height <= available_height {
            break;
        }
        scale = (scale * (available_height / text_height)).max(min_scale);
        if scale <= min_scale {
            break;
        }
    }
    scale
}

/// One line of a laid-out text block.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLine {
    /// The paragraph the line is in, 0-based.
    pub paragraph: usize,
    /// Where the line's words start and end in the paragraph's text, in
    /// characters; the space a break consumed is in neither line.
    pub start: usize,
    /// See `start`.
    pub end: usize,
    /// The drawn width of the line's words in px, trailing spaces left out.
    pub width: f64,
    /// The room the line takes in the block's height, in px: for the
    /// block's first line, its paragraph's natural line height times its
    /// line spacing; for every line after it, its [`Self::advance`], so the
    /// block grows by exactly what its baselines step by. A block is
    /// anchored by the sum of these.
    pub height: f64,
    /// The distance to the next line's baseline, in px: the line's own font
    /// size (or, with `compat_ln_spc`, its natural line height) times its
    /// line spacing. This is what the drawn lines advance by.
    pub advance: f64,
    /// Space before the line in px: the paragraph spacing above a
    /// paragraph's first line, 0 for every other line.
    pub gap_before: f64,
}

/// A text block laid out in a column.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLayout {
    /// Every line's advance and every gap between paragraphs, in px.
    pub height: f64,
    /// The widest line, in px.
    pub width: f64,
    /// The lines in order.
    pub lines: Vec<BlockLine>,
}

/// The lines of `paragraphs` in a column, with the height the block takes:
/// every paragraph wrapped by the renderer's wrap, its lines at its natural
/// line height times its line spacing, and between two paragraphs the
/// larger of the space after the first and the space before the second.
///
/// A paragraph without words is one empty line at its end-of-paragraph
/// size. With `should_wrap` false a paragraph breaks only at `<a:br/>`.
#[must_use]
pub fn layout_paragraphs(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> BlockLayout {
    layout_paragraphs_with(
        paragraphs,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        false,
        measurer,
    )
}

/// [`layout_paragraphs`], with `compat_ln_spc` (`<a:bodyPr compatLnSpc>`)
/// saying how a line's advance follows its line spacing: the font's own
/// line height when set, the font size when not.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn layout_paragraphs_with(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    measurer: &dyn TextMeasurer,
) -> BlockLayout {
    let default_ratio = default_line_height_ratio_of(paragraphs, measurer);
    let default_ascender = default_ascender_ratio_of(paragraphs, measurer);
    let mut total = 0.0_f64;
    let mut widest = 0.0_f64;
    let mut lines: Vec<BlockLine> = Vec::new();
    let mut belows: Vec<f64> = Vec::new();
    let mut prev_space_after_px = 0.0_f64;
    // Each paragraph wraps in the column its own margins, indent and
    // bullet leave it, by the rules the renderer draws it by
    // (`crate::paragraph_room`), so a block measured here is as tall as
    // the block drawn.
    let rooms =
        crate::paragraph_room::paragraph_rooms(paragraphs, default_font_size, font_scale, measurer);
    for (idx, para) in paragraphs.iter().enumerate() {
        let mut gap = 0.0;
        if idx > 0 {
            let para_font_size_pt =
                get_paragraph_font_size(para, default_font_size, font_scale, measurer) * font_scale;
            let space_before_px =
                resolve_spacing_px_opt(para.properties.space_before, para_font_size_pt);
            gap = prev_space_after_px.max(space_before_px);
        }
        total += gap;
        let own = paragraph_lines(
            para,
            idx,
            &ParagraphLayout {
                default_font_size,
                should_wrap,
                column: rooms
                    .get(idx)
                    .map_or_else(|| column.clone(), |room| room.wrap_column(column)),
                ln_spc_reduction,
                font_scale,
                compat_ln_spc,
                default_ratio,
                default_ascender,
                gap,
            },
            measurer,
        );
        for (line, below) in own {
            // A line takes the room of its own box, so the block is the
            // sum of its lines' boxes and its paragraph gaps.
            widest = widest.max(line.width);
            total += line.height;
            lines.push(line);
            belows.push(below);
        }
        let para_font_size_after_pt =
            get_paragraph_font_size(para, default_font_size, font_scale, measurer) * font_scale;
        prev_space_after_px =
            resolve_spacing_px_opt(para.properties.space_after, para_font_size_after_pt);
    }
    // A baseline steps to the next by what lies below it in its own box
    // and what lies above the next baseline in the next line's box, so a
    // smaller line after a larger one comes up by the difference.
    for i in 1..lines.len() {
        let above_next = lines[i].height - belows[i];
        lines[i - 1].advance = belows[i - 1] + above_next;
    }
    BlockLayout {
        height: total,
        width: widest,
        lines,
    }
}

/// A paragraph's natural line height in points: the tallest face among
/// its runs, or the `<a:endParaRPr>` size for a paragraph with no words.
fn natural_height_of(
    para: &Paragraph,
    is_empty: bool,
    default_font_size: f64,
    font_scale: f64,
    default_ratio: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    if is_empty
        && let Some(size) = para
            .end_para_run_properties
            .as_ref()
            .and_then(|p| p.font_size)
    {
        return size.raw() * font_scale * default_ratio;
    }
    compute_line_natural_height(&para.runs, default_font_size, font_scale, measurer)
}

/// The drawn width of one line's words in px, its character spacing
/// included and its trailing spaces left out (the wrap trimmed them).
fn line_width(
    line: &crate::text_wrap::WrappedLine,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    line.segments
        .iter()
        .map(|seg| {
            // A tab draws no glyph and moves the pen to the stop it
            // reached, which is the room it takes on the line.
            if let Some(advance) = seg.tab_advance {
                return advance;
            }
            let pt = seg.properties.font_size.map_or(default_font_size, Pt::raw) * font_scale;
            // A run that measures itself takes its own advance and not
            // the width of the characters standing in for it.
            if let Some(own) = measurer.atomic_run_box(&seg.properties, pt) {
                return own.advance;
            }
            crate::text_wrap::tracked_run_width(
                measurer,
                &seg.text,
                pt,
                crate::text_measurer::FontStyle {
                    bold: seg.properties.bold.unwrap_or(false),
                    italic: seg.properties.italic.unwrap_or(false),
                },
                &seg.properties,
                None,
            )
        })
        .sum()
}

/// What one paragraph's lines are laid out with.
#[derive(Clone)]
struct ParagraphLayout {
    default_font_size: f64,
    should_wrap: bool,
    column: WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    default_ratio: f64,
    /// The body's ascender ratio, for a line that names no face.
    default_ascender: f64,
    /// The space before the paragraph's first line, in px.
    gap: f64,
}

/// The advance of a line with no words in `para`, in px: the one line
/// the renderer draws for a paragraph with no words, else the
/// paragraph's own pitch.
fn empty_line_advance_px(
    para: &Paragraph,
    is_empty: bool,
    paragraph_size_pt: f64,
    at: &ParagraphLayout,
    measurer: &dyn TextMeasurer,
) -> f64 {
    let ParagraphLayout {
        default_font_size,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        default_ratio,
        ..
    } = *at;
    let natural_height_pt = natural_height_of(
        para,
        is_empty,
        default_font_size,
        font_scale,
        default_ratio,
        measurer,
    );
    let safe_height_pt = if natural_height_pt > 0.0 {
        natural_height_pt
    } else {
        default_font_size * font_scale * default_ratio
    };
    // A paragraph with no words is the one line the renderer draws for it.
    let empty_paragraph_px = is_empty.then(|| {
        empty_paragraph_line_height_pt(
            para,
            paragraph_size_pt,
            default_font_size * font_scale,
            ln_spc_reduction,
        ) * PX_PER_PT
    });
    let paragraph_pitch_px = pitch_pt(
        para,
        paragraph_size_pt,
        safe_height_pt,
        ln_spc_reduction,
        compat_ln_spc,
    ) * PX_PER_PT;
    empty_paragraph_px.unwrap_or(paragraph_pitch_px)
}

/// A paragraph's lines as the renderer's wrap breaks them, or one empty
/// line for a paragraph that puts nothing on the slide.
fn wrap_for_block(
    para: &Paragraph,
    is_empty: bool,
    at: &ParagraphLayout,
    measurer: &dyn TextMeasurer,
) -> Vec<crate::text_wrap::WrappedLine> {
    if is_empty {
        return vec![crate::text_wrap::WrappedLine::default()];
    }
    // Through the column rather than its width and its overhang: the
    // column also carries the deck's own line-breaking sets, and a wrap
    // that rebuilt the column from two of its three figures broke lines
    // the renderer does not break. A block laid out that way reserves
    // room for lines nobody draws.
    let mut column = at.column.clone();
    if !at.should_wrap {
        column.width = f64::INFINITY;
        column.first_line_width = f64::INFINITY;
    }
    crate::text_wrap::wrap_paragraph_with_first_line(
        para,
        &column,
        at.default_font_size * at.font_scale,
        at.font_scale,
        measurer,
        &|_| None,
    )
}

/// Where one line's words sit in its paragraph's text, in characters,
/// searching forward from `cursor`.
///
/// The words are looked for rather than counted, because the wrap drops
/// the whitespace a break consumed: it belongs to neither line. A line
/// the search cannot place starts where the line before it ended.
fn line_span(text: &[char], words: &[char], cursor: usize) -> (usize, usize) {
    let mut start = cursor;
    while start < text.len() && !text[start..].starts_with(words) {
        start += 1;
    }
    if start > text.len() || !text[start..].starts_with(words) {
        start = cursor;
    }
    (start, (start + words.len()).min(text.len()))
}

/// One paragraph's lines: its wrap, each line's room in the block, its
/// advance to the next baseline, its width and where its words sit in the
/// paragraph's text.
fn paragraph_lines(
    para: &Paragraph,
    idx: usize,
    at: &ParagraphLayout,
    measurer: &dyn TextMeasurer,
) -> Vec<(BlockLine, f64)> {
    let at = at.clone();
    let ParagraphLayout {
        default_font_size,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        default_ascender,
        gap,
        ..
    } = at;
    let is_empty = !para
        .runs
        .iter()
        .any(|r| run_has_content(r, default_font_size, font_scale, measurer));
    let paragraph_size_pt =
        get_paragraph_font_size(para, default_font_size, font_scale, measurer) * font_scale;
    let empty_advance = empty_line_advance_px(para, is_empty, paragraph_size_pt, &at, measurer);
    let wrapped = wrap_for_block(para, is_empty, &at, measurer);
    let text: Vec<char> = para.runs.iter().flat_map(|r| r.text.chars()).collect();
    let mut cursor = 0usize;
    let mut out = Vec::with_capacity(wrapped.len());
    for (k, line) in wrapped.iter().enumerate() {
        // Under `wrap="none"` the column is unbounded, so every line after
        // the first starts at an `<a:br/>`, where PowerPoint breaks too.
        let words: Vec<char> = line.segments.iter().flat_map(|s| s.text.chars()).collect();
        let (start, end) = line_span(&text, &words, cursor);
        cursor = end;
        let line_font_size = line
            .segments
            .iter()
            .find_map(|seg| seg.properties.font_size.map(Pt::raw))
            .unwrap_or(default_font_size)
            * font_scale;
        let line_natural =
            compute_line_natural_height(&line.segments, default_font_size, font_scale, measurer);
        let (size_for_box, ascender) = if line.segments.is_empty() {
            (paragraph_size_pt, default_ascender)
        } else {
            (
                line_font_size,
                segment_ascender_ratio(&line.segments, default_ascender, measurer),
            )
        };
        let advance = if line.segments.is_empty() {
            empty_advance
        } else {
            pitch_pt(
                para,
                line_font_size,
                line_natural,
                ln_spc_reduction,
                compat_ln_spc,
            ) * PX_PER_PT
        };
        // A line holding an equation is at least as tall as the equation
        // was laid out, whatever the paragraph's line spacing gives its
        // font size, so the equation reaches into neither neighbour.
        let atomic = AtomicLine::of(&line.segments, default_font_size, font_scale, measurer);
        let width = line_width(line, default_font_size, font_scale, measurer);
        // A line of text alone keeps the figures it was always given, in px
        // throughout, so no rounding of a unit round trip moves it.
        let (pitch, below) = if atomic.is_empty() {
            (
                advance,
                below_baseline_pt(size_for_box, ascender, advance / PX_PER_PT) * PX_PER_PT,
            )
        } else {
            let (above, below) = atomic.line_box_pt(advance / PX_PER_PT, size_for_box, ascender);
            ((above + below) * PX_PER_PT, below * PX_PER_PT)
        };
        out.push((
            BlockLine {
                paragraph: idx,
                start,
                end,
                width,
                height: pitch,
                advance: pitch,
                gap_before: if k == 0 { gap } else { 0.0 },
            },
            below,
        ));
    }
    out
}

/// Where a block of text sits in its box: the insets of the box and the
/// anchor its words are held by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockBox {
    /// The box's width in px.
    pub width: f64,
    /// The box's height in px.
    pub height: f64,
    /// The left inset in px.
    pub margin_left: f64,
    /// The right inset in px.
    pub margin_right: f64,
    /// The top inset in px.
    pub margin_top: f64,
    /// The bottom inset in px.
    pub margin_bottom: f64,
    /// `t`, `ctr` or `b`, as `<a:bodyPr @anchor>` says it.
    pub anchor: BlockAnchor,
    /// A table cell's words take half the extra leading of their first
    /// line, whatever the anchor; see `render_text_body`.
    pub is_table_cell: bool,
}

/// Where the words of a block are held in their box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockAnchor {
    /// The words sit at the top inset.
    Top,
    /// The words are centred between the insets.
    Centre,
    /// The words sit on the bottom inset.
    Bottom,
}

/// Where one character of a line sits, for a caret or a selection drawn
/// on the words the page shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineGlyph {
    /// The character's offset in its paragraph's text, in characters.
    pub offset: usize,
    /// The character's left edge, in px from where the line's words start.
    pub x: f64,
    /// How far the next character starts from this one's left edge, in px.
    pub advance: f64,
    /// The character itself, as the paragraph's text holds it.
    pub ch: char,
}

/// What ends a line: where the paragraph's text goes on from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineEnding {
    /// The paragraph goes on on the next line because this one is full.
    Wrap,
    /// A line break in the paragraph's text (`<a:br/>`, a `\n`) ends it.
    Break,
    /// The paragraph ends here.
    #[default]
    Paragraph,
}

/// What ends `line`, `next` being the line after it in the block.
///
/// A line followed by one of the same paragraph ends at a break where
/// the characters between the two, past the spaces hanging after this
/// line's words, hold a line break; otherwise it wrapped.
#[must_use]
pub fn line_ending(para: &Paragraph, line: &BlockLine, next: Option<&BlockLine>) -> LineEnding {
    line_ending_in(&ParagraphText::of(para), line, next)
}

/// A paragraph's characters, collected once for the questions asked of
/// every line in it. Asking each of a paragraph's lines by walking the
/// runs from the paragraph's start costs the paragraph's length per line,
/// which a long unbroken run of text makes quadratic; a block lays out
/// each paragraph's text once here and answers every line from it. It
/// lives for one layout pass and is dropped with it.
pub(crate) struct ParagraphText {
    /// Every character of the paragraph, in order.
    chars: Vec<char>,
    /// The index of the run each character belongs to.
    run_of: Vec<usize>,
}

impl ParagraphText {
    pub(crate) fn of(para: &Paragraph) -> Self {
        let mut chars = Vec::new();
        let mut run_of = Vec::new();
        for (index, run) in para.runs.iter().enumerate() {
            for ch in run.text.chars() {
                chars.push(ch);
                run_of.push(index);
            }
        }
        Self { chars, run_of }
    }

    /// [`hanging_end`] over the collected characters.
    fn hanging_end(&self, end: usize) -> usize {
        let hanging = self
            .chars
            .get(end..)
            .unwrap_or_default()
            .iter()
            .take_while(|ch| ch.is_whitespace() && !matches!(ch, '\n' | '\r' | '\t' | '\u{b}'))
            .count();
        end + hanging
    }

    /// The index of the run holding the first line break in `from..upto`.
    fn break_run(&self, from: usize, upto: usize) -> Option<usize> {
        let upto = upto.min(self.chars.len());
        (from..upto).find_map(|k| {
            matches!(self.chars.get(k), Some('\n' | '\r' | '\u{b}'))
                .then(|| self.run_of.get(k).copied())
                .flatten()
        })
    }
}

/// [`line_ending`] for a paragraph whose characters are collected.
fn line_ending_in(text: &ParagraphText, line: &BlockLine, next: Option<&BlockLine>) -> LineEnding {
    let Some(next) = next.filter(|next| next.paragraph == line.paragraph) else {
        return LineEnding::Paragraph;
    };
    let from = text.hanging_end(line.end);
    if text.break_run(from, next.start).is_some() {
        LineEnding::Break
    } else {
        LineEnding::Wrap
    }
}

/// Each paragraph's [`ParagraphText`], collected the first time a line of
/// it asks.
struct ParagraphTexts<'a> {
    paragraphs: &'a [Paragraph],
    texts: Vec<Option<ParagraphText>>,
}

impl<'a> ParagraphTexts<'a> {
    fn new(paragraphs: &'a [Paragraph]) -> Self {
        Self {
            paragraphs,
            texts: std::iter::repeat_with(|| None)
                .take(paragraphs.len())
                .collect(),
        }
    }

    fn get(&mut self, paragraph: usize) -> Option<(&'a Paragraph, &ParagraphText)> {
        let para = self.paragraphs.get(paragraph)?;
        let slot = self.texts.get_mut(paragraph)?;
        Some((para, slot.get_or_insert_with(|| ParagraphText::of(para))))
    }
}

/// Every character of `line`, placed from where the line's words start.
///
/// Each character advances by its share of its run's shaped advances
/// ([`TextMeasurer::measure_run_advances`]) and its run's character
/// spacing, which is how the renderer lays a line out: it draws a run as
/// one sequence of shaped glyphs, so a character's place is the sum of the
/// advances before it, a kerned pair's second character moved by the pair
/// and a ligature's width on its first character.
///
/// **The spaces the wrap trimmed off the line's end are placed too**, each
/// after the one before it, past [`BlockLine::end`] and so past
/// [`BlockLine::width`]. Measured in PowerPoint 16.113 for Mac (Arial
/// 20 pt, 2 in and 1.2 in boxes, left, centred and right aligned):
/// trailing spaces on the last line of a paragraph and on a wrapped line
/// stand one after another at their own advances right after the words,
/// running past the box's right edge rather than wrapping (sixty spaces
/// in a 2 in box all stay on the first line), and they move neither a
/// centred nor a right-aligned line's words. So the line's width, its
/// alignment and its breaking leave them out, and a caret or a character
/// box placed among them finds them here. The spaces stop at a line
/// break and at a tab, whose advance is the wrap's and not the run's.
#[must_use]
pub fn line_glyphs(
    para: &Paragraph,
    line: &BlockLine,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Vec<LineGlyph> {
    let mut glyphs = Vec::new();
    let mut offset = 0_usize;
    let mut x = 0.0_f64;
    let until = hanging_end(para, line.end);
    for run in &para.runs {
        let pt = run.properties.font_size.map_or(default_font_size, Pt::raw) * font_scale;
        let style = crate::text_measurer::FontStyle {
            bold: run.properties.bold.unwrap_or(false),
            italic: run.properties.italic.unwrap_or(false),
        };
        let characters = run.text.chars().count();
        if offset + characters <= line.start || offset >= until {
            offset += characters;
            continue;
        }
        // The run's own advances, as the drawer steps them: shaped
        // together, so a kerned pair and a ligature place the characters
        // where they are drawn rather than where each would sit alone.
        let advances = measurer.measure_run_advances(&run.text, pt, style, &run.properties, None);
        for (index, ch) in run.text.chars().enumerate() {
            if offset >= line.start && offset < until {
                let advance = crate::shaping::tracked_advance_px(
                    advances.get(index).copied().unwrap_or(0.0),
                    crate::text_wrap::char_tracking_px(&run.properties),
                );
                glyphs.push(LineGlyph {
                    offset,
                    x,
                    advance,
                    ch,
                });
                x += advance;
            }
            offset += 1;
        }
    }
    glyphs
}

/// Where the spaces hanging after a line's words end: the offset of the
/// first character from `end` on that is not a space the wrap trims, in
/// the paragraph's text.
fn hanging_end(para: &Paragraph, end: usize) -> usize {
    let hanging = para
        .runs
        .iter()
        .flat_map(|run| run.text.chars())
        .skip(end)
        .take_while(|ch| ch.is_whitespace() && !matches!(ch, '\n' | '\r' | '\t' | '\u{b}'))
        .count();
    end + hanging
}

/// One line of a block, placed in its box.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedLine {
    /// The line as it was laid out.
    pub line: BlockLine,
    /// The baseline's y in the box, in px from the box's top. It lies a
    /// whole number of points below the block's top
    /// ([`baseline_on_whole_point_pt`]), so two baselines differ by the
    /// lines' steps only to within a point.
    pub baseline: f64,
    /// How far this line's words were raised above where the line boxes
    /// put them, in px, before the baseline was set on its point: the
    /// first line's lift where a break in another face ends it
    /// ([`first_line_lift_pt`]), and 0 on every other line. A reader that
    /// wants the lift reads it here, never from the step between two
    /// baselines, which carries each baseline's rounding as well.
    pub lift: f64,
    /// The top of the room the line takes, in px from the box's top: the
    /// strip the line occupies in the block, `BlockLine::height` tall.
    pub top: f64,
    /// Where the line's words start, in px from the box's left: the left of
    /// the words for a left-aligned paragraph, their middle for a centred
    /// one, their right for a right-aligned one.
    pub anchor_x: f64,
    /// `start`, `middle` or `end`: which end of the words `anchor_x` names.
    pub anchor: &'static str,
    /// What ends the line.
    pub ending: LineEnding,
    /// Every character's own place, from where the line's words start.
    ///
    /// Empty from [`place_paragraphs`] itself: computing them costs one
    /// measurer call per character, which a layout pass pays many times
    /// over for one settled line while probing candidate widths. A
    /// caller that wants them for a *settled* line calls [`line_glyphs`]
    /// once itself, the way `slideglance-layout`'s final line-placement
    /// pass does for the editor's model.
    pub glyphs: Vec<LineGlyph>,
}

/// The lines of a block placed in `at`.
///
/// The block is anchored by the room its lines take
/// ([`layout_paragraphs`]), the first baseline sits an ascender below the
/// top of the block, and every line after it follows by its own advance;
/// each baseline is then drawn on the whole point below the block's top
/// nearest to where those steps put it ([`baseline_on_whole_point_pt`]).
/// This is where the renderer draws them, so a layout engine that sizes
/// the box by the same lines knows where every word of the box lands -
/// **as long as it hands over the same line-breaking rules**, which is
/// what `kinsoku` is for and what decides which words are on a line at
/// all.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn place_paragraphs(
    paragraphs: &[Paragraph],
    at: BlockBox,
    default_font_size: f64,
    should_wrap: bool,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    // The deck's line-breaking rules, which decide where a line may be
    // broken and so which words are on it. `WrapColumn` carries the
    // built-in tables on its own, so a caller passing `Kinsoku::default`
    // gets those and differs from a deck that states its own
    // `<p:kinsoku>` sets. Hand over the sets the deck states, as every
    // wrap the renderer runs does, or the lines placed here are not the
    // lines it draws.
    //
    // The rules rather than the whole column: the width the words wrap
    // in is derived from `at` here, as every production caller derives it
    // from its own box. Taking the column instead would move that
    // derivation to each call site, where it can drift; the rules are the
    // one figure a box cannot state.
    kinsoku: &Kinsoku,
    measurer: &dyn TextMeasurer,
) -> Vec<PlacedLine> {
    let text_width = at.width - at.margin_left - at.margin_right;
    let layout = layout_paragraphs_with(
        paragraphs,
        default_font_size,
        should_wrap,
        &WrapColumn::new(text_width).with_kinsoku(kinsoku),
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        measurer,
    );
    let usable_height = at.height - at.margin_top - at.margin_bottom;
    let mut y = match at.anchor {
        BlockAnchor::Top => at.margin_top,
        BlockAnchor::Centre => at.margin_top + (usable_height - layout.height) / 2.0,
        BlockAnchor::Bottom => at.margin_top + (usable_height - layout.height),
    };
    let first = paragraphs.first();
    let first_font_size = first.map_or(default_font_size, |p| {
        get_paragraph_font_size(p, default_font_size, font_scale, measurer)
    }) * font_scale;
    let ascender = default_ascender_ratio_of(paragraphs, measurer);
    let first_spacing = first.map_or(DEFAULT_LINE_SPACING, |p| {
        first_line_spacing_factor(p, first_font_size, ln_spc_reduction)
    });
    let block_top = y;
    // An equation on the first line drops the baseline until the equation
    // starts its room below the block's top, as the renderer sets it.
    let first_atomic = first.map_or_else(AtomicLine::default, |p| {
        AtomicLine::of(&p.runs, default_font_size, font_scale, measurer)
    });
    let text_offset = first_baseline_offset_pt(
        first_font_size,
        first_atomic.ascender_ratio(ascender),
        first_spacing,
        at.is_table_cell,
        at.anchor == BlockAnchor::Top,
    );
    let pitch = first_spacing * first_font_size * SINGLE_LINE_PITCH_EM;
    let first_offset = first_atomic.first_offset_pt(text_offset, pitch, first_font_size, ascender);
    // The first line alone rises where a break in another face ends it;
    // an equation that drops the baseline below the text's own ascent
    // sets it instead.
    let break_ratio = first_line_break_ratio(
        paragraphs,
        ascender,
        default_font_size,
        should_wrap,
        &WrapColumn::new(text_width).with_kinsoku(kinsoku),
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        measurer,
    );
    let lift = if (first_offset - text_offset).abs() <= 1e-9 {
        first_line_lift_pt(
            first_font_size,
            first_atomic.ascender_ratio(ascender),
            break_ratio,
            first_spacing,
            at.is_table_cell,
            at.anchor == BlockAnchor::Top,
        )
    } else {
        0.0
    };
    y += first_offset * PX_PER_PT;
    let lifts = block_line_lifts_pt(
        paragraphs,
        &layout,
        ascender,
        default_font_size,
        font_scale,
        ln_spc_reduction,
        (at.is_table_cell, at.anchor == BlockAnchor::Top),
        measurer,
    );
    let mut placed: Vec<PlacedLine> = Vec::with_capacity(layout.lines.len());
    let mut texts = ParagraphTexts::new(paragraphs);
    // The strip each line takes in the block, from the block's own top.
    let mut top = block_top;
    for (i, line) in layout.lines.iter().enumerate() {
        if i > 0 {
            y += placed[i - 1].line.advance + line.gap_before;
            top += placed[i - 1].line.height + line.gap_before;
        }
        // A line a break in another face ends rises as the first does;
        // the lines after it keep their places.
        let line_lift = if i == 0 { lift } else { lifts[i] };
        let para = paragraphs.get(line.paragraph);
        let (anchor_x, anchor) = line_anchor(para, at, text_width);
        let ending = texts
            .get(line.paragraph)
            .map_or(LineEnding::Paragraph, |(_, text)| {
                line_ending_in(text, line, layout.lines.get(i + 1))
            });
        placed.push(PlacedLine {
            line: line.clone(),
            baseline: drawn_baseline_px(block_top, y - line_lift * PX_PER_PT),
            lift: line_lift * PX_PER_PT,
            top,
            anchor_x,
            anchor,
            ending,
            glyphs: Vec::new(),
        });
    }
    placed
}

/// Where a line of `para` is anchored in `at`, and how: its start, centre
/// or end, by the paragraph's alignment and its margins.
fn line_anchor(para: Option<&Paragraph>, at: BlockBox, text_width: f64) -> (f64, &'static str) {
    let margin_left = para
        .and_then(|p| p.properties.margin_left)
        .map_or(0.0, slideglance_units::Emu::to_pixels);
    // `<a:pPr @marR>` takes room off the right of the column, so a
    // line has less of it and a right-aligned line ends further in.
    let margin_right = para
        .and_then(|p| p.properties.margin_right)
        .map_or(0.0, slideglance_units::Emu::to_pixels);
    let start_x = at.margin_left + margin_left;
    let column = text_width - margin_left - margin_right;
    let (anchor_x, anchor) = match para.and_then(|p| p.properties.alignment) {
        Some(crate::text_model::ParagraphAlignment::Ctr) => (start_x + column / 2.0, "middle"),
        Some(crate::text_model::ParagraphAlignment::R) => {
            (at.width - at.margin_right - margin_right, "end")
        }
        _ => (start_x, "start"),
    };
    (anchor_x, anchor)
}

/// How far a line after the block's first sits above where the line boxes
/// put it, in pt: [`first_line_lift_pt`] for a line a break in a face
/// other than the text's (`ascender_ratio`) ends, at the line's own size
/// and spacing, and 0 for any other line or one holding an equation.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs: a paragraph `Hx`
/// `<a:br/>` `Hy` after a paragraph `Hx`, in Arial, Malgun Gothic, Yu
/// Gothic, Microsoft YaHei and Microsoft JhengHei (the Hangul and Han
/// letters in place of `H` in the four CJK faces), at 12, 20, 32 and 54 pt
/// and 80 %, 100 % and 150 %: at 100 % the line the break ends stands
/// where the first line's rule puts it, a point above or below where the
/// line boxes put it, and the line after it where the boxes put it; at
/// 80 % and 150 % every line stands where the boxes put it.
#[allow(clippy::too_many_arguments)]
fn later_line_lift_pt(
    (para, text): (&Paragraph, &ParagraphText),
    atomic: &mut Option<bool>,
    line: &BlockLine,
    next: Option<&BlockLine>,
    ascender_ratio: f64,
    default_font_size: f64,
    font_scale: f64,
    ln_spc_reduction: f64,
    (is_table_cell, anchor_top): (bool, bool),
    measurer: &dyn TextMeasurer,
) -> f64 {
    if line_ending_in(text, line, next) != LineEnding::Break {
        return 0.0;
    }
    // Whether the paragraph holds an atomic run is the paragraph's, asked
    // once for all its lines.
    let has_atomic = *atomic.get_or_insert_with(|| {
        !AtomicLine::of(&para.runs, default_font_size, font_scale, measurer).is_empty()
    });
    if has_atomic {
        return 0.0;
    }
    let size = get_paragraph_font_size(para, default_font_size, font_scale, measurer) * font_scale;
    // The run holding the break that ends the line.
    let from = text.hanging_end(line.end);
    let upto = next.map_or(usize::MAX, |next| next.start);
    let run = text
        .break_run(from, upto)
        .and_then(|index| para.runs.get(index));
    let Some(props) = run.map(|run| &run.properties) else {
        return 0.0;
    };
    if props.font_family.is_none() && props.font_family_ea.is_none() {
        return 0.0;
    }
    let ratio = measurer.get_ascender_ratio(
        props.font_family.as_deref(),
        props.font_family_ea.as_deref(),
    );
    if (ratio - ascender_ratio).abs() < 1e-9 {
        return 0.0;
    }
    // Below single spacing a later line keeps its place.
    let spacing = first_line_spacing_factor(para, size, ln_spc_reduction);
    if spacing < 1.0 - 1e-9 {
        return 0.0;
    }
    first_line_lift_pt(
        size,
        ascender_ratio,
        Some(ratio),
        spacing,
        is_table_cell,
        anchor_top,
    )
}

/// The lines after the block's first that rise where a break in another
/// face ends them ([`place_paragraphs`] sets them so), each as its
/// paragraph and its line in the paragraph with its lift in pt. Empty,
/// without laying anything out, for a body whose breaks are all in the
/// text's face (`ascender_ratio`) or name none. The renderer's line boxes
/// take them from here, so both place a lifted line alike.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn later_line_lifts_pt(
    paragraphs: &[Paragraph],
    ascender_ratio: f64,
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    (is_table_cell, anchor_top): (bool, bool),
    measurer: &dyn TextMeasurer,
) -> Vec<((usize, usize), f64)> {
    let foreign_break = paragraphs.iter().flat_map(|p| &p.runs).any(|run| {
        let props = &run.properties;
        run.text
            .chars()
            .any(|ch| matches!(ch, '\n' | '\r' | '\u{b}'))
            && (props.font_family.is_some() || props.font_family_ea.is_some())
            && (measurer.get_ascender_ratio(
                props.font_family.as_deref(),
                props.font_family_ea.as_deref(),
            ) - ascender_ratio)
                .abs()
                >= 1e-9
    });
    if !foreign_break {
        return Vec::new();
    }
    let layout = layout_paragraphs_with(
        paragraphs,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        measurer,
    );
    let lifts = block_line_lifts_pt(
        paragraphs,
        &layout,
        ascender_ratio,
        default_font_size,
        font_scale,
        ln_spc_reduction,
        (is_table_cell, anchor_top),
        measurer,
    );
    let mut keyed = Vec::new();
    let mut in_paragraph = 0;
    for (i, line) in layout.lines.iter().enumerate() {
        in_paragraph = if i > 0 && layout.lines[i - 1].paragraph == line.paragraph {
            in_paragraph + 1
        } else {
            0
        };
        if lifts[i] != 0.0 {
            keyed.push(((line.paragraph, in_paragraph), lifts[i]));
        }
    }
    keyed
}

/// Each line's lift in `layout`, in pt, by its place in the block: 0 for
/// the first ([`first_line_lift_pt`] sets it) and [`later_line_lift_pt`]
/// for the others.
#[allow(clippy::too_many_arguments)]
fn block_line_lifts_pt(
    paragraphs: &[Paragraph],
    layout: &BlockLayout,
    ascender_ratio: f64,
    default_font_size: f64,
    font_scale: f64,
    ln_spc_reduction: f64,
    anchor: (bool, bool),
    measurer: &dyn TextMeasurer,
) -> Vec<f64> {
    let mut texts = ParagraphTexts::new(paragraphs);
    let mut atomic: Vec<Option<bool>> = vec![None; paragraphs.len()];
    layout
        .lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            if i == 0 {
                return 0.0;
            }
            let (Some(found), Some(atomic)) =
                (texts.get(line.paragraph), atomic.get_mut(line.paragraph))
            else {
                return 0.0;
            };
            later_line_lift_pt(
                found,
                atomic,
                line,
                layout.lines.get(i + 1),
                ascender_ratio,
                default_font_size,
                font_scale,
                ln_spc_reduction,
                anchor,
                measurer,
            )
        })
        .collect()
}

/// The strip a placed line's words occupy, in px from the box's top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WordStrip {
    /// The strip's top.
    pub top: f64,
    /// The strip's height.
    pub height: f64,
}

/// The strip each line of `lines` occupies around its own words, in px
/// from the box's top: what a caret, a hit test, a selection or a
/// character's box is placed in.
///
/// [`PlacedLine::top`] is the strip a line takes **in the block**, and the
/// block's strips advance by each line's height; the drawn words advance
/// by each line's advance and sit on a whole point
/// ([`baseline_on_whole_point_pt`]). So each strip here stands around its
/// own drawn baseline, at the offset the first line's strip has from its
/// own (the first line's lift, [`PlacedLine::lift`], taken off it), and
/// its bottom is where the line boxes put it relative to the next strip's
/// top: the next top less the next line's gap and less what the line's
/// advance falls short of its height. The rounding of the two baselines
/// therefore goes into the height, never into a gap or an overlap: two
/// lines whose boxes meet have strips that meet, and two whose advance
/// is less than their height overlap by exactly that much, as the drawing
/// does. The last line keeps its own height.
#[must_use]
pub fn word_strips(lines: &[PlacedLine]) -> Vec<WordStrip> {
    let above_baseline = lines
        .first()
        .map_or(0.0, |first| first.baseline - first.top + first.lift);
    let tops: Vec<f64> = lines
        .iter()
        .map(|placed| placed.baseline + placed.lift - above_baseline)
        .collect();
    lines
        .iter()
        .enumerate()
        .map(|(i, placed)| {
            let height = match (lines.get(i + 1), tops.get(i + 1)) {
                (Some(next), Some(&next_top)) => {
                    next_top - next.line.gap_before - placed.line.advance + placed.line.height
                        - tops[i]
                }
                _ => placed.line.height,
            };
            WordStrip {
                top: tops[i],
                height,
            }
        })
        .collect()
}

/// Where a baseline the line boxes put at `y` px is drawn, in px from the
/// box's top: on the whole point below `block_top` nearest to it
/// ([`baseline_on_whole_point_pt`]).
fn drawn_baseline_px(block_top: f64, y: f64) -> f64 {
    block_top + baseline_on_whole_point_pt((y - block_top) / PX_PER_PT) * PX_PER_PT
}

/// The ascender ratio of the first paragraph holding a run that names a
/// face, read over its runs from that one ([`segment_ascender_ratio`]);
/// 1.0 when none does. The paragraph's runs stand for its first line,
/// which they are wherever the paragraph sets one line.
#[must_use]
pub fn default_ascender_ratio_of(paragraphs: &[Paragraph], measurer: &dyn TextMeasurer) -> f64 {
    for para in paragraphs {
        let named = para.runs.iter().position(|run| {
            run.properties.font_family.is_some() || run.properties.font_family_ea.is_some()
        });
        if let Some(first) = named {
            // The paragraph's runs from the first that names a face, so a
            // line mixing faces across runs takes its mixed ratio
            // ([`segment_ascender_ratio`]) whichever run comes first.
            return segment_ascender_ratio(&para.runs[first..], 1.0, measurer);
        }
    }
    1.0
}

/// PowerPoint's line box, against what PowerPoint 16.113 for Mac drew
/// on a top-anchored text box with no inset. PowerPoint's PDF places a
/// baseline on a 0.96 pt grid at these sizes, so a reading is held to
/// within one grid step.
#[cfg(test)]
mod powerpoint_line_box_tests {
    use super::{
        PX_PER_PT, SINGLE_LINE_PITCH_EM, below_baseline_pt, first_baseline_offset_pt,
        line_height_pt, resolve_spacing_px,
    };
    use crate::text_model::SpacingValue;
    use crate::text_model::{Paragraph, ParagraphProperties};

    const GRID_PT: f64 = 0.96;

    /// Ascender ratios as the measurer answers them: 1.2 of the size
    /// divided in the face's `usWinAscent : usWinDescent` proportion.
    fn share(ascent: f64, descent: f64) -> f64 {
        SINGLE_LINE_PITCH_EM * ascent / (ascent + descent)
    }

    fn spaced(percent: f64) -> Paragraph {
        Paragraph {
            runs: Vec::new(),
            properties: ParagraphProperties {
                line_spacing: Some(percent * 1000.0),
                ..ParagraphProperties::default()
            },
            end_para_run_properties: None,
        }
    }

    /// Single spacing pitches every face by 1.2 of its size: 72.0 and
    /// 120.0 pt at 60 and 100 pt for Calibri and Malgun Gothic alike,
    /// and 90 % and 150 % scale that pitch.
    #[test]
    fn the_pitch_is_the_size_times_1_2_times_the_percent() {
        let single = spaced(100.0);
        assert!((line_height_pt(&single, 60.0, 0.0) - 72.0).abs() < 1e-9);
        assert!((line_height_pt(&single, 100.0, 0.0) - 120.0).abs() < 1e-9);
        assert!((line_height_pt(&spaced(90.0), 40.0, 0.0) - 43.2).abs() < 1e-9);
        assert!((line_height_pt(&spaced(150.0), 40.0, 0.0) - 72.0).abs() < 1e-9);
    }

    /// The first baseline at 100 pt: Calibri 94.08, Malgun Gothic 97.92,
    /// MS Gothic 102.96; at 90 % and 40 pt Calibri 32.88 and MS Gothic
    /// 36.0; above single spacing three quarters of the pitch for these
    /// shallow faces, 54.0 at 150 % and 40 pt and 80.88 at 300 % and
    /// 30 pt.
    #[test]
    fn the_first_baseline_divides_the_first_line_box() {
        let calibri = share(1950.0, 550.0);
        let malgun = share(2229.0, 495.0);
        let ms_gothic = share(220.0, 36.0);
        let readings = [
            (100.0, calibri, 1.0, 94.08),
            (100.0, malgun, 1.0, 97.92),
            (100.0, ms_gothic, 1.0, 102.96),
            (40.0, calibri, 0.9, 32.88),
            (40.0, ms_gothic, 0.9, 36.0),
            (40.0, calibri, 1.5, 54.0),
            (40.0, ms_gothic, 1.5, 54.0),
            (30.0, malgun, 3.0, 80.88),
        ];
        for (size, ascender, spacing, drawn) in readings {
            let ours = first_baseline_offset_pt(size, ascender, spacing, false, true);
            assert!(
                (ours - drawn).abs() <= GRID_PT,
                "{size} pt at {spacing}: ours {ours}, PowerPoint {drawn}"
            );
        }
    }

    /// One-line boxes held at the top, `H` at 100 pt, as PowerPoint
    /// 16.113 for Mac drew them. A face whose single-line descent is at
    /// least a quarter of the box keeps all the added leading above its
    /// first line; past that the first baseline drops to three quarters
    /// of the box less the descent beyond a quarter of the single pitch
    /// (Gautami from 180 % to 190 %, Tunga 150 % to 160 %, Myanmar Text
    /// 170 % to 180 %, Dubai 130 % to 140 %, Kartika 120 % to 130 %,
    /// Meiryo 110 % to 120 %, Calibri and Arial from single up). Below
    /// single spacing the baseline is the higher of the single line's
    /// less the removed pitch and that spaced figure (Calibri at 50 % is
    /// 44.9, not 33.9).
    #[test]
    fn a_deep_descent_keeps_the_leading_above_until_a_quarter_of_the_box_passes_it() {
        let calibri = share(1950.0, 550.0);
        let arial = share(1854.0, 434.0);
        let meiryo = share(2171.0, 901.0);
        let gautami = share(1892.0, 1664.0);
        let tunga = share(2048.0, 1352.0);
        let myanmar = share(2122.0, 1689.0);
        let dubai = share(1129.0, 559.0);
        let kartika = share(2013.0, 908.0);
        let readings = [
            (calibri, 0.5, 44.9),
            (calibri, 0.9, 81.9),
            (calibri, 1.0, 93.9),
            (calibri, 1.1, 98.9),
            (calibri, 2.0, 180.0),
            (calibri, 3.0, 270.0),
            (arial, 0.8, 73.0),
            (arial, 0.9, 85.0),
            (arial, 1.0, 97.0),
            (arial, 1.1, 98.9),
            (meiryo, 0.5, 39.9),
            (meiryo, 1.1, 97.0),
            (meiryo, 1.2, 103.0),
            (meiryo, 3.0, 265.0),
            (gautami, 0.5, 19.0),
            (gautami, 0.9, 55.0),
            (gautami, 1.0, 63.9),
            (gautami, 1.5, 123.9),
            (gautami, 1.8, 159.9),
            (gautami, 1.9, 145.0),
            (gautami, 3.0, 243.9),
            (tunga, 1.5, 132.0),
            (tunga, 1.6, 126.0),
            (myanmar, 1.7, 151.0),
            (myanmar, 1.8, 139.0),
            (dubai, 1.3, 116.0),
            (dubai, 1.4, 116.0),
            (kartika, 1.2, 107.1),
            (kartika, 1.3, 110.0),
        ];
        for (ascender, spacing, drawn) in readings {
            let ours = first_baseline_offset_pt(100.0, ascender, spacing, false, true);
            assert!(
                (ours - drawn).abs() <= 0.5,
                "ascender {ascender} at {spacing}: ours {ours}, PowerPoint {drawn}"
            );
        }
    }

    /// An exact `<a:spcPts>` height follows the same box: PowerPoint 16.113
    /// for Mac set `H` in a top-held box at 8.96 pt in Arial 18 pt under
    /// 11.88 pt spacing, 27.92 in Gautami 18 pt under 43.2 pt and 14.0 in
    /// Calibri 40 pt under 19.2 pt, each as the factor of the single pitch
    /// the height is ([`first_line_spacing_factor`]).
    #[test]
    fn an_exact_line_height_takes_the_same_first_line_box() {
        let arial = share(1854.0, 434.0);
        let gautami = share(1892.0, 1664.0);
        let calibri = share(1950.0, 550.0);
        for (size, ascender, height, drawn) in [
            (18.0, arial, 11.88, 8.96),
            (18.0, gautami, 43.2, 27.92),
            (40.0, calibri, 19.2, 14.0),
        ] {
            let spacing = height / (size * SINGLE_LINE_PITCH_EM);
            let ours = first_baseline_offset_pt(size, ascender, spacing, false, true);
            assert!(
                (ours - drawn).abs() <= GRID_PT,
                "{size} pt under {height} pt: ours {ours}, PowerPoint {drawn}"
            );
        }
    }

    /// Paragraphs of 32, 28 and 20 pt in Calibri step by the part of
    /// each box below its baseline and the part of the next above its
    /// own: PowerPoint drew 35.04 and 25.92 pt at single spacing and
    /// 30.96 and 24.0 at 90 %.
    #[test]
    fn a_smaller_line_steps_by_the_boxes_either_side_of_the_baselines() {
        let calibri = share(1950.0, 550.0);
        let step = |above_size: f64, below_size: f64, spacing: f64| {
            let pitch = |size: f64| size * SINGLE_LINE_PITCH_EM * spacing;
            let below_prev = below_baseline_pt(above_size, calibri, pitch(above_size));
            let below_this = below_baseline_pt(below_size, calibri, pitch(below_size));
            below_prev + pitch(below_size) - below_this
        };
        for (a, b, spacing, drawn) in [
            (32.0, 28.0, 1.0, 35.04),
            (28.0, 20.0, 1.0, 25.92),
            (32.0, 28.0, 0.9, 30.96),
            (28.0, 20.0, 0.9, 24.0),
        ] {
            let ours = step(a, b, spacing);
            assert!(
                (ours - drawn).abs() <= GRID_PT,
                "{a} to {b} pt at {spacing}: ours {ours}, PowerPoint {drawn}"
            );
        }
    }

    /// A percent `<a:spcBef>` is a share of the line pitch: 50 % before
    /// a 28 pt paragraph added 15.84 pt in PowerPoint, 16.8 by the line
    /// and 14 by the size.
    #[test]
    fn a_percent_space_before_is_a_share_of_the_line_pitch() {
        let ours = resolve_spacing_px(SpacingValue::Pct { value: 50_000.0 }, 28.0) / PX_PER_PT;
        assert!((ours - 16.8).abs() < 1e-9, "{ours}");
        assert!((ours - 15.84).abs() <= GRID_PT + 1e-9, "{ours}");
    }
}

#[cfg(test)]
mod line_height_tests {
    use super::{PX_PER_PT, fixed_line_height_pt, layout_paragraphs, line_height_pt};
    use crate::text_measurer::HeuristicTextMeasurer;
    use crate::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
    use crate::text_wrap::WrapColumn;
    use slideglance_units::{HundredthPt, Pt};

    fn para(percent: Option<f64>, points: Option<HundredthPt>) -> Paragraph {
        let properties = ParagraphProperties {
            line_spacing: percent,
            line_spacing_points: points,
            ..ParagraphProperties::default()
        };
        Paragraph {
            runs: vec![TextRun {
                text: String::from("word"),
                properties: RunProperties {
                    font_size: Some(Pt::new(18.0)),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
            properties,
            end_para_run_properties: None,
        }
    }

    #[test]
    fn an_exact_point_height_ignores_the_size_it_would_have_scaled() {
        let p = para(None, Some(HundredthPt::new(3000)));
        assert!((line_height_pt(&p, 18.0, 0.0) - 30.0).abs() < 1e-9);
        assert!((line_height_pt(&p, 72.0, 0.0) - 30.0).abs() < 1e-9);
    }

    #[test]
    fn a_percent_height_scales_the_single_pitch() {
        // 150 % of an 18 pt line's 1.2 pitch.
        let p = para(Some(150_000.0), None);
        assert!((line_height_pt(&p, 18.0, 0.0) - 32.4).abs() < 1e-9);
        assert_eq!(fixed_line_height_pt(&p, 0.0), None);
    }

    #[test]
    fn the_block_layout_advances_a_line_by_its_exact_point_height() {
        // The height the block plans with is what the renderer draws
        // with, so a deck's planning and its drawing agree.
        let lines = layout_paragraphs(
            &[para(None, Some(HundredthPt::new(3000)))],
            18.0,
            false,
            &WrapColumn::new(1_000.0),
            0.0,
            1.0,
            &HeuristicTextMeasurer,
        );
        let advance = lines.lines.first().expect("one line").advance;
        assert!(
            (advance - 30.0 * PX_PER_PT).abs() < 1e-9,
            "advance={advance}"
        );
    }

    #[test]
    fn a_block_that_does_not_wrap_breaks_at_a_line_break_only() {
        // PowerPoint breaks a `wrap="none"` body at `<a:br/>`, so the block
        // reserves room for the line the break starts and for no other.
        let mut p = para(None, None);
        let run = p.runs[0].clone();
        p.runs = vec![
            run.clone(),
            TextRun {
                text: String::from("\n"),
                ..run.clone()
            },
            run,
        ];
        let lines = layout_paragraphs(
            &[p],
            18.0,
            false,
            &WrapColumn::new(1.0),
            0.0,
            1.0,
            &HeuristicTextMeasurer,
        );
        assert_eq!(lines.lines.len(), 2);
    }
}

#[cfg(test)]
mod line_ending_tests {
    use super::{BlockAnchor, BlockBox, LineEnding, place_paragraphs};
    use crate::kinsoku::Kinsoku;
    use crate::text_measurer::HeuristicTextMeasurer;
    use crate::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};

    fn paragraph(runs: &[&str]) -> Paragraph {
        Paragraph {
            runs: runs
                .iter()
                .map(|text| TextRun {
                    text: (*text).to_owned(),
                    properties: RunProperties::default(),
                    field_type: None,
                })
                .collect(),
            properties: ParagraphProperties::default(),
            end_para_run_properties: None,
        }
    }

    fn endings(paragraphs: &[Paragraph], width: f64) -> Vec<LineEnding> {
        place_paragraphs(
            paragraphs,
            BlockBox {
                width,
                height: 400.0,
                margin_left: 0.0,
                margin_right: 0.0,
                margin_top: 0.0,
                margin_bottom: 0.0,
                anchor: BlockAnchor::Top,
                is_table_cell: false,
            },
            18.0,
            true,
            0.0,
            1.0,
            false,
            &Kinsoku::default(),
            &HeuristicTextMeasurer,
        )
        .iter()
        .map(|placed| placed.ending)
        .collect()
    }

    /// `<a:br/>` is a `\n` run to the model: the line before it ends at a
    /// break even with spaces hanging after its words, a full line wraps,
    /// and a paragraph's last line ends the paragraph. CJK equality: the
    /// words are Latin, Hangul, kana, Simplified and Traditional Han.
    #[test]
    fn a_line_ends_at_a_break_a_wrap_or_its_paragraph() {
        for word in ["ab", "한글", "かな", "汉字", "漢字"] {
            let broken = paragraph(&[&format!("{word}  "), "\n", word]);
            let next = paragraph(&[word]);
            assert_eq!(
                endings(&[broken, next], 2000.0),
                vec![
                    LineEnding::Break,
                    LineEnding::Paragraph,
                    LineEnding::Paragraph
                ],
                "{word:?}"
            );
            let long = paragraph(&[&format!("{word} {}", "w".repeat(40))]);
            let wrapped = endings(&[long], 120.0);
            assert!(wrapped.len() > 1, "{word:?}");
            assert!(
                wrapped[..wrapped.len() - 1]
                    .iter()
                    .all(|ending| *ending == LineEnding::Wrap)
            );
            assert_eq!(wrapped.last(), Some(&LineEnding::Paragraph));
        }
    }
}

/// The first line PowerPoint lifts when a break in another face ends it.
#[cfg(test)]
mod first_line_lift {
    use super::{
        BlockAnchor, BlockBox, first_line_break_ratio, first_line_lift_pt, place_paragraphs,
        word_strips,
    };
    use crate::kinsoku::Kinsoku;
    use crate::text_measurer::{FontStyle, TextMeasurer};
    use crate::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
    use crate::text_wrap::WrapColumn;
    use slideglance_units::Pt;

    /// 1.2 of the size split by win ascent and descent, per face.
    const MS_GOTHIC: f64 = 1.2 * 0.859 / 1.0;
    const ARIAL: f64 = 1.2 * 0.905 / (0.905 + 0.212);
    const MEIRYO: f64 = 1.2 * 1.060 / (1.060 + 0.440);
    const CALIBRI: f64 = 1.2 * 0.952 / (0.952 + 0.269);

    /// Every character 10 px; each face's ascender ratio as measured.
    struct Faces;

    impl TextMeasurer for Faces {
        fn measure_text_width(
            &self,
            text: &str,
            _: f64,
            _: FontStyle,
            _: Option<&str>,
            _: Option<&str>,
        ) -> f64 {
            10.0 * text.chars().count() as f64
        }

        fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
            1.2
        }

        fn get_ascender_ratio(&self, family: Option<&str>, _: Option<&str>) -> f64 {
            match family {
                Some("MS Gothic") => MS_GOTHIC,
                Some("Calibri") => CALIBRI,
                _ => ARIAL,
            }
        }
    }

    fn run(text: &str, face: &str) -> TextRun {
        TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                font_family: Some(face.to_owned()),
                font_size: Some(Pt::new(100.0)),
                ..RunProperties::default()
            },
            field_type: None,
        }
    }

    fn para(runs: Vec<TextRun>) -> Paragraph {
        Paragraph {
            runs,
            properties: ParagraphProperties::default(),
            end_para_run_properties: None,
        }
    }

    /// PowerPoint 16.113 for Mac, 100 pt `Hxg` `<a:br>` `Hxg`: the first
    /// baseline over the size, by the text's face and the break's.
    #[test]
    fn the_first_line_moves_from_the_breaks_share_toward_the_texts() {
        for (text, brk, drawn) in [
            (MS_GOTHIC, CALIBRI, 0.9600),
            (MS_GOTHIC, MEIRYO, 0.8904),
            (ARIAL, CALIBRI, 0.9408),
            (ARIAL, MEIRYO, 0.8808),
            (MEIRYO, CALIBRI, 0.8688),
        ] {
            let ours = text - first_line_lift_pt(100.0, text, Some(brk), 1.0, false, true) / 100.0;
            assert!(
                (ours - drawn).abs() <= 0.0096,
                "text {text:.4} break {brk:.4}: ours {ours:.4}, PowerPoint {drawn}"
            );
        }
        // No break, a break in the text's own face, and a first baseline
        // above single spacing that the ascent does not set lift nothing.
        assert_eq!(
            first_line_lift_pt(100.0, MS_GOTHIC, None, 1.0, false, true),
            0.0
        );
        assert!(
            first_line_lift_pt(100.0, MS_GOTHIC, Some(MS_GOTHIC), 1.0, false, true).abs() < 1e-9
        );
        assert_eq!(
            first_line_lift_pt(100.0, MS_GOTHIC, Some(CALIBRI), 1.5, false, true),
            0.0
        );
    }

    /// Only a break in another face that ends the first line lifts it,
    /// and the line after keeps the place it had.
    #[test]
    fn a_break_in_another_face_ending_the_first_line_lifts_it_alone() {
        let column = WrapColumn::new(2000.0);
        let ratio = |paragraphs: &[Paragraph]| {
            first_line_break_ratio(
                paragraphs, MS_GOTHIC, 18.0, true, &column, 0.0, 1.0, false, &Faces,
            )
        };
        let other = [para(vec![
            run("Hxg", "MS Gothic"),
            run("\n", "Calibri"),
            run("Hxg", "MS Gothic"),
        ])];
        let same = [para(vec![
            run("Hxg", "MS Gothic"),
            run("\n", "MS Gothic"),
            run("Hxg", "MS Gothic"),
        ])];
        let two = [
            para(vec![run("Hxg", "MS Gothic")]),
            para(vec![run("Hxg", "MS Gothic")]),
        ];
        assert_eq!(ratio(&other), Some(CALIBRI));
        assert_eq!(ratio(&same), None);
        assert_eq!(ratio(&two), None);
        // A break past a wrap does not end the first line.
        let narrow = WrapColumn::new(35.0);
        let wrapped = [para(vec![
            run("Hxg Hxg", "MS Gothic"),
            run("\n", "Calibri"),
            run("Hxg", "MS Gothic"),
        ])];
        assert_eq!(
            first_line_break_ratio(
                &wrapped, MS_GOTHIC, 18.0, true, &narrow, 0.0, 1.0, false, &Faces
            ),
            None
        );

        let at = BlockBox {
            width: 2000.0,
            height: 1000.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
        };
        let place = |paragraphs: &[Paragraph]| {
            place_paragraphs(
                paragraphs,
                at,
                18.0,
                true,
                0.0,
                1.0,
                false,
                &Kinsoku::default(),
                &Faces,
            )
        };
        let (lifted, level) = (place(&other), place(&same));
        assert!(
            lifted[0].baseline < level[0].baseline - 1.0,
            "{lifted:?} {level:?}"
        );
        assert!(
            (lifted[1].baseline - level[1].baseline).abs() < 1e-6,
            "{lifted:?} {level:?}"
        );
    }

    /// A break in another face that ends a later line lifts that line
    /// alone at single spacing, and nothing below it: the line after keeps
    /// its place, and at 80 % no line moves. CJK equality: the text is set
    /// in each of the four CJK scripts' faces (Malgun Gothic, Yu Gothic,
    /// Microsoft YaHei, Microsoft JhengHei) and in Arial, before a Calibri
    /// break, and each is lifted alike.
    #[test]
    fn a_break_in_another_face_ending_a_later_line_lifts_it_alone() {
        let at = BlockBox {
            width: 2000.0,
            height: 2000.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
        };
        let spaced = |mut p: Paragraph, spacing: f64| {
            p.properties.line_spacing = Some(spacing * 100_000.0);
            p
        };
        for face in [
            "Arial",
            "Malgun Gothic",
            "Yu Gothic",
            "Microsoft YaHei",
            "Microsoft JhengHei",
        ] {
            for spacing in [1.0, 0.8] {
                let body = |brk: &str| {
                    vec![
                        spaced(para(vec![run("Hxg", face)]), spacing),
                        spaced(
                            para(vec![run("Hxg", face), run("\n", brk), run("Hxg", face)]),
                            spacing,
                        ),
                    ]
                };
                let place = |paragraphs: &[Paragraph]| {
                    place_paragraphs(
                        paragraphs,
                        at,
                        18.0,
                        true,
                        0.0,
                        1.0,
                        false,
                        &Kinsoku::default(),
                        &Faces,
                    )
                };
                let (lifted, level) = (place(&body("Calibri")), place(&body(face)));
                let lift = first_line_lift_pt(100.0, ARIAL, Some(CALIBRI), 1.0, false, true);
                let expected = if spacing < 1.0 { 0.0 } else { lift };
                assert!(
                    ((level[1].baseline - lifted[1].baseline) / super::PX_PER_PT - expected).abs()
                        <= 0.5,
                    "{face} at {spacing}: {lifted:?} {level:?}"
                );
                for i in [0, 2] {
                    assert!(
                        (lifted[i].baseline - level[i].baseline).abs() < 1e-6,
                        "{face} at {spacing}, line {i}: {lifted:?} {level:?}"
                    );
                }
            }
        }
    }

    /// Lines whose boxes meet have word strips that meet, although each
    /// baseline is drawn on its own whole point: the rounding goes into
    /// a strip's height, and every strip holds its own drawn baseline.
    /// The first line's lift is taken off as well.
    #[test]
    fn word_strips_meet_where_the_line_boxes_do() {
        let at = BlockBox {
            width: 2000.0,
            height: 1000.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
        };
        let lines: Vec<Paragraph> = (0..6).map(|_| para(vec![run("Hxg", "Calibri")])).collect();
        let lifted = [
            para(vec![
                run("Hxg", "MS Gothic"),
                run("\n", "Calibri"),
                run("Hxg", "MS Gothic"),
                run("\n", "MS Gothic"),
                run("Hxg", "MS Gothic"),
            ]),
            para(vec![run("Hxg", "MS Gothic")]),
        ];
        let mut rounded = false;
        for (size, paragraphs) in [(11.0, &lines[..]), (13.0, &lines[..]), (18.0, &lifted[..])] {
            let placed = place_paragraphs(
                paragraphs,
                at,
                size,
                true,
                0.0,
                1.0,
                false,
                &Kinsoku::default(),
                &Faces,
            );
            let strips = word_strips(&placed);
            assert_eq!(strips.len(), placed.len());
            for (i, pair) in placed.windows(2).enumerate() {
                let (this, next) = (&pair[0], &pair[1]);
                let step = next.baseline - this.baseline - if i == 0 { this.lift } else { 0.0 };
                rounded |= (step - this.line.advance - next.line.gap_before).abs() > 1e-6;
                if (this.line.advance - this.line.height).abs() < 1e-9
                    && next.line.gap_before == 0.0
                {
                    assert!(
                        (strips[i].top + strips[i].height - strips[i + 1].top).abs() < 1e-9,
                        "size {size}, line {i}: {strips:?} {placed:?}"
                    );
                }
            }
            for (strip, line) in strips.iter().zip(&placed) {
                let baseline = line.baseline + line.lift;
                assert!(
                    strip.top < baseline && baseline < strip.top + strip.height,
                    "size {size}: {strip:?} {line:?}"
                );
            }
            assert!(
                (strips.last().unwrap().height - placed.last().unwrap().line.height).abs() < 1e-9
            );
        }
        assert!(rounded, "no baseline was rounded off its line step");
    }
}

#[cfg(test)]
mod mixed_line_tests {
    use super::*;

    /// Where a top-anchored box with no extra spacing draws a first
    /// baseline of ratio `ratio` at `size` pt, in whole points.
    fn drawn(size: f64, ratio: f64) -> f64 {
        baseline_on_whole_point_pt(first_baseline_offset_pt(size, ratio, 1.0, false, true))
    }

    /// The first-line probe: Calibri (0.936) beside each East Asian face,
    /// in each of the four scripts (CJK equality), drawn by PowerPoint 16
    /// at 11, 23 and 45 pt below the inset for 12, 24 and 48 pt, and Yu
    /// Gothic's at 11, 22 and 44. The largest ascent and descent would
    /// have set Malgun Gothic's line at 12 and 46.
    #[test]
    fn calibri_beside_each_east_asian_face_lands_where_powerpoint_drew_it() {
        let calibri = 0.936;
        let cases = [
            ("Malgun Gothic", 0.9825, [11.0, 23.0, 45.0]),
            ("Yu Gothic", 0.9182, [11.0, 22.0, 44.0]),
            ("Microsoft YaHei", 0.9620, [11.0, 23.0, 45.0]),
            ("Microsoft JhengHei", 0.9705, [11.0, 23.0, 45.0]),
        ];
        for (face, ratio, expected) in cases {
            let mixed = mixed_line_ascender_ratio(calibri, [ratio]);
            for (size, want) in [12.0, 24.0, 48.0].into_iter().zip(expected) {
                assert_eq!(
                    drawn(size, mixed),
                    want,
                    "{face} at {size} pt: ratio {mixed}"
                );
            }
        }
        assert_eq!(
            drawn(12.0, 0.9624),
            12.0,
            "the largest-parts rule is a point low"
        );
    }

    /// The `한x` witness: Yu Gothic, Microsoft YaHei and Microsoft
    /// JhengHei with their Hangul drawn in Malgun Gothic stood where ratios
    /// of 0.9248 to 0.9350, 0.9648 to 0.9713 and 0.9722 to 0.9742 put them.
    #[test]
    fn the_hangul_in_malgun_gothic_witness_still_holds() {
        let malgun = 0.9825;
        for (own, low, high) in [
            (0.9182, 0.9248, 0.9350),
            (0.9620, 0.9648, 0.9713),
            (0.9705, 0.9722, 0.9742),
        ] {
            let mixed = mixed_line_ascender_ratio(own, [malgun]);
            assert!((low..=high).contains(&mixed), "{own}: {mixed}");
        }
    }

    /// A space before stated in points counts in whole points, a half
    /// going up (first-line probe, slide 8).
    #[test]
    fn a_space_before_in_points_counts_whole_points() {
        let px = |hundredths: i64| {
            resolve_spacing_px(
                SpacingValue::Pts {
                    value: slideglance_units::HundredthPt::new(hundredths),
                },
                18.0,
            ) / PX_PER_PT
        };
        for (stated, counted) in [
            (1417, 14.0),
            (1440, 14.0),
            (1450, 15.0),
            (1525, 15.0),
            (1550, 16.0),
        ] {
            assert!(
                (px(stated) - counted).abs() < 1e-9,
                "{stated}: {}",
                px(stated)
            );
        }
    }

    /// A line of one face, or of faces all at its own ratio, keeps it.
    #[test]
    fn one_face_keeps_its_own_ratio() {
        assert_eq!(mixed_line_ascender_ratio(0.936, []), 0.936);
        assert_eq!(mixed_line_ascender_ratio(0.936, [0.936, 0.936]), 0.936);
    }
}
