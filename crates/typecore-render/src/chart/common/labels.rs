//! Data labels: the settings in force at a point and the text they compose.

use std::sync::Arc;

use typecore_model::chart::{
    ChartData, ChartDataLabels, ChartSeries, ChartType, LabelField, LabelPosition, ManualLayout,
    NumberFormat, ShapeLook,
};
use typecore_model::schema::a;

use super::colors::text_body_text_with;
use super::values::value_text;
use crate::chart::context::Chart;
use crate::chart::scale::AxisScale;
use crate::chart::text::label_within;

/// Whether a point's label standing `ratio` of the way along its value axis is left out:
/// `c:showDLblsOverMax` off hides a label whose place on its point is past the axis's
/// maximum ([`label_anchor`]).
///
/// PowerPoint 16.114 for Mac drew the labels of columns of 30, 26 and 22 under a maximum of
/// 20 above the plot when the chart stated the flag on or left it out, and left exactly
/// those labels out under `val="0"`, a line's points alike. Of stacked columns under a
/// maximum of 30 labelled in their middles it left out the one segment whose middle stood
/// past 30 and kept two segments that reached past it from below their middles
/// (`testing/powerpoint-probes/chart-3d`, `flags`).
/// `ratio` is the label's place along `scale` as [`AxisScale::ratio`] measures it, so the
/// maximum is the far end of an axis running `minMax` and the near end of one running
/// `maxMin`.
pub(crate) fn hidden_over_max(chart: &ChartData<'_>, scale: &AxisScale, ratio: f64) -> bool {
    /// How far past the axis's end a label stands before it is over the maximum, as a share
    /// of the axis: a label at the maximum is kept.
    const PAST: f64 = 1e-9;
    let past = if scale.reverse {
        ratio < -PAST
    } else {
        ratio > 1.0 + PAST
    };
    chart.show_data_labels_over_max == Some(false) && past
}

/// The value at which a bar's label stands along its axis, the bar running from `base` to
/// `tip`: its middle under `ctr` (a stacked bar's default), its base under `inBase`, its
/// end otherwise.
pub(crate) fn label_anchor(
    position: Option<LabelPosition>,
    stacked: bool,
    base: f64,
    tip: f64,
) -> f64 {
    match position {
        Some(LabelPosition::InBase) => base,
        Some(LabelPosition::Ctr) => f64::midpoint(base, tip),
        None if stacked => f64::midpoint(base, tip),
        _ => tip,
    }
}

