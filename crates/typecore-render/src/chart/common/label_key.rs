//! The legend key a data label draws before its text (`c:showLegendKey`).

use slideglance_color::ResolvedColor;
use slideglance_draw::Item;
use typecore_text::drawn::label::Anchor;

use super::pt_px;
use crate::chart::context::Chart;
use crate::chart::paint::{rect_path, solid};
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// A label key's side, in multiples of the label's text size.
const KEY_EM: f64 = 0.549;
/// The room a label sets between its key and its text when it centres itself, pt.
const KEY_ROOM_PT: f64 = 1.5;
/// How far past the key's right edge the text starts, beyond half the key, pt.
const KEY_TEXT_PT: f64 = 2.25;

/// Where a data label's key and text stand.
///
/// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/ppt-findings`,
/// `label-key-9`, `label-key-14`, `label-key-20`, `label-key-cat-14`): a column chart's
/// labels of 9, 14 and 20 pt Calibri drew keys 4.94, 7.69 and 10.98 pt square in the series'
/// colour, centred on the line. The label is placed as a box of the key, 1.5 pt and its text,
/// the key at its left edge, while the text starts half a key and 2.25 pt past the key, so
/// it reaches past the box on the right: `12` at 14 pt stood its key from 91.20 to 98.89 pt
/// and its text from 104.99 pt, where without a key the text stood from 95.80 pt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LabelKey {
    /// The key's side, px.
    pub side: f64,
    /// The key's colour.
    pub color: ResolvedColor,
}

impl LabelKey {
    /// The key of a label of `size_pt` text in `color`.
    pub(crate) fn of(size_pt: f64, color: ResolvedColor) -> Self {
        Self {
            side: pt_px(KEY_EM * size_pt),
            color,
        }
    }

    /// The width a label of text `text_width` px wide places itself by, px.
    pub(crate) fn box_width(&self, text_width: f64) -> f64 {
        self.side + pt_px(KEY_ROOM_PT) + text_width
    }

    /// The left edge of the box `box_width` wide anchored at `x` by `anchor`.
    pub(crate) fn box_left(anchor: Anchor, x: f64, box_width: f64) -> f64 {
        match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - box_width / 2.0,
            Anchor::End => x - box_width,
        }
    }

    /// Where the text starts in a box whose left edge is `left`, px.
    pub(crate) fn text_left(&self, left: f64) -> f64 {
        left + 1.5 * self.side + pt_px(KEY_TEXT_PT)
    }

    /// The key drawn with its left edge at `left`, centred on `mid_y`.
    pub(crate) fn draw(
        &self,
        chart: &Chart<'_, '_>,
        left: f64,
        mid_y: f64,
    ) -> Result<Vec<Item>, RenderError> {
        let rect = Rect {
            x: left,
            y: mid_y - self.side / 2.0,
            w: self.side,
            h: self.side,
        };
        Ok(chart
            .env
            .path_item(rect_path(rect)?, Some(&solid(self.color)), None)?
            .into_iter()
            .collect())
    }
}
