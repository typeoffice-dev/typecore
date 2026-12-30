//! The lines of an extended chart's column plot: the plot surface's box, the gridlines, and
//! the axis lines with their tick marks.

use typecore_draw::Item;
use typecore_model::chart::ShapeLook;
use typecore_model::chartex::TickMarksType;

use super::axes::{Axes, Plot};
use super::look::{Area, LINE_PX, Look, PX_PER_PT};
use crate::chart::paint::{line_or, plain_line};
use crate::error::RenderError;
use crate::spec::OutlineSpec;

/// How far a major tick mark runs on each side it is drawn on: 2.88 pt, `out`, `in` and
/// `cross` on both axes (`chartex-drawing`, `axes`).
const MAJOR_TICK: f64 = 2.88 * PX_PER_PT;
/// How far a minor tick mark runs on each side: 1.8 pt (drawn 1.68 and 1.92 pt, snapped
/// to the device's pixels), `chartex-drawing`, `axes`.
const MINOR_TICK: f64 = 1.8 * PX_PER_PT;

/// How far the plot surface's box stands outside the plot: 1.2 pt left and right, 0.96 pt
/// above and below (`chartex-drawing`, `boxes`).
const SURFACE_OUTSET: (f64, f64) = (1.2 * PX_PER_PT, 0.96 * PX_PER_PT);

/// How far a tick mark of `kind` runs inside and outside its axis, each `length` long.
fn tick_extent(kind: Option<&TickMarksType>, length: f64) -> (f64, f64) {
    match kind {
        Some(TickMarksType::In) => (length, 0.0),
        Some(TickMarksType::Out) => (0.0, length),
        Some(TickMarksType::Cross) => (length, length),
        Some(TickMarksType::None | TickMarksType::Unknown(_)) | None => (0.0, 0.0),
    }
}

impl Look<'_, '_, '_> {
    /// The plot surface's fill and border, where `cx:plotSurface` states them.
    pub(super) fn surface(&self, rect: &Area) -> Result<Option<Item>, RenderError> {
        let look = &self.data.plot_surface;
        if look.fill.is_none() && look.line.is_none() {
            return Ok(None);
        }
        let (dx, dy) = SURFACE_OUTSET;
        let fill = self.fill_of(look, self.background())?;
        let line = self.stated_line(look)?;
        self.rect(
            (
                rect.x - dx,
                rect.y - dy,
                rect.w + 2.0 * dx,
                rect.h + 2.0 * dy,
            ),
            &fill,
            line.as_ref(),
        )
    }

    /// The line `look` states, `None` where it states none or one of no fill.
    pub(super) fn stated_line(
        &self,
        look: &ShapeLook<'_>,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        let unstated = plain_line(self.line_color(), LINE_PX);
        let stated = self.env.drawn_outline(look.line)?;
        Ok(stated.and_then(|line| line_or(Some(&line), Some(&unstated))))
    }

    /// The minor and major gridlines of the value axis and the category axis's gridlines at
    /// the band bounds. Major gridlines stating no line draw in the line colour 0.75 pt;
    /// minor gridlines stating none draw nothing (`chartex-drawing`, `axes`).
    pub(super) fn gridlines(
        &self,
        plot: &Plot,
        axes: &Axes<'_, '_>,
    ) -> Result<Vec<Item>, RenderError> {
        let r = &plot.rect;
        let mut out = Vec::new();
        let horizontal = |values: &[f64], line: &OutlineSpec, out: &mut Vec<Item>| {
            for v in values {
                let y = plot.y(*v);
                out.extend(self.stroke((r.x, y), (r.right(), y), line)?);
            }
            Ok::<(), RenderError>(())
        };
        if let Some(look) = axes.value.and_then(|a| a.minor_gridlines)
            && let Some(line) = self.stated_line(&look)?
        {
            horizontal(&plot.minor, &line, &mut out)?;
        }
        if let Some(look) = axes.value.and_then(|a| a.major_gridlines)
            && let Some(line) = self.default_line(&look)?
        {
            horizontal(&plot.values, &line, &mut out)?;
        }
        if let Some(look) = axes.category.and_then(|a| a.major_gridlines)
            && let Some(line) = self.default_line(&look)?
            && plot.bands > 0
        {
            let band = r.w / plot.bands as f64;
            for i in 0..=plot.bands {
                let x = r.x + band * i as f64;
                out.extend(self.stroke((x, r.y), (x, r.bottom()), &line)?);
            }
        }
        Ok(out)
    }

    /// The line `look` states, else the line colour 0.75 pt; `None` for a line of no fill.
    fn default_line(&self, look: &ShapeLook<'_>) -> Result<Option<OutlineSpec>, RenderError> {
        let outline = self.env.outline(look.line)?;
        let unstated = plain_line(self.line_color(), LINE_PX);
        Ok(line_or(outline.as_ref(), Some(&unstated)))
    }

    /// The category axis line at zero (or the plot's bottom) and the value axis line at the
    /// plot's left, with their tick marks, drawn over the series as PowerPoint draws them.
    /// An axis's `cx:spPr` line takes the place of the line colour 0.75 pt, for its tick
    /// marks too, and a line of no fill draws neither (`chartex-drawing`, `axes`).
    pub fn axis_lines(&self, plot: &Plot, axes: &Axes<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let zero = if plot.lo <= 0.0 && plot.hi >= 0.0 {
            plot.y(0.0)
        } else {
            plot.rect.bottom()
        };
        let r = &plot.rect;
        let mut out = Vec::new();
        let unstated = ShapeLook::default();
        let cat_look = axes.category.map_or(&unstated, |a| &a.line);
        if let Some(line) = self.default_line(cat_look)? {
            out.extend(self.stroke((r.x, zero), (r.right(), zero), &line)?);
            if let Some(axis) = axes.category
                && plot.bands > 0
            {
                // Major marks at the band bounds, minor ones at the bounds and the bands'
                // middles; `out` runs down, away from the plot.
                let band = r.w / plot.bands as f64;
                let marks = [
                    (
                        axis.minor_tick_marks.as_ref(),
                        MINOR_TICK,
                        2 * plot.bands,
                        band / 2.0,
                    ),
                    (axis.major_tick_marks.as_ref(), MAJOR_TICK, plot.bands, band),
                ];
                for (kind, length, count, step) in marks {
                    let (inside, outside) = tick_extent(kind, length);
                    if inside + outside == 0.0 {
                        continue;
                    }
                    for i in 0..=count {
                        let x = r.x + step * i as f64;
                        out.extend(self.stroke((x, zero - inside), (x, zero + outside), &line)?);
                    }
                }
            }
        }
        let value_look = axes.value.map_or(&unstated, |a| &a.line);
        if let Some(line) = self.default_line(value_look)? {
            out.extend(self.stroke((r.x, r.y), (r.x, r.bottom()), &line)?);
            if let Some(axis) = axes.value {
                // `out` runs left, away from the plot.
                let marks = [
                    (axis.minor_tick_marks.as_ref(), MINOR_TICK, &plot.minor),
                    (axis.major_tick_marks.as_ref(), MAJOR_TICK, &plot.values),
                ];
                for (kind, length, values) in marks {
                    let (inside, outside) = tick_extent(kind, length);
                    if inside + outside == 0.0 {
                        continue;
                    }
                    for v in values {
                        let y = plot.y(*v);
                        out.extend(self.stroke((r.x - outside, y), (r.x + inside, y), &line)?);
                    }
                }
            }
        }
        Ok(out)
    }
}