/// Chart-level and series-level data label settings merged, or `None` where neither side
/// states any.
pub(crate) fn resolve_series_data_labels<'e>(
    chart: &Chart<'_, 'e>,
    series: &ChartSeries<'e>,
) -> Option<ChartDataLabels<'e>> {
    if chart.data_labels.is_none() && series.data_labels.is_none() {
        return None;
    }
    let chart_lbl = chart.data_labels.clone().unwrap_or_default();
    let series_lbl = series.data_labels.clone().unwrap_or_default();
    // `c:delete val="1"` on the series is how a series turns off the labels the chart level
    // switched on.
    if series_lbl.delete == Some(true) {
        return None;
    }
    // `c:numFmt sourceLinked="1"` says the label follows the source cell, and the cached
    // `c:formatCode` on the series is that cell's own format.
    let stated_format = series_lbl.number_format.or(chart_lbl.number_format);
    let cached = || {
        series.value_format.as_ref().map(|code| NumberFormat {
            format_code: code.clone(),
            source_linked: Some(true),
        })
    };
    let number_format = match stated_format {
        Some(fmt) if fmt.source_linked == Some(true) => cached().or(Some(fmt)),
        Some(fmt) => Some(fmt),
        None => cached(),
    };
    Some(ChartDataLabels {
        show_value: series_lbl.show_value.or(chart_lbl.show_value),
        show_category_name: series_lbl
            .show_category_name
            .or(chart_lbl.show_category_name),
        show_series_name: series_lbl.show_series_name.or(chart_lbl.show_series_name),
        show_percent: series_lbl.show_percent.or(chart_lbl.show_percent),
        show_legend_key: series_lbl.show_legend_key.or(chart_lbl.show_legend_key),
        position: series_lbl.position.or(chart_lbl.position),
        // A pie's or doughnut's labels that state no separator put each part on a line of
        // its own: PowerPoint 16.113 for Mac drew "Alpha" over "24%" for a pie showing both
        // (`chart-text.pptx` slide 12).
        separator: series_lbl.separator.or(chart_lbl.separator).or_else(|| {
            matches!(chart.chart_type, ChartType::Pie | ChartType::Doughnut)
                .then(|| "\n".to_owned())
        }),
        show_bubble_size: series_lbl.show_bubble_size.or(chart_lbl.show_bubble_size),
        show_leader_lines: series_lbl.show_leader_lines.or(chart_lbl.show_leader_lines),
        leader_lines: series_lbl.leader_lines.or(chart_lbl.leader_lines),
        number_format,
        // `c:dLbl` normally sits under the series, and a chart-level one applies to every
        // series that states none of its own.
        per_point: if series_lbl.per_point.is_empty() {
            chart_lbl.per_point
        } else {
            series_lbl.per_point
        },
        // A series' `c:txPr` draws its labels, else the chart level's.
        text_properties: series_lbl.text_properties.or(chart_lbl.text_properties),
        look: ShapeLook {
            fill: series_lbl.look.fill.or(chart_lbl.look.fill),
            line: series_lbl.look.line.or(chart_lbl.look.line),
            ..ShapeLook::default()
        },
        delete: None,
        show_range: series_lbl.show_range.or(chart_lbl.show_range),
        fields: if series_lbl.fields.is_empty() {
            chart_lbl.fields
        } else {
            series_lbl.fields
        },
    })
}

/// What one point's label says and where it sits, after the `c:dLbl` naming the point has
/// overridden the series' settings.
#[derive(Debug, Clone)]
pub(crate) struct PointLabel<'e> {
    pub labels: ChartDataLabels<'e>,
    /// The rich text the document typed in place of the parts the label shows.
    pub body: Option<&'e a::TextBody>,
    /// The cached texts of the cell fields that text may name: the point's own
    /// `c15:dlblFieldTable`, then its series'.
    pub fields: [Arc<[LabelField]>; 2],
    /// The point's text from the series' label range, where the label shows it.
    pub range: Option<String>,
    /// The point's text in the series' label range: `None` where the series states no
    /// range, `Some(None)` where its cache leaves the point out.
    pub cell: Option<Option<String>>,
    /// Where the label was dragged to.
    pub layout: Option<ManualLayout>,
}

/// What a point's label may say: its value, its category, its series' name, its share of a
/// pie, its bubble's size and a scatter or bubble point's x value.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PointFacts<'a> {
    pub value: f64,
    pub category: Option<&'a str>,
    pub series_name: Option<&'a str>,
    pub percent: Option<f64>,
    pub bubble_size: Option<f64>,
    pub x: Option<f64>,
}

