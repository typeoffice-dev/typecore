//! The text an axis's tick labels are drawn in and how far they stand from their axis.

use typecore_draw::Item;
use typecore_font::text_measurer::FaceExtents;
use typecore_model::chart::{ChartAxis, LabelAlign, TickMark, tick_label_turn};
use typecore_text::chart::TextLook;
use typecore_text::drawn::label::Anchor;

use super::setting::{NameLine, is_upright};
use crate::chart::common::{pt_px, tick_extent};
use crate::chart::context::Chart;
use crate::error::RenderError;

/// How far below the line of an axis along the bottom the box of its tick labels starts, in
/// multiples of the ascent of their face at their size; their baseline stands the ascent, a whole
/// number of points, farther down.
///
/// PowerPoint 16.113.4 for Mac stood the labels of nine faces at 8 to 24 pt, Calibri, Arial, Times
/// New Roman, Corbel, Consolas, Aptos, Verdana, Cambria and Malgun Gothic, within 0.15 pt of it
/// (`testing/powerpoint-probes/chart-plot-area`, `labels` and `label-faces`): 16.42 pt under the
/// line at 10 pt Calibri, 28.36 at 18 pt, 26.92 at 18 pt Arial and 33.18 at 18 pt Malgun Gothic.
const BELOW_AXIS_ASCENT_SHARE: f64 = 2.0 / 3.0;

/// How far a tick label up the side of the plot stands from the axis line, to the label's
/// near edge, for labels `size` px high in a face of `metrics`: five sixths of the face's
/// single-line ascent and half its descent, at the size.
///
/// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/chart-plot-area`):
/// value labels of one to six digits and of two decimals, at 10, 18 and 24 pt in Calibri,
/// Arial, Verdana and Times New Roman, two digits at 10 to 24 pt in Corbel, Consolas,
/// Aptos, Cambria and Malgun Gothic and at 18 pt in the East Asian faces of
/// `ea-label-faces`, ended that far short of the plot's left edge, within 0.7 px of their
/// widths in the PDF; a horizontal bar chart's category labels the same. The share of the
/// size it gives runs from 0.851 (Times New Roman) to 1.028 (Malgun Gothic).
pub(crate) fn side_label_offset(size: f64, metrics: FaceExtents) -> f64 {
    size * (SIDE_LABEL_ASCENT_SHARE * metrics.ascent + SIDE_LABEL_DESCENT_SHARE * metrics.descent)
}

const SIDE_LABEL_ASCENT_SHARE: f64 = 5.0 / 6.0;
const SIDE_LABEL_DESCENT_SHARE: f64 = 0.5;

/// How much taller than the face's single line the box a flat chart draws a line of tick labels in
/// is, above and below the line alike: this much of the size for every em of the line, less
/// [`LINE_BOX_LESS`] of the size.
///
/// PowerPoint 16.114 for Mac stood value labels of 8 to 32 pt 2.6 to 7.9 pt under their ticks in
/// Calibri, 2.9 to 7.5 in Arial from 10 to 24 pt, 6.4 at 18 pt in Malgun Gothic and 5.4 in Times New
/// Roman, and names along the top 10.2, 19.3 and 25.4 pt over the axis line at 10, 18 and 24 pt in
/// Calibri and 16.6 at 18 pt in Arial (`testing/powerpoint-probes/axis-readings`, `seats`): the
/// ascent, a whole number of points, below the top of a box this much taller than the line, the box
/// centred on the tick or standing on its place over the axis.
const LINE_BOX_SHARE: f64 = 0.1823;
const LINE_BOX_LESS: f64 = 0.148;

/// How much of the ascent of its names a major tick mark runs on each side it is drawn on, and how
/// much a minor one: 3.17 and 2.38 pt under 10 pt Calibri names, 5.71 and 4.29 under 18 pt ones,
/// 10.15 under 32 pt ones, 5.43 under 18 pt Arial ones and 6.53 under 18 pt Malgun Gothic ones, for
/// `in`, `out` and `cross` alike (`testing/powerpoint-probes/axis-readings`, `seats`).
const MAJOR_MARK_SHARE: f64 = 1.0 / 3.0;
const MINOR_MARK_SHARE: f64 = 0.25;

/// What names up the side keep clear of the axis beside two thirds of their ascent, pt.
const SIDE_CUT_PT: f64 = 3.6;

