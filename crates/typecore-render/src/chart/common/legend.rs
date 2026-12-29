//! The legend: its entries, their keys, and where they are drawn.

use std::collections::BTreeSet;

use typecore_draw::{Affine, Group, Item};
use typecore_model::chart::{
    BarDirection, ChartGrouping, ChartLegend, ChartMarker, ChartSeries, ChartType, LegendPosition,
};
use typecore_text::chart::TextLook;
use typecore_text::drawn::label::Anchor;
use typecore_text::text_block::line_face_line;

use super::breaks::NameLine;
use super::colors::{legend_lists_points, point_color, series_label};
use super::line::TextLine;
use super::pt_px;
use super::stroke::SeriesLine;
use super::values::point_name;
use crate::chart::context::Chart;
use crate::chart::frame::text_box;
use crate::chart::layout::legend::LegendLayout;
use crate::chart::marker::{MarkerLook, point_marker, series_marker};
use crate::chart::paint::{rect_path, segment};
use crate::chart::scale::Rect;
use crate::chart::text::{holds_east_asian, measured};
use crate::chart::trendline::{MAX_TRENDLINES, legend_name, stroke as trendline_stroke};
use crate::error::RenderError;
use crate::spec::line::DashStyle;
use crate::spec::{FillSpec, OutlineSpec};

/// One legend entry: its label and its key.
pub(crate) struct LegendEntry<'e> {
    /// The category or series name.
    pub label: String,
    /// The key drawn before the label.
    pub key: LegendKey<'e>,
}

/// The key a legend entry draws before its label.
pub(crate) enum LegendKey<'e> {
    /// A square of what the shapes of the entry are filled with, in their border, or a bar as long
    /// as the lines of a legend that draws any.
    Fill(FillSpec, Option<OutlineSpec>),
    /// The line a series or a trendline is drawn in, `None` for one that is hidden, and the marker
    /// of a series on its middle.
    Line(Option<OutlineSpec>, Option<KeyMarker<'e>>),
}

/// The marker the key of a series or of a point draws.
pub(crate) struct KeyMarker<'e> {
    stated: Option<ChartMarker<'e>>,
    look: MarkerLook,
}

impl LegendKey<'_> {
    /// The line the key draws.
    fn line(&self) -> Option<&OutlineSpec> {
        match self {
            Self::Fill(..) => None,
            Self::Line(line, _) => line.as_ref(),
        }
    }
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

/// The column of the keys is 24 pt wide where an entry draws a line and 31.5 where one draws a line
/// in a preset dash, whatever the size of the text, and a line runs over four fifths of it. Where none
/// draws a line it is nine tenths of the names' line wide.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`: keys of 19.2 and 25.2 pt in
/// line, scatter, radar, stock and combined charts and beside trendlines at 8 to 44 pt; a line in a
/// dash of its own (`a:custDash`) took the narrower column.
const LINE_COLUMN_PT: f64 = 24.0;
const DASHED_COLUMN_PT: f64 = 31.5;
const LINE_SHARE: f64 = 0.8;
const COLUMN_SHARE: f64 = 0.9;

/// The side of a filled key, or its height where it is as long as a line, as a share of the names'
/// line: 4.4 to 24.2 pt under 8 to 44 pt Calibri (`side-legend`).
const FILL_SHARE: f64 = 0.45;

/// How far before the end of the column of the keys the names start, pt.
const NAME_BACK_PT: f64 = 0.387;

/// The widest a key draws a line, pt, for names of `size_pt`: 3 to 15 pt of 20 pt lines under names
/// of 8 to 32 pt, 4 under 10 and 10.5 pt alike (`side-legend`).
fn widest_line_pt(size_pt: f64) -> f64 {
    (size_pt.floor() / 2.0 - 1.0).max(0.0)
}

/// The largest marker a key draws, pt, for names of `size_pt`: 4 to 19 pt of 20 pt markers under
/// names of 8 to 32 pt (`side-legend`).
fn largest_marker_pt(size_pt: f64) -> f64 {
    (size_pt * 0.6).floor()
}

