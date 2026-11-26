//! Where a body's baselines fall: the first one, and the stack of line
//! boxes every later one steps through (SlideGlance 1's `text/layout.rs`,
//! `text/column_rule.rs` and `first_baseline` of `text/body/mod.rs`).

use slideglance_font::text_model::{Paragraph, TextBody};
use slideglance_font::{TextMeasurer, is_cjk_codepoint};
use slideglance_units::Pt;

use super::layout::stands_east_asian_upright;
use crate::text_block::{
    AtomicLine, DEFAULT_LINE_SPACING, PX_PER_PT, SINGLE_LINE_PITCH_EM, baseline_on_whole_point_pt,
    first_baseline_offset_pt, first_line_ascender_ratio, first_line_box, first_line_face,
    first_line_spacing_factor, get_paragraph_font_size, on_face_line,
};
use crate::text_wrap::WrapColumn;

/// `x` rounded to the nearest whole number, a half going up.
fn round_half_up(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Where a body's first baseline sits.
#[derive(Debug, Clone, PartialEq)]
pub struct FirstBaseline {
    /// The first baseline below the start of the block, in pt.
    pub offset_pt: f64,
}

/// The wrap a body's lines are set in, as its first baseline needs it.
#[derive(Clone, Copy)]
pub struct FirstLineWrap<'a> {
    pub should_wrap: bool,
    pub column: &'a WrapColumn,
    pub compat_ln_spc: bool,
}

/// The body's first baseline: an ascender below the block's start, the
/// ascender the first line's faces and the mark ending it give
/// ([`first_line_ascender_ratio`]), or lower where an equation on the
/// first line needs the room.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn first_baseline(
    body: &TextBody,
    default_font_size: f64,
    font_scale: f64,
    ln_spc_reduction: f64,
    default_ascender_ratio: f64,
    is_table_cell: bool,
    wrap: FirstLineWrap<'_>,
    measurer: &dyn TextMeasurer,
) -> FirstBaseline {
    let first = body.paragraphs.first();
    let size_pt = first.map_or(default_font_size, |p| {
        get_paragraph_font_size(p, default_font_size, font_scale, measurer)
    }) * font_scale;
    // A first line holding runs of several sizes sets its box by its largest.
    let first_box = first_line_box(
        &body.paragraphs,
        default_font_size,
        wrap.should_wrap,
        wrap.column,
        ln_spc_reduction,
        font_scale,
        wrap.compat_ln_spc,
        default_ascender_ratio,
        measurer,
    );
    let size_pt = first_box.map_or(size_pt, |(size, _)| size);
    let line_ascender = first_box.map_or_else(
        || {
            first_line_ascender_ratio(
                &body.paragraphs,
                default_ascender_ratio,
                default_font_size,
                wrap.should_wrap,
                wrap.column,
                ln_spc_reduction,
                font_scale,
                wrap.compat_ln_spc,
                measurer,
            )
        },
        |(_, ratio)| ratio,
    );
    let face = first_line_face(
        &body.paragraphs,
        default_font_size,
        wrap.should_wrap,
        wrap.column,
        ln_spc_reduction,
        font_scale,
        wrap.compat_ln_spc,
        body.body_properties.face_lines,
        measurer,
    );
    let (size_pt, line_ascender) = on_face_line(face, size_pt, line_ascender);
    let spacing = first.map_or(DEFAULT_LINE_SPACING, |p| {
        first_line_spacing_factor(p, size_pt, ln_spc_reduction)
    });
    let first_atomic = first.map_or_else(AtomicLine::default, |p: &Paragraph| {
        AtomicLine::of(&p.runs, default_font_size, font_scale, measurer)
    });
    // A line holding an equation is set with a ratio no lower than the
    // equation line's own, as PowerPoint sets it.
    let ascender_ratio = first_atomic.ascender_ratio(line_ascender);
    let text_pt = first_baseline_offset_pt(size_pt, ascender_ratio, spacing, is_table_cell);
    let atomic_pt = first_atomic.first_offset_pt(
        text_pt,
        spacing * size_pt * SINGLE_LINE_PITCH_EM,
        size_pt,
        default_ascender_ratio,
    );
    FirstBaseline {
        offset_pt: atomic_pt,
    }
}

