//! `<c:dTable>`: the table of values under a chart's plot.
//!
//! The table takes the place of the category axis's labels. Its header
//! row holds the categories, one column to each category slot of the plot;
//! each outer level of a multi-level axis adds a header row under it, and
//! each series a row of its own, led by its name and (under
//! `<c:showKeys>`) its legend key in a column left of the plot, so the
//! plot starts where that column ends. A date axis keeps its labels, and
//! the table under them has a column for each point, all of one width.
//!
//! Measured in PowerPoint 16.113 for Mac on
//! `SlideGlance/slideglance:testing/corpus/decks/probes/chart-combo.pptx` slides 17 to 24 and 31
//! to 37, in text of 8 to 24 pt:
//!
//! - the header rows stand one line of text and 4.23 px tall, and each
//!   series' row 4.5 px (17.245 and 17.513 px at 8 pt, 20.505 and 20.773
//!   at 10, 23.758 and 24.027 at 12, 27.012 and 27.279 at 14, 33.518 and
//!   33.787 at 18, 43.292 and 43.559 at 24 in Calibri);
//! - the table ends 6.667 px (5 pt) above the frame's foot and starts
//!   7.33 px past the inset on the left, and its right edge is the
//!   plot's;
//! - the key column is the widest series name, plus 1.1 times the text
//!   size and 4 px with a key, 0.125 times the size and 4 px without, and
//!   a line series' longer key adds 1.31 times the size to that;
//! - text is black unless `<c:txPr>` says otherwise, centred in its cell;
//!   a series name starts after its key and stands left.
//!
//! In PowerPoint 16.114 the table of a chart over a date axis, in text of 18 pt, stood
//! [`UNDER_LABELS`] under the labels' own band and ended at the chart's
//! inset on the left and at the foot, its header row a line of text high
//! (`testing/powerpoint-probes/chart-drawing`, `dates`).

use typecore_draw::{Item, PathBuilder};
use typecore_model::chart::{BarDirection, ChartData, ChartDataTable, ChartSeries, ChartType};
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::grid::CategorySlots;
use crate::chart::common::colors::series_label;
use crate::chart::common::stroke::SeriesLine;
use crate::chart::context::Chart;
use crate::chart::dress::{Dresses, Figure};
use crate::chart::layout_metrics::INSET;
use crate::chart::levels::{MAX_LEVELS, clipped_label, draws_level_rows, outer_levels};
use crate::chart::paint::{line_or, segment};
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// The room a table keeps between its edges and the frame's: half the
/// plot's inset.
pub(crate) const TABLE_MARGIN: f64 = INSET / 2.0;

/// What the plot's vertical inset keeps of the room under a table's foot:
/// the foot stood 5 pt (6.667 px) above the frame's foot at 8 to 24 pt
/// text (`chart-combo.pptx` slides 17 to 24 and 31 to 37).
pub(crate) const TABLE_FOOT_MARGIN: f64 = INSET - 20.0 / 3.0;

/// How far under the band the labels of a date axis take a table stands, 12 pt.
pub(crate) const UNDER_LABELS: f64 = 16.0;

/// The most category columns a table draws, and the most series rows: a
/// table wider or taller than this has cells narrower than a character or
/// a table taller than any page, and their number is a document's to state.
/// The rest are left out, and the key column and the rows measure what is
/// drawn.
pub(crate) const MAX_TABLE_COLUMNS: usize = 1024;
pub(crate) const MAX_TABLE_SERIES: usize = 256;

/// A header row's height beyond its line of text, and a series row's.
const HEADER_ROW_PADDING: f64 = 4.229;
const ROW_PADDING: f64 = 4.497;
/// A key column's width beyond its widest name: a key's share of the text
/// size and its constant, and the same without a key.
const KEY_SHARE: f64 = 1.1;
const KEY_CONSTANT: f64 = 4.65;
const NO_KEY_SHARE: f64 = 0.125;
const NO_KEY_CONSTANT: f64 = 5.0;
/// What a line series' key adds to the column, as a share of the size.
const LINE_KEY_SHARE: f64 = 1.31;
/// Where a legend key starts in its column, and how large it is, as shares
/// of the text size.
const KEY_LEFT_SHARE: f64 = 0.375;
const KEY_SIZE_SHARE: f64 = 0.6;
/// The baseline's drop below the middle of a row at text of 8, 10, 12, 14,
/// 18 and 24 pt in Calibri, as (size px, drop px), measured on
/// `chart-combo.pptx` slides 17, 21 and 31 to 34.
const BASELINE_DROPS: [(f64, f64); 6] = [
    (10.667, 3.28),
    (13.333, 4.15),
    (16.0, 3.6),
    (18.667, 4.44),
    (24.0, 6.2),
    (32.0, 8.57),
];