/// The text an axis draws its tick labels in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AxisText {
    pub look: TextLook,
    /// The label size, px.
    pub size: f64,
    /// How far the axis states its labels turned, degrees clockwise (`a:bodyPr @rot` of its
    /// `c:txPr`); `None` for an axis that leaves it to where they fit.
    pub turn: Option<f64>,
    /// The vertical metrics of the face the labels are measured in.
    pub metrics: FaceExtents,
    /// How much farther from the axis line than at `c:lblOffset` 100 the labels stand, px
    /// ([`label_offset_px`]).
    pub offset: f64,
    /// `c:lblAlgn`: where each level label stands in its category's slot.
    pub align: Option<LabelAlign>,
}

/// How much farther from its axis line a tick label stands at `c:lblOffset` `offset` than
/// at 100, for lines of labels `line` px high: a quarter of the line for every 100, the offset
/// taken from 0 to 1000. PowerPoint 16.114 for Mac stood 10 pt category labels 10, 12, 14, 18 and 30 px
/// under the axis line at 0, 50, 100, 200 and 500, 24 pt ones 22, 27, 32, 41, 71 and 119 px
/// at those and 1000, and 14 pt labels up the side of a bar chart 57 px farther at 1000
/// than at 0 (`testing/powerpoint-probes/not-drawn`, `lbloffset`).
pub(crate) fn label_offset_px(offset: Option<u32>, line: f64) -> f64 {
    let offset = f64::from(offset.unwrap_or(100).min(1000));
    (offset - 100.0) / 100.0 * LABEL_GAP_SHARE * line
}

/// The share of a line of labels every 100 of `c:lblOffset` keeps them clear of the tick marks.
const LABEL_GAP_SHARE: f64 = 0.25;

impl AxisText {
    /// What names up the side leave between them and the axis when they are cut, px: the names of
    /// 10 pt ended 9.8 to 10.1 pt short of half of the room and those of 20 pt 10.5 to 17.2
    /// (`testing/powerpoint-probes/axis-readings`, `low`).
    pub(crate) fn side_cut(&self) -> f64 {
        self.box_gap() + pt_px(SIDE_CUT_PT) + self.offset
    }

    /// How far a label up the side stands from the axis line ([`side_label_offset`]).
    pub(crate) fn side_offset(&self) -> f64 {
        side_label_offset(self.size, self.metrics) + self.offset
    }

    /// The baseline of a label under an axis whose line runs at `axis_y`.
    pub(crate) fn below(&self, axis_y: f64) -> f64 {
        axis_y + self.box_gap() + self.ascent() + self.offset
    }

    /// How far below the line of an axis along the bottom the box of its names starts, px.
    pub(super) fn box_gap(&self) -> f64 {
        self.size * self.metrics.ascent * BELOW_AXIS_ASCENT_SHARE
    }

    /// The ascent of a line of these labels, px: the face's at the size, a whole number of points.
    fn ascent(&self) -> f64 {
        pt_px((self.size * self.metrics.ascent / pt_px(1.0)).round())
    }

    /// The baseline of a label over an axis whose line runs at `axis_y`: the box of its line stands
    /// as far over the axis as the box of one under an axis starts below it.
    pub(crate) fn above(&self, axis_y: f64) -> f64 {
        axis_y - self.box_gap() - self.line_box() + self.ascent() - self.offset
    }

    /// The baseline of a label over an axis at the top of a 3D chart's box, its line at `axis_y`:
    /// [`AxisText::above`] by the line itself, which has no box of its own there
    /// (`testing/powerpoint-probes/chart-3d`, `axes` slides 4 and 5).
    pub(crate) fn over(&self, axis_y: f64) -> f64 {
        axis_y - self.box_gap() - self.line() + self.ascent() - self.offset
    }

    /// The height of the box a line of these labels is drawn in on a flat chart, px
    /// ([`LINE_BOX_SHARE`]).
    fn line_box(&self) -> f64 {
        self.line() + self.over_line()
    }

    /// How much taller than its lines the box of a level label is, px.
    pub(super) fn over_line(&self) -> f64 {
        2.0 * (LINE_BOX_SHARE * self.line() - LINE_BOX_LESS * self.size).max(0.0)
    }

