//! A histogram, whose columns are bins or aggregated categories, and the cumulative line of a Pareto chart over it.

use std::collections::HashMap;

use typecore_draw::{Item, PathBuilder};
use typecore_model::chartex::{BinRange, ChartExSeries, SeriesLayout, SeriesPoints, bins};

use super::MAX_BARS;
use super::axes::{Axes, gap_width};
use super::columns::{Bar, HEAVY_LINE_PX, label_code, label_text, shown_labels};
use super::look::{Area, LegendEntry, Look};
use crate::chart::common::numbers::Numbers;
use crate::chart::paint::plain_line;
use crate::error::RenderError;
use crate::spec::FillSpec;
use crate::spec::{line::Cap, line::Join};

/// The label of a histogram bin, its bounds written by the number format `code`: that of the category axis, else that of
/// the cells (PowerPoint 16.114 for Mac, `testing/powerpoint-probes/number-formats`, `extended`).
pub(super) fn bin_label(range: &BinRange, numbers: &Numbers, code: Option<&str>) -> String {
    let bound = |v: f64| numbers.text(v, code);
    match *range {
        BinRange::Below {
            bound: b,
            inclusive,
        } => {
            format!("{}{}", if inclusive { "\u{2264}" } else { "<" }, bound(b))
        }
        BinRange::Between {
            from,
            to,
            from_closed,
            to_closed,
        } => format!(
            "{}{}, {}{}",
            if from_closed { "[" } else { "(" },
            bound(from),
            bound(to),
            if to_closed { "]" } else { ")" }
        ),
        BinRange::Above {
            bound: b,
            inclusive,
        } => {
            format!("{}{}", if inclusive { "\u{2265}" } else { ">" }, bound(b))
        }
    }
}

/// The categories of `points` in the order they first name them, each with the sum of its values. One whose sum is below zero
/// is left out: of four categories of 1234.567, -5, 0 and 2500 PowerPoint 16.114 for Mac drew the names and the columns of
/// three (`testing/powerpoint-probes/number-formats`, `extended`).
fn aggregated(points: &SeriesPoints) -> Vec<(String, f64)> {
    let mut sums: Vec<(String, f64)> = Vec::new();
    let mut position: HashMap<&str, usize> = HashMap::new();
    for i in 0..points.len() {
        let category = points.category(i);
        let value = points.value(i).unwrap_or(0.0);
        let at = *position.entry(category).or_insert_with(|| {
            sums.push((category.to_owned(), 0.0));
            sums.len() - 1
        });
        sums[at].1 += value;
    }
    sums.retain(|(_, sum)| *sum >= 0.0);
    sums
}

