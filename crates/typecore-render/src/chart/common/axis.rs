//! An axis's tick labels, tick marks and gridlines, and the lines a chart states no
//! outline for.

use std::ptr;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Item, Path};
use typecore_model::chart::{ChartAxis, ChartType, TickLabelPosition, TickMark};
use typecore_text::drawn::label::Anchor;

pub(crate) use self::names::{AxisText, Stand, axis_text};
pub(crate) use self::setting::{END_MARGIN, NameRoom, Names, RoundNames};
pub(crate) use self::spokes::{AtSpoke, cut_at_frame};
use super::numbers::Written;
use super::values::TickNumbers;
use super::{UNSTATED_TICK_MARK, pt_px};
use crate::chart::context::Chart;
use crate::chart::layout::sides::{AxisSides, labels_along_side};
use crate::chart::paint::{Outline, line_or, segment};
use crate::chart::scale::{
    AxisScale, axis_is_deleted, baseline_value, draws_nth, tick_label_position,
};
use crate::chart::snap;
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use crate::spec::line::LineFill;

pub(crate) mod names;
mod setting;
mod spokes;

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
    /// Where the labels of an axis up the plot stand.
    pub labels: LabelsUp,
    /// The axis stands on the box of a 3D chart, whose names keep their line's middle on their
    /// ticks ([`AxisText::centred`]).
    pub on_box: bool,
    /// Where the axis stands that runs across the plot: the value axis of a horizontal bar chart and the
    /// one across of a scatter or bubble chart.
    pub across: Option<Across>,
}

/// Whether an axis states a line that is painted, or none.
fn axis_line_painted(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
) -> Result<bool, RenderError> {
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    Ok(stated.is_none_or(|line| !line.no_fill))
}

/// Whether the line of an axis is drawn: the axis is not deleted and its line is painted.
pub(crate) fn axis_line_drawn(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
) -> Result<bool, RenderError> {
    Ok(!axis_is_deleted(axis) && axis_line_painted(chart, axis)?)
}

/// Whether a chart stands over two value axes, one across and one up.
pub(crate) fn over_two_value_axes(chart: &Chart<'_, '_>) -> bool {
    matches!(chart.chart_type, ChartType::Scatter | ChartType::Bubble)
}

/// Where the labels of a value axis up the plot stand.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LabelsUp {
    /// Beside the axis, on the side it stands on.
    Beside,
    /// Along the plot's left side or its right one, wherever the axis stands.
    AlongLeft,
    AlongRight,
}

impl LabelsUp {
    /// Where `axis` states them, the sides of its chart being `sides`.
    pub(crate) fn of(axis: Option<&ChartAxis<'_>>, sides: AxisSides) -> Self {
        match (labels_along_side(axis), sides.labels_right) {
            (false, _) => Self::Beside,
            (true, false) => Self::AlongLeft,
            (true, true) => Self::AlongRight,
        }
    }
}

/// Where a value axis running across the plot stands.
#[derive(Clone, Copy)]
pub(crate) struct Across {
    /// The y of its line, px.
    pub line_y: f64,
    /// Its outside marks point up.
    pub over: bool,
    /// Which side of which line its labels are on.
    pub labels: Stand,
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
        labels: LabelsUp::Beside,
        on_box: false,
        across: None,
    }
}

/// Where the parts of a value axis stand: its plot, px, and its line, whose outside marks point `away`.
struct Standing {
    plot: (f64, f64, Option<f64>, f64),
    line: f64,
    away: f64,
    across: bool,
}

impl Standing {
    fn of(plot: (f64, f64, Option<f64>, f64), opts: &ValueAxisLabelOptions<'_, '_, '_>) -> Self {
        let (x, _, w, _) = plot;
        // Outside marks point away from the plot, which is right of an axis on the plot's right.
        let (line, away) = match (opts.across, opts.line_x, w) {
            (Some(own), _, _) => (own.line_y, if own.over { -1.0 } else { 1.0 }),
            (None, Some(at), _) if opts.right => (at, 1.0),
            (None, Some(at), _) => (at, -1.0),
            (None, None, Some(w)) if opts.right => (x + w, 1.0),
            (None, None, _) if opts.right => (x, 1.0),
            (None, None, _) => (x, -1.0),
        };
        Self {
            plot,
            line,
            away,
            across: opts.across.is_some(),
        }
    }

    /// Where `ratio` of the axis stands along it, px, and the same on the grid ([`snap`]).
    fn along(&self, ratio: f64) -> (f64, f64) {
        let (x, y, w, h) = self.plot;
        if self.across {
            let w = w.unwrap_or(0.0);
            let at = x + ratio * w;
            (at, snap::along_x(at, x, x + w))
        } else {
            let at = y + h - ratio * h;
            (at, snap::along_y(at, y, y + h))
        }
    }