    /// Where a level label in a category's slot `slot` px wide around `cx` is anchored:
    /// centred, or at the slot's start or end as `c:lblAlgn` says. PowerPoint 16.114 for
    /// Mac started 14 pt labels 2 px in from their slot's left edge at `l` and ended them
    /// 1 px short of its right edge at `r`, the glyphs' side bearings
    /// (`testing/powerpoint-probes/not-drawn`, `catax`).
    pub(crate) fn in_slot(&self, cx: f64, slot: f64) -> (f64, Anchor) {
        match self.align {
            Some(LabelAlign::L) => (cx - slot / 2.0, Anchor::Start),
            Some(LabelAlign::R) => (cx + slot / 2.0, Anchor::End),
            Some(LabelAlign::Ctr) | None => (cx, Anchor::Middle),
        }
    }

    /// How far down from its slot's middle a name of `lines` lines up the side of a horizontal bar
    /// chart stands as `c:lblAlgn` says: the axis runs up, so `l` puts the name at the slot's foot
    /// and `r` at its top (`testing/powerpoint-probes/not-drawn`, `catax`: 14 pt labels 28 px
    /// under and 35 px over the middle of 83 px slots).
    pub(crate) fn along_slot(&self, slot: f64, lines: usize) -> f64 {
        let free = slot - lines as f64 * self.line();
        match self.align {
            Some(LabelAlign::L) => free / 2.0,
            Some(LabelAlign::R) => -free / 2.0,
            Some(LabelAlign::Ctr) | None => 0.0,
        }
    }

    /// The baseline of a label beside the tick at `tick_y`, the middle of its line's box on it.
    pub(crate) fn beside(&self, tick_y: f64) -> f64 {
        tick_y + self.ascent() - self.line_box() / 2.0
    }

    /// The height of a line of names, px: the face's single-line extent at the size.
    pub(crate) fn line(&self) -> f64 {
        self.size * (self.metrics.ascent + self.metrics.descent)
    }

    /// How far a major tick mark of the axis runs on each side it is drawn on, px
    /// ([`MAJOR_MARK_SHARE`]).
    pub(crate) fn mark_length(&self) -> f64 {
        self.size * self.metrics.ascent * MAJOR_MARK_SHARE
    }

    /// How long, px, a major tick mark of the axis runs inside and outside it.
    pub(crate) fn major_marks(&self, mark: TickMark) -> (f64, f64) {
        tick_extent(mark, self.mark_length())
    }

    /// How long, px, a minor tick mark of the axis runs inside and outside it.
    pub(crate) fn minor_marks(&self, mark: TickMark) -> (f64, f64) {
        tick_extent(mark, self.size * self.metrics.ascent * MINOR_MARK_SHARE)
    }

    /// How far names stand clear of an axis they run along at a right angle to it, px: a tick
    /// mark's length, which they keep whatever marks the axis draws, and a quarter of a line for
    /// every 100 of `c:lblOffset`.
    pub(crate) fn clear_of_line(&self) -> f64 {
        self.mark_length() + self.line() * LABEL_GAP_SHARE + self.offset
    }

    /// The baseline of a name whose line stands level with `y`: the line's middle on it, the
    /// ascent a whole number of points (`rooms`: 3.9 pt under it at 10 pt and 6 at 18, in Calibri
    /// and Arial).
    pub(crate) fn centred(&self, y: f64) -> f64 {
        y + self.ascent() - self.line() / 2.0
    }

    /// The lines a level name takes in its slot, `slot` px wide: broken between its words where it
    /// is wider, and whole where one word alone is.
    pub(crate) fn lines_in(&self, chart: &Chart<'_, '_>, name: &str, slot: f64) -> Vec<String> {
        let width = |text: &str| chart.measure(&self.look, text);
        if slot <= 0.0 || width(name) <= slot {
            return vec![name.to_owned()];
        }
        let words: Vec<&str> = name.split(' ').filter(|word| !word.is_empty()).collect();
        if words.is_empty() || words.iter().any(|word| width(word) > slot) {
            return vec![name.to_owned()];
        }
        let mut lines: Vec<String> = Vec::new();
        for word in words {
            let longer = lines.last().map(|line| format!("{line} {word}"));
            match (longer, lines.last_mut()) {
                (Some(longer), Some(line)) if width(&longer) <= slot => *line = longer,
                _ => lines.push(word.to_owned()),
            }
        }
        lines
    }

    /// How far the box of `lines` lines of text, the widest `width` px, reaches along the axis its
    /// names stand on the foot of and away from it, turned by `turn`.
    pub(super) fn block_extent(&self, turn: f64, width: f64, lines: usize) -> (f64, f64) {
        let turn = turn.to_radians();
        let (sin, cos) = (libm::sin(turn).abs(), libm::cos(turn).abs());
        let deep = lines as f64 * self.line();
        (width * cos + deep * sin, width * sin + deep * cos)
    }

