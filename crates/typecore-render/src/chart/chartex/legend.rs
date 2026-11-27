//! The title and the legend around an extended chart's plot.

use slideglance_draw::{Affine, Group, Item};
use typecore_model::chartex::{PosAlign, SidePosition};
use typecore_text::drawn::label::Anchor;

use super::look::{
    Area, LEGEND_PT, LegendEntry, Look, PAD_BOTTOM, PAD_TOP, PX_PER_PT, ascent, centred_baseline,
    line_height, offset_px,
};
use crate::error::RenderError;

/// A title stating no size. The measured documents state theirs (13 pt); this is the 14 pt of
/// the chart style PowerPoint writes for a new extended chart.
const TITLE_PT: f64 = 14.0;
/// The most legend entries one chart lists. A legend taller than any page is cut off by
/// the frame anyway, and one entry to a category of a treemap a document chose to give
/// thousands would measure and draw all of them.
const MAX_LEGEND_ENTRIES: usize = 64;
/// How far in from the frame's edges a chart title aligned to one end and a legend aligned
/// to one end stand: 5.4 pt (`chartex-drawing`, `boxes`: a title at `min` started 5.7 pt
/// in, a legend's box at `min` or `max` stood 5.4 pt from the edge).
const INNER: f64 = 5.4 * PX_PER_PT;
/// A legend's box around its entries: 7.2 pt above and below, 8.88 pt left of the
/// swatches and 5.54 pt right of the text (`chartex-drawing`, `boxes`).
const LEGEND_PAD_Y: f64 = 7.2 * PX_PER_PT;
const LEGEND_PAD_LEFT: f64 = 8.88 * PX_PER_PT;
const LEGEND_PAD_RIGHT: f64 = 5.54 * PX_PER_PT;

