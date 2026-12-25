//! The text an axis's tick labels are drawn in and how far they stand from their axis.

use typecore_draw::Item;
use typecore_font::text_measurer::FaceExtents;
use typecore_model::chart::{ChartAxis, LabelAlign};
use typecore_text::chart::TextLook;
use typecore_text::drawn::label::Anchor;

use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::text::body_turn;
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

/// How far above the line of an axis along the top its tick labels' baseline sits, in
/// multiples of the label size: PowerPoint 16.113 for Mac put the middle of 10 pt category
/// labels 13 pt over the top of a column chart whose value axis ran `maxMin`, as far as it
/// puts them under the bottom of one running `minMax`.
const ABOVE_AXIS_BASELINE: f64 = 1.135;

/// How far below its tick a label up the side of the plot sits its baseline, in multiples
/// of the label size: 3.9 px at 10 pt.
const BESIDE_TICK_BASELINE: f64 = 0.29;

/// How much more room a turned category label's band takes than the box of its widest
/// label turned and what a level label's band adds to its box (0.4 px at 12 pt).
pub(crate) const TURNED_LABEL_BAND_EXTRA: f64 = 0.4;

/// The text an axis draws its tick labels in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AxisText {
    pub look: TextLook,
    /// The label size, px.
    pub size: f64,
    /// How far the labels are turned, degrees clockwise (`a:bodyPr @rot` of the axis's
    /// `c:txPr`).
    pub turn: f64,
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
    /// How far a label up the side stands from the axis line ([`side_label_offset`]).
    pub(crate) fn side_offset(&self) -> f64 {
        side_label_offset(self.size, self.metrics) + self.offset
    }

    /// The baseline of a label under an axis whose line runs at `axis_y`.
    pub(crate) fn below(&self, axis_y: f64) -> f64 {
        axis_y + self.box_gap() + self.ascent() + self.offset
    }

    /// How far below the line of an axis along the bottom the box of its names starts, px.
    fn box_gap(&self) -> f64 {
        self.size * self.metrics.ascent * BELOW_AXIS_ASCENT_SHARE
    }

    /// The ascent of a line of these labels, px: the face's at the size, a whole number of points.
    fn ascent(&self) -> f64 {
        pt_px((self.size * self.metrics.ascent / pt_px(1.0)).round())
    }

    /// The baseline of a label over an axis whose line runs at `axis_y`.
    pub(crate) fn above(&self, axis_y: f64) -> f64 {
        axis_y - ABOVE_AXIS_BASELINE * self.size - self.offset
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

    /// How far down from its slot's middle a label up the side of a horizontal bar chart
    /// stands as `c:lblAlgn` says: the axis runs up, so `l` puts the label's line at the
    /// slot's foot and `r` at its top (`testing/powerpoint-probes/not-drawn`, `catax`: 14 pt
    /// labels 28 px under and 35 px over the middle of 83 px slots).
    pub(crate) fn along_slot(&self, slot: f64) -> f64 {
        let line = self.line();
        match self.align {
            Some(LabelAlign::L) => (slot - line) / 2.0,
            Some(LabelAlign::R) => -(slot - line) / 2.0,
            Some(LabelAlign::Ctr) | None => 0.0,
        }
    }

    /// The baseline of a label beside the tick at `tick_y`.
    pub(crate) fn beside(&self, tick_y: f64) -> f64 {
        tick_y + BESIDE_TICK_BASELINE * self.size
    }

    /// The height of a line of names, px: the face's single-line extent at the size.
    pub(crate) fn line(&self) -> f64 {
        self.size * (self.metrics.ascent + self.metrics.descent)
    }

    /// How far a major tick mark of the axis runs on each side it is drawn on, px: a third of the
    /// ascent of its names ([`FaceExtents::ascent`]).
    ///
    /// PowerPoint 16.114 for Mac ran the marks of 3D charts 3.17 pt under 10 pt Calibri names,
    /// 5.71 under 18 pt ones and 5.43 under 18 pt Arial ones
    /// (`testing/powerpoint-probes/chart-3d`, `rooms`).
    pub(crate) fn mark_length(&self) -> f64 {
        self.size * self.metrics.ascent / 3.0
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

    /// The width and height the box of the widest of `labels` takes turned, px.
    pub(crate) fn extent_of<'a>(
        &self,
        chart: &Chart<'_, '_>,
        labels: impl Iterator<Item = &'a str>,
    ) -> (f64, f64) {
        labels
            .map(|label| chart.label_geom(&self.look, label, self.turn).extent())
            .fold((0.0, 0.0), |(w, h), (lw, lh)| (w.max(lw), h.max(lh)))
    }

    /// These labels turned as far as it takes them not to run into one another, where the
    /// axis states no turn of its own: level when the widest fits its category's `slot`,
    /// else the first of -45 and -90 degrees whose turned box fits it. PowerPoint 16.113 for
    /// Mac turned 20 pt labels of four categories in a 70 px slot to -90
    /// (`chart-text.pptx` slide 16).
    pub(crate) fn fitted<'a>(
        mut self,
        chart: &Chart<'_, '_>,
        labels: impl Iterator<Item = &'a str>,
        slot: f64,
    ) -> Self {
        if self.turn.abs() > f64::EPSILON || slot <= 0.0 {
            return self;
        }
        let labels: Vec<&str> = labels.collect();
        for turn in [0.0, -45.0, -90.0] {
            self.turn = turn;
            let (across, _) = self.extent_of(chart, labels.iter().copied());
            if across <= slot || turn <= -90.0 {
                break;
            }
        }
        self
    }

    /// One category label centred on `cx` under an axis, its baseline `baseline` where it
    /// stands level. A turned label hangs from the axis instead: the top of its turned box as far
    /// under the axis line as a level one's, the end of its text on the tick when it runs up to
    /// the right and its start when it runs down to it, centred on the tick at a quarter turn
    /// (PowerPoint 16.113 for Mac, 12 pt labels turned -45 and -90 degrees, their tops 9.9 and
    /// 10.2 px under the line, where two thirds of the ascent are 10.2).
    pub(crate) fn across(
        &self,
        chart: &Chart<'_, '_>,
        label: &str,
        (cx, slot): (f64, f64),
        baseline: f64,
    ) -> Result<Vec<Item>, RenderError> {
        if self.turn.abs() < f64::EPSILON {
            let (x, anchor) = self.in_slot(cx, slot);
            return chart.label(&self.look, label, (x, baseline), anchor, None);
        }
        let geom = chart.label_geom(&self.look, label, self.turn);
        let (_, height) = geom.extent();
        let axis_y = baseline - self.below(0.0);
        let theta = self.turn.to_radians();
        let half_run = libm::cos(theta) * geom.width / 2.0;
        let centre_x = if theta < 0.0 {
            cx - half_run
        } else {
            cx + half_run
        };
        let centre_y = axis_y + self.box_gap() + height / 2.0;
        chart.label(
            &self.look,
            label,
            (centre_x, centre_y + geom.ascent - geom.pitch() / 2.0),
            Anchor::Middle,
            Some((self.turn, centre_x, centre_y)),
        )
    }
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
        turn: body.map_or(0.0, |b| body_turn(Some(b))),
        metrics,
        offset: label_offset_px(axis.and_then(|a| a.label_offset), line),
        align: axis.and_then(|a| a.label_align),
    })
}