/// The baseline's drop below the middle of a row for text of `size` px:
/// between the measured sizes along their line, and beyond them along the
/// nearest pair's.
fn baseline_drop(size: f64) -> f64 {
    let last = BASELINE_DROPS.len() - 1;
    let at = BASELINE_DROPS
        .windows(2)
        .position(|pair| size < pair[1].0)
        .unwrap_or(last - 1);
    let ((x0, y0), (x1, y1)) = (BASELINE_DROPS[at], BASELINE_DROPS[at + 1]);
    y0 + (size - x0) * (y1 - y0) / (x1 - x0)
}

/// Where a table's rows stand, and how big its text is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TableMetrics {
    /// The text size, px.
    pub size: f64,
    /// A header row's height.
    pub header_row: f64,
    /// A series row's height.
    pub row: f64,
    /// The key column's width.
    pub key: f64,
    /// The header rows: the categories and one for each outer level.
    pub header_rows: usize,
    /// The rows after the header: one for each series.
    pub series_rows: usize,
}

impl TableMetrics {
    /// The table's height.
    pub(crate) fn height(&self) -> f64 {
        self.at(self.header_rows + self.series_rows)
    }

    /// Where row `row` starts, from the table's top.
    fn at(&self, row: usize) -> f64 {
        let header = row.min(self.header_rows);
        self.header_row * header as f64 + self.row * (row - header) as f64
    }

    /// The height of row `row`.
    fn height_of(&self, row: usize) -> f64 {
        if row < self.header_rows {
            self.header_row
        } else {
            self.row
        }
    }
}

/// Whether `series` draws as a line, whose key is a line.
fn line_key(chart: &ChartData<'_>, series: &ChartSeries<'_>) -> bool {
    matches!(
        series.sub_chart_type.unwrap_or(chart.chart_type),
        ChartType::Line
    )
}

/// The metrics of `chart`'s table.
pub(crate) fn table_metrics(
    chart: &Chart<'_, '_>,
    table: &ChartDataTable<'_>,
) -> Result<TableMetrics, RenderError> {
    let props = table.text_properties;
    let size = chart.body_size_px(props);
    let keys = table.show_legend_keys.unwrap_or(false);
    let mut widest = 0.0_f64;
    for (i, s) in chart.series.iter().enumerate().take(MAX_TABLE_SERIES) {
        widest = widest.max(chart.body_width(props, &clipped_label(&series_label(chart, s, i)))?);
    }
    let mut pad = if keys {
        KEY_SHARE * size + KEY_CONSTANT
    } else {
        NO_KEY_SHARE * size + NO_KEY_CONSTANT
    };
    if keys && chart.series.iter().any(|s| line_key(chart, s)) {
        pad += LINE_KEY_SHARE * size;
    }
    let line = chart.body_line_height(props);
    let padding = if chart.dates.is_some() {
        0.0
    } else {
        HEADER_ROW_PADDING
    };
    Ok(TableMetrics {
        size,
        header_row: line + padding,
        row: line + ROW_PADDING,
        key: widest + pad,
        header_rows: 1 + if draws_level_rows(chart) {
            chart.category_levels.len().min(MAX_LEVELS)
        } else {
            0
        },
        series_rows: chart.series.len().min(MAX_TABLE_SERIES),
    })
}

