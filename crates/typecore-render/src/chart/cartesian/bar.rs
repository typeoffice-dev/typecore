//! Bar and column charts: clustered, stacked and percent-stacked bars in either direction.

use typecore_color::ResolvedColor;
use typecore_draw::Item;
use typecore_model::chart::{BarDirection, ChartSeries, TickLabelPosition};

use super::axes::{
    bottom_value_axis, category_axis_inside, category_labels_drawn, category_reversed,
    level_labels, sided_axis_lines, sided_value_labels, sided_value_marks,
};
use super::bar_tips::BarTips;
use super::grid::{
    CategoryGrid, CategorySlots, PlotScale, category_tick_marks_at, clipped, error_bars, inverts,
    plot_scale, snapped_span,
};
use super::names::category_names;
use super::points::category_points;
use super::{Parts, category_count, category_label, forecast_categories};
use crate::chart::common::axis::axis_text;
use crate::chart::common::bars::clipped_to;
use crate::chart::common::blanks::{held, not_available};
use crate::chart::common::colors::point_color;
use crate::chart::common::labels::{
    hidden_over_max, label_anchor, resolve_point_label, resolve_series_data_labels,
};
use crate::chart::common::values::{Stacking, bar_slots, stacking};
use crate::chart::context::Chart;
use crate::chart::label_place::Host;
use crate::chart::layout::sides::axis_sides;
use crate::chart::levels::{draws_level_rows, levels_side};
use crate::chart::marker::inverted_look;
use crate::chart::paint::rect_path;
use crate::chart::picture::PictureBar;
use crate::chart::scale::{Rect, tick_label_position};
use crate::chart::trendline::trendlines;
use crate::error::RenderError;

/// A bar, column or stacked bar chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn bar_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    bar_parts(chart, plot, frame, Parts::ALL)
}

/// [`bar_chart`] drawing the part of the plot `parts` names: a combination chart draws one
/// plot's axes once and each sub-chart's bars on its own.
pub(crate) fn bar_parts(
    chart: &Chart<'_, '_>,
    plot_rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    parts: Parts,
) -> Result<Vec<Item>, RenderError> {
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    // A date axis lays its points out in time slots (`crate::chart::dates`).
    let dated = chart.dated();
    let dated_view = dated.as_ref().map(|d| chart.with_dates(&d.chart, &d.ticks));
    let chart = dated_view.as_ref().unwrap_or(chart);
    let slot_of = |i: usize| dated.as_ref().map_or(i, |d| d.slot(i));
    let cat_count = category_count(chart) + forecast_categories(chart);
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    let (w, h) = (plot_rect.2, plot_rect.3);
    let horizontal = matches!(chart.bar_direction, Some(BarDirection::Bar));
    let axis_length = if horizontal { w } else { h };
    let Some(plot) = plot_scale(chart, cat_count, axis_length, horizontal)? else {
        return Ok(Vec::new());
    };
    let inside = category_axis_inside(chart, &plot.scale);

    let mut out = Vec::new();
    // The gridlines lie under the bars and the axis lines and tick marks over them: the PDF
    // PowerPoint 16.113.4 for Mac saved of `chart-effects/style-3` drew its gridlines, then
    // its bars, then its axis lines and tick marks, and the category axis line covered the
    // foot of each bar (`testing/powerpoint-probes/chart-plot-area`, `effect-charts`).
    // The data labels draw over the axis lines (`label-order`: a column chart's filled
    // labels came after its axis lines in the PDF).
    let mut over = Vec::new();
    if parts.marks {
        over.extend(sided_axis_lines(chart, plot_rect, inside)?);
        if !horizontal {
            over.extend(sided_value_marks(chart, &plot.scale, plot_rect)?);
        }
        if !draws_level_rows(chart) {
            over.extend(category_tick_marks_at(
                chart, plot_rect, cat_count, horizontal, inside,
            )?);
        }
    }
    if parts.furniture {
        out.extend(
            CategoryGrid::of(chart, if horizontal { h } else { w }, cat_count)
                .items(chart, plot_rect, horizontal)?,
        );
        if horizontal {
            out.extend(bottom_value_axis(chart, &plot, plot_rect)?);
        } else {
            out.extend(sided_value_labels(chart, &plot.scale, plot_rect)?);
        }
    }
    let bars = Bars {
        chart,
        plot: &plot,
        rect: plot_rect,
        frame,
        cat_count,
        slot_of: &slot_of,
        inside,
    };
    let mut labels = Vec::new();
    if horizontal {
        bars.horizontal(parts, &mut out, &mut labels)?;
    } else {
        bars.vertical(parts, &mut out, &mut labels)?;
    }
    out.extend(over);
    out.extend(labels);
    Ok(out)
}

