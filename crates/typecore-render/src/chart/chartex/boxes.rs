//! Box and whisker charts.

use std::collections::{HashMap, HashSet};

use typecore_draw::{Item, PathBuilder};
use typecore_model::chartex::{ChartExSeries, QuartileMethod, SeriesLayout, quartile};

use super::axes::{Axes, gap_width};
use super::box_labels::{MEAN_HALF, MEAN_REACH, Mark, MarkKind};
use super::columns::shown_labels;
use super::look::{Area, LINE_PX, LegendEntry, Look};
use super::{MAX_BARS, MAX_DOTS, MAX_LABELS, MAX_SERIES};
use crate::chart::paint::{plain_line, polyline};
use crate::error::RenderError;
use crate::spec::FillSpec;

/// A point's dot: 3 pt (4 px) across. PowerPoint 16.114 for Mac drew it 2.88 or 3.12 pt
/// across on its 0.24 pt grid, alike in a frame half the size and under a 3 pt series line
/// (`testing/powerpoint-probes/unprobed-rows`, `chartex` slides 3, 7 to 9).
pub(super) const DOT_RADIUS: f64 = 2.0;

/// One box: its category's sorted values and the statistics drawn from them.
struct Stats {
    q1: f64,
    median: f64,
    q3: f64,
    /// The furthest values within 1.5 interquartile ranges of the box.
    low: f64,
    high: f64,
    fences: (f64, f64),
    mean: f64,
}

impl Stats {
    fn of(sorted: &[f64], method: &QuartileMethod) -> Option<Self> {
        let q1 = quartile(sorted, 0.25, method)?;
        let median = quartile(sorted, 0.5, method)?;
        let q3 = quartile(sorted, 0.75, method)?;
        let iqr = q3 - q1;
        let fences = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
        Some(Self {
            q1,
            median,
            q3,
            low: sorted
                .iter()
                .copied()
                .find(|x| *x >= fences.0)
                .unwrap_or(q1),
            high: sorted
                .iter()
                .rev()
                .copied()
                .find(|x| *x <= fences.1)
                .unwrap_or(q3),
            fences,
            mean: sorted.iter().sum::<f64>() / sorted.len() as f64,
        })
    }
}

