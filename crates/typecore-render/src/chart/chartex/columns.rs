//! The extended charts drawn as columns or bars: waterfall, histogram and Pareto, and
//! funnel.

use std::collections::{BTreeSet, HashMap};

use typecore_draw::{Item, PathBuilder};
use typecore_model::chartex::{
    BinRange, ChartExDataLabels, ChartExSeries, DataLabelPosition, SeriesLayout, bins,
};
use typecore_model::schema::a;
use typecore_text::drawn::label::Anchor;

use super::MAX_BARS;
use super::axes::{Axes, gap_width};
use super::look::{
    Area, LABEL_PT, LINE_PX, LegendEntry, Look, PX_PER_PT, centred_baseline, line_height,
};
use crate::chart::common::value_text;
use crate::chart::paint::plain_line;
use crate::error::RenderError;
use crate::spec::FillSpec;
use crate::spec::{line::Cap, line::Join};

/// A waterfall's connector lines and a Pareto line: 2.25 pt.
const HEAVY_LINE_PX: f64 = 2.25 * PX_PER_PT;

/// The label of a histogram bin, its bounds as general numbers write them.
pub(super) fn bin_label(range: &BinRange) -> String {
    let bound = |v: f64| value_text((v * 1e9).round() / 1e9, None);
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

/// A bar a label is placed against: its centre and sides, and the y of the value it starts
/// from and the value it ends at, px.
#[derive(Clone, Copy)]
struct Bar {
    x: f64,
    left: f64,
    right: f64,
    start: f64,
    end: f64,
}

/// A label's box 1.05 pt lower than `inBase` puts it: `b` on a column chart
/// (`chartex-drawing`, `labels`).
const BELOW_BASE: f64 = 1.05 * PX_PER_PT;

/// The labels a series shows values in, where it shows them.
pub(super) fn shown_labels<'d, 's>(
    series: &'d ChartExSeries<'s>,
) -> Option<&'d ChartExDataLabels<'s>> {
    series
        .data_labels
        .as_ref()
        .filter(|labels| labels.shows_values())
}

/// The number format of point `index`'s label: the point's own label's `cx:numFmt`, else
/// the series' labels', else the points' format code `points`. PowerPoint 16.114 for Mac
/// wrote a column's value 10 as `10.00` and a box and whisker chart's statistics and
/// outliers as `41.00`, `21.50` under labels stating `0.00`
/// (`testing/powerpoint-probes/unprobed-rows`, `chartex` slides 5 and 6).
pub(super) fn label_code<'a>(
    labels: &'a ChartExDataLabels<'_>,
    index: Option<usize>,
    points: Option<&'a str>,
) -> Option<&'a str> {
    index
        .and_then(|i| labels.points.get(&i))
        .and_then(|p| p.format_code.as_deref())
        .or(labels.format.format_code.as_deref())
        .or(points)
}

/// The text of point `index`'s label showing `value`: the series' `name` and the value, joined
/// by the labels' separator (", " unless stated), where the point's labels show the series'
/// name (`cx:visibility@seriesName`). PowerPoint 16.114 for Mac wrote `Series, 10` on a column
/// under `seriesName="1"` and `10` under `"0"` (`testing/powerpoint-probes/chart-3d`,
/// `g0-chartex` slides 1 and 2).
pub(super) fn label_text(
    labels: &ChartExDataLabels<'_>,
    index: usize,
    name: &str,
    value: String,
) -> String {
    let own = labels.points.get(&index);
    let shows_name = own
        .and_then(|p| p.visibility)
        .or(labels.format.visibility)
        .is_some_and(|v| v.series_name == Some(true));
    if !shows_name || name.is_empty() {
        return value;
    }
    let separator = own
        .and_then(|p| p.separator.as_deref())
        .or(labels.format.separator.as_deref())
        .unwrap_or(", ");
    format!("{name}{separator}{value}")
}

/// The look of the value labels a series shows, where it shows them.
fn value_labels<'s>(series: &ChartExSeries<'s>) -> Option<Option<&'s a::TextBody>> {
    let labels = series.data_labels.as_ref()?;
    labels
        .shows_values()
        .then_some(labels.format.text_properties)
}