/// What the names of `legend` are drawn in, its entries `entries`.
pub(crate) fn legend_text(
    chart: &Chart<'_, '_>,
    legend: &ChartLegend<'_>,
    entries: &[LegendEntry<'_>],
) -> Result<LegendText, RenderError> {
    let mut look = chart.body_look(legend.text_properties)?;
    look.face = Some(chart.body_face(legend.text_properties));
    let line = TextLine {
        size: chart.body_size_px(legend.text_properties),
        metrics: chart.body_metrics(legend.text_properties),
    };
    let drawn = || entries.iter().filter_map(|entry| entry.key.line());
    let dashed = drawn().any(|line| line.dash != DashStyle::Solid);
    let lines = drawn().next().is_some();
    let key = if dashed {
        pt_px(DASHED_COLUMN_PT)
    } else if lines {
        pt_px(LINE_COLUMN_PT)
    } else {
        COLUMN_SHARE * line.height()
    };
    Ok(LegendText {
        look: measured(&look),
        line,
        key,
        lines,
    })
}

/// `key` about the middle of its column and of the first line of its name.
fn legend_key(
    chart: &Chart<'_, '_>,
    text: &LegendText,
    key: &LegendKey<'_>,
) -> Result<Vec<Item>, RenderError> {
    let size_pt = text.line.size / pt_px(1.0);
    let length = LINE_SHARE * text.key;
    let mut out = Vec::new();
    match key {
        LegendKey::Fill(fill, border) => {
            let high = FILL_SHARE * text.line.height();
            let wide = if text.lines { length } else { high };
            let rect = Rect::new(-wide / 2.0, -high / 2.0, wide, high);
            let square = rect_path(rect)?;
            out.extend(chart.env.path_item(square, Some(fill), border.as_ref())?);
        }
        LegendKey::Line(line, marker) => {
            if let Some(line) = line {
                let mut line = line.clone();
                line.width = line.width.min(pt_px(widest_line_pt(size_pt)));
                let path = segment(-length / 2.0, 0.0, length / 2.0, 0.0)?;
                out.extend(chart.env.path_item(path, None, Some(&line))?);
            }
            if let Some(marker) = marker {
                out.extend(series_marker(
                    chart,
                    marker.stated.as_ref(),
                    &marker.look,
                    (0.0, 0.0),
                    Some(largest_marker_pt(size_pt)),
                )?);
            }
        }
    }
    Ok(out)
}

/// The key of `series`, the one at `index` in the chart's, drawn as a line with its marker.
fn line_key<'e>(
    chart: &Chart<'_, 'e>,
    index: usize,
    series: &ChartSeries<'e>,
) -> Result<LegendKey<'e>, RenderError> {
    let marker = KeyMarker {
        stated: series.marker,
        look: MarkerLook::of(chart, index, series),
    };
    let line = SeriesLine::of(chart, series)?.whole();
    Ok(LegendKey::Line(line, Some(marker)))
}

/// The entries of a legend that lists points, those of the first series: one for each of its values
/// but the ones `deleted`, blanks among them, named as [`ChartData::point_names`] names them and keyed
/// with what the plot draws of the point, its shape or the line into it and its marker.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`: a legend of a chart of bars or of
/// stacked columns, which may list its series last first, lists its points in their order.
///
/// [`ChartData::point_names`]: typecore_model::chart::ChartData::point_names
fn point_entries<'e>(
    chart: &Chart<'_, 'e>,
    deleted: &dyn Fn(usize) -> bool,
) -> Result<Vec<LegendEntry<'e>>, RenderError> {
    let Some(series) = chart.series.first() else {
        return Ok(Vec::new());
    };
    let lines = chart
        .draws_lines()
        .then(|| SeriesLine::of(chart, series))
        .transpose()?;
    let look = MarkerLook::of(chart, 0, series);
    let key = |i: usize| -> Result<LegendKey<'e>, RenderError> {
        if let Some(lines) = &lines {
            let marker = KeyMarker {
                stated: point_marker(series, i),
                look: look.at(chart, series, i),
            };
            return Ok(LegendKey::Line(
                lines.segment_into(chart, series, i)?,
                Some(marker),
            ));
        }
        let index = i as u32;
        let color = point_color(chart, series, index);
        Ok(LegendKey::Fill(
            chart.point_fill(series, index, color)?,
            chart.point_border(series, index)?,
        ))
    };
    let names = chart.point_names().into_iter().enumerate();
    names
        .filter(|(i, _)| !deleted(*i))
        .map(|(i, name)| {
            Ok(LegendEntry {
                label: point_name(chart, name),
                key: key(i)?,
            })
        })
        .collect()
}

/// The entries the legend draws, in order, leaving out the ones
/// `c:legendEntry c:delete val="1"` names.
pub(crate) fn legend_entries<'e>(
    chart: &Chart<'_, 'e>,
) -> Result<Vec<LegendEntry<'e>>, RenderError> {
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
    let mut entries: Vec<LegendEntry<'e>> = Vec::new();
    for (i, s) in chart.series.iter().enumerate() {
        if deleted(i) {
            continue;
        }
        let key = if chart.draws_lines() || (chart.is_combo && combo_line(s)) {
            line_key(chart, i, s)?
        } else {
            LegendKey::Fill(chart.series_fill(s, s.color)?, chart.series_border(s)?)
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
                    key: LegendKey::Line(trendline_stroke(chart, tl)?, None),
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
        let key = legend_key(chart, text, &entry.key)?;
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
/// in ([`TextLine::on_whole_points`]).
fn baselines(chart: &Chart<'_, '_>, text: &LegendText, lines: &[NameLine]) -> Vec<f64> {
    if !lines.iter().any(|line| holds_east_asian(&line.text)) {
        let first = text.line.around(0.0);
        let apart = text.line.height();
        return (0..lines.len()).map(|n| first + n as f64 * apart).collect();
    }
    let props = text.look.props();
    let face = |line: &NameLine| {
        let pieces = [(line.text.as_str(), &props)];
        line_face_line(pieces, None, true, chart.measurer())
            .unwrap_or_else(|| text.line.metrics.face_line())
    };
    let faces: Vec<_> = lines.iter().map(face).collect();
    text.line.on_whole_points(&faces)
}

#[cfg(test)]
mod tests;
