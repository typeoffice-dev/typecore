//! The box a 3D chart is drawn in, laid out once for every kind: its size and depth, the
//! value scale along it, where each category and series stands, its walls and the view it is
//! fitted into the plot with.

use typecore_draw::Item;
use typecore_model::chart::{BarDirection, ChartGrouping, ChartType};

use super::space::{Space, View};
use super::walls::{self, Walls};
use crate::chart::cartesian::category_count;
use crate::chart::cartesian::grid::{PlotScale, plot_scale};
use crate::chart::context::Chart;
use crate::error::RenderError;

/// The depth the box adds to its rows under right-angle axes, as a share of its width: fitted to `view` slides 1, 11
/// and 12 and `bars` slides 1, 6, 7, 9 and 10, whose depths came out
/// `depthPercent / 100 x bar width x (1 + gapDepth / 100)` plus this share of the width within
/// 0.002 of it. The share is the measurement. A turned box adds none: its tick marks came out
/// 0.14 pt off without and 1.2 pt off with it (`view`, `light`).
const DEPTH_EXTRA: f64 = 0.0079;

/// `c:gapWidth` and `c:gapDepth` where the chart states none, percent.
const GAP_WIDTH: f64 = 150.0;
const GAP_DEPTH: f64 = 150.0;

/// A 3D chart's box laid out in a plot.
pub(super) struct Plot3d {
    /// The values run across the box (a bar chart's `c:barDir val="bar"`).
    pub horizontal: bool,
    /// The box's length along its values and along its categories, px before the fit.
    pub along_values: f64,
    pub cat_count: usize,
    pub scale: PlotScale,
    pub layout: Layout,
    pub walls: Walls,
    pub space: Space,
}

impl Plot3d {
    /// The box of `chart` in `plot`, its series in rows into the depth where `rows`; `None`
    /// where it draws nothing.
    pub(super) fn of(
        chart: &Chart<'_, '_>,
        plot: (f64, f64, f64, f64),
        rows: bool,
    ) -> Result<Option<Self>, RenderError> {
        let cat_count = category_count(chart);
        if chart.series.is_empty() || cat_count == 0 || plot.2 <= 0.0 || plot.3 <= 0.0 {
            return Ok(None);
        }
        let view = View::of(chart);
        let (w, h) = box_size(&view, plot);
        let horizontal = chart.bar_direction == Some(BarDirection::Bar);
        let (along_values, along_categories) = if horizontal { (w, h) } else { (h, w) };
        let Some(scale) = plot_scale(chart, cat_count, along_values, horizontal)? else {
            return Ok(None);
        };
        let layout = Layout::of(chart, &view, along_categories, w, cat_count, rows);
        let walls = Walls::of(chart, &view, h);
        // A surface's series run as far into the box as its categories run across it, times
        // `c:depthPercent` (`kinds` slides 11 to 13: the top view drew a square).
        let depth = if chart.chart_type == ChartType::Surface {
            w * view.depth_percent / 100.0
        } else {
            layout.depth
        };
        let size = (w, h, depth);
        let space = Space::fit(&view, plot, size, walls.bounds(size));
        Ok(Some(Self {
            horizontal,
            along_values,
            cat_count,
            scale,
            layout,
            walls,
            space,
        }))
    }

    /// The share of the value axis `value` stands at, held to the axis.
    pub(super) fn ratio(&self, value: f64) -> f64 {
        self.scale.scale.ratio(value).clamp(0.0, 1.0)
    }

    /// What stands behind the series: the walls and the floor, the gridlines on them and the
    /// axis lines.
    pub(super) fn behind(&self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let mut out = walls::walls(chart, &self.space, &self.walls)?;
        out.extend(walls::gridlines(
            chart,
            &self.space,
            &self.walls,
            &self.scale.scale,
            self.horizontal,
        )?);
        out.extend(walls::axis_lines(
            chart,
            &self.space,
            &self.walls,
            self.horizontal,
        )?);
        Ok(out)
    }

    /// What stands over the series: the axes' marks and labels, and the series axis of a box
    /// of rows.
    pub(super) fn over(&self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let mut out = walls::axes(
            chart,
            &self.space,
            &self.walls,
            &self.scale.scale,
            self.cat_count,
            self.horizontal,
        )?;
        if self.layout.rows {
            let names: Vec<String> = chart
                .series
                .iter()
                .map(|s| s.name.clone().unwrap_or_default())
                .collect();
            let at_points = chart.chart_type == ChartType::Surface;
            out.extend(walls::series_axis(
                chart,
                &self.space,
                &self.walls,
                &names,
                at_points,
            )?);
        }
        Ok(out)
    }
}

/// The box's width and height before the fit: the plot's, its height `c:hPercent` of its
/// width where a turned view states one (`view` slide 14: hPercent 200 drew a box twice as
/// tall as wide). Right-angle axes keep the plot's proportions (`view` slide 13 drew
/// hPercent 50 as the default).
fn box_size(view: &View, (_, _, w, h): (f64, f64, f64, f64)) -> (f64, f64) {
    match view.height_percent {
        Some(percent) if !view.right_angle => (w, w * percent / 100.0),
        _ => (w, h),
    }
}

/// Where the bars stand across and into the box.
pub(super) struct Layout {
    slot: f64,
    bar: f64,
    gap: f64,
    series: usize,
    /// One series per row into the depth (`c:grouping val="standard"`).
    pub rows: bool,
    stacked: bool,
    row: f64,
    bar_depth: f64,
    extra: f64,
    pub depth: f64,
}

impl Layout {
    /// The layout of `cat_count` categories along `extent` of a box `w` wide.
    fn of(
        chart: &Chart<'_, '_>,
        view: &View,
        extent: f64,
        w: f64,
        cat_count: usize,
        rows: bool,
    ) -> Self {
        let series = chart.series.len();
        let gap = chart.gap_width.unwrap_or(GAP_WIDTH).max(0.0) / 100.0;
        let gap_depth = chart.gap_depth.unwrap_or(GAP_DEPTH).max(0.0) / 100.0;
        let stacked = matches!(
            chart.grouping,
            Some(ChartGrouping::Stacked | ChartGrouping::PercentStacked)
        );
        let slot = extent / cat_count as f64;
        let across = if rows || stacked { 1.0 } else { series as f64 };
        let bar = slot / (across + gap);
        let bar_depth = bar * view.depth_percent / 100.0;
        let row = bar_depth * (1.0 + gap_depth);
        let extra = if view.right_angle {
            DEPTH_EXTRA * w
        } else {
            0.0
        };
        let depth = row * if rows { series as f64 } else { 1.0 } + extra;
        Self {
            slot,
            bar,
            gap,
            series,
            rows,
            stacked,
            row,
            bar_depth,
            extra,
            depth,
        }
    }

    /// The left and right of series `s`'s bar in category `c`.
    pub(super) fn across(&self, c: usize, s: usize) -> (f64, f64) {
        let left = c as f64 * self.slot + self.bar * self.gap / 2.0;
        let left = if self.rows || self.stacked {
            left
        } else {
            left + s as f64 * self.bar
        };
        (left, left + self.bar)
    }

    /// The front and back of series `s`'s bars.
    pub(super) fn along(&self, s: usize) -> (f64, f64) {
        // The first series stands in the front row (`bars` slide 4).
        let row = if self.rows {
            s.min(self.series - 1) as f64
        } else {
            0.0
        };
        let front = self.extra / 2.0 + row * self.row + (self.row - self.bar_depth) / 2.0;
        (front, front + self.bar_depth)
    }
}
