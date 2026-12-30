//! The legend: its entries, their keys, and where they are drawn.

use std::collections::BTreeSet;

use typecore_draw::{Affine, Group, Item};
use typecore_model::chart::{
    BarDirection, ChartGrouping, ChartLegend, ChartSeries, ChartType, LegendPosition,
};
use typecore_text::chart::TextLook;
use typecore_text::drawn::label::Anchor;

pub(crate) use self::key::Key;
use self::key::PointKeys;
use super::breaks::NameLine;
use super::colors::{legend_lists_points, series_label};
use super::line::{TextLine, face_lines};
use super::pt_px;
use super::values::point_name;
use crate::chart::context::Chart;
use crate::chart::frame::text_box;
use crate::chart::layout::legend::LegendLayout;
use crate::chart::text::measured;
use crate::chart::trendline::{MAX_TRENDLINES, legend_name, stroke as trendline_stroke};
use crate::error::RenderError;

mod key;

/// One legend entry: its label and its key.
pub(crate) struct LegendEntry {
    /// The category or series name.
    pub label: String,
    /// The key drawn before the label.
    pub key: Key,
}

/// What a legend's names are drawn in and the column its keys stand in the middle of.
#[derive(Clone, Debug)]
pub(crate) struct LegendText {
    pub look: TextLook,
    /// The line a name stands on.
    pub line: TextLine,
    /// The width of the column of the keys, px.
    pub key: f64,
    /// Whether an entry draws a line, which every filled key is then as long as.
    lines: bool,
}

/// How far before the end of the column of the keys the names start, pt.
const NAME_BACK_PT: f64 = 0.387;

/// What the names of `legend` are drawn in, its entries `entries`.
pub(crate) fn legend_text(
    chart: &Chart<'_, '_>,
    legend: &ChartLegend<'_>,
    entries: &[LegendEntry],
) -> Result<LegendText, RenderError> {
    let mut look = chart.body_look(legend.text_properties)?;
    look.face = Some(chart.body_face(legend.text_properties));
    let line = TextLine {
        size: chart.body_size_px(legend.text_properties),
        metrics: chart.body_metrics(legend.text_properties),
    };
    let (key, lines) = Key::column(entries.iter().map(|entry| &entry.key), line);
    Ok(LegendText {
        look: measured(&look),
        line,
        key,
        lines,
    })
}

/// The entries of a legend that lists points, those of the first series: one for each of its values
/// but the ones `deleted`, blanks among them, named as [`ChartData::point_names`] names them and keyed
/// with what the plot draws of the point, its shape or the line into it and its marker.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`: a legend of a chart of bars or of
/// stacked columns, which may list its series last first, lists its points in their order.
///
/// [`ChartData::point_names`]: typecore_model::chart::ChartData::point_names
fn point_entries(
    chart: &Chart<'_, '_>,
    deleted: &dyn Fn(usize) -> bool,
) -> Result<Vec<LegendEntry>, RenderError> {
    let Some(series) = chart.series.first() else {
        return Ok(Vec::new());
    };
    let keys = PointKeys::of(chart, 0, series)?;
    let names = chart.point_names().into_iter().enumerate();
    names
        .filter(|(i, _)| !deleted(*i))
        .map(|(i, name)| {
            Ok(LegendEntry {
                label: point_name(chart, name),
                key: keys.at(i)?,
            })
        })
        .collect()
}

/// The entries the legend draws, in order, leaving out the ones
/// `c:legendEntry c:delete val="1"` names.
pub(crate) fn legend_entries(chart: &Chart<'_, '_>) -> Result<Vec<LegendEntry>, RenderError> {
    let stated = chart.legend.iter().flat_map(|legend| &legend.entries);
    let left_out: BTreeSet<usize> = stated
        .filter(|entry| entry.delete == Some(true))
        .map(|entry| entry.idx as usize)
        .collect();
    let deleted = |idx: usize| left_out.contains(&idx);
    if legend_lists_points(chart) {
        return point_entries(chart, &deleted);
    }
    // PowerPoint 16.113 for Mac keyed the line series of a column and line combo with a line in the
    // series' own colour and its columns with bars.
    let combo_line = |s: &ChartSeries<'_>| {
        matches!(
            s.sub_chart_type,
            Some(ChartType::Line | ChartType::Scatter | ChartType::Radar | ChartType::Stock)
        )
    };
    let mut entries: Vec<LegendEntry> = Vec::new();
    for (i, s) in chart.series.iter().enumerate() {
        if deleted(i) {
            continue;
        }
        let key = if chart.draws_lines() || (chart.is_combo && combo_line(s)) {
            Key::of_line(chart, i, s)?
        } else {
            Key::of_fill(chart, s)?
        };
        entries.push(LegendEntry {
            label: series_label(chart, s, i),
            key,
        });
    }
    if !chart.is_combo
        && legend_reversed(chart.bar_direction, chart.grouping, chart.legend.as_ref())
    {
        entries.reverse();
    }
    // Every trendline has its own entry after the series' entries, keyed by its own stroke:
    // PowerPoint for Mac 16.113 listed a scatter's linear trendline and a line's moving
    // average after their series (`chart-look.pptx` slides 7 and 8). Its `c:legendEntry`
    // index counts on from the series.
    let mut index = chart.series.len();
    for (i, s) in chart.series.iter().enumerate() {
        for tl in s.trendlines.iter().take(MAX_TRENDLINES) {
            if !deleted(index) {
                entries.push(LegendEntry {
                    label: legend_name(chart, tl, &series_label(chart, s, i)),
                    key: Key::Line(trendline_stroke(chart, tl)?, None),
                });
            }
            index += 1;
        }
    }
    Ok(entries)
}