/// The room the chart's layout gives its table: its height and the width of its key
/// column, `None` for a chart with no table or no series.
pub(crate) fn table_room(chart: &Chart<'_, '_>) -> Result<Option<TableMetrics>, RenderError> {
    let Some(table) = chart.data_table.as_ref() else {
        return Ok(None);
    };
    // Only a column, line or area chart has a data table; a horizontal bar chart, a
    // scatter chart and the round charts show none.
    let tabled = !chart.is_combo
        && matches!(
            chart.chart_type,
            ChartType::Bar | ChartType::Line | ChartType::Area
        )
        && chart.bar_direction != Some(BarDirection::Bar);
    if !tabled || chart.series.is_empty() {
        return Ok(None);
    }
    table_metrics(chart, table).map(Some)
}

/// A rule of a table from one point to another, px.
type Rule = ((f64, f64), (f64, f64));

/// The rules of `table`, whose key column begins at `left`, its cells at `x` and its rows at `top` and end at
/// `right`, `dividers` between the cells of each row, in the strokes they are drawn in: the top of the table by
/// itself, then for each row the rule over it, its sides and the dividers of its cells, and with those of the
/// last row the foot of the table. The rules under the header rows begin at the plot: the key column has no
/// cell beside them.
///
/// PowerPoint 16.114 for Mac: a gradient in the lines of a table ran from side to side of each stroke
/// (`testing/powerpoint-probes/chart-styles`, `ruled`).
fn rules(
    table: &ChartDataTable<'_>,
    m: &TableMetrics,
    (left, x, right, top): (f64, f64, f64, f64),
    dividers: impl Fn(usize) -> Vec<f64>,
) -> Vec<Vec<Rule>> {
    let shown = |stated: Option<bool>| stated.unwrap_or(true);
    let outline = shown(table.show_outline);
    let rows = m.header_rows + m.series_rows;
    let mut strokes = Vec::with_capacity(rows + 1);
    if outline {
        strokes.push(vec![((x, top), (right, top))]);
    }
    for row in 0..rows {
        let (from, to) = (top + m.at(row), top + m.at(row + 1));
        let start = if row < m.header_rows { x } else { left };
        let mut stroke = Vec::new();
        if row > 0 && shown(table.show_horizontal_border) {
            stroke.push(((start, from), (right, from)));
        }
        let mut upright = if shown(table.show_vertical_border) {
            dividers(row)
        } else {
            Vec::new()
        };
        if outline {
            upright.extend([start, right]);
        }
        upright.sort_by(f64::total_cmp);
        upright.dedup();
        stroke.extend(upright.into_iter().map(|at| ((at, from), (at, to))));
        if outline && row + 1 == rows {
            stroke.push(((left, to), (right, to)));
        }
        strokes.push(stroke);
    }
    strokes.retain(|stroke| !stroke.is_empty());
    strokes
}

