//! Bar and column charts: clustered, stacked and percent-stacked bars in either direction.

use typecore_color::ResolvedColor;
use typecore_draw::Item;
use typecore_model::chart::ChartSeries;

use super::axes::{
    category_axis_inside, category_labels_drawn, category_reversed, horizontal_bars,
    sided_value_axis,
};
use super::axis_lines::sided_axis_lines;
use super::bar_places::BarPlaces;
use super::bar_tips::BarTips;
use super::grid::{CategoryGrid, PlotScale, inverts, named_slots, plot_scale};
use super::line::upright_axis_labels;
use super::points::{category_points, numbers_along};
use super::{Parts, category_label};
use crate::chart::common::axis::{axis_text, value_axis_grid, value_axis_labels};
use crate::chart::common::blanks::{held, not_available};
use crate::chart::common::colors::point_color;
use crate::chart::common::labels::{
    hidden_over_max, label_anchor, resolve_point_label, resolve_series_data_labels,
};
use crate::chart::common::values::{Stacking, stacking};
use crate::chart::common::within::{series_box, within};
use crate::chart::context::Chart;
use crate::chart::error_bars::{ErrorAxis, error_bars};
use crate::chart::label_place::Host;
use crate::chart::layout::sides::{axis_sides, labels_along_side};
use crate::chart::levels::{draws_level_rows, levels_side};
use crate::chart::marker::inverted_look;
use crate::chart::paint::rect_path;
use crate::chart::picture::PictureBar;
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
    // The category a point belongs to and the slot it stands in.
    let category_of = |i: usize| dated.as_ref().map_or(i, |d| d.slot(i));
    let slot_of = |i: usize| chart.empty.before + category_of(i);
    let cat_count = chart.slots();
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    let horizontal = horizontal_bars(chart);
    let length = if horizontal { plot_rect.2 } else { plot_rect.3 };
    let Some(plot) = plot_scale(chart, cat_count, length, horizontal)? else {
        return Ok(Vec::new());
    };
    let bars = Bars {
        chart,
        plot: &plot,
        places: BarPlaces::of(chart, &plot.scale, plot_rect, cat_count),
        rect: plot_rect,
        frame,
        cat_count,
        category_of: &category_of,
        slot_of: &slot_of,
    };
    // The gridlines lie under the bars and the axis lines and tick marks over them: the PDF
    // PowerPoint 16.113.4 for Mac saved of `chart-effects/style-3` drew its gridlines, then
    // its bars, then its axis lines and tick marks, and the category axis line covered the
    // foot of each bar (`testing/powerpoint-probes/chart-plot-area`, `effect-charts`).
    // The data labels draw over the axis lines (`label-order`: a column chart's filled
    // labels came after its axis lines in the PDF).
    let mut out = Vec::new();
    let (x, y, w, h) = plot_rect;
    let axis = sided_value_axis(chart, plot_rect);
    if parts.grid {
        out.extend(value_axis_grid(&plot.scale, (x, y, h), axis)?);
        let grid = CategoryGrid::of(chart, if horizontal { h } else { w }, cat_count);
        out.extend(grid.items(chart, plot_rect, horizontal)?);
    }
    let (series, words) = if parts.series || parts.labels {
        bars.drawn()?
    } else {
        (Vec::new(), Vec::new())
    };
    if parts.series {
        out.extend(series);
    }
    if parts.marks {
        out.extend(sided_axis_lines(chart, &plot, plot_rect, cat_count)?);
    }
    if parts.labels {
        out.extend(words);
    }
    if parts.axis_labels && horizontal {
        out.extend(value_axis_labels(&plot.scale, (x, y, h), axis)?);
        out.extend(bars.names_up_the_side()?);
    } else if parts.axis_labels {
        let slots = (cat_count, bars.places.cats.size);
        let middle = |c: usize| bars.places.middle(c);
        out.extend(upright_axis_labels(chart, &plot, plot_rect, slots, middle)?);
    }
    Ok(out)
}

/// What every bar of one plot is drawn against.
struct Bars<'a, 'd, 'e> {
    chart: &'a Chart<'d, 'e>,
    plot: &'a PlotScale,
    places: BarPlaces<'a>,
    rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    cat_count: usize,
    /// The category a point belongs to and the slot it stands in.
    category_of: &'a dyn Fn(usize) -> usize,
    slot_of: &'a dyn Fn(usize) -> usize,
}

