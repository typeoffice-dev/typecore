//! An axis's tick labels, tick marks and gridlines, and the lines a chart states no
//! outline for.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::Item;
use slideglance_font::text_measurer::FaceExtents;
use typecore_model::chart::{ChartAxis, LabelAlign, TickLabelPosition, TickMark};
use typecore_text::chart::TextLook;
use typecore_text::drawn::label::Anchor;

use super::values::value_text;
use super::{UNSTATED_TICK_MARK, minor_tick_lengths, pt_px, tick_lengths, unit_divisor};
use crate::chart::context::Chart;
use crate::chart::paint::{Outline, line_or, segment};
use crate::chart::scale::{
    AxisScale, axis_is_deleted, baseline_value, draws_nth, tick_label_position,
};
use crate::chart::snap;
use crate::chart::text::body_turn;
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use crate::spec::line::LineFill;

/// How far below the line of an axis along the bottom its tick labels' baseline sits, in
/// multiples of the label size: 21.63 px at 10 pt in PowerPoint 16.113.4 for Mac, read from
/// the PDF's glyph boxes on `chart-layout.pptx` slides 3 to 8.
const BELOW_AXIS_BASELINE: f64 = 1.622;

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

/// How far the top of a turned label's box stands under the axis line, px: 10.2 for labels
/// turned -90 degrees and 9.9 for -45, against the 10.7 a level label's top stands
/// (`chart-text.pptx` slide 3, 12 pt labels).
const TURNED_LABEL_TOP_GAP: f64 = 10.2;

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
/// at 100, for labels `size` px high: 0.3 of the size for every 100, the offset taken from
/// 0 to 1000. PowerPoint 16.114 for Mac stood 10 pt category labels 10, 12, 14, 18 and 30 px
/// under the axis line at 0, 50, 100, 200 and 500, 24 pt ones 22, 27, 32, 41, 71 and 119 px
/// at those and 1000, and 14 pt labels up the side of a bar chart 57 px farther at 1000
/// than at 0 (`testing/powerpoint-probes/not-drawn`, `lbloffset`).
pub(crate) fn label_offset_px(offset: Option<u32>, size: f64) -> f64 {
    let offset = f64::from(offset.unwrap_or(100).min(1000));
    (offset - 100.0) / 100.0 * LABEL_OFFSET_SHARE * size
}

const LABEL_OFFSET_SHARE: f64 = 0.3;

impl AxisText {
    /// How far a label up the side stands from the axis line ([`side_label_offset`]).
    pub(crate) fn side_offset(&self) -> f64 {
        side_label_offset(self.size, self.metrics) + self.offset
    }