    /// What labels of a value axis up the side, the widest `width` px, take: away from the axis,
    /// and over the highest tick. Upright ones take the band of level ones
    /// (`testing/powerpoint-probes/axis-readings`, `stated-turns` slides 1 to 4).
    pub(crate) fn value_room_beside(&self, width: f64) -> (f64, f64) {
        match self.turn {
            Some(turn) if is_upright(turn) => (width, width / 2.0),
            turn => {
                let (across, up) = self.block_extent(turn.unwrap_or(0.0), width, 1);
                (across, up / 2.0)
            }
        }
    }

    /// What labels of a value axis along the foot, the widest `width` px, take: away from the
    /// axis, and past its last tick (`stated-turns` slides 6 to 10).
    pub(crate) fn value_room_along(&self, width: f64) -> (f64, f64) {
        let turn = self.turn.unwrap_or(0.0);
        if is_upright(turn) {
            return (self.line(), 0.0);
        }
        let (_, across) = self.block_extent(turn, width, 1);
        let reach = if turn.abs() < f64::EPSILON {
            width / 2.0
        } else if turn < 0.0 {
            self.line() * libm::sin(turn.to_radians()).abs()
        } else {
            width * libm::cos(turn.to_radians()).abs()
        };
        (across, reach)
    }

    /// The first baseline of `lines` lines whose block's middle stands at `middle`.
    fn first_baseline(&self, middle: f64, lines: usize) -> f64 {
        middle + self.ascent() - lines as f64 * self.line() / 2.0
    }

    /// The lines of one name, turned by `turn`, at the foot or the top of a plot, its category's
    /// slot `slot` px wide around `cx`.
    ///
    /// The box of level lines starts two thirds of the ascent from the axis, each line aligned in
    /// the slot. A turned name's box starts there too: the end nearer the axis stands on the tick,
    /// upright ones their middle, their lines beside one another and centred in their box.
    pub(crate) fn set_along(
        &self,
        chart: &Chart<'_, '_>,
        (turn, lines): (f64, &[NameLine]),
        (cx, slot): (f64, f64),
        stand: Stand,
    ) -> Result<Vec<Item>, RenderError> {
        let count = lines.len();
        if turn.abs() < f64::EPSILON {
            let (x, anchor) = self.in_slot(cx, slot);
            let first = match stand {
                Stand::Under(axis_y) => self.below(axis_y),
                Stand::Over(axis_y) => {
                    self.above(axis_y) - count.saturating_sub(1) as f64 * self.line()
                }
            };
            return self.lines(chart, lines, (x, first), anchor, None);
        }
        let width = self.widest_of(chart, lines);
        let (_, across) = self.block_extent(turn, width, count);
        let away = self.box_gap() + self.offset + across / 2.0;
        let along = libm::cos(turn.to_radians()) * width / 2.0;
        let lean = if is_upright(turn) {
            0.0
        } else {
            along.copysign(turn)
        };
        let (x, y) = match stand {
            Stand::Under(axis_y) => (cx + lean, axis_y + away),
            Stand::Over(axis_y) => (cx - lean, axis_y - away),
        };
        self.lines(
            chart,
            lines,
            (x, self.first_baseline(y, count)),
            Anchor::Middle,
            Some((turn, x, y)),
        )
    }

    /// The lines of one label, turned by `turn`, beside an axis up the plot, `tick_y` its tick and
    /// `near_x` where its box ends on the side of the axis, `right` of it or left.
    ///
    /// A leaning label's end stands level with the tick, an upright one's middle. The lines of a
    /// label of several are centred in their box.
    pub(crate) fn set_beside(
        &self,
        chart: &Chart<'_, '_>,
        (turn, lines): (f64, &[NameLine]),
        (near_x, tick_y): (f64, f64),
        right: bool,
    ) -> Result<Vec<Item>, RenderError> {
        let count = lines.len();
        let level = turn.abs() < f64::EPSILON;
        if level && count == 1 {
            let anchor = if right { Anchor::Start } else { Anchor::End };
            return self.lines(chart, lines, (near_x, self.beside(tick_y)), anchor, None);
        }
        let width = self.widest_of(chart, lines);
        let (across, _) = self.block_extent(turn, width, count);
        let outward = if right { 1.0 } else { -1.0 };
        let x = near_x + outward * across / 2.0;
        if level {
            let first = self.beside(tick_y) - (count - 1) as f64 * self.line() / 2.0;
            return self.lines(chart, lines, (x, first), Anchor::Middle, None);
        }
        let y = if is_upright(turn) {
            tick_y
        } else {
            tick_y + outward * libm::sin(turn.to_radians()) * width / 2.0
        };
        self.lines(
            chart,
            lines,
            (x, self.first_baseline(y, count)),
            Anchor::Middle,
            Some((turn, x, y)),
        )
    }