/// One bar to draw: its series and point, its colour, its box and its picture placement.
struct Bar<'s, 'e> {
    series: &'s ChartSeries<'e>,
    index: u32,
    color: ResolvedColor,
    inverted: bool,
    picture: PictureBar,
}

/// What one bar draws: its shadow under every bar, its body, and its line, which PowerPoint 16.114 drew
/// over the bodies of all bars of its series (`testing/powerpoint-probes/chart-drawing`, `layers`, columns
/// and bars with a line round them, side by side and stacked).
#[derive(Default)]
struct DrawnBar {
    shadow: Vec<Item>,
    body: Vec<Item>,
    line: Option<Item>,
}

impl Bars<'_, '_, '_> {
    /// One bar: its picture fill, else its series' style paint, else its point's colour, a negative bar
    /// inverted, with the point's border.
    fn bar(&self, bar: Bar<'_, '_>) -> Result<DrawnBar, RenderError> {
        let chart = self.chart;
        if let Some(body) = chart.picture_bar(bar.series, bar.index, &bar.picture)? {
            return Ok(DrawnBar {
                body,
                ..DrawnBar::default()
            });
        }
        let rect = bar.picture.rect;
        if let Some(styled) =
            chart.style_painted_bar(bar.series, bar.index, &bar.color, bar.inverted, rect)?
        {
            return Ok(DrawnBar {
                shadow: styled.shadow,
                body: styled.body,
                line: None,
            });
        }
        let border = chart.point_border(bar.series, bar.index)?;
        let (fill, line) = if bar.inverted {
            let (fill, line) = inverted_look(&bar.color, None);
            (fill, border.or(line))
        } else {
            (chart.point_fill(bar.series, bar.index, bar.color)?, border)
        };
        let body = chart.env.path_item(rect_path(rect)?, Some(&fill), None)?;
        let line = chart.env.path_item(rect_path(rect)?, None, line.as_ref())?;
        Ok(DrawnBar {
            body: body.into_iter().collect(),
            line,
            ..DrawnBar::default()
        })
    }

    /// The names of the categories of a horizontal bar chart up its side, and the rows of a multi-level
    /// axis.
    fn names_up_the_side(&self) -> Result<Vec<Item>, RenderError> {
        let chart = self.chart;
        let (x, _, w, _) = self.rect;
        let (places, sides) = (&self.places, axis_sides(chart));
        let mut out = Vec::new();
        if !category_labels_drawn(chart.category_axis.as_ref()) {
            return Ok(out);
        }
        if let Some(names) = chart.names {
            let text = axis_text(chart, chart.category_axis.as_ref())?;
            let edge = |right: bool| if right { x + w } else { x };
            let line = if labels_along_side(chart.category_axis.as_ref()) {
                edge(sides.labels_right)
            } else {
                category_axis_inside(chart, &self.plot.scale)
                    .map_or(edge(sides.vertical_right), |ratio| x + ratio * w)
            };
            let near_x = if sides.labels_right {
                line + text.side_offset()
            } else {
                line - text.side_offset()
            };
            for (c, lines) in names.lines.iter().enumerate().take(self.cat_count) {
                if lines.is_empty() {
                    continue;
                }
                let middle = places.middle(c) + text.along_slot(places.cats.size, lines.len());
                out.extend(text.set_beside(
                    chart,
                    (names.turn, lines),
                    (near_x, middle),
                    sides.labels_right,
                )?);
            }
        }
        // The rows of a multi-level axis stand left of it, so names on the right have none.
        if !sides.labels_right
            && draws_level_rows(chart)
            && let Some(axis) = &chart.category_axis
        {
            let top_down = category_reversed(chart);
            let (count, rect) = named_slots(chart, places.cats, self.cat_count, self.rect, true);
            out.extend(levels_side(
                chart,
                axis,
                rect,
                count,
                places.cats,
                top_down,
            )?);
        }
        Ok(out)
    }

    /// The bars, the lines between them and their error bars, and what is drawn over the series of every
    /// chart of a combination: the data labels of each series, its trendlines over them.
    ///
    /// PowerPoint 16.114 drew the error bars of all series after the bars of all series
    /// (`testing/powerpoint-probes/chart-drawing`, `layers`).
    fn drawn(&self) -> Result<(Vec<Item>, Vec<Item>), RenderError> {
        let (chart, places) = (self.chart, &self.places);
        let horizontal = horizontal_bars(chart);
        let stacked = stacking(chart) != Stacking::None;
        let cut_at = series_box(self.rect);
        let mut tips = BarTips::new(chart, self.plot.mode);
        let (mut shadows, mut body) = (Vec::new(), Vec::new());
        let (mut errors, mut words) = (Vec::new(), Vec::new());
        for (s_idx, s) in chart.series.iter().enumerate() {
            let labels = resolve_series_data_labels(chart, s);
            let values = held(&s.values);
            let mut ends = Vec::with_capacity(values.len());
            let mut lines = Vec::new();
            for (c, slot) in values.iter().enumerate() {
                // A cell holding `#N/A` draws no bar, and its label stands where a bar of zero's
                // would (PowerPoint 16.114).
                let lacking = slot.is_none() && not_available(chart, s, c);
                let Some(val) = slot.or_else(|| lacking.then_some(0.0)) else {
                    ends.push(None);
                    continue;
                };
                let (base, top) = self.plot.segment(s_idx, c, val);
                let place = places.bar(s_idx, (self.slot_of)(c), (base, top));
                tips.record(s_idx, c, place.sides.0, place.sides.1, place.tip);
                let index = c as u32;
                if !lacking && !place.empty {
                    let bar = self.bar(Bar {
                        series: s,
                        index,
                        color: point_color(chart, s, index),
                        inverted: inverts(s, index, val),
                        picture: PictureBar {
                            rect: place.rect,
                            horizontal,
                            grows_forward: place.grows_forward,
                            px_per_unit: places.px_per_unit(),
                        },
                    })?;
                    body.extend(chart.mark_within((s_idx, Some(c), ""), bar.body, cut_at)?);
                    let line = bar.line.into_iter().collect();
                    lines.extend(chart.mark_within((s_idx, Some(c), "o"), line, cut_at)?);
                    shadows.extend(chart.env.mark(s_idx, Some(c), "h", bar.shadow)?);
                }
                ends.push((!lacking).then(|| places.point(place.middle(), place.tip)));
                let (middle, tip, base_px) = (place.middle(), place.tip, place.base);
                let host = if horizontal {
                    Host::Bar {
                        y: middle,
                        tip,
                        base: base_px,
                        stacked,
                    }
                } else {
                    Host::Column {
                        x: middle,
                        tip,
                        base: base_px,
                        stacked,
                    }
                };
                let position =
                    resolve_point_label(labels.as_ref(), s, index).and_then(|p| p.labels.position);
                let anchor = label_anchor(position, stacked, base, top);
                if hidden_over_max(chart, &self.plot.scale, self.plot.scale.ratio(anchor)) {
                    continue;
                }
                let value = if lacking { f64::NAN } else { val };
                let label = category_label(chart, labels.as_ref(), s, c, value, host, self.frame)?;
                words.extend(chart.env.mark(s_idx, Some(c), "l", label)?);
            }
            body.extend(lines);
            body.extend(tips.series_lines(chart, s_idx, horizontal)?);
            let along_values = |value| places.along_ratio(self.plot.scale.place(value));
            let axis = ErrorAxis {
                at: &|c, value| self.plot.segment(s_idx, c, value).1,
                unit: &|c| self.plot.unit(c),
                ..ErrorAxis::of(horizontal, &s.values, &along_values)
            };
            let numbers = numbers_along(chart, s_idx, self.category_of);
            let to_px = |number| places.middle_of(number);
            let along = ErrorAxis::beside(!horizontal, &numbers, &to_px);
            let axes = [&axis, &along];
            errors.extend(error_bars(chart, (s_idx, s), &ends, axes, self.rect)?);
            let points = category_points(&s.values, self.category_of);
            let mut to_px = |number: f64, value: f64| {
                places.point(places.middle_of(number), places.along(value))
            };
            let boxes = (self.frame, self.rect);
            let trends = trendlines(chart, &s.trendlines, &points, boxes, &mut to_px)?;
            words.extend(chart.env.mark(s_idx, None, "t", trends)?);
        }
        shadows.extend(body);
        let mut out = within(shadows, cut_at)?;
        out.extend(errors);
        Ok((out, words))
    }
}