    /// The tick mark at `at` along the axis, reaching so far into the plot and out of it.
    fn mark(&self, at: f64, (inward, outward): (f64, f64)) -> Result<Path, RenderError> {
        let inner = self.line - self.away * inward;
        let outer = self.line + self.away * outward;
        if self.across {
            segment(at, inner, at, outer)
        } else {
            segment(outer, at, inner, at)
        }
    }

    /// The gridline at `at` along the axis, none over a plot of no width.
    fn gridline(&self, at: f64) -> Result<Option<Path>, RenderError> {
        let (x, y, w, h) = self.plot;
        let Some(w) = w else {
            return Ok(None);
        };
        let line = if self.across {
            segment(at, y, at, y + h)
        } else {
            segment(x, at, x + w, at)
        };
        line.map(Some)
    }
}

/// Those of `ticks` that stand on the axis of `scale`, each with its number and its place along the axis.
fn on_the_axis<'s>(
    scale: &'s AxisScale,
    ticks: &'s [f64],
) -> impl Iterator<Item = (usize, f64, f64)> + 's {
    let all = ticks.iter().enumerate();
    all.map(|(index, &tick)| (index, tick, scale.ratio(tick)))
        .filter(|(_, _, ratio)| !scale.is_degenerate() && (-0.001..=1.001).contains(ratio))
}

/// The gridlines of the value axis of `scale` over a plot at `(x, y)` that is `h` high, the minor ones, then
/// the major ones over them (PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-styles`, `told-1`).
/// The axis runs up the plot, or across it where `opts` says so. A deleted axis states its gridlines apart
/// and keeps them.
pub(crate) fn value_axis_grid(
    scale: &AxisScale,
    (x, y, h): (f64, f64, f64),
    opts: ValueAxisLabelOptions<'_, '_, '_>,
) -> Result<Vec<Item>, RenderError> {
    let chart = opts.chart;
    let standing = Standing::of((x, y, opts.plot_w, h), &opts);
    // Where the primary category axis crosses this axis: its line covers the gridline
    // there. An axis other than the chart's primary value axis is crossed at zero, and a gridline of
    // two value axes is drawn wherever the other one stands (`chart-drawing`, `scatters`).
    let primary = opts
        .axis
        .zip(chart.data.value_axis.as_ref())
        .is_some_and(|(a, v)| ptr::eq(a, v));
    let crossing = chart.data.category_axis.as_ref();
    let axis_value = if primary {
        baseline_value(scale, crossing)
    } else {
        0.0
    };
    let covered = !over_two_value_axes(chart)
        && !(primary && axis_is_deleted(crossing))
        && axis_line_painted(chart, crossing)?;
    let under_axis_line =
        |tick: f64| covered && (tick - axis_value).abs() <= 1e-9 * axis_value.abs().max(1.0);
    let mut out = Vec::new();
    if opts.axis.is_some_and(|a| a.minor_gridlines) {
        let line = minor_gridline(chart, opts.axis)?;
        for (_, _, ratio) in on_the_axis(scale, &scale.minor_ticks) {
            if let Some(path) = standing.gridline(standing.along(ratio).1)? {
                out.extend(chart.env.path_item(path, None, line.as_ref())?);
            }
        }
    }
    if opts.gridlines {
        let line = major_gridline(chart, opts.axis)?;
        for (_, tick, ratio) in on_the_axis(scale, &scale.ticks) {
            let path = standing.gridline(standing.along(ratio).1)?;
            if let Some(path) = path.filter(|_| !under_axis_line(tick)) {
                out.extend(chart.env.path_item(path, None, line.as_ref())?);
            }
        }
    }
    Ok(out)
}

