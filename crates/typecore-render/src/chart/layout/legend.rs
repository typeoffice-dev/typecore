//! How a legend lays its entries out and how large its box is.

use crate::chart::common::legend::{legend_entries, legend_key_room, line_key_extra};
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{
    LEGEND_KEY, LEGEND_LINE_KEY_COLUMN, LEGEND_LINE_KEY_ROW, LEGEND_PAD_RIGHT, LEGEND_ROW_EXTRA,
    LEGEND_ROW_LINE, LEGEND_ROW_PAD, LEGEND_ROW_TEXT,
};
use crate::chart::scale::Rect;
use crate::error::RenderError;
use typecore_model::chart::LegendPosition;

/// How a legend lays its entries out inside its box.
#[derive(Debug, Clone)]
pub(crate) struct LegendMetrics {
    /// The text size, px.
    pub font_px: f64,
    /// From one row to the next, for entries in a column.
    pub pitch: f64,
    /// From the box's left edge to the text, for entries in a column.
    pub text_x: f64,
    /// Whether the entries run in a row.
    pub row: bool,
    /// From the box's left edge to each entry's text, for entries in a row.
    pub row_text_x: Vec<f64>,
}

/// Room a row legend adds to its entries, as a share of their own width (keys and labels)
/// plus [`LEGEND_ROW_ENTRY_ROOM_PT`] per entry.
const LEGEND_ROW_SHARE: f64 = 0.19;
const LEGEND_ROW_ENTRY_ROOM_PT: f64 = 4.0;
/// How much shorter the room after the last label is than the gaps.
const LEGEND_ROW_END_PT: f64 = 4.0;

/// Where a row legend's texts start, from its box's left edge, and the box's width, px.
///
/// PowerPoint 16.113 for Mac gives each entry its own key and label width, not the widest
/// one's: a row of North, South and "Eastern region" spaced the first two 41.7 pt apart and
/// a row led by "Eastern region" spaced it 76.8 pt from the next. The room left over is
/// split into equal gaps before and between the entries, the one after the last label 4 pt
/// shorter, and the box is wider than its entries by 0.19 of their width plus 4 pt an
/// entry: within 1 pt on eight bar, line and combo legends of two and three entries at
/// 10 pt.
fn row_legend(rooms_and_widths: &[(f64, f64)]) -> (Vec<f64>, f64) {
    let n = rooms_and_widths.len() as f64;
    let content: f64 = rooms_and_widths.iter().map(|(room, w)| room + w).sum();
    let extra = LEGEND_ROW_SHARE * content + n * pt_px(LEGEND_ROW_ENTRY_ROOM_PT);
    let gap = (extra + pt_px(LEGEND_ROW_END_PT)) / (n + 1.0);
    let mut key = gap;
    let mut starts = Vec::with_capacity(rooms_and_widths.len());
    for (room, w) in rooms_and_widths {
        starts.push(key + room);
        key += room + w + gap;
    }
    (starts, content + extra)
}

/// How the legend's entries sit, and the size of its box.
pub(crate) fn legend_metrics(
    chart: &Chart<'_, '_>,
) -> Result<Option<(LegendMetrics, f64, f64)>, RenderError> {
    let Some(legend) = chart.legend.as_ref() else {
        return Ok(None);
    };
    let entries = legend_entries(chart)?;
    if entries.is_empty() {
        return Ok(None);
    }
    let props = legend.text_properties;
    let font_px = chart.body_size_px(props);
    let widths = entries
        .iter()
        .map(|e| chart.body_width(props, &e.label))
        .collect::<Result<Vec<_>, _>>()?;
    let widest = widths.iter().copied().fold(0.0, f64::max);
    let lines = entries.iter().any(|e| e.key.is_long());
    let row_h = LEGEND_ROW_LINE * font_px + LEGEND_ROW_PAD;
    let n = entries.len() as f64;
    if matches!(legend.position, LegendPosition::T | LegendPosition::B) {
        let rooms: Vec<(f64, f64)> = entries
            .iter()
            .zip(&widths)
            .map(|(e, w)| (legend_key_room(e, font_px), *w))
            .collect();
        let (row_text_x, width) = row_legend(&rooms);
        let metrics = LegendMetrics {
            font_px,
            pitch: 0.0,
            text_x: 0.0,
            row: true,
            row_text_x,
        };
        Ok(Some((metrics, width, row_h)))
    } else {
        let key = if lines {
            LEGEND_LINE_KEY_COLUMN + line_key_extra(&entries)
        } else {
            0.0
        };
        let metrics = LegendMetrics {
            font_px,
            pitch: row_h,
            text_x: LEGEND_KEY + key,
            row: false,
            row_text_x: Vec::new(),
        };
        Ok(Some((
            metrics,
            LEGEND_KEY + key + widest + LEGEND_PAD_RIGHT,
            n * row_h,
        )))
    }
}

/// Where each legend entry's text starts and each row's top, for a legend whose manual
/// layout states its box's size: `None` for one sized automatically, whose entries sit as
/// [`legend_metrics`] places them.
///
/// Measured in PowerPoint 16.113 for Mac on three-entry legends given boxes of 240 x 162,
/// 768 x 54, 192 x 108 and 96 x 324 px: entries that fit side by side at their row width
/// run in one row, whatever the legend's position, with the room left over split into
/// equal gaps before, between and after them, and the row centred down the box. Entries
/// that do not fit stack, each centred in an equal share of the box's height, the column
/// centred across it.
pub(crate) fn manual_legend_places(
    chart: &Chart<'_, '_>,
    placed: Rect,
) -> Result<Option<Vec<(f64, f64)>>, RenderError> {
    let Some(legend) = chart.legend.as_ref() else {
        return Ok(None);
    };
    let Some(layout) = legend.layout.as_ref() else {
        return Ok(None);
    };
    if layout.width.is_none() || layout.height.is_none() {
        return Ok(None);
    }
    let entries = legend_entries(chart)?;
    if entries.is_empty() {
        return Ok(None);
    }
    let props = legend.text_properties;
    let font_px = chart.body_size_px(props);
    let mut widest = 0.0_f64;
    for e in &entries {
        widest = widest.max(chart.body_width(props, &e.label)?);
    }
    let lines = entries.iter().any(|e| e.key.is_long());
    let row_h = LEGEND_ROW_LINE * font_px + LEGEND_ROW_PAD;
    let n = entries.len() as f64;
    let row_key = if lines {
        LEGEND_LINE_KEY_ROW + line_key_extra(&entries)
    } else {
        0.0
    };
    let cell = widest + LEGEND_ROW_EXTRA + row_key;
    if n * cell <= placed.w {
        let gap = (placed.w - n * cell) / (n + 1.0);
        let top = placed.y + (placed.h - row_h) / 2.0;
        return Ok(Some(
            (0..entries.len())
                .map(|i| {
                    let start = placed.x + gap + i as f64 * (cell + gap);
                    (start + LEGEND_ROW_TEXT + row_key, top)
                })
                .collect(),
        ));
    }
    let column_key = if lines {
        LEGEND_LINE_KEY_COLUMN + line_key_extra(&entries)
    } else {
        0.0
    };
    let text_x = LEGEND_KEY + column_key;
    let left = placed.x + (placed.w - text_x - widest) / 2.0;
    let band = placed.h / n;
    Ok(Some(
        (0..entries.len())
            .map(|i| {
                (
                    left + text_x,
                    placed.y + i as f64 * band + (band - row_h) / 2.0,
                )
            })
            .collect(),
    ))
}
