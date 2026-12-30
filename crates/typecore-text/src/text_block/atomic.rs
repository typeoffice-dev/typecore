//! A line's natural height from its segments, and lines held whole: equations and other atomic runs.

use super::*;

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
        let line_size = props.line_size().map_or(default_font_size, Pt::raw) * font_scale;
        let mut height = line_size * ratio;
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
/// reaches a little past its rule (`typecore_math`'s radical boxes).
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
pub(super) struct TextParts {
    pub(super) above: f64,
    pub(super) below: f64,
    pub(super) size: f64,
    pub(super) pitch: f64,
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
    pub(super) fn text_parts(&self, pitch_pt: f64, size_pt: f64, ascender_ratio: f64) -> TextParts {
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