/// The tick marks of the same axis, which PowerPoint draws with the axis lines
/// (`testing/powerpoint-probes/chart-plot-area`, `axis-order` and `combo-order`: the value axis's crossing
/// tick marks came after the columns and the areas in the PDF, with the axis lines). A deleted axis draws
/// none.
pub(crate) fn value_axis_marks(
    scale: &AxisScale,
    (x, y, h): (f64, f64, f64),
    opts: ValueAxisLabelOptions<'_, '_, '_>,
) -> Result<Vec<Item>, RenderError> {
    let (chart, axis) = (opts.chart, opts.axis);
    let mut out = Vec::new();
    if axis_is_deleted(axis) {
        return Ok(out);
    }
    let standing = Standing::of((x, y, opts.plot_w, h), &opts);
    let text = axis_text(chart, axis)?;
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    if !matches!(opts.tick_mark, TickMark::None) {
        let line = axis_line(chart, stated.as_ref());
        let skip = axis.and_then(|a| a.tick_mark_skip);
        let reach = text.major_marks(opts.tick_mark);
        for (index, _, ratio) in on_the_axis(scale, &scale.ticks) {
            if draws_nth(index, skip) {
                let mark = standing.mark(standing.along(ratio).1, reach)?;
                out.extend(chart.env.path_item(mark, None, line.as_ref())?);
            }
        }
    }
    let minor = axis.map(|a| a.minor_tick_mark.unwrap_or(UNSTATED_TICK_MARK));
    if let Some(minor) = minor.filter(|mark| !matches!(mark, TickMark::None)) {
        // A minor tick mark keeps its thinner stroke in the same colour.
        let line = line_or(stated.as_ref(), unstated_line_color(chart), 0.75);
        let reach = text.minor_marks(minor);
        for (_, _, ratio) in on_the_axis(scale, &scale.minor_ticks) {
            let mark = standing.mark(standing.along(ratio).1, reach)?;
            out.extend(chart.env.path_item(mark, None, line.as_ref())?);
        }
    }
    Ok(out)
}

/// Which of `labels`, each with its number and its place along an axis across the plot, are drawn: every so
/// many from the first, the fewest of them left out that keep the widest clear of one another.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `scales`: labels turned by 30, 45 and
/// 90 degrees were left out by the widths they have lying level, those of one digit at 18 pt, 9.13 pt wide,
/// where they stood 5.99 pt apart and not at 9.48, those of four, 36.5 pt wide, at 35.6 and not at 37.5.
fn clear_nth(
    chart: &Chart<'_, '_>,
    text: &AxisText,
    labels: &[(usize, Written, f64)],
) -> Option<u32> {
    let [(_, _, first), (_, _, second), ..] = labels else {
        return None;
    };
    let widths = labels
        .iter()
        .map(|(_, label, _)| chart.measure(&text.look, &label.text));
    let widest = widths.fold(0.0, f64::max);
    Some((widest / (second - first).abs() - 1e-9).ceil() as u32)
}

/// The labels of the same axis. PowerPoint 16.114 drew the labels of the axes of every chart over its
/// series, their data labels and their trendlines (`testing/powerpoint-probes/chart-drawing`, `layers` and
/// `scatters`), and a label whose format states a colour in it, whatever colour the axis states
/// (`testing/powerpoint-probes/number-formats`). A deleted axis draws none.
pub(crate) fn value_axis_labels(
    scale: &AxisScale,
    (x, y, h): (f64, f64, f64),
    opts: ValueAxisLabelOptions<'_, '_, '_>,
) -> Result<Vec<Item>, RenderError> {
    let (chart, axis) = (opts.chart, opts.axis);
    let mut out = Vec::new();
    if axis_is_deleted(axis) || tick_label_position(axis) == Some(TickLabelPosition::None) {
        return Ok(out);
    }
    let standing = Standing::of((x, y, opts.plot_w, h), &opts);
    let text = axis_text(chart, axis)?;
    let turn = text.turn.unwrap_or(0.0);
    let numbers = TickNumbers::of(chart, axis);
    let labels: Vec<(usize, Written, f64)> = on_the_axis(scale, &scale.ticks)
        .map(|(index, tick, ratio)| (index, numbers.label(tick), standing.along(ratio).0))
        .collect();
    let stated = axis.and_then(|a| a.tick_label_skip);
    let skip = stated.or_else(|| opts.across.and_then(|_| clear_nth(chart, &text, &labels)));
    // An axis up the plot has its labels beside it, or beside the plot.
    let (beside, anchor) = match (opts.labels, opts.plot_w) {
        (LabelsUp::AlongRight, Some(plot_w)) => (x + plot_w + text.side_offset(), Anchor::Start),
        (LabelsUp::AlongLeft, Some(_)) => (x - text.side_offset(), Anchor::End),
        _ if opts.right => (standing.line + text.side_offset(), Anchor::Start),
        _ => (standing.line - text.side_offset(), Anchor::End),
    };
    for (index, label, at) in labels {
        if !draws_nth(index, skip) {
            continue;
        }
        let text = text.in_color(label.color);
        out.extend(if let Some(own) = opts.across {
            text.set_along(chart, (turn, &[label.text.into()]), (at, 0.0), own.labels)?
        } else if opts.on_box {
            let place = (beside, text.centred(at));
            chart.label(&text.look, &label.text, place, anchor, None)?
        } else {
            let right = anchor == Anchor::Start;
            text.set_beside(chart, (turn, &[label.text.into()]), (beside, at), right)?
        });
    }
    Ok(out)
}