/// Draw `chart`'s `c:dTable` from `top` down under a plot that starts at `x` and is `w` wide. Its columns are the
/// category slots of the plot, the empty ones a trendline or error bars take past the categories among them
/// (PowerPoint 16.114, `testing/powerpoint-probes/chart-drawing`, `layers`), and over a date axis its points.
#[allow(clippy::many_single_char_names, clippy::too_many_lines)]
pub(crate) fn data_table(
    chart: &Chart<'_, '_>,
    table: &ChartDataTable<'_>,
    (x, w): (f64, f64),
    top: f64,
) -> Result<Vec<Item>, RenderError> {
    // The slot of the first category.
    let (count, first_slot, slots) = match chart.dates {
        Some(dates) => {
            let points = dates.points();
            (points, 0, CategorySlots::shares(w, points))
        }
        None => {
            let count = chart.slots();
            let slots = CategorySlots::of(chart, w, count);
            (count, chart.empty.before, slots)
        }
    };
    if chart.series.is_empty() || count == 0 {
        return Ok(Vec::new());
    }
    let m = table_metrics(chart, table)?;
    let columns = count.min(MAX_TABLE_COLUMNS);
    let left = x - m.key;
    let right = x + w;
    // Each cell is written in the face the table's `c:txPr`, else the chart space's, else
    // the theme's minor face states.
    let props = table.text_properties;
    let mut look = chart.body_look(props)?;
    look.face = Some(chart.body_face(props));
    let stated = chart.env.outline(table.line)?;
    let border = line_or(stated.as_ref(), chart.env.style.lines.table.as_ref());
    let boundary = |i: usize| (x + slots.start(i.min(count))).clamp(x, right);
    let levels = if draws_level_rows(chart) {
        outer_levels(chart, count - first_slot)
    } else {
        Vec::new()
    };
    // A header row of an outer level divides at its groups, the leaf row and each series' row at every
    // category.
    let dividers = |row: usize| -> Vec<f64> {
        let level = row.checked_sub(1).and_then(|level| levels.get(level));
        match level {
            Some(groups) => {
                let first = groups.iter().map(|(first, _)| first_slot + first);
                first.chain([count]).map(boundary).collect()
            }
            None => (0..=columns).map(boundary).collect(),
        }
    };
    let mut out = Vec::new();
    for stroke in rules(table, &m, (left, x, right, top), dividers) {
        let mut path = PathBuilder::new();
        for ((x1, y1), (x2, y2)) in stroke {
            path.move_to(x1, y1).line_to(x2, y2);
        }
        let path = path.finish()?;
        out.extend(chart.env.path_item(path, None, border.as_ref())?);
    }

    let baseline = |row: usize| top + m.at(row) + m.height_of(row) / 2.0 + baseline_drop(m.size);
    // The categories, and each outer level's groups, across the header.
    let names = chart.column_names();
    for c in first_slot..columns {
        let label = names.get(c - first_slot);
        let label = label.map_or("", String::as_str);
        if label.is_empty() {
            continue;
        }
        out.extend(chart.label(
            &look,
            &clipped_label(label),
            (x + slots.middle(c), baseline(0)),
            Anchor::Middle,
            None,
        )?);
    }
    for (k, groups) in levels.iter().enumerate() {
        for (at, (first, label)) in groups.iter().enumerate() {
            let next = groups.get(at + 1);
            let last = next.map_or(count, |(next, _)| first_slot + next);
            out.extend(chart.label(
                &look,
                &clipped_label(label),
                (
                    f64::midpoint(boundary(first_slot + first), boundary(last)),
                    baseline(k + 1),
                ),
                Anchor::Middle,
                None,
            )?);
        }
    }

    // One row for each series: its key, its name and its values.
    let keys = table.show_legend_keys.unwrap_or(false);
    for (row, series) in chart.series.iter().enumerate().take(MAX_TABLE_SERIES) {
        let row_top = top + m.at(m.header_rows + row);
        let key_left = left + KEY_LEFT_SHARE * m.size;
        let mut name_x = key_left;
        if keys {
            let size = KEY_SIZE_SHARE * m.size;
            let middle = row_top + m.row / 2.0;
            if line_key(chart, series) {
                let length = 1.8 * m.size;
                let line = SeriesLine::of(chart, series)?.whole();
                let key = segment(key_left, middle, key_left + length, middle)?;
                out.extend(chart.env.path_item(key, None, line.as_ref())?);
                name_x = key_left + length + 0.3 * m.size;
            } else {
                let key = Rect::new(key_left, middle - size / 2.0, size, size);
                let dresses = Dresses::of(chart, series)?;
                out.extend(chart.alone(dresses.whole(), Figure::Rect(key))?);
                name_x = key_left + size + 0.3 * m.size;
            }
        }
        out.extend(chart.label(
            &look,
            &clipped_label(&series_label(chart, series, row)),
            (name_x, baseline(m.header_rows + row)),
            Anchor::Start,
            None,
        )?);
        for c in first_slot..columns {
            // The cell of a blank is empty also where the chart draws the blank as zero (PowerPoint
            // 16.114).
            let point = c - first_slot;
            let Some(value) = series.values.get(point).filter(|v| v.is_finite()) else {
                continue;
            };
            if series.blanks.binary_search(&point).is_ok() {
                continue;
            }
            out.extend(
                chart.label(
                    &look,
                    &chart
                        .env
                        .numbers
                        .in_table(*value, series.value_formats.at(point)),
                    (x + slots.middle(c), baseline(m.header_rows + row)),
                    Anchor::Middle,
                    None,
                )?,
            );
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