impl PointLabel<'_> {
    /// The label's text: its own rich text with its fields filled from `facts`, else the
    /// parts it shows; `None` when it shows nothing.
    ///
    /// PowerPoint 16.114 for Mac filled the fields of a point's own rich text from the chart
    /// rather than from the text they store (`testing/powerpoint-probes/undrawn-parts`,
    /// `labels-range` and `fields-*`): a field the label's `c15:dlblFieldTable` names with
    /// that table's cached text; `CELLRANGE` with the point's range text, with nothing where
    /// the range's cache leaves the point out and with `[CELLRANGE]` where the series states
    /// no range; `VALUE`, `SERIESNAME` and `CATEGORYNAME` with the value, the series name and
    /// the category, a scatter's or a bubble's category being its x value; `PERCENTAGE` with a
    /// slice's share, `BUBBLESIZE` with a bubble's size and `XVALUE` and `YVALUE` with a
    /// scatter's or a bubble's x and y; and a field the chart has no value for with its type
    /// in brackets (`[PERCENTAGE]` on a column, `[BUBBLESIZE]` on a column or a scatter).
    pub(crate) fn text(&self, facts: &PointFacts<'_>) -> Option<String> {
        let Some(body) = self.body else {
            let text = compose_point_label(
                Some(&self.labels),
                self.range.as_deref(),
                facts.value,
                facts.category,
                facts.series_name,
                facts.percent,
                facts.bubble_size,
            );
            return text.map(label_within);
        };
        let format_code = self
            .labels
            .number_format
            .as_ref()
            .map(|f| f.format_code.as_str());
        Some(text_body_text_with(body, |field: &a::TextField| {
            if let Some(found) = self
                .fields
                .iter()
                .flat_map(|fields| fields.iter())
                .find(|f| field.id.as_deref() == Some(f.id.as_str()))
            {
                return Some(found.text.clone());
            }
            let kind = field.type_.as_deref()?;
            let filled = match kind {
                "CELLRANGE" => self
                    .cell
                    .as_ref()
                    .map(|cell| cell.clone().unwrap_or_default()),
                "VALUE" => Some(value_text(facts.value, format_code)),
                "SERIESNAME" => facts.series_name.map(str::to_owned),
                "CATEGORYNAME" => facts
                    .category
                    .map(str::to_owned)
                    .or_else(|| facts.x.map(|x| value_text(x, None))),
                "PERCENTAGE" => facts.percent.map(percent_text),
                "BUBBLESIZE" => facts.bubble_size.map(|b| value_text(b, format_code)),
                "XVALUE" => facts.x.map(|x| value_text(x, None)),
                "YVALUE" => facts.x.map(|_| value_text(facts.value, format_code)),
                _ => return None,
            };
            Some(filled.unwrap_or_else(|| format!("[{kind}]")))
        }))
    }
}

/// The label of point `idx` of `series`, or `None` where it draws none: the series draws
/// none, or the point's own `c:dLbl c:delete val="1"` suppresses it.
///
/// A label following its source's format takes the point's own `@formatCode` where its
/// cache states one: PowerPoint 16.114 for Mac drew a point cached with `0.00%` as
/// `3000.00%` among labels in `General` (`testing/powerpoint-probes/not-drawn`,
/// `same-chart-point-format`).
///
/// A label stating `c15:showDataLabelsRange` shows the point's text from the series'
/// `c15:datalabelsRange` cache, and a point the cache leaves out shows none of it.
/// PowerPoint 16.114 for Mac drew the range text first, before the series name, the
/// category and the value and parted from them by the separator, and drew nothing for the
/// range of a series whose labels do not state the flag (`testing/powerpoint-probes/
/// undrawn-parts`, `labels-range`).
pub(crate) fn resolve_point_label<'e>(
    labels: Option<&ChartDataLabels<'e>>,
    series: &ChartSeries<'_>,
    idx: u32,
) -> Option<PointLabel<'e>> {
    let labels = labels?;
    let over = labels.point(idx);
    let mut merged = match over {
        None => merge_point_label(labels, &ChartDataLabels::default()),
        Some(over) if over.labels.delete == Some(true) => return None,
        Some(over) => merge_point_label(labels, &over.labels),
    };
    let own = series
        .point_formats
        .get(idx as usize)
        .and_then(Option::as_ref);
    if let (Some(format), Some(code)) = (merged.number_format.as_mut(), own)
        && format.source_linked == Some(true)
    {
        format.format_code.clone_from(code);
    }
    let cell = series
        .label_range
        .as_ref()
        .map(|range| range.get(idx as usize).cloned().flatten());
    let range = cell
        .clone()
        .flatten()
        .filter(|_| merged.show_range == Some(true));
    let own = over.map(|over| Arc::clone(&over.labels.fields));
    let fields = [own.unwrap_or_default(), Arc::clone(&labels.fields)];
    Some(PointLabel {
        labels: merged,
        body: over.and_then(|o| o.text),
        fields,
        range,
        cell,
        layout: over.and_then(|o| o.layout),
    })
}