/// What every bar of one plot is drawn against.
struct Bars<'a, 'd, 'e> {
    chart: &'a Chart<'d, 'e>,
    plot: &'a PlotScale,
    rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    cat_count: usize,
    slot_of: &'a dyn Fn(usize) -> usize,
    inside: Option<f64>,
}

/// One bar to draw: its series and point, its colour, its box and its picture placement.
struct Bar<'s, 'e> {
    series: &'s ChartSeries<'e>,
    index: u32,
    color: ResolvedColor,
    inverted: bool,
    picture: PictureBar,
}

impl Bars<'_, '_, '_> {
    /// One bar: its picture fill, else its series' style paint (whose shadow joins
    /// `shadows`), else its point's colour, a negative bar inverted, with the point's
    /// border.
    fn bar(
        &self,
        bar: Bar<'_, '_>,
        out: &mut Vec<Item>,
        shadows: &mut Vec<Item>,
    ) -> Result<(), RenderError> {
        let chart = self.chart;
        if let Some(items) = chart.picture_bar(bar.series, &bar.picture)? {
            out.extend(items);
            return Ok(());
        }
        let rect = bar.picture.rect;
        if let Some(styled) =
            chart.style_painted_bar(bar.series, bar.index, &bar.color, bar.inverted, rect)?
        {
            shadows.extend(styled.shadow);
            out.extend(styled.body);
            return Ok(());
        }
        let border = chart.point_border(bar.series, bar.index)?;
        let (fill, line) = if bar.inverted {
            let (fill, line) = inverted_look(&bar.color, None);
            (fill, border.or(line))
        } else {
            (chart.point_fill(bar.series, bar.index, bar.color)?, border)
        };
        out.extend(
            chart
                .env
                .path_item(rect_path(rect)?, Some(&fill), line.as_ref())?,
        );
        Ok(())
    }

    /// The bars of a horizontal bar chart, its category labels up the side and its levels.
    fn horizontal(
        &self,
        parts: Parts,
        out: &mut Vec<Item>,
        labels_out: &mut Vec<Item>,
    ) -> Result<(), RenderError> {
        let chart = self.chart;
        let (x, y, w, h) = self.rect;
        let cat_count = self.cat_count;
        let scale = &self.plot.scale;
        let sides = axis_sides(chart);
        let cats = CategorySlots::of(chart, h, cat_count);
        let slots = bar_slots(
            cats.size,
            chart.series.len(),
            chart.gap_width,
            chart.overlap,
        );
        // A bar chart's category axis runs up from the value axis, so the first category is
        // the bottom row and the first series the lowest bar of its cluster; `maxMin` turns
        // it top down (measured in PowerPoint for Mac 16.113 on a two-series, four-category
        // bar chart: Q1 at the bottom, series 1 under series 2 in each row).
        let top_down = category_reversed(chart);
        let row = |c: usize| if top_down { c } else { cat_count - 1 - c };
        if parts.furniture
            && category_labels_drawn(chart.category_axis.as_ref())
            && let Some(names) = chart.names
        {
            let text = axis_text(chart, chart.category_axis.as_ref())?;
            let near_x = if sides.vertical_right {
                x + w + text.side_offset()
            } else {
                let line = self.inside.map_or(x, |ratio| {
                    match tick_label_position(chart.category_axis.as_ref()) {
                        Some(TickLabelPosition::Low) => x,
                        _ => x + ratio * w,
                    }
                });
                line - text.side_offset()
            };
            for (c, lines) in names.lines.iter().enumerate().take(cat_count) {
                if lines.is_empty() {
                    continue;
                }
                let middle = y + cats.middle(row(c)) + text.along_slot(cats.size, lines.len());
                out.extend(text.set_beside(
                    chart,
                    (names.turn, lines),
                    (near_x, middle),
                    sides.vertical_right,
                )?);
            }
        }
        // The rows of a multi-level axis stand left of it, so an axis on the right draws
        // none.
        if parts.furniture
            && !sides.vertical_right
            && draws_level_rows(chart)
            && let Some(axis) = chart
                .category_axis
                .as_ref()
                .filter(|a| category_labels_drawn(Some(*a)))
        {
            out.extend(levels_side(
                chart, axis, self.rect, cat_count, cats, top_down,
            )?);
        }
        if !parts.series && !parts.labels {
            return Ok(());
        }
        let mut body = Vec::new();
        let mut shadows = Vec::new();
        let mut tips = BarTips::new(chart, self.plot.mode);
        let stacked = stacking(chart) != Stacking::None;
        for (s_idx, s) in chart.series.iter().enumerate() {
            let labels = resolve_series_data_labels(chart, s);
            let values = held(&s.values);
            for (c, slot) in values.iter().enumerate() {
                // A cell holding `#N/A` draws no bar, and its label stands where a bar of zero's
                // would (PowerPoint 16.114).
                let lacking = slot.is_none() && not_available(chart, s, c);
                let Some(val) = slot.or_else(|| lacking.then_some(0.0)) else {
                    continue;
                };
                let (base_v, top_v) = self.plot.segment(s_idx, c, val);
                let base_r = scale.ratio(base_v);
                let top_r = scale.ratio(top_v);
                let (lo_r, hi_r) = if top_r >= base_r {
                    (base_r, top_r)
                } else {
                    (top_r, base_r)
                };
                // A bar past the value axis's end stops at the plot's edge, as a column does.
                let (bar_x, bar_w) = clipped(x + lo_r * w, (hi_r - lo_r) * w, x, x + w);
                let (bar_x, bar_w) = snapped_span(bar_x, bar_w, x, x + w, false);
                // The cluster is laid out from the bottom of its row, and the plot cuts off
                // what falls outside it.
                let bar_y = y + cats.start(row((self.slot_of)(c))) + cats.size
                    - slots.offset
                    - s_idx as f64 * slots.step
                    - slots.size;
                let (drawn_y, drawn_h) = clipped(bar_y, slots.size, y, y + h);
                let (drawn_y, drawn_h) = snapped_span(drawn_y, drawn_h, y, y + h, true);
                tips.record(s_idx, c, bar_y, bar_y + slots.size, x + top_r * w);
                let index = c as u32;
                let mut point = Vec::new();
                let mut shade = Vec::new();
                let tip = x + top_r * w;
                if !lacking {
                    self.bar(
                        Bar {
                            series: s,
                            index,
                            color: point_color(chart, s, index),
                            inverted: inverts(s, index, val),
                            picture: PictureBar {
                                rect: Rect::new(bar_x, drawn_y, bar_w, drawn_h),
                                horizontal: true,
                                grows_forward: top_r >= base_r,
                                px_per_unit: (scale.ratio(1.0) - scale.ratio(0.0)) * w,
                            },
                        },
                        &mut point,
                        &mut shade,
                    )?;
                    point.extend(error_bars(
                        chart,
                        s,
                        c,
                        val,
                        (tip, bar_y + slots.size / 2.0),
                        &|v| x + scale.ratio(v) * w,
                    )?);
                }
                body.extend(chart.env.mark(s_idx, Some(c), "", point)?);
                shadows.extend(chart.env.mark(s_idx, Some(c), "h", shade)?);
                let label = category_label(
                    chart,
                    labels.as_ref(),
                    s,
                    c,
                    if lacking { f64::NAN } else { val },
                    Host::Bar {
                        y: bar_y + slots.size / 2.0,
                        tip,
                        base: x + base_r * w,
                        stacked,
                    },
                    self.frame,
                )?;
                let position = resolve_point_label(labels.as_ref(), s, c as u32)
                    .and_then(|p| p.labels.position);
                let anchor = label_anchor(position, stacked, base_v, top_v);
                if parts.labels && !hidden_over_max(chart, scale, scale.ratio(anchor)) {
                    labels_out.extend(chart.env.mark(s_idx, Some(c), "l", label)?);
                }
            }
        }
        body.extend(tips.series_lines(chart, self.plot.mode, true)?);
        if parts.series {
            out.extend(clipped_to(shadows, Rect::new(x, y, w, h))?);
            out.extend(body);
        }
        Ok(())
    }

    /// The columns of a column chart, its category labels along the bottom and its levels.
    fn vertical(
        &self,
        parts: Parts,
        out: &mut Vec<Item>,
        labels_out: &mut Vec<Item>,
    ) -> Result<(), RenderError> {
        let chart = self.chart;
        let (x, y, w, h) = self.rect;
        let cat_count = self.cat_count;
        let scale = &self.plot.scale;
        let cats = CategorySlots::of(chart, w, cat_count);
        let slots = bar_slots(
            cats.size,
            chart.series.len(),
            chart.gap_width,
            chart.overlap,
        );
        // A column chart whose category axis runs `maxMin` draws its first category, and
        // the first series of each cluster, at the right.
        let reversed = category_reversed(chart);
        let across = |left: f64, width: f64| {
            if reversed {
                2.0 * x + w - left - width
            } else {
                left
            }
        };
        let line_y = self.inside.map(|ratio| y + h - ratio * h);
        if parts.furniture {
            let middle = |c| across(x + cats.middle(c), 0.0);
            out.extend(category_names(chart, (y, h), line_y, cats.size, middle)?);
        }
        if parts.furniture {
            out.extend(level_labels(chart, self.rect, cat_count, reversed)?);
        }
        if !parts.series && !parts.labels {
            return Ok(());
        }
        let mut body = Vec::new();
        let mut shadows = Vec::new();
        let mut tips = BarTips::new(chart, self.plot.mode);
        let stacked = stacking(chart) != Stacking::None;
        for (s_idx, s) in chart.series.iter().enumerate() {
            let labels = resolve_series_data_labels(chart, s);
            let values = held(&s.values);
            for (c, slot) in values.iter().enumerate() {
                // A cell holding `#N/A` draws no bar, and its label stands where a bar of zero's
                // would (PowerPoint 16.114).
                let lacking = slot.is_none() && not_available(chart, s, c);
                let Some(val) = slot.or_else(|| lacking.then_some(0.0)) else {
                    continue;
                };
                let (base_v, top_v) = self.plot.segment(s_idx, c, val);
                let base_r = scale.ratio(base_v);
                let top_r = scale.ratio(top_v);
                let (lo_r, hi_r) = if top_r >= base_r {
                    (base_r, top_r)
                } else {
                    (top_r, base_r)
                };
                let bar_x = across(
                    x + cats.start((self.slot_of)(c)) + slots.offset + s_idx as f64 * slots.step,
                    slots.size,
                );
                // The plot cuts off what falls outside it.
                let (drawn_x, drawn_w) = clipped(bar_x, slots.size, x, x + w);
                let (drawn_x, drawn_w) = snapped_span(drawn_x, drawn_w, x, x + w, false);
                tips.record(s_idx, c, bar_x, bar_x + slots.size, y + h - top_r * h);
                // A column past the value axis's end stops at the plot's edge (`chart-3d`
                // `flags` slide 13: columns of 30 under a maximum of 20 ended at the top).
                let (bar_y, bar_h) = clipped(y + h - hi_r * h, (hi_r - lo_r) * h, y, y + h);
                let (bar_y, bar_h) = snapped_span(bar_y, bar_h, y, y + h, true);
                let index = c as u32;
                let mut point = Vec::new();
                let mut shade = Vec::new();
                let tip_y = y + h - top_r * h;
                if !lacking {
                    self.bar(
                        Bar {
                            series: s,
                            index,
                            color: point_color(chart, s, index),
                            inverted: inverts(s, index, val),
                            picture: PictureBar {
                                rect: Rect::new(drawn_x, bar_y, drawn_w, bar_h),
                                horizontal: false,
                                grows_forward: top_r < base_r,
                                px_per_unit: (scale.ratio(1.0) - scale.ratio(0.0)) * h,
                            },
                        },
                        &mut point,
                        &mut shade,
                    )?;
                    point.extend(error_bars(
                        chart,
                        s,
                        c,
                        val,
                        (bar_x + slots.size / 2.0, tip_y),
                        &|v| y + h - scale.ratio(v) * h,
                    )?);
                }
                body.extend(chart.env.mark(s_idx, Some(c), "", point)?);
                shadows.extend(chart.env.mark(s_idx, Some(c), "h", shade)?);
                let label = category_label(
                    chart,
                    labels.as_ref(),
                    s,
                    c,
                    if lacking { f64::NAN } else { val },
                    Host::Column {
                        x: bar_x + slots.size / 2.0,
                        tip: tip_y,
                        base: y + h - base_r * h,
                        stacked,
                    },
                    self.frame,
                )?;
                let position = resolve_point_label(labels.as_ref(), s, c as u32)
                    .and_then(|p| p.labels.position);
                let anchor = label_anchor(position, stacked, base_v, top_v);
                if parts.labels && !hidden_over_max(chart, scale, scale.ratio(anchor)) {
                    labels_out.extend(chart.env.mark(s_idx, Some(c), "l", label)?);
                }
            }
            // Category `n` is x = n, counted from 1.
            let mut to_px = |n: f64, v: f64| {
                (
                    x + (n - 1.0) * cats.size + cats.middle(0),
                    y + h - scale.ratio(v) * h,
                )
            };
            body.extend(trendlines(
                chart,
                &s.trendlines,
                &category_points(&s.values, self.slot_of),
                &s.color,
                self.frame,
                &mut to_px,
            )?);
        }
        body.extend(tips.series_lines(chart, self.plot.mode, false)?);
        if parts.series {
            out.extend(clipped_to(shadows, Rect::new(x, y, w, h))?);
            out.extend(body);
        }
        Ok(())
    }
}
