//! Area charts: each series' area down to the axis, or its band over the series below it
//! when stacked, and what stands over every area: the drop lines, the error bars of every series and, over
//! the axis lines, each series' data labels and its trendlines
//! (PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `layers`).

use typecore_draw::Item;
use typecore_model::chart::ChartSeries;

use super::axes::category_reversed;
use super::axis_lines::sided_axis_lines;
use super::grid::{CategorySlots, plot_scale};
use super::line::{upright_axis_labels, upright_grid};
use super::points::{category_points, numbers_along, point_x};
use super::{Parts, category_label};
use crate::chart::common::axis::{unstated_line_color, unstated_line_px};
use crate::chart::common::bars::ShadowPiece;
use crate::chart::common::blanks::held;
use crate::chart::common::labels::{hidden_over_max, resolve_series_data_labels};
use crate::chart::common::pt_px;
use crate::chart::common::values::Stacking;
use crate::chart::common::within::{series_box, within};
use crate::chart::context::Chart;
use crate::chart::decor::drop_lines;
use crate::chart::error_bars::{ErrorAxis, error_bars};
use crate::chart::label_place::Host;
use crate::chart::paint::{plain_line, polygon};
use crate::chart::scale::{Rect, baseline_ratio};
use crate::chart::trendline::trendlines;
use crate::error::RenderError;
use crate::spec::OutlineSpec;

/// The width, pt, of an area series' line that states a colour and no width
/// ([`Chart::area_stroke`]).
const AREA_UNSTATED_LINE_PT: f64 = 0.75;

/// An area chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn area_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    area_parts(chart, plot, frame, Parts::ALL)
}

/// Where an area's outline closes at one end: along the axis at `baseline` for an area
/// standing alone, along the series below it (at `base`) for a stacked band.
fn baseline_or(mode: Stacking, baseline: f64, base: f64) -> f64 {
    if mode == Stacking::None {
        baseline
    } else {
        base
    }
}

/// The box of `points`, or `None` for none.
fn points_box(points: &[(f64, f64)]) -> Option<Rect> {
    let first = points.first()?;
    let (lo_x, lo_y, hi_x, hi_y) = points
        .iter()
        .fold((first.0, first.1, first.0, first.1), |(a, b, c, d), p| {
            (a.min(p.0), b.min(p.1), c.max(p.0), d.max(p.1))
        });
    Some(Rect::new(lo_x, lo_y, hi_x - lo_x, hi_y - lo_y))
}

impl Chart<'_, '_> {
    /// The stroke of an area's outline, or a filled radar's: the line `a:ln` states, or none.
    ///
    /// Measured in PowerPoint 16.113.2's PDF export on area series: one whose `c:spPr`
    /// states no `a:ln`, or an `a:ln` holding `a:noFill`, or one stating only a width, was
    /// filled and not stroked; one stating a colour was stroked in it, at its width (6 and
    /// 12 pt) or at 0.75 pt where it states none. A glow runs from the stroke's outer edge:
    /// 10 pt of glow reached 10.2 pt past the fill with no line, 13.1 pt with a 6 pt line
    /// and 16.2 pt with a 12 pt one.
    pub(crate) fn area_stroke(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        if self.line_hidden(series) {
            return Ok(None);
        }
        let pattern = self.line_pattern(series)?;
        let Some(color) = self
            .line_color(series)?
            .or_else(|| pattern.as_ref().map(|_| series.color))
        else {
            return Ok(None);
        };
        let width = self
            .line_width(series)
            .unwrap_or_else(|| pt_px(AREA_UNSTATED_LINE_PT));
        let mut line = plain_line(color, width);
        if let Some(pattern) = pattern {
            line.fill = pattern;
        }
        Ok(Some(line))
    }
}