impl Chart<'_, '_> {
    /// [`resolve_point_label`], or `None` once the page has no characters left to draw it with.
    pub(crate) fn point_label_of<'l>(
        &self,
        labels: Option<&ChartDataLabels<'l>>,
        series: &ChartSeries<'_>,
        idx: u32,
    ) -> Option<PointLabel<'l>> {
        let labels = labels?;
        if self.env.words_spent() {
            return None;
        }
        resolve_point_label(Some(labels), series, idx)
    }
}

/// The series' settings with those a point states, `o`, on top.
fn merge_point_label<'e>(
    base: &ChartDataLabels<'e>,
    o: &ChartDataLabels<'e>,
) -> ChartDataLabels<'e> {
    ChartDataLabels {
        show_value: o.show_value.or(base.show_value),
        show_category_name: o.show_category_name.or(base.show_category_name),
        show_series_name: o.show_series_name.or(base.show_series_name),
        show_percent: o.show_percent.or(base.show_percent),
        show_legend_key: o.show_legend_key.or(base.show_legend_key),
        position: o.position.or(base.position),
        separator: o.separator.clone().or_else(|| base.separator.clone()),
        show_bubble_size: o.show_bubble_size.or(base.show_bubble_size),
        show_leader_lines: o.show_leader_lines.or(base.show_leader_lines),
        leader_lines: o.leader_lines.or(base.leader_lines),
        number_format: o
            .number_format
            .clone()
            .or_else(|| base.number_format.clone()),
        text_properties: o.text_properties.or(base.text_properties),
        look: ShapeLook {
            fill: o.look.fill.or(base.look.fill),
            line: o.look.line.or(base.look.line),
            ..ShapeLook::default()
        },
        delete: None,
        show_range: o.show_range.or(base.show_range),
        fields: Arc::default(),
        per_point: Arc::default(),
    }
}

/// A share as a label shows it: a whole percent.
fn percent_text(share: f64) -> String {
    format!("{}%", (share * 100.0).round() as i64)
}

/// A data label's text from the point's range text, the settings in force and its value, category,
/// series name, percent and bubble size; `None` when nothing is shown.
pub(crate) fn compose_point_label(
    labels: Option<&ChartDataLabels<'_>>,
    range: Option<&str>,
    value: f64,
    category: Option<&str>,
    series_name: Option<&str>,
    percent: Option<f64>,
    bubble_size: Option<f64>,
) -> Option<String> {
    let labels = labels?;
    let sep = labels.separator.as_deref().unwrap_or(", ");
    let format_code = labels
        .number_format
        .as_ref()
        .map(|f| f.format_code.as_str());
    let mut parts: Vec<String> = Vec::new();
    if let Some(range) = range.filter(|r| !r.is_empty()) {
        parts.push(range.to_owned());
    }
    if labels.show_series_name.unwrap_or(false)
        && let Some(name) = series_name.filter(|n| !n.is_empty())
    {
        parts.push(name.to_string());
    }
    if labels.show_category_name.unwrap_or(false)
        && let Some(cat) = category.filter(|c| !c.is_empty())
    {
        parts.push(cat.to_string());
    }
    if labels.show_value.unwrap_or(false) {
        parts.push(value_text(value, format_code));
    }
    if labels.show_percent.unwrap_or(false)
        && let Some(pct) = percent
    {
        parts.push(percent_text(pct));
    }
    if labels.show_bubble_size.unwrap_or(false)
        && let Some(size) = bubble_size
    {
        parts.push(value_text(size, format_code));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(sep))
    }
}