impl Look<'_, '_, '_> {
    /// The title, over the chart or under it (`pos="b"`), centred on the frame or at one
    /// end of it as `align` says, in the box its `cx:spPr` states, taken off `area` unless it
    /// overlays the plot (`chartex-drawing`, `boxes`: a title at `min` started 5.7 pt in,
    /// one at `max` ended 5.77 pt short of the frame's right edge, one at the bottom stood
    /// on the frame's inner bottom edge and pushed the plot up as far as one at the top
    /// pushed it down).
    pub fn title(&self, w: f64, area: &mut Area) -> Result<Vec<Item>, RenderError> {
        let Some(title) = self.data.title.as_ref() else {
            return Ok(Vec::new());
        };
        if title.text.is_empty() {
            return Ok(Vec::new());
        }
        let look = self.text_look(title.text_properties, TITLE_PT, self.label_color())?;
        let size = look.size_pt * PX_PER_PT;
        let width = self.width(&look, &title.text);
        // A moved title stands its offset from its place, which the area below it does
        // not follow.
        let (shift_x, shift_y) = offset_px(title.offset);
        let bottom = title.position == Some(SidePosition::B);
        let top = if bottom {
            area.bottom() - line_height(size)
        } else {
            area.y
        } + shift_y;
        let left = match title.align {
            Some(PosAlign::Min) => 5.7 * PX_PER_PT,
            Some(PosAlign::Max) => w - 5.77 * PX_PER_PT - width,
            Some(PosAlign::Ctr | PosAlign::Unknown(_)) | None => (w - width) / 2.0,
        } + shift_x;
        let mut items = Vec::new();
        items.extend(self.text_box(&title.look, (left, top, width, line_height(size)))?);
        items.extend(self.text(
            &look,
            &title.text,
            (left, top + ascent(size)),
            Anchor::Start,
        )?);
        if !title.overlay {
            // The top value label of a waterfall and a histogram starts 4.5 px under the
            // title's box (`sales-dashboard#1`).
            if bottom {
                area.cut_bottom(line_height(size) + 4.5);
            } else {
                area.cut_top(line_height(size) + 4.5);
            }
        }
        Ok(items)
    }

    /// The legend, taken off `area` at the side the chart states and drawn the offset a
    /// moved legend stands from there.
    pub fn legend(
        &self,
        area: &mut Area,
        entries: &[LegendEntry],
    ) -> Result<Vec<Item>, RenderError> {
        let Some(legend) = self.data.legend.as_ref() else {
            return Ok(Vec::new());
        };
        let items = self.legend_in_place(area, entries)?;
        let (shift_x, shift_y) = offset_px(legend.offset);
        if items.is_empty() || (shift_x == 0.0 && shift_y == 0.0) {
            return Ok(items);
        }
        let mut moved = Group::new(items);
        moved.transform = Affine::translate(shift_x, shift_y);
        Ok(vec![Item::Group(moved)])
    }

    /// The legend at the place the chart gives it.
    fn legend_in_place(
        &self,
        area: &mut Area,
        entries: &[LegendEntry],
    ) -> Result<Vec<Item>, RenderError> {
        let Some(legend) = self.data.legend.as_ref() else {
            return Ok(Vec::new());
        };
        let entries = entries.get(..MAX_LEGEND_ENTRIES).unwrap_or(entries);
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let look = self.text_look(legend.text_properties, LEGEND_PT, self.label_color())?;
        let size = look.size_pt * PX_PER_PT;
        // The swatch is 9.6 px square and its text starts 4.8 px past it; entries in a row
        // are 9.7 px apart (`sales-dashboard#1`).
        let (swatch, gap, spacing) = (9.6, 4.8, 9.7);
        let widths: Vec<f64> = entries
            .iter()
            .map(|e| swatch + gap + self.width(&look, &e.text))
            .collect();
        let row_h = line_height(size);
        let mut out = Vec::new();
        let draw = |out: &mut Vec<Item>,
                    entry: &LegendEntry,
                    x: f64,
                    center_y: f64|
         -> Result<(), RenderError> {
            out.extend(self.rect(
                (x, center_y - swatch / 2.0, swatch, swatch),
                &entry.fill,
                None,
            )?);
            out.extend(self.text(
                &look,
                &entry.text,
                (x + swatch + gap, centred_baseline(center_y, size)),
                Anchor::Start,
            )?);
            Ok(())
        };
        let (fw, fh) = self.frame;
        match legend.position {
            SidePosition::T | SidePosition::B => {
                let total =
                    widths.iter().sum::<f64>() + spacing * (widths.len().saturating_sub(1)) as f64;
                // At `min` or `max` the legend's box stands at the frame's inner left or
                // right edge (`chartex-drawing`, `boxes`).
                let mut x = match legend.align {
                    Some(PosAlign::Min) => INNER + LEGEND_PAD_LEFT,
                    Some(PosAlign::Max) => fw - INNER - LEGEND_PAD_RIGHT - total,
                    Some(PosAlign::Ctr | PosAlign::Unknown(_)) | None => {
                        area.x + (area.w - total) / 2.0
                    }
                };
                // A legend row's centre is 24.2 px in from the frame's edge, and what is
                // laid out beside it starts 40.6 px in from the frame's top (46.1 px up from
                // its bottom) past the chart space's padding: `chartex-pareto` slide 2 (top)
                // and `sales-dashboard#1` (bottom).
                let bottom = legend.position == SidePosition::B;
                let (center_y, taken) = if bottom {
                    (area.bottom() + PAD_BOTTOM - 24.2, 46.1 - PAD_BOTTOM)
                } else {
                    (area.y - PAD_TOP + 24.2, 47.6 - PAD_TOP)
                };
                out.extend(self.text_box(
                    &legend.look,
                    (
                        x - LEGEND_PAD_LEFT,
                        center_y - row_h / 2.0 - LEGEND_PAD_Y,
                        total + LEGEND_PAD_LEFT + LEGEND_PAD_RIGHT,
                        row_h + 2.0 * LEGEND_PAD_Y,
                    ),
                )?);
                for (entry, width) in entries.iter().zip(&widths) {
                    draw(&mut out, entry, x, center_y)?;
                    x += width + spacing;
                }
                if legend.overlay {
                    // A legend over the plot takes no room from it.
                } else if bottom {
                    area.cut_bottom(taken);
                } else {
                    area.cut_top(taken);
                }
            }
            SidePosition::L | SidePosition::R | SidePosition::Unknown(_) => {
                let widest = widths.iter().copied().fold(0.0, f64::max);
                let total = row_h * entries.len() as f64;
                let left = legend.position == SidePosition::L;
                let x = if left { area.x } else { area.right() - widest };
                // At `min` or `max` the legend's box stands at the frame's inner top or
                // bottom edge (`chartex-drawing`, `boxes`).
                let first_top = match legend.align {
                    Some(PosAlign::Min) => INNER + LEGEND_PAD_Y,
                    Some(PosAlign::Max) => fh - INNER - LEGEND_PAD_Y - total,
                    Some(PosAlign::Ctr | PosAlign::Unknown(_)) | None => {
                        area.y + (area.h - total) / 2.0
                    }
                };
                out.extend(self.text_box(
                    &legend.look,
                    (
                        x - LEGEND_PAD_LEFT,
                        first_top - LEGEND_PAD_Y,
                        widest + LEGEND_PAD_LEFT + LEGEND_PAD_RIGHT,
                        total + 2.0 * LEGEND_PAD_Y,
                    ),
                )?);
                let mut center_y = first_top + row_h / 2.0;
                for entry in entries {
                    draw(&mut out, entry, x, center_y)?;
                    center_y += row_h;
                }
                // A legend over the plot takes no room from it: PowerPoint 16.114 for Mac drew
                // a column chart's columns across the whole frame under a legend at the right
                // stating `overlay="1"`, the legend where it stands beside them
                // (`testing/powerpoint-probes/chart-3d`, `g0-chartex` slides 3 and 4).
                if !legend.overlay {
                    if left {
                        area.cut_left(widest + 8.0);
                    } else {
                        area.cut_right(widest + 8.0);
                    }
                }
            }
        }
        Ok(out)
    }
}
