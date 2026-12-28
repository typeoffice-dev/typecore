//! The legend: its entries, their keys, and where they are drawn.

use std::collections::BTreeSet;

use typecore_color::ResolvedColor;
use typecore_draw::{Affine, Group, Item};
use typecore_model::chart::{
    BarDirection, ChartData, ChartGrouping, ChartLegend, ChartMarker, ChartSeries, ChartType,
    LegendPosition,
};
use typecore_text::drawn::label::Anchor;

use super::colors::{legend_lists_points, pie_slice_color, point_color, series_label};
use super::pt_px;
use crate::chart::context::Chart;
use crate::chart::frame::text_box;
use crate::chart::layout::legend::{legend_metrics, manual_legend_places};
use crate::chart::layout_metrics::LEGEND_TEXT_TOP;
use crate::chart::marker::{LEGEND_LINE_MAX_PT, MarkerLook, series_marker};
use crate::chart::paint::{plain_line, rect_path, segment, solid};
use crate::chart::scale::{Rect, resolve_layout};
use crate::chart::text::measured;
use crate::chart::trendline::{MAX_TRENDLINES, legend_name, stroke as trendline_stroke};
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};

/// One legend entry: its label and its key.
pub(crate) struct LegendEntry<'e> {
    /// The category or series name.
    pub label: String,
    /// The colour of a key drawn as a line.
    pub color: ResolvedColor,
    /// The key drawn before the label.
    pub key: LegendKey<'e>,
    /// How long a line-shaped key is, in points: [`LINE_KEY_PT`], or
    /// [`TREND_LEGEND_KEY_PT`] for every key of a legend that lists a trendline.
    pub key_pt: f64,
}

/// The key a legend entry draws before its label.
pub(crate) enum LegendKey<'e> {
    /// A filled square.
    Swatch(FillSpec),
    /// A short stroke carrying the series marker, for a series the plot draws as a line.
    /// The flag is whether the stroke is drawn, which it is not for a series whose `a:ln`
    /// hides its line: PowerPoint 16.113 for Mac drew such a key as the marker alone.
    Line(Option<ChartMarker<'e>>, bool, Box<MarkerLook>),
    /// A filled bar as long as a line key, for a series that is not a line in a combo
    /// chart that also draws lines.
    Bar(FillSpec),
    /// A line key in a trendline's own stroke, dash included.
    Trend(Option<OutlineSpec>),
}

impl LegendKey<'_> {
    /// Whether the key is as long as a line key.
    pub(crate) fn is_long(&self) -> bool {
        !matches!(self, Self::Swatch(_))
    }
}

/// A long bar key's height, in multiples of the legend's text size: PowerPoint 16.113 for
/// Mac drew it 19.2 x 5.5 pt under 10 pt text.
const BAR_KEY: f64 = 0.55;

/// How long a line series' legend key is: 19.2 pt.
const LINE_KEY_PT: f64 = 19.2;

/// How long every line-shaped key of a legend is when the legend lists a trendline: 25.2 pt,
/// the trendline's key and the series' alike (`chart-look.pptx` slides 7 and 8).
const TREND_LEGEND_KEY_PT: f64 = 25.2;

/// The largest marker a legend key draws, in points: PowerPoint 16.113 for Mac drew the key
/// of a 9 pt marker 6 pt across and the key of a 5 pt marker 5 pt across.
const LINE_KEY_MARKER_PT: f64 = 6.0;

/// A filled legend key's side, in multiples of the legend's text size, and the room after
/// it before the text: 6.8, 9.5 and 13.6 px across under 10, 14 and 20 pt text, 3.0, 4.4
/// and 6.3 px before it.
const SWATCH_KEY: f64 = 0.51;
const SWATCH_KEY_GAP: f64 = 0.235;

/// The room after a line key before the text: 2.7 px under 10 and 20 pt text alike.
const LINE_KEY_GAP: f64 = 2.7;

/// The room a legend key takes before its label, px: the key and the gap after it.
pub(crate) fn legend_key_room(entry: &LegendEntry<'_>, font_px: f64) -> f64 {
    match entry.key {
        LegendKey::Swatch(_) => (SWATCH_KEY + SWATCH_KEY_GAP) * font_px,
        LegendKey::Line(..) | LegendKey::Bar(_) | LegendKey::Trend(_) => {
            pt_px(entry.key_pt) + LINE_KEY_GAP
        }
    }
}