impl Look<'_, '_, '_> {
    /// The value label of point `index` against `bar`, placed as its own `@pos` or its
    /// series' says, in the box its `cx:spPr` states (`chartex-drawing`, `labels` and
    /// `boxes`, on columns and a waterfall): `outEnd`, `t` and an unstated position stand
    /// past the bar's end; `inEnd` inside it at the end, `ctr` in its middle, `inBase`
    /// inside it at its start, and `b` 1.05 pt lower than that, all in `bg1`; `l` and `r`
    /// beside the bar, level with its middle; `bestFit` centred on the bar's end.
    fn bar_label(
        &self,
        labels: &ChartExDataLabels<'_>,
        index: usize,
        text: &str,
        bar: Bar,
    ) -> Result<Vec<Item>, RenderError> {
        if labels.hidden.contains(&index) || self.env.words_spent() {
            return Ok(Vec::new());
        }
        let own = labels.points.get(&index);
        let position = own
            .and_then(|p| p.position.clone())
            .or_else(|| labels.format.position.clone());
        let body = own
            .and_then(|p| p.text_properties)
            .or(labels.format.text_properties);
        let frame = own
            .map(|p| p.look)
            .filter(|l| l.fill.is_some() || l.line.is_some())
            .unwrap_or(labels.format.look);
        let inside = matches!(
            position,
            Some(
                DataLabelPosition::InEnd
                    | DataLabelPosition::Ctr
                    | DataLabelPosition::InBase
                    | DataLabelPosition::B
            )
        );
        let color = if inside {
            self.background()
        } else {
            self.label_color()
        };
        let look = self.text_look(body, LABEL_PT, color)?;
        let size = look.size_pt * PX_PER_PT;
        let (w, h) = (self.width(&look, text), line_height(size));
        // `rising`: the bar's end stands above its start.
        let rising = bar.end <= bar.start;
        let middle = f64::midpoint(bar.start, bar.end);
        let (left, top) = match position {
            Some(DataLabelPosition::InEnd) => {
                (bar.x - w / 2.0, if rising { bar.end } else { bar.end - h })
            }
            Some(DataLabelPosition::Ctr) => (bar.x - w / 2.0, middle - h / 2.0),
            Some(DataLabelPosition::InBase) => (
                bar.x - w / 2.0,
                if rising { bar.start - h } else { bar.start },
            ),
            Some(DataLabelPosition::B) => (
                bar.x - w / 2.0,
                if rising { bar.start - h } else { bar.start } + BELOW_BASE,
            ),
            Some(DataLabelPosition::L) => (bar.left - w, middle - h / 2.0),
            Some(DataLabelPosition::R) => (bar.right, middle - h / 2.0),
            Some(DataLabelPosition::BestFit) => (bar.x - w / 2.0, bar.end - h / 2.0),
            Some(
                DataLabelPosition::OutEnd | DataLabelPosition::T | DataLabelPosition::Unknown(_),
            )
            | None => (bar.x - w / 2.0, if rising { bar.end - h } else { bar.end }),
        };
        self.data_label(&frame, &look, text, (left, top, w, h))
    }

    /// A waterfall: each point a bar floating from the running total, the subtotal points
    /// bars from zero.
    ///
    /// Increases draw in `accent1`, decreases in `accent2` and subtotals in `accent3`,
    /// every bar outlined in `bg1`; connector lines in `tx1` at 2.25 pt run from each bar's
    /// end to the next bar at the running total, and labels at `outEnd` sit against the
    /// bar's far end, above an increase and below a decrease (`sales-dashboard#1`,
    /// `chartex#1`-`#3`).
    pub fn waterfall(&self, area: &mut Area) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        let Some(series) = self.data.series_of(&SeriesLayout::Waterfall) else {
            return Ok(out);
        };
        let points = &series.points;
        let subtotals: BTreeSet<usize> =
            series.layout_properties.subtotals.iter().copied().collect();
        let kinds = [
            ("Increase", self.accent(0)),
            ("Decrease", self.accent(1)),
            ("Total", self.accent(2)),
        ];
        let entries: Vec<LegendEntry> = kinds
            .iter()
            .map(|(text, color)| LegendEntry {
                fill: FillSpec::Solid(*color),
                text: (*text).to_owned(),
            })
            .collect();
        out.extend(self.legend(area, &entries)?);
        // (start, end, kind) of each bar: kind 0 increase, 1 decrease, 2 total. A point past
        // `MAX_BARS` is not drawn.
        let mut running = 0.0;
        let mut bars = Vec::with_capacity(points.len().min(MAX_BARS));
        for i in 0..points.len().min(MAX_BARS) {
            let v = points.value(i).unwrap_or(0.0);
            if subtotals.contains(&i) {
                bars.push((0.0, v, 2usize));
                running = v;
            } else {
                bars.push((running, running + v, usize::from(v < 0.0)));
                running += v;
            }
        }
        let data_min = bars.iter().map(|b| b.0.min(b.1)).fold(0.0, f64::min);
        let data_max = bars.iter().map(|b| b.0.max(b.1)).fold(0.0, f64::max);
        let axes = Axes::of(self.data);
        let categories: Vec<String> = (0..bars.len())
            .map(|i| points.category(i).to_owned())
            .collect();
        let plot = self.column_plot(&axes, area, &categories, (data_min, data_max), &mut out)?;
        if bars.is_empty() {
            return Ok(out);
        }
        let band = plot.rect.w / bars.len() as f64;
        let width = band / (1.0 + gap_width(axes.category, 0.5));
        for (i, (start, end, kind)) in bars.iter().enumerate() {
            let x = plot.rect.x + band * i as f64 + (band - width) / 2.0;
            let (top, bottom) = (plot.y(start.max(*end)), plot.y(start.min(*end)));
            let look = series.look_of(i);
            let fill = self.fill_of(&look, kinds[*kind].1)?;
            let line = self.outline_of(&look)?;
            let bar = self.rect((x, top, width, bottom - top), &fill, line.as_ref())?;
            out.extend(self.env.mark(0, Some(i), "", bar.into_iter().collect())?);
        }
        if series.layout_properties.visibility.connector_lines != Some(false) {
            for (i, (_, end, _)) in bars.iter().enumerate().take(bars.len() - 1) {
                let x1 = plot.rect.x + band * i as f64 + f64::midpoint(band, width);
                let x2 = x1 + band - width;
                let y = plot.y(*end);
                let connector = self.line(
                    (x1, y),
                    (x2, y),
                    self.text_color(),
                    HEAVY_LINE_PX,
                    Some(Cap::Round),
                )?;
                // A connector joins a bar to the next, which it is shown with.
                out.extend(
                    self.env
                        .mark(0, Some(i + 1), "c", connector.into_iter().collect())?,
                );
            }
        }
        out.extend(self.axis_lines(&plot, &axes)?);
        if let Some(labels) = shown_labels(series) {
            for (i, (start, end, _)) in bars.iter().enumerate() {
                let Some(value) = points.value(i) else {
                    continue;
                };
                let left = plot.rect.x + band * i as f64 + (band - width) / 2.0;
                let bar = Bar {
                    x: plot.rect.x + band * (i as f64 + 0.5),
                    left,
                    right: left + width,
                    start: plot.y(*start),
                    end: plot.y(*end),
                };
                let code = label_code(labels, Some(i), points.format_code.as_deref());
                let text = label_text(labels, i, &series.name, plot.scale.text(value, code));
                let label = self.bar_label(labels, i, &text, bar)?;
                out.extend(
                    self.env
                        .mark(0, Some(i), "l", label.into_iter().collect())?,
                );
            }
        }
        Ok(out)
    }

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
            let mut sums: Vec<(String, f64)> = Vec::new();
            let mut position: HashMap<&str, usize> = HashMap::new();
            for i in 0..points.len() {
                let category = points.category(i);
                let v = points.value(i).unwrap_or(0.0);
                match position.get(category) {
                    Some(&at) => {
                        if let Some((_, sum)) = sums.get_mut(at) {
                            *sum += v;
                        }
                    }
                    None => {
                        position.insert(category, sums.len());
                        sums.push((category.to_owned(), v));
                    }
                }
            }
            sums
        } else if let Some(binning) = props.binning.as_ref() {
            let values: Vec<f64> = points.values.iter().flatten().copied().collect();
            bins(&values, binning)
                .into_iter()
                .map(|b| (bin_label(&b.range), b.count))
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
        let mut axes = Axes::of(self.data);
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
                let value = plot.scale.text(*value, label_code(labels, Some(i), None));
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
        self.env.path_item(path.finish()?, None, Some(&stroke))
    }

    /// A funnel: one centred bar per category, as wide against the widest as its value, the
    /// categories right-aligned left of a vertical axis line and the values centred in the
    /// bars in `bg1`.
    ///
    /// Measured on `sales-dashboard#1`: bands share the plot's height and a bar is the band
    /// over `1 + gapWidth` tall; category labels end 8.9 px left of the axis line; the plot
    /// ends 6.1 px under the title and 8.8 px above the frame's bottom.
    pub fn funnel(&self, area: &mut Area) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        let Some(series) = self.data.series_of(&SeriesLayout::Funnel) else {
            return Ok(out);
        };
        let automatic = self.accent(series.format_index.map_or(0, |i| i as usize));
        let entries = vec![LegendEntry {
            fill: self.fill_of(&series.look, automatic)?,
            text: series.name.clone(),
        }];
        out.extend(self.legend(area, &entries)?);
        let points = &series.points;
        let axes = Axes::of(self.data);
        let cat_look = self.label_look(axes.category.and_then(|a| a.text_properties))?;
        let cat_size = cat_look.size_pt * PX_PER_PT;
        let mut rect = *area;
        rect.cut_top(1.6);
        rect.cut_bottom(1.4);
        // A stage past `MAX_BARS` is not drawn.
        let n = points.len().min(MAX_BARS);
        let show_categories = axes.category.is_some_and(|a| a.shows_labels());
        if show_categories {
            let widest = (0..n)
                .map(|i| self.width(&cat_look, points.category(i)))
                .fold(0.0, f64::max);
            rect.cut_left(widest + 8.9);
        }
        if n == 0 {
            return Ok(out);
        }
        let max = (0..n)
            .filter_map(|i| points.value(i))
            .map(f64::abs)
            .fold(0.0, f64::max);
        let band = rect.h / n as f64;
        let height = band / (1.0 + gap_width(axes.category, 0.06));
        let center = rect.x + rect.w / 2.0;
        let labels = value_labels(series)
            .map(|body| self.text_look(body, LABEL_PT, self.background()))
            .transpose()?;
        for i in 0..n {
            let value = points.value(i).unwrap_or(0.0);
            let width = if max > 0.0 {
                value.abs() / max * rect.w
            } else {
                0.0
            };
            let y = rect.y + band * i as f64 + (band - height) / 2.0;
            let look = series.look_of(i);
            let fill = self.fill_of(&look, automatic)?;
            let line = self.outline_of(&look)?;
            let stage = self.rect(
                (center - width / 2.0, y, width, height),
                &fill,
                line.as_ref(),
            )?;
            out.extend(self.env.mark(0, Some(i), "", stage.into_iter().collect())?);
            let mid = rect.y + band * (i as f64 + 0.5);
            if show_categories {
                out.extend(self.text(
                    &cat_look,
                    points.category(i),
                    (rect.x - 8.9, centred_baseline(mid, cat_size)),
                    Anchor::End,
                )?);
            }
            if let Some(look) = &labels {
                let size = look.size_pt * PX_PER_PT;
                let code = series
                    .data_labels
                    .as_ref()
                    .and_then(|l| label_code(l, Some(i), points.format_code.as_deref()));
                let text = value_text(value, code.or(points.format_code.as_deref()));
                let label = self.text(
                    look,
                    &text,
                    (center, centred_baseline(mid, size)),
                    Anchor::Middle,
                )?;
                out.extend(
                    self.env
                        .mark(0, Some(i), "l", label.into_iter().collect())?,
                );
            }
        }
        if show_categories {
            out.extend(self.line(
                (rect.x, rect.y),
                (rect.x, rect.bottom()),
                self.line_color(),
                LINE_PX,
                None,
            )?);
        }
        Ok(out)
    }
}
