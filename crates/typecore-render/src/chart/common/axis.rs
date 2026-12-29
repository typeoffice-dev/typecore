//! An axis's tick labels, tick marks and gridlines, and the lines a chart states no
//! outline for.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_model::chart::{ChartAxis, TickLabelPosition, TickMark};
use typecore_text::drawn::label::Anchor;

pub(crate) use self::names::{AxisText, Stand, axis_text};
pub(crate) use self::setting::{END_MARGIN, NameRoom, Names, RoundNames};
pub(crate) use self::spokes::{AtSpoke, cut_at_frame};
use super::values::value_text;
use super::{UNSTATED_TICK_MARK, pt_px, unit_divisor};
use crate::chart::context::Chart;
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
    /// The axis stands on the box of a 3D chart, whose names keep their line's middle on their
    /// ticks ([`AxisText::centred`]).
    pub on_box: bool,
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
        on_box: false,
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
            let value = value_text(scaled, number_format);
            out.extend(if opts.on_box {
                let at = (label_x, text.centred(label_y));
                chart.label(&text.look, &value, at, anchor, None)?
            } else {
                text.set_beside(
                    chart,
                    (text.turn.unwrap_or(0.0), &[value.into()]),
                    (label_x, label_y),
                    anchor == Anchor::Start,
                )?
            });
        }
        if !deleted && !matches!(opts.tick_mark, TickMark::None) && draws_nth(index, mark_skip) {
            let (in_len, out_len) = text.major_marks(opts.tick_mark);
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
            let (in_len, out_len) = text.minor_marks(mark);
            marks.extend(chart.env.path_item(
                segment(
                    line_x - outward * out_len,
                    tick_y,
                    line_x + outward * in_len,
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