/// How much longer than [`LINE_KEY_PT`] the legend's line-shaped keys are, px, which is
/// what each legend placement adds to its key room.
pub(crate) fn line_key_extra(entries: &[LegendEntry<'_>]) -> f64 {
    let longest = entries
        .iter()
        .filter(|e| e.key.is_long())
        .map(|e| e.key_pt)
        .fold(LINE_KEY_PT, f64::max);
    pt_px(longest - LINE_KEY_PT)
}

/// Whether the plot draws `chart`'s series as lines, which is when its legend keys are
/// lines rather than squares.
fn draws_series_as_lines(chart: &ChartData<'_>) -> bool {
    matches!(chart.chart_type, ChartType::Line | ChartType::Scatter)
}

/// The key before a legend label, centred on `mid_y` with its left edge at `x`, and the
/// label's offset from the key's left edge.
fn legend_key(
    chart: &Chart<'_, '_>,
    entry: &LegendEntry<'_>,
    x: f64,
    mid_y: f64,
    font_px: f64,
) -> Result<(Vec<Item>, f64), RenderError> {
    let mut out = Vec::new();
    match &entry.key {
        LegendKey::Bar(fill) => {
            let height = BAR_KEY * font_px;
            let rect = Rect {
                x,
                y: mid_y - height / 2.0,
                w: pt_px(entry.key_pt),
                h: height,
            };
            out.extend(chart.env.path_item(rect_path(rect)?, Some(fill), None)?);
            Ok((out, legend_key_room(entry, font_px)))
        }
        LegendKey::Trend(stroke) => {
            out.extend(chart.env.path_item(
                segment(x, mid_y, x + pt_px(entry.key_pt), mid_y)?,
                None,
                stroke.as_ref(),
            )?);
            Ok((out, legend_key_room(entry, font_px)))
        }
        LegendKey::Swatch(fill) => {
            let side = SWATCH_KEY * font_px;
            let rect = Rect {
                x,
                y: mid_y - side / 2.0,
                w: side,
                h: side,
            };
            out.extend(chart.env.path_item(rect_path(rect)?, Some(fill), None)?);
            Ok((out, side + SWATCH_KEY_GAP * font_px))
        }
        LegendKey::Line(marker, stroked, look) => {
            let length = pt_px(entry.key_pt);
            if *stroked {
                let line = plain_line(entry.color, look.line_px.min(pt_px(LEGEND_LINE_MAX_PT)));
                out.extend(chart.env.path_item(
                    segment(x, mid_y, x + length, mid_y)?,
                    None,
                    Some(&line),
                )?);
            }
            out.extend(series_marker(
                chart,
                marker.as_ref(),
                look,
                None,
                (x + length / 2.0, mid_y),
                Some(LINE_KEY_MARKER_PT),
            )?);
            Ok((out, length + LINE_KEY_GAP))
        }
    }
}

/// The legend entries of a chart that lists its points, one for each category not deleted:
/// a swatch of the point's colour, or a line key for a line chart (`chart-combo.pptx`
/// slide 29).
fn point_entries<'e>(
    chart: &Chart<'_, 'e>,
    pie: bool,
    deleted: &dyn Fn(usize) -> bool,
) -> Result<Vec<LegendEntry<'e>>, RenderError> {
    let first = chart.series.first();
    chart
        .categories
        .iter()
        .enumerate()
        .filter(|(i, _)| !deleted(*i))
        .map(|(i, cat)| {
            let color = match first {
                Some(series) if !pie => point_color(chart, series, i as u32),
                _ => pie_slice_color(i, chart),
            };
            let key = match first {
                Some(series) if !pie && draws_series_as_lines(chart) => LegendKey::Line(
                    series.marker,
                    !chart.line_hidden(series),
                    Box::new(MarkerLook::of(chart, 0, series)),
                ),
                Some(series) => LegendKey::Swatch(chart.point_fill(series, i as u32, color)?),
                None => LegendKey::Swatch(solid(color)),
            };
            Ok(LegendEntry {
                label: cat.clone(),
                color,
                key,
                key_pt: LINE_KEY_PT,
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
    let pie = matches!(
        chart.chart_type,
        ChartType::Pie | ChartType::Doughnut | ChartType::OfPie
    );
    if legend_lists_points(chart) {
        return point_entries(chart, pie, &deleted);
    }
    // A combo chart that draws any series as a line gives every key a line key's length:
    // PowerPoint 16.113 for Mac drew a column and line combo's legend with 19.2 pt lines in
    // the line series' own colour and 19.2 x 5.5 pt bars for the columns.
    let combo_line = |s: &ChartSeries<'_>| {
        matches!(
            s.sub_chart_type,
            Some(ChartType::Line | ChartType::Scatter | ChartType::Radar)
        )
    };
    let long_keys = chart.is_combo && chart.series.iter().any(combo_line);
    let mut entries: Vec<LegendEntry<'e>> = Vec::new();
    for (i, s) in chart.series.iter().enumerate() {
        if deleted(i) {
            continue;
        }
        let line_key = || {
            LegendKey::Line(
                s.marker,
                !chart.line_hidden(s),
                Box::new(MarkerLook::of(chart, i, s)),
            )
        };
        let (key, color) = if draws_series_as_lines(chart) {
            (line_key(), s.color)
        } else if long_keys && combo_line(s) {
            (line_key(), chart.series_line_color(s)?)
        } else if long_keys {
            (LegendKey::Bar(chart.series_fill(s, s.color)?), s.color)
        } else {
            (LegendKey::Swatch(chart.series_fill(s, s.color)?), s.color)
        };
        entries.push(LegendEntry {
            label: series_label(s, i),
            color,
            key,
            key_pt: LINE_KEY_PT,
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
                    label: legend_name(tl, &series_label(s, i)),
                    color: s.color,
                    // The plot draws a trendline from the series' own colour.
                    key: LegendKey::Trend(trendline_stroke(chart, tl, &s.color)?),
                    key_pt: LINE_KEY_PT,
                });
            }
            index += 1;
        }
    }
    if entries.iter().any(|e| matches!(e.key, LegendKey::Trend(_))) {
        for entry in entries.iter_mut().filter(|e| e.key.is_long()) {
            entry.key_pt = TREND_LEGEND_KEY_PT;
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

/// The legend drawn in `auto`, the box the layout placed it in, moved by the legend's
/// manual layout. Each entry's text sits where the legend metrics measured it in
/// PowerPoint, its key just before it.
pub(crate) fn legend(
    chart: &Chart<'_, '_>,
    chart_w: f64,
    chart_h: f64,
    legend: &ChartLegend<'_>,
    auto: Option<Rect>,
) -> Result<Vec<Item>, RenderError> {
    let entries = legend_entries(chart)?;
    let (Some(auto), Some((metrics, _, _))) = (auto, legend_metrics(chart)?) else {
        return Ok(Vec::new());
    };
    let placed = resolve_layout(legend.layout.as_ref(), chart_w, chart_h, auto);
    let mut look = chart.body_look(legend.text_properties)?;
    look.face = Some(chart.body_face(legend.text_properties));
    let look = measured(&look);
    // The text's top sits `LEGEND_TEXT_TOP` into its row, its baseline an ascent below
    // that, and the key is centred on its x-height.
    let baseline = LEGEND_TEXT_TOP + 0.95 * metrics.font_px;
    let key_mid = baseline - 0.3 * metrics.font_px;
    let manual = manual_legend_places(chart, placed)?;
    let mut out = text_box(chart, &legend.look, placed)?;
    for (i, e) in entries.iter().enumerate() {
        let step = i as f64 * metrics.pitch;
        let (text_x, row_y) = match manual.as_ref().and_then(|m| m.get(i)) {
            Some(&place) => place,
            None if metrics.row => (
                placed.x + metrics.row_text_x.get(i).copied().unwrap_or(0.0),
                placed.y,
            ),
            None => (placed.x + metrics.text_x, placed.y + step),
        };
        let (key, dx) = legend_key(chart, e, 0.0, 0.0, metrics.font_px)?;
        if !key.is_empty() {
            let mut group = Group::new(key);
            group.transform = Affine::translate(text_x - dx, row_y + key_mid);
            out.push(Item::Group(group));
        }
        out.extend(chart.label(
            &look,
            &e.label,
            (text_x, row_y + baseline),
            Anchor::Start,
            None,
        )?);
    }
    Ok(out)
}