impl Look<'_, '_, '_> {
    /// Box and whisker: per category and series, a box from the first to the third
    /// quartile split at the median, whiskers to the furthest values within 1.5
    /// interquartile ranges, outliers as dots, the mean as an X and optionally a line
    /// through the means.
    ///
    /// Measured on `sales-dashboard#1`: the box is the category band over `1 + gapWidth`
    /// wide, filled `accent1`; whiskers, caps, median and the mean's X are `bg1` lines
    /// 0.75 pt; a cap is 0.3 of the box wide, the X 8 px across, a dot 4 px across in
    /// the series colour. Where the series shows data labels, each statistic and
    /// each outlier is labelled (`box_labels`).
    pub fn box_whisker(&self, area: &mut Area) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        let series: Vec<&ChartExSeries<'_>> = self
            .data
            .series
            .iter()
            .filter(|s| s.layout == SeriesLayout::BoxWhisker && !s.hidden)
            .take(MAX_SERIES)
            .collect();
        let fills = series
            .iter()
            .enumerate()
            .map(|(i, s)| {
                self.fill_of(
                    &s.look,
                    self.accent(s.format_index.map_or(i, |f| f as usize)),
                )
            })
            .collect::<Result<Vec<FillSpec>, _>>()?;
        let entries: Vec<LegendEntry> = series
            .iter()
            .zip(&fills)
            .map(|(s, fill)| LegendEntry {
                fill: fill.clone(),
                text: s.name.clone(),
            })
            .collect();
        out.extend(self.legend(area, &entries)?);
        // Categories in the order they first appear across the series; a category past
        // `MAX_BARS` is not drawn.
        let mut categories: Vec<String> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for s in &series {
            for i in 0..s.points.len() {
                let c = s.points.category(i);
                if categories.len() < MAX_BARS && seen.insert(c) {
                    categories.push(c.to_owned());
                }
            }
        }
        // Each series' values by category, sorted, grouped in one pass.
        let grouped: Vec<HashMap<&str, Vec<f64>>> = series
            .iter()
            .map(|s| {
                let mut groups: HashMap<&str, Vec<f64>> = HashMap::new();
                for i in 0..s.points.len() {
                    if let Some(v) = s.points.value(i) {
                        groups.entry(s.points.category(i)).or_default().push(v);
                    }
                }
                for group in groups.values_mut() {
                    group.sort_by(f64::total_cmp);
                }
                groups
            })
            .collect();
        let all = series.iter().flat_map(|s| s.points.values.iter().flatten());
        let (mut data_min, mut data_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for v in all {
            data_min = data_min.min(*v);
            data_max = data_max.max(*v);
        }
        if !data_min.is_finite() {
            (data_min, data_max) = (0.0, 1.0);
        }
        let cells = series.first().and_then(|s| s.points.format_code.as_deref());
        let axes = Axes {
            cells,
            ..Axes::of(self.data)
        };
        let plot = self.column_plot(&axes, area, &categories, (data_min, data_max), &mut out)?;
        if categories.is_empty() || series.is_empty() {
            return Ok(out);
        }
        let band = plot.rect.w / categories.len() as f64;
        let cluster = band / (1.0 + gap_width(axes.category, 1.0));
        let box_w = cluster / series.len() as f64;
        let line = plain_line(self.background(), LINE_PX);
        let mut dots_left = MAX_DOTS;
        let mut labels_left = MAX_LABELS;
        // The marks each series labels, drawn over the rest once the plot is.
        let mut labelled: Vec<(&ChartExSeries<'_>, Vec<Mark>)> = Vec::new();
        for (si, ((s, groups), fill)) in series.iter().zip(&grouped).zip(&fills).enumerate() {
            let layout = &s.layout_properties;
            let visibility = layout.visibility;
            let method = layout
                .quartile_method
                .clone()
                .unwrap_or(QuartileMethod::Exclusive);
            let stroke = self.outline_of(&s.look)?;
            let labels = shown_labels(s).is_some();
            let mut marks: Vec<Mark> = Vec::new();
            let mut means = Vec::new();
            for (ci, category) in categories.iter().enumerate() {
                let Some(values) = groups.get(category.as_str()) else {
                    continue;
                };
                let Some(stats) = Stats::of(values, &method) else {
                    continue;
                };
                let mut drawn: Vec<Item> = Vec::new();
                let x = plot.rect.x + band * ci as f64 + (band - cluster) / 2.0 + box_w * si as f64;
                let cx = x + box_w / 2.0;
                let cap = box_w * 0.3;
                for (from, to) in [(stats.q1, stats.low), (stats.q3, stats.high)] {
                    let (y_to, y_from) = (plot.y(to), plot.y(from));
                    let mut whisker = PathBuilder::new();
                    whisker
                        .move_to(cx - cap / 2.0, y_to)
                        .line_to(cx + cap / 2.0, y_to)
                        .move_to(cx, y_to)
                        .line_to(cx, y_from);
                    drawn.extend(self.path(whisker.finish()?, None, Some(&line))?);
                }
                let (top, bottom) = (plot.y(stats.q3), plot.y(stats.q1));
                drawn.extend(self.rect((x, top, box_w, bottom - top), fill, stroke.as_ref())?);
                if labels {
                    for (value, width) in [
                        (stats.low, cap),
                        (stats.q1, box_w),
                        (stats.median, box_w),
                        (stats.q3, box_w),
                        (stats.high, cap),
                    ] {
                        if labels_left > 0 {
                            labels_left -= 1;
                            marks.push(Mark::line(value, (cx, plot.y(value)), width));
                        }
                    }
                }
                let my = plot.y(stats.median);
                drawn.extend(self.line(
                    (x, my),
                    (x + box_w, my),
                    self.background(),
                    LINE_PX,
                    None,
                )?);
                for value in values {
                    let outlier = *value < stats.fences.0 || *value > stats.fences.1;
                    let shown = if outlier {
                        visibility.outliers != Some(false)
                    } else {
                        visibility.nonoutliers == Some(true)
                    };
                    if !shown {
                        continue;
                    }
                    if dots_left == 0 {
                        break;
                    }
                    dots_left -= 1;
                    let at = (cx, plot.y(*value));
                    drawn.extend(self.dot(at, DOT_RADIUS, fill, Some(&line))?);
                    // Every dot drawn is labelled, an inner point's as an outlier's, but
                    // for an inner point at a whisker's end, whose value the whisker's
                    // label already shows: PowerPoint 16.114 for Mac labelled 13 of the
                    // 17 inner points of two boxes, all but the four at their whiskers'
                    // ends, and the one at a median twice
                    // (`testing/powerpoint-probes/unprobed-rows`, `chartex` slides 3 and 4).
                    let at_whisker = !outlier && (*value == stats.low || *value == stats.high);
                    if labels && !at_whisker && labels_left > 0 {
                        labels_left -= 1;
                        marks.push(Mark {
                            value: *value,
                            at,
                            reach: (DOT_RADIUS, DOT_RADIUS),
                            kind: MarkKind::Dot,
                        });
                    }
                }
                let mean_y = plot.y(stats.mean);
                means.push((cx, mean_y));
                if visibility.mean_marker != Some(false) {
                    let h = MEAN_HALF;
                    let mut x_mark = PathBuilder::new();
                    x_mark
                        .move_to(cx - h, mean_y - h)
                        .line_to(cx + h, mean_y + h)
                        .move_to(cx - h, mean_y + h)
                        .line_to(cx + h, mean_y - h);
                    drawn.extend(self.path(x_mark.finish()?, None, Some(&line))?);
                    if labels && labels_left > 0 {
                        labels_left -= 1;
                        marks.push(Mark {
                            value: stats.mean,
                            at: (cx, mean_y),
                            reach: MEAN_REACH,
                            kind: MarkKind::Statistic,
                        });
                    }
                }
                out.extend(self.env.mark(si, Some(ci), "", drawn)?);
            }
            if labels {
                labelled.push((*s, marks));
            }
            if visibility.mean_line == Some(true)
                && let Some(path) = polyline(&means)?
            {
                let color = match fill {
                    FillSpec::Solid(c) => *c,
                    _ => self.accent(si),
                };
                let mean = self.path(path, None, Some(&plain_line(color, LINE_PX)))?;
                out.extend(self.env.mark(si, None, "m", mean.into_iter().collect())?);
            }
        }
        out.extend(self.axis_lines(&plot, &axes)?);
        for (series, marks) in &labelled {
            out.extend(self.box_labels(series, marks, plot.scale)?);
        }
        Ok(out)
    }
}