    /// The baseline of a label under an axis whose line runs at `axis_y`.
    pub(crate) fn below(&self, axis_y: f64) -> f64 {
        axis_y + BELOW_AXIS_BASELINE * self.size + self.offset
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
        let line = self.size * (self.metrics.ascent + self.metrics.descent);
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
    /// stands level. A turned label hangs from the axis instead: the top of its turned box
    /// [`TURNED_LABEL_TOP_GAP`] under the axis line, the end of its text on the tick when it
    /// runs up to the right and its start when it runs down to it, centred on the tick at a
    /// quarter turn (PowerPoint 16.113 for Mac, 12 pt labels turned -45 and -90 degrees).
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
        let axis_y = baseline - BELOW_AXIS_BASELINE * self.size - self.offset;
        let theta = self.turn.to_radians();
        let half_run = libm::cos(theta) * geom.width / 2.0;
        let centre_x = if theta < 0.0 {
            cx - half_run
        } else {
            cx + half_run
        };
        let centre_y = axis_y + TURNED_LABEL_TOP_GAP + height / 2.0;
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
    Ok(AxisText {
        size,
        look,
        turn: body.map_or(0.0, |b| body_turn(Some(b))),
        metrics: chart.body_metrics(body),
        offset: label_offset_px(axis.and_then(|a| a.label_offset), size),
        align: axis.and_then(|a| a.label_align),
    })
}

/// The colour of a line the chart states no outline for (an axis, its tick marks, a
/// gridline, a series line joining an of-pie chart's plots): `tx1`. The built-in style does
/// not change it: under a theme whose `dk1` is `7F0000` and whose first line style is 2 pt,
/// PowerPoint 16.113.2 drew the gridlines, both axis lines and their tick marks `7F0000`
/// 2 pt under every `c:style` from 1 to 48, as under none.
pub(crate) fn unstated_line_color(chart: &Chart<'_, '_>) -> ResolvedColor {
    ResolvedColor::opaque(chart.theme_text_color.unwrap_or(Rgb::new(0, 0, 0)))
}

/// The width, in points, of the theme's first line style, 0.75 pt for a chart that names
/// none.
pub(crate) fn theme_line_pt(chart: &Chart<'_, '_>) -> f64 {
    chart
        .theme_line_width
        .filter(|w| *w > 0)
        .map_or(0.75, |w| w as f64 / 12_700.0)
}

/// The width, px, of a line `chart` states no width for: the theme's first line style.
/// PowerPoint 16.113 for Mac drew the axes, gridlines, marker outlines, hi-low lines and
/// up-down bar outlines of a chart with no `c:style` 0.25, 0.5, 0.75, 1, 1.5 and 2 pt wide
/// under first line styles of those widths.
pub(crate) fn unstated_line_px(chart: &Chart<'_, '_>) -> f64 {
    pt_px(theme_line_pt(chart))
}

/// An axis line or tick mark as `outline` states it, else the unstated default.
pub(crate) fn axis_line(chart: &Chart<'_, '_>, outline: Option<&Outline>) -> Option<OutlineSpec> {
    line_or(outline, unstated_line_color(chart), unstated_line_px(chart))
}

/// A major gridline's line. One stating no `c:spPr` is drawn in the unstated line colour.
pub(crate) fn major_gridline(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
) -> Result<Option<OutlineSpec>, RenderError> {
    let stated = chart.env.outline(axis.and_then(|a| a.major_gridline))?;
    Ok(line_or(
        stated.as_ref(),
        unstated_line_color(chart),
        unstated_line_px(chart),
    ))
}

/// The colour of a minor gridline in a chart whose theme names no line style: `tx1` black
/// at a 50% tint under the Office 2007 first line style, as PowerPoint 16.113.2 drew it.
const UNSTATED_MINOR_GRIDLINE: Rgb = Rgb::new(0xB7, 0xB7, 0xB7);

/// A minor gridline's line. One stating no `c:spPr` is drawn in the line the style module
/// worked out from the theme ([`crate::chart::style::StyleLook::minor_gridline`]), else
/// B7B7B7 at the unstated width.
pub(crate) fn minor_gridline(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
) -> Result<Option<OutlineSpec>, RenderError> {
    let theme = chart.env.style.minor_gridline.as_ref();
    let fallback = theme
        .and_then(|o| match &o.fill {
            Some(LineFill::Solid(c)) => Some(*c),
            _ => None,
        })
        .unwrap_or(ResolvedColor::opaque(UNSTATED_MINOR_GRIDLINE));
    let fallback_px = theme.map_or_else(|| unstated_line_px(chart), |o| o.width);
    let stated = chart.env.outline(axis.and_then(|a| a.minor_gridline))?;
    Ok(line_or(stated.as_ref(), fallback, fallback_px))
}

/// What a value axis's labels, marks and gridlines are drawn with.
#[derive(Clone, Copy)]
pub(crate) struct ValueAxisLabelOptions<'o, 'd, 'e> {
    /// Plot area width: when set, gridlines are drawn across the full plot.
    pub plot_w: Option<f64>,
    /// Whether to draw the horizontal gridlines.
    pub gridlines: bool,
    /// Major tick mark style.
    pub tick_mark: TickMark,
    /// The axis the rest of the properties are read from.
    pub axis: Option<&'o ChartAxis<'e>>,
    /// The chart the axis belongs to: its text and line defaults.
    pub chart: &'o Chart<'d, 'e>,
    /// Where the axis line stands, px, when the other axis crosses it inside the plot
    /// rather than at the plot's left edge: its labels and tick marks follow it, its
    /// gridlines still span the plot.
    pub line_x: Option<f64>,
    /// The axis stands on the plot's right: its labels start right of the line and its
    /// outside marks point right.
    pub right: bool,
}