/// Whether a bar chart's legend lists its series last first, as they meet the eye.
///
/// A clustered horizontal bar chart draws its first series lowest in each cluster, so every
/// legend lists the last series first; a stacked column chart draws its first series at the
/// foot of the stack, so a legend running down the side lists the last series first while
/// one running across keeps the series order; a stacked horizontal bar and a clustered
/// column keep it everywhere. Measured in PowerPoint 16.113.4 for Mac on a two-series chart
/// under each of the four legend positions (`testing/powerpoint-probes/vrt-variants`, `legend-order`).
fn legend_reversed(
    direction: Option<BarDirection>,
    grouping: Option<ChartGrouping>,
    legend: Option<&ChartLegend<'_>>,
) -> bool {
    let Some(legend) = legend else {
        return false;
    };
    let stacked = matches!(
        grouping,
        Some(ChartGrouping::Stacked | ChartGrouping::PercentStacked)
    );
    let column = matches!(
        legend.position,
        LegendPosition::R | LegendPosition::L | LegendPosition::Tr
    );
    match direction {
        Some(BarDirection::Bar) => !stacked,
        Some(BarDirection::Col) => stacked && column,
        None => false,
    }
}

/// The legend `stated` states, as `layout` lays it out: its box, then the key and the name of every
/// entry that finds room.
pub(crate) fn legend(
    chart: &Chart<'_, '_>,
    stated: &ChartLegend<'_>,
    layout: &LegendLayout,
) -> Result<Vec<Item>, RenderError> {
    let entries = legend_entries(chart)?;
    let text = &layout.text;
    let mut out = text_box(chart, &stated.look, layout.placed)?;
    for seat in &layout.seats {
        let Some(entry) = entries.get(seat.entry) else {
            continue;
        };
        let x = layout.placed.x + seat.x;
        let middle = layout.placed.y + seat.middle;
        let column = (text.key, text.lines);
        let key = entry.key.drawn(chart, text.line, column)?;
        if !key.is_empty() {
            let mut group = Group::new(key);
            group.transform = Affine::translate(x + text.key / 2.0, middle);
            out.push(Item::Group(group));
        }
        let start = x + text.key - pt_px(NAME_BACK_PT);
        for (line, baseline) in seat.lines.iter().zip(baselines(chart, text, &seat.lines)) {
            let at = (start, middle + baseline);
            out.extend(chart.label(&text.look, &line.text, at, Anchor::Start, None)?);
        }
    }
    Ok(out)
}

/// The baselines of `lines`, the lines of one name, px under the middle of the first.
///
/// A name without East Asian words stands its lines one line of the legend's face apart, whatever
/// the script of the others; each line of a name with some takes the line of the faces it is drawn
/// in ([`TextLine::on_whole_points`]), the box of the first as high as they are on average.
fn baselines(chart: &Chart<'_, '_>, text: &LegendText, lines: &[NameLine]) -> Vec<f64> {
    let line = text.line;
    let Some(faces) = face_lines(chart, (&text.look, line.metrics), lines) else {
        let first = line.around(0.0);
        let apart = line.height();
        return (0..lines.len()).map(|n| first + n as f64 * apart).collect();
    };
    let whole: f64 = faces.iter().map(|face| face.line * line.size).sum();
    let half = (whole / faces.len() as f64 + line.over()) / 2.0;
    let under_top = line.on_whole_points(&faces);
    under_top.into_iter().map(|under| under - half).collect()
}

#[cfg(test)]
mod tests;