/// How a vertical body's columns are pitched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnRule {
    /// An upright body: the first column's offset from the face's centre
    /// and every column on the rounded half column plus the steps.
    Upright {
        /// The size of the first East Asian run, in pt, at the drawn scale.
        size_pt: f64,
        /// The height of the middle of that run's face's em box above its
        /// baseline, as a share of the size.
        centre_em: f64,
    },
}

/// The rule `body`'s columns are pitched by, or `None` for a body whose
/// lines step as a horizontal body's do: one that holds no East Asian text,
/// and every turned one (`vert`, `vert270`). Only the two that stand East
/// Asian characters upright (`eaVert`, `mongolianVert`) take the upright
/// rule.
///
/// A turned body is the horizontal layout turned: PowerPoint 16.113.4 for
/// Mac stood the three columns of 96 `vert` and `vert270` boxes, wrapped
/// or in paragraphs of one line, in Noto Sans CJK KR, Malgun Gothic, Yu
/// Gothic, Microsoft YaHei, Microsoft JhengHei and Calibri from 14 to 40 pt,
/// on the whole point nearest the first baseline plus the exact steps, as
/// a horizontal body's lines stand (`testing/powerpoint-probes/vertical-text`,
/// `turned`). CJK equality: the rule is read from the body's East Asian
/// characters, never from a script.
#[must_use]
pub fn east_asian_column_rule(
    body: &TextBody,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Option<ColumnRule> {
    if !stands_east_asian_upright(body.body_properties.vert) {
        return None;
    }
    let run = body
        .paragraphs
        .iter()
        .flat_map(|p| &p.runs)
        .find(|r| r.text.chars().any(|c| is_cjk_codepoint(u32::from(c))))?;
    // The columns stand by the face drawing the East Asian characters, the run's East Asian
    // face where it names one: PowerPoint 16.113.4 for Mac stood 18 and 24 pt columns of runs
    // naming Arial and Noto Sans CJK KR 19 and 24 pt from the right inset, where Noto's
    // centre puts them and Arial's would put them 17 and 22 (`text/vertical-pitch`).
    let east_asian = run.properties.font_family_ea.as_deref();
    Some(ColumnRule::Upright {
        size_pt: run.properties.font_size.map_or(default_font_size, Pt::raw) * font_scale,
        centre_em: measurer.upright_centre(
            east_asian.or(run.properties.font_family.as_deref()),
            east_asian,
        ),
    })
}

/// The stack of line boxes a body's baselines step through.
///
/// Each line is a box its pitch tall, and a baseline steps to the next by
/// the part of the previous box below its baseline plus the part of this
/// box above its own. Lines of one size step by their pitch; a smaller
/// line after a larger one steps by less. PowerPoint then draws each
/// baseline on the whole point below the block's top nearest to where the
/// steps put it ([`baseline_on_whole_point_pt`]).
#[derive(Debug, Default)]
pub struct LineBoxes {
    prev_below_pt: f64,
    last: Option<((usize, usize), f64)>,
    /// Where the steps put the current baseline below the block's top, in
    /// pt, unrounded.
    stepped_pt: f64,
    /// Where the current baseline is drawn below the block's top, in pt.
    drawn_pt: f64,
    /// Where the first baseline is drawn below the block's top, in pt.
    first_drawn_pt: f64,
    /// The exact steps taken so far in an upright body, in pt.
    exact_run_pt: f64,
    /// Half a column and the rounded centre of the em box, in pt, for an
    /// upright East Asian body.
    upright: Option<(f64, f64)>,
    /// Whether baselines are drawn on whole points. A stacked body's
    /// columns restart at offsets of their own.
    on_points: bool,
    last_drawn: Option<((usize, usize), f64)>,
}

impl LineBoxes {
    /// A stack whose first baseline the line boxes put `first_offset_pt`
    /// below the block's top; `on_points` says whether its baselines are
    /// drawn on whole points.
    #[must_use]
    pub fn new(first_offset_pt: f64, on_points: bool) -> Self {
        let drawn_pt = if on_points {
            baseline_on_whole_point_pt(first_offset_pt)
        } else {
            first_offset_pt
        };
        Self {
            stepped_pt: first_offset_pt,
            drawn_pt,
            first_drawn_pt: drawn_pt,
            on_points,
            ..Self::default()
        }
    }

    /// Stands the columns of an upright (`eaVert`) body of East Asian text
    /// of `size_pt` where PowerPoint does: the baseline of column `k` lies
    /// `round(0.6 size (2k + 1)) + round(centre size)` points from the
    /// box's right edge. Measured in PowerPoint 16.113 for Mac on
    /// `vertical.pptx`, slides 2, 4 and 29 to 37, in Yu Gothic, Malgun
    /// Gothic, Microsoft YaHei and Microsoft JhengHei from 12 to 34 pt.
    #[must_use]
    pub fn with_upright_columns(mut self, size_pt: f64, centre_em: f64) -> Self {
        let half_pt = 0.6 * size_pt;
        let centre_pt = round_half_up(centre_em * size_pt);
        let first = round_half_up(half_pt) + centre_pt;
        self.upright = Some((half_pt, centre_pt));
        self.first_drawn_pt = first;
        self.drawn_pt = first;
        self.stepped_pt = first;
        self
    }

    /// The stack with its columns pitched by `rule`.
    #[must_use]
    pub fn with_column_rule(self, rule: Option<ColumnRule>) -> Self {
        match rule {
            None => self,
            Some(ColumnRule::Upright { size_pt, centre_em }) => {
                self.with_upright_columns(size_pt, centre_em)
            }
        }
    }

    /// Where the first baseline is drawn below the block's top, in px.
    #[must_use]
    pub fn first_offset_px(&self) -> f64 {
        self.first_drawn_pt * PX_PER_PT
    }

    /// How far below the previous baseline the line last stepped to is
    /// drawn, in px, given that step and the paragraph gap before the line.
    /// Asked twice for one line, it answers the same step.
    pub fn drawn_step_px(&mut self, step_pt: f64, gap_px: f64) -> f64 {
        let key = self.last.map(|(key, _)| key);
        if let (Some(key), Some((last, step))) = (key, self.last_drawn)
            && last == key
        {
            return step;
        }
        let step_px = if self.on_points {
            let exact_pt = step_pt + gap_px / PX_PER_PT;
            let drawn = if let Some((half_pt, centre_pt)) = self.upright {
                self.exact_run_pt += exact_pt;
                round_half_up(half_pt + self.exact_run_pt) + centre_pt
            } else {
                self.stepped_pt += exact_pt;
                baseline_on_whole_point_pt(self.stepped_pt)
            };
            let step_px = (drawn - self.drawn_pt) * PX_PER_PT;
            self.drawn_pt = drawn;
            step_px
        } else {
            step_pt * PX_PER_PT + gap_px
        };
        self.last_drawn = key.map(|key| (key, step_px));
        step_px
    }

    /// The step to the line `key` names (its paragraph and its line in the
    /// paragraph) from the line before it, in pt, for a line of `pitch_pt`
    /// set at `size_pt` in a face of `ascender_ratio`, carrying the
    /// equations `atomic` names. Asked twice for one line, it answers the
    /// same step.
    pub fn step(
        &mut self,
        key: (usize, usize),
        pitch_pt: f64,
        size_pt: f64,
        ascender_ratio: f64,
        atomic: AtomicLine,
    ) -> f64 {
        if let Some((last, step)) = self.last
            && last == key
        {
            return step;
        }
        let (above, below) = atomic.line_box_pt(pitch_pt, size_pt, ascender_ratio);
        // Summed in this order for a line of text alone, so its step is
        // the same float it always was.
        let step = if atomic.is_empty() {
            self.prev_below_pt + pitch_pt - below
        } else {
            self.prev_below_pt + above
        };
        self.prev_below_pt = below;
        self.last = Some((key, step));
        step
    }
}