impl Look<'_, '_, '_> {
    /// A histogram, and a Pareto chart where a `paretoLine` series is beside the columns:
    /// bins (or aggregated categories, in the order the points first name them) drawn as
    /// touching columns in `accent1`, and the cumulative percentage as a `tx1` line
    /// 2.25 pt wide from the first column's centre against a 0-100 % axis on the right
    /// (`chartex-pareto` slides 1-3; a Pareto chart's columns run largest first).
    pub fn histogram(&self, area: &mut Area) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        let pareto = self.data.series_of(&SeriesLayout::ParetoLine);
        // A Pareto line's columns are the series its `@ownerIdx` names, the index of a series
        // of the plot area in source order ([MS-ODRAWXML] CT_Series: "the index of the series
        // that owns this series"), where that
        // series is columns; else the first column series.
        let owner = pareto
            .and_then(|line| line.owner_index)
            .and_then(|i| self.data.series.get(i as usize))
            .filter(|s| s.layout == SeriesLayout::ClusteredColumn);
        let Some(series) = owner.or_else(|| self.data.series_of(&SeriesLayout::ClusteredColumn))
        else {
            return Ok(out);
        };
        let points = &series.points;
        let props = &series.layout_properties;
        let mut columns: Vec<(String, f64)> = if props.aggregation {
            aggregated(points)
        } else if let Some(binning) = props.binning.as_ref() {
            let values: Vec<f64> = points.values.iter().flatten().copied().collect();
            let code = Axes::of(self.data)
                .category
                .and_then(|axis| axis.format_code.as_deref())
                .or(points.format_code.as_deref());
            bins(&values, binning)
                .into_iter()
                .map(|b| (bin_label(&b.range, &self.env.numbers, code), b.count))
                .collect()
        } else {
            (0..points.len())
                .map(|i| {
                    (
                        points.category(i).to_owned(),
                        points.value(i).unwrap_or(0.0),
                    )
                })
                .collect()
        };
        if pareto.is_some() {
            // A Pareto chart orders its columns from the largest down.
            columns.sort_by(|a, b| b.1.total_cmp(&a.1));
        }
        // The cumulative line is over every column; the drawing of those past `MAX_BARS`
        // is what is left out.
        let total: f64 = columns.iter().map(|c| c.1.max(0.0)).sum();
        columns.truncate(MAX_BARS);
        let automatic = self.accent(series.format_index.map_or(0, |i| i as usize));
        let mut entries = vec![LegendEntry {
            fill: FillSpec::Solid(automatic),
            text: series.name.clone(),
        }];
        // A Pareto line names nothing unless it states a name, and an entry with no name is
        // not drawn (`chartex-pareto` slide 2: one entry).
        if let Some(line) = pareto.filter(|line| !line.name.is_empty()) {
            entries.push(LegendEntry {
                fill: FillSpec::Solid(self.text_color()),
                text: line.name.clone(),
            });
        }
        out.extend(self.legend(area, &entries)?);
        let counts = props.binning.is_some() && !props.aggregation;
        let mut axes = Axes {
            cells: points.format_code.as_deref().filter(|_| !counts),
            ..Axes::of(self.data)
        };
        if pareto.is_none() {
            axes.percent = None;
        }
        let categories: Vec<String> = columns.iter().map(|c| c.0.clone()).collect();
        let data_max = columns.iter().map(|c| c.1).fold(0.0, f64::max);
        let data_min = columns.iter().map(|c| c.1).fold(0.0, f64::min);
        let plot = self.column_plot(&axes, area, &categories, (data_min, data_max), &mut out)?;
        if columns.is_empty() {
            return Ok(out);
        }
        let band = plot.rect.w / columns.len() as f64;
        let width = band / (1.0 + gap_width(axes.category, 0.0));
        let fill = self.fill_of(&series.look, automatic)?;
        let line = self.outline_of(&series.look)?;
        for (i, (_, value)) in columns.iter().enumerate() {
            let x = plot.rect.x + band * i as f64 + (band - width) / 2.0;
            let (top, bottom) = (plot.y(value.max(0.0)), plot.y(value.min(0.0)));
            let column = self.rect((x, top, width, bottom - top), &fill, line.as_ref())?;
            out.extend(
                self.env
                    .mark(0, Some(i), "", column.into_iter().collect())?,
            );
        }
        out.extend(self.axis_lines(&plot, &axes)?);
        if let Some(pareto) = pareto
            && total > 0.0
        {
            let line = self.pareto_line(pareto, &plot.rect, band, &columns, total)?;
            out.extend(self.env.mark(1, None, "", line.into_iter().collect())?);
        }
        if let Some(labels) = shown_labels(series) {
            for (i, (_, value)) in columns.iter().enumerate() {
                let left = plot.rect.x + band * i as f64 + (band - width) / 2.0;
                let bar = Bar {
                    x: plot.rect.x + band * (i as f64 + 0.5),
                    left,
                    right: left + width,
                    start: plot.y(0.0_f64.clamp(plot.lo, plot.hi)),
                    end: plot.y(*value),
                };
                let code = label_code(labels, Some(i), axes.cells);
                let value = plot.scale.text(&self.env.numbers, *value, code);
                let text = label_text(labels, i, &series.name, value);
                let label = self.bar_label(labels, i, &text, bar)?;
                out.extend(
                    self.env
                        .mark(0, Some(i), "l", label.into_iter().collect())?,
                );
            }
        }
        Ok(out)
    }

    /// The cumulative percentage of `columns` over `total`, through each column's centre.
    fn pareto_line(
        &self,
        line: &ChartExSeries<'_>,
        rect: &Area,
        band: f64,
        columns: &[(String, f64)],
        total: f64,
    ) -> Result<Option<Item>, RenderError> {
        let mut path = PathBuilder::new();
        let mut cumulative = 0.0;
        for (i, (_, value)) in columns.iter().enumerate() {
            cumulative += value.max(0.0);
            let x = rect.x + band * (i as f64 + 0.5);
            let y = rect.bottom() - cumulative / total * rect.h;
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        let color = match self.fill_of(&line.look, self.text_color())? {
            FillSpec::Solid(c) => c,
            _ => self.text_color(),
        };
        let mut stroke = plain_line(color, HEAVY_LINE_PX);
        stroke.cap = Some(Cap::Round);
        stroke.join = Some(Join::Round);
        self.path(path.finish()?, None, Some(&stroke))
    }
}