/// A value axis's options read from the chart: gridlines are drawn when the chart states
/// no value axis, so a chart with no axis settings still draws them.
pub(crate) fn value_axis_options<'o, 'd, 'e>(
    chart: &'o Chart<'d, 'e>,
    plot_w: f64,
) -> ValueAxisLabelOptions<'o, 'd, 'e> {
    axis_label_options(chart, chart.data.value_axis.as_ref(), plot_w)
}

/// The same options for an axis the caller already holds, which is how a combo chart's
/// secondary axis is drawn.
pub(crate) fn axis_label_options<'o, 'd, 'e>(
    chart: &'o Chart<'d, 'e>,
    axis: Option<&'o ChartAxis<'e>>,
    plot_w: f64,
) -> ValueAxisLabelOptions<'o, 'd, 'e> {
    ValueAxisLabelOptions {
        plot_w: Some(plot_w),
        gridlines: axis.is_none_or(|a| a.major_gridlines),
        tick_mark: axis.map_or(TickMark::Out, |a| {
            a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
        }),
        axis,
        chart,
        line_x: None,
        right: false,
    }
}

/// The y-axis tick labels, tick marks and (where on) horizontal gridlines of `scale` up
/// the plot from `y` to `y + h`, standing at `x`: [`value_axis_parts`], the marks after the
/// labels and gridlines.
pub(crate) fn value_axis_labels(
    scale: &AxisScale,
    x: f64,
    y: f64,
    h: f64,
    opts: ValueAxisLabelOptions<'_, '_, '_>,
) -> Result<Vec<Item>, RenderError> {
    let (mut out, marks) = value_axis_parts(scale, x, y, h, opts)?;
    out.extend(marks);
    Ok(out)
}