    /// The widest of `lines`, px.
    fn widest_of(&self, chart: &Chart<'_, '_>, lines: &[NameLine]) -> f64 {
        lines
            .iter()
            .map(|line| chart.measure(&self.look, line.own()))
            .fold(0.0, f64::max)
    }

    /// `lines` one under another from the baseline `first`, all turned about one point. A line
    /// that is cut stands where it would without its ellipsis, which hangs past its end.
    fn lines(
        &self,
        chart: &Chart<'_, '_>,
        lines: &[NameLine],
        (x, first): (f64, f64),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        for (at, line) in lines.iter().enumerate() {
            let baseline = first + at as f64 * self.line();
            let past =
                chart.measure(&self.look, &line.text) - chart.measure(&self.look, line.own());
            let x = match anchor {
                Anchor::Start => x,
                Anchor::Middle => x + past / 2.0,
                Anchor::End => x + past,
            };
            out.extend(chart.label(&self.look, &line.text, (x, baseline), anchor, turn)?);
        }
        Ok(out)
    }
}

/// The axis line the names of an axis along the plot stand under or over, px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Stand {
    Under(f64),
    Over(f64),
}

/// The text `axis`'s tick labels draw in. Tick labels follow the rule the chart's body text
/// follows: under a theme whose `dk1` was `C00000` and whose minor font was Georgia, the
/// value and category labels of a chart with no `c:txPr` anywhere came out 10 pt Georgia
/// `C00000`, with and without `c:style val="2"`.
pub(crate) fn axis_text(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
) -> Result<AxisText, RenderError> {
    let body = axis.and_then(|a| a.text_properties);
    let mut look = chart.body_look(body)?;
    look.face = Some(chart.body_face(body));
    let size = chart.body_size_px(body);
    let metrics = chart.body_metrics(body);
    let line = size * (metrics.ascent + metrics.descent);
    Ok(AxisText {
        size,
        look,
        turn: body.and_then(tick_label_turn),
        metrics,
        offset: label_offset_px(axis.and_then(|a| a.label_offset), line),
        align: axis.and_then(|a| a.label_align),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use typecore_font::text_measurer::{FontStyle, TextMeasurer};
    use typecore_model::chart::ChartType;

    use crate::chart::frame::chart_items;
    use crate::chart::rig::{Rig, chart_data, series};

    /// Every character half its size wide, the texts measured counted.
    #[derive(Default)]
    struct Counted(AtomicU64);

    impl TextMeasurer for Counted {
        fn measure_text_width(
            &self,
            text: &str,
            size: f64,
            _: FontStyle,
            _: Option<&str>,
            _: Option<&str>,
        ) -> f64 {
            self.0.fetch_add(1, Ordering::Relaxed);
            size / 2.0 * text.chars().count() as f64
        }

        fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
            self.0.fetch_add(1, Ordering::Relaxed);
            1.2
        }

        fn get_ascender_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
            self.0.fetch_add(1, Ordering::Relaxed);
            0.9
        }
    }

    /// A chart states how many categories it has in a few bytes; those it gives no name take no
    /// measuring of their own.
    #[test]
    fn categories_without_a_name_are_measured_once() {
        let asked = |categories: usize| {
            let mut data = chart_data(ChartType::Bar, vec![series(&[1.0, 2.0, 3.0], "FF0000")]);
            data.categories = vec!["A".to_owned()];
            data.categories.resize(categories, String::new());
            let counted = Counted::default();
            Rig::default().with_text(&data, &counted, None, |chart| {
                chart_items(chart, 640.0, 360.0).expect("a chart");
            });
            counted.0.load(Ordering::Relaxed)
        };
        let (few, many) = (asked(100), asked(3_000));
        assert!(many <= few + 100, "{many} against {few}");
    }
}