/// [`area_chart`] drawing the part of the plot `parts` names.
#[allow(clippy::too_many_lines)]
pub(crate) fn area_parts(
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
    let (x, y, w, h) = plot_rect;
    let Some(plot) = plot_scale(chart, cat_count, h, false)? else {
        return Ok(Vec::new());
    };
    let scale = &plot.scale;
    let mut out = Vec::new();
    // The gridlines lie under the areas and the axis lines and tick marks over them: the PDF
    // PowerPoint 16.113.4 for Mac saved of an area chart and a stacked one drew the
    // gridlines, then the areas, then the axis lines and tick marks
    // (`testing/powerpoint-probes/chart-plot-area`, `axis-order`), and the data labels over
    // the axis lines (`label-order`: an area, a stacked area and a `midCat` area chart).
    let mut over = Vec::new();
    if parts.grid {
        out.extend(upright_grid(chart, &plot, plot_rect, cat_count)?);
    }
    if parts.marks {
        over.extend(sided_axis_lines(chart, &plot, plot_rect, cat_count)?);
    }
    // A category axis running `maxMin` runs the same positions from the right, as the line
    // chart does.
    let (x, w) = if category_reversed(chart) {
        (x + w, -w)
    } else {
        (x, w)
    };
    // An area's points sit where a line's do: in the middle of each category under
    // `c:crossBetween val="between"`, on the ticks under `midCat`. PowerPoint for Mac
    // 16.113 drew a four-category area chart stating `between` from the first eighth of its
    // plot to the seventh (177.30 to 797.61 pt in a plot from 73.92 to 901.00), and one
    // stating `midCat` from edge to edge.
    let cats = CategorySlots::of(chart, w, cat_count);
    let axis_labels = || {
        let middle = |c: usize| x + cats.middle(c);
        upright_axis_labels(chart, &plot, plot_rect, (cat_count, cats.size), middle)
    };
    if !parts.series && !parts.labels {
        out.extend(over);
        if parts.axis_labels {
            out.extend(axis_labels()?);
        }
        return Ok(out);
    }
    let baseline = y + h - baseline_ratio(scale, chart.category_axis.as_ref()) * h;
    // Category `n` is x = n, counted from 1.
    let first = x + cats.middle(chart.empty.before);
    let along_categories = |number: f64| first + (number - 1.0) * cats.size;
    // What is drawn over every area.
    let (mut points, mut errors, mut words) = (Vec::new(), Vec::new(), Vec::new());
    for (s_idx, s) in chart.series.iter().enumerate() {
        let values = held(&s.values);
        let labels = resolve_series_data_labels(chart, s);
        let mut tops: Vec<(f64, f64)> = Vec::new();
        let mut bases: Vec<(f64, f64)> = Vec::new();
        // Each point's index and value, for its label.
        let mut marks: Vec<(usize, f64)> = Vec::new();
        let mut places = vec![None; values.len()];
        for (i, slot) in values.iter().enumerate() {
            let Some(value) = *slot else {
                continue;
            };
            let (base_v, top_v) = plot.segment(s_idx, i, value);
            let px = point_x(
                x + cats.middle(slot_of(i)),
                slot_of(i),
                chart.empty.ends(cat_count),
                (x, w),
            );
            tops.push((px, y + h - scale.ratio(top_v) * h));
            bases.push((px, y + h - scale.ratio(base_v) * h));
            marks.push((i, value));
            places[i] = tops.last().copied();
        }
        let up = |value: f64| y + h - scale.ratio(value) * h;
        let ends_up = |value: f64| y + h - scale.place(value) * h;
        let axis = ErrorAxis {
            at: &|i, value| plot.segment(s_idx, i, value).1,
            unit: &|i| plot.unit(i),
            ..ErrorAxis::of(false, &s.values, &ends_up)
        };
        let numbers = numbers_along(chart, s_idx, &category_of);
        let along = ErrorAxis::beside(true, &numbers, &along_categories);
        let bars = error_bars(chart, (s_idx, s), &places, [&axis, &along], plot_rect)?;
        errors.extend(bars);
        points.push(places);
        let (Some(first_top), Some(last_top), Some(first_base), Some(last_base)) =
            (tops.first(), tops.last(), bases.first(), bases.last())
        else {
            continue;
        };
        let (first_top, last_top, first_base, last_base) =
            (*first_top, *last_top, *first_base, *last_base);
        // An area's label stands in the middle of its band at each point: from the area's
        // edge to the axis for an area alone and the lowest of a stack, and from the one below
        // it for the others (`chart-text.pptx` slide 11; PowerPoint 16.114 where the axis
        // starts over zero, `testing/powerpoint-probes/chart-drawing`, `layers`).
        let foot = |base: f64| {
            if s_idx == 0 {
                baseline
            } else {
                baseline_or(plot.mode, baseline, base)
            }
        };
        for (k, (i, value)) in marks.iter().enumerate() {
            if hidden_over_max(
                chart,
                scale,
                (y + h - f64::midpoint(tops[k].1, bases[k].1)) / h,
            ) {
                continue;
            }
            let label = category_label(
                chart,
                labels.as_ref(),
                s,
                *i,
                *value,
                Host::Band {
                    x: tops[k].0,
                    top: tops[k].1,
                    bottom: foot(bases[k].1),
                },
                frame,
            )?;
            words.extend(chart.env.mark(s_idx, Some(*i), "l", label)?);
        }
        let mut to_px = |number: f64, value: f64| (along_categories(number), up(value));
        let fitted = category_points(&s.values, &category_of);
        let boxes = (frame, plot_rect);
        let trends = trendlines(chart, &s.trendlines, &fitted, boxes, &mut to_px)?;
        words.extend(chart.env.mark(s_idx, None, "t", trends)?);
        // An area fills at its colour's own alpha: PowerPoint 16.113 for Mac painted
        // opaque series colours opaque, each area hiding the one behind it.
        let fill = chart.series_fill(s, s.color)?;
        let stroke = chart.area_stroke(s)?;
        let mut outline_points = tops.clone();
        if plot.mode == Stacking::None {
            outline_points.push((last_top.0, baseline));
            outline_points.push((first_top.0, baseline));
        } else {
            // A stacked band closes along the series below it rather than along the axis,
            // so its lower edge retraces those points.
            outline_points.extend(bases.iter().rev().copied());
        }
        let area: Vec<Item> = match polygon(&outline_points)? {
            Some(path) => chart
                .env
                .path_item(path, Some(&fill), stroke.as_ref())?
                .into_iter()
                .collect(),
            None => Vec::new(),
        };
        // The series' own shadow and glow go under its area, over the areas drawn before
        // it: PowerPoint 16.113.2 drew the second series' red glow over the first series' area along
        // their border.
        let mut under = Vec::new();
        // A shadow that scales or skews is a copy of the whole area on the box of its
        // outline: PowerPoint 16.113.2 drew one flattened at `bl` and leaning right from the
        // area's foot, and none of a flipped one at `b`, which stands below the plot.
        let outline: Vec<(f64, f64)> = tops
            .iter()
            .chain(bases.iter())
            .copied()
            .chain([
                (first_top.0, baseline_or(plot.mode, baseline, first_base.1)),
                (last_top.0, baseline_or(plot.mode, baseline, last_base.1)),
            ])
            .collect();
        if let Some(rect) = points_box(&outline) {
            under.extend(chart.series_shadow_copies(
                s,
                &[ShadowPiece {
                    body: area.clone(),
                    rect,
                }],
            )?);
        }
        under.extend(chart.series_under_layer(s, &area)?);
        if !parts.series {
            continue;
        }
        under.extend(area);
        out.extend(
            chart
                .env
                .mark(s_idx, None, "", within(under, series_box(plot_rect))?)?,
        );
    }
    if parts.series {
        if let Some(lines) = &chart.drop_lines {
            let (color, px) = (unstated_line_color(chart), unstated_line_px(chart));
            let lines = drop_lines(chart, lines, &points, baseline, color, px)?;
            out.extend(within(lines, series_box(plot_rect))?);
        }
        out.extend(errors);
    }
    out.extend(over);
    if parts.labels {
        out.extend(words);
    }
    if parts.axis_labels {
        out.extend(axis_labels()?);
    }
    Ok(out)
}