/// The y-axis of `scale` up the plot from `y` to `y + h`, standing at `x`, in its two
/// layers: its tick labels and (where on) horizontal gridlines, and its tick marks, which
/// PowerPoint draws with the axis lines (`testing/powerpoint-probes/chart-plot-area`,
/// `axis-order` and `combo-order`: the value axis's crossing tick marks came after the
/// columns and the areas in the PDF, with the axis lines).
#[allow(clippy::too_many_lines)]
pub(crate) fn value_axis_parts(
    scale: &AxisScale,
    x: f64,
    y: f64,
    h: f64,
    opts: ValueAxisLabelOptions<'_, '_, '_>,
) -> Result<(Vec<Item>, Vec<Item>), RenderError> {
    let mut out = Vec::new();
    let mut marks = Vec::new();
    if scale.is_degenerate() {
        return Ok((out, marks));
    }
    let chart = opts.chart;
    // A deleted axis draws neither its labels nor its tick marks. Its gridlines are stated
    // separately and stay.
    let deleted = axis_is_deleted(opts.axis);
    let label_position = tick_label_position(opts.axis);
    let labels_drawn = !deleted && label_position != Some(TickLabelPosition::None);
    let number_format = opts
        .axis
        .and_then(|a| a.number_format.as_ref())
        .map(|f| f.format_code.as_str());
    let divisor = unit_divisor(opts.axis);
    let label_skip = opts.axis.and_then(|a| a.tick_label_skip);
    let mark_skip = opts.axis.and_then(|a| a.tick_mark_skip);
    let text = axis_text(chart, opts.axis)?;
    let stated = chart.env.outline(opts.axis.and_then(|a| a.line))?;
    let mark_line = axis_line(chart, stated.as_ref());
    // A minor tick mark keeps its thinner stroke in the same colour.
    let minor_line = line_or(stated.as_ref(), unstated_line_color(chart), 0.75);

    // Where the primary category axis crosses this axis: its line covers the gridline
    // there. An axis other than the chart's primary value axis is crossed at zero.
    let primary = opts
        .axis
        .zip(chart.data.value_axis.as_ref())
        .is_some_and(|(a, v)| std::ptr::eq(a, v));
    let crossing = chart.data.category_axis.as_ref();
    let axis_value = if primary {
        baseline_value(scale, crossing)
    } else {
        0.0
    };
    let axis_hidden = primary && axis_is_deleted(crossing);
    let crossing_line = chart.env.outline(crossing.and_then(|a| a.line))?;
    let axis_unstroked = crossing_line.as_ref().is_some_and(|o| o.fill.is_none());
    let axis_line_drawn = !axis_hidden && !axis_unstroked;
    let under_axis_line = |tick: f64| {
        axis_line_drawn && (tick - axis_value).abs() <= 1e-9 * axis_value.abs().max(1.0)
    };
    let gridline = major_gridline(chart, opts.axis)?;

    let line_x = match (opts.line_x, opts.plot_w) {
        (Some(at), _) => at,
        (None, Some(plot_w)) if opts.right => x + plot_w,
        _ => x,
    };
    // Outside marks point away from the plot, which is right of an axis on the plot's
    // right.
    let outward = if opts.right { -1.0 } else { 1.0 };
    for (index, &tick) in scale.ticks.iter().enumerate() {
        let ratio = scale.ratio(tick);
        if !(-0.001..=1.001).contains(&ratio) {
            continue;
        }
        let label_y = y + h - ratio * h;
        let tick_y = snap::along_y(label_y, y, y + h);
        if labels_drawn && draws_nth(index, label_skip) {
            let scaled = tick / divisor;
            let (label_x, anchor) = match (label_position, opts.plot_w) {
                (Some(TickLabelPosition::High), Some(plot_w)) => {
                    (x + plot_w + text.side_offset(), Anchor::Start)
                }
                // An axis standing inside the plot keeps `low` labels at the plot's own
                // edge.
                (Some(TickLabelPosition::Low), Some(_)) if opts.line_x.is_some() => {
                    (x - text.side_offset(), Anchor::End)
                }
                _ if opts.right => (line_x + text.side_offset(), Anchor::Start),
                _ => (line_x - text.side_offset(), Anchor::End),
            };
            out.extend(chart.label(
                &text.look,
                &value_text(scaled, number_format),
                (label_x, text.beside(label_y)),
                anchor,
                None,
            )?);
        }
        if !deleted && !matches!(opts.tick_mark, TickMark::None) && draws_nth(index, mark_skip) {
            let (in_len, out_len) = tick_lengths(opts.tick_mark);
            marks.extend(chart.env.path_item(
                segment(
                    line_x - outward * out_len,
                    tick_y,
                    line_x + outward * in_len,
                    tick_y,
                )?,
                None,
                mark_line.as_ref(),
            )?);
        }
        // The gridline at the value where the category axis stands lies under that axis's
        // line, and is drawn where that line is not.
        if opts.gridlines
            && (!under_axis_line(tick) || deleted)
            && let Some(plot_w) = opts.plot_w
        {
            out.extend(chart.env.path_item(
                segment(x, tick_y, x + plot_w, tick_y)?,
                None,
                gridline.as_ref(),
            )?);
        }
    }

    let minor_mark = opts
        .axis
        .map(|a| a.minor_tick_mark.unwrap_or(UNSTATED_TICK_MARK));
    let minor_gridlines = opts.axis.is_some_and(|a| a.minor_gridlines);
    let minor_grid = minor_gridline(chart, opts.axis)?;
    for &tick in &scale.minor_ticks {
        let ratio = scale.ratio(tick);
        if !(-0.001..=1.001).contains(&ratio) {
            continue;
        }
        let tick_y = snap::along_y(y + h - ratio * h, y, y + h);
        if !deleted && let Some(mark) = minor_mark.filter(|m| !matches!(m, TickMark::None)) {
            let (in_len, out_len) = minor_tick_lengths(mark);
            marks.extend(chart.env.path_item(
                segment(
                    line_x - outward * out_len / 2.0,
                    tick_y,
                    line_x + outward * in_len / 2.0,
                    tick_y,
                )?,
                None,
                minor_line.as_ref(),
            )?);
        }
        if minor_gridlines && let Some(plot_w) = opts.plot_w {
            out.extend(chart.env.path_item(
                segment(x, tick_y, x + plot_w, tick_y)?,
                None,
                minor_grid.as_ref(),
            )?);
        }
    }
    Ok((out, marks))
}
