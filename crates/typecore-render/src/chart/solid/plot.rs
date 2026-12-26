//! The box a 3D chart is drawn in, laid out once for every kind: its size and depth, the
//! value scale along it, where each category and series stands, its walls and the view it is
//! fitted into the plot with.

use typecore_draw::Item;
use typecore_model::chart::{
    AxisCrosses, BarDirection, ChartGrouping, ChartType, TickLabelPosition,
};

use super::axes;
use super::lean::Lean;
use super::sides::Walls;
use super::space::{Space, View};
use super::walls;
use crate::chart::cartesian::category_count;
use crate::chart::cartesian::grid::{CategorySlots, PlotScale, plot_scale};
use crate::chart::cartesian::points::points_between_categories;
use crate::chart::context::Chart;
use crate::chart::scale::{AxisScale, Rect, baseline_ratio};
use crate::error::RenderError;

#[cfg(test)]
mod tests;

/// `c:gapWidth` and `c:gapDepth` where the chart states none, percent.
const GAP_WIDTH: f64 = 150.0;
const GAP_DEPTH: f64 = 150.0;

/// What of its axes a 3D chart is drawn without: the axes stand along the box's near edges whatever
/// they state.
pub(super) const PLAIN_AXES: &str = "where a 3D chart's axes cross, their reversed order or their labels' side, drawn as if left out";

/// A 3D chart's box laid out in a plot.
pub(super) struct Plot3d {
    /// The values run across the box (a bar chart's `c:barDir val="bar"`).
    pub horizontal: bool,
    /// The box's length along its values and along its categories, px before the fit.
    pub along_values: f64,
    pub cat_count: usize,
    pub scale: PlotScale,
    /// Where the points of a line, an area or a surface stand across the box: in the middles of
    /// their categories' slots or, under `c:crossBetween` `midCat`, on the ticks, the first on the
    /// box's left and the last on its right (`rooms` slides 52, 55 and 57, a box of the depth it
    /// has under `between`).
    pub points: CategorySlots,
    /// The points stand on the ticks, and their names with them.
    pub points_on_ticks: bool,
    pub layout: Layout,
    pub walls: Walls,
    pub space: Space,
    /// A surface chart stated as a flat one (`c:surfaceChart`): contours seen from above.
    contour: bool,
}

/// Whether the series of `chart` stand in rows into the depth: columns and bars grouped
/// `standard`, lines and areas unless they are stacked, and surfaces.
fn in_rows(chart: &Chart<'_, '_>) -> bool {
    match chart.chart_type {
        ChartType::Bar => chart.grouping == Some(ChartGrouping::Standard),
        ChartType::Surface => true,
        _ => !matches!(
            chart.grouping,
            Some(ChartGrouping::Stacked | ChartGrouping::PercentStacked)
        ),
    }
}

/// Whether the axes of `chart`, its values along `scale`, state nothing but what is drawn of them. An
/// axis that is not drawn (`c:delete`) counts for its order alone.
fn axes_are_plain(chart: &Chart<'_, '_>, scale: &AxisScale) -> bool {
    let axes = [
        chart.category_axis.as_ref(),
        chart.value_axis.as_ref(),
        chart.series_axis.as_ref(),
    ];
    if axes
        .iter()
        .flatten()
        .any(|axis| axis.reverse_order == Some(true))
    {
        return false;
    }
    let [category, value, series] = axes.map(|axis| axis.filter(|axis| axis.delete != Some(true)));
    // The values' axis crosses the categories before the first, the others the values at their least.
    let value_first = value.is_none_or(|axis| {
        axis.crosses_at
            .map_or(axis.crosses != Some(AxisCrosses::Max), |at| at <= 1.0)
    });
    let at_least = [category, series]
        .into_iter()
        .flatten()
        .all(|axis| baseline_ratio(scale, Some(axis)) < 1e-3);
    let low = [category, value, series]
        .into_iter()
        .flatten()
        .all(|axis| axis.tick_label_position != Some(TickLabelPosition::High));
    value_first && at_least && low
}

impl Plot3d {
    /// The box of `chart` in `plot`; `None` where it draws nothing.
    pub(super) fn of(
        chart: &Chart<'_, '_>,
        plot: (f64, f64, f64, f64),
    ) -> Result<Option<Self>, RenderError> {
        let cat_count = category_count(chart);
        let rows = in_rows(chart);
        if chart.series.is_empty() || cat_count == 0 || plot.2 <= 0.0 || plot.3 <= 0.0 {
            return Ok(None);
        }
        let view = View::of(chart);
        let horizontal = chart.bar_direction == Some(BarDirection::Bar);
        let counts = rows.then_some((chart.series.len(), cat_count));
        let (w, h) = box_size(&view, plot, horizontal, counts);
        let (along_values, along_categories) = if horizontal { (w, h) } else { (h, w) };
        let Some(scale) = plot_scale(chart, cat_count, along_values, horizontal)? else {
            return Ok(None);
        };
        if !axes_are_plain(chart, &scale.scale) {
            chart.env.note(PLAIN_AXES);
        }
        let layout = Layout::of(chart, &view, along_categories, cat_count, rows);
        let walls = Walls::of(chart, &view, h);
        let size = (w, h, layout.depth);
        let space = Space::fit(&view, plot, size, walls.bounds(size));
        Ok(Some(Self {
            horizontal,
            along_values,
            cat_count,
            scale,
            points: CategorySlots::of(chart, w, cat_count),
            points_on_ticks: chart.chart_type != ChartType::Bar
                && !points_between_categories(chart),
            layout,
            walls,
            space,
            contour: chart.chart_type == ChartType::Surface && !chart.three_d,
        }))
    }

    /// The axis up the box. That of contours, looked at along its length, keeps its marks and its
    /// names on the left as one standing on the page does, and the plot reaches down to the axis
    /// along the foot (`kinds` slides 11 to 13).
    pub(super) fn upright(&self) -> Lean {
        if self.contour {
            Lean::of(&self.space, self.walls.upright(&self.space))
        } else {
            Lean::up(&self.space, &self.walls)
        }
    }

    /// The share of the value axis `value` stands at, held to the axis.
    pub(super) fn ratio(&self, value: f64) -> f64 {
        self.scale.scale.ratio(value).clamp(0.0, 1.0)
    }

    /// What stands behind the series: the walls and the floor, the gridlines on them and the
    /// axis lines.
    pub(super) fn behind(&self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let mut out = walls::walls(chart, &self.space, &self.walls)?;
        out.extend(axes::gridlines(
            chart,
            &self.space,
            &self.walls,
            &self.scale.scale,
            self.horizontal,
        )?);
        out.extend(axes::axis_lines(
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
        let mut out = axes::axes(chart, self)?;
        if self.layout.rows {
            let names: Vec<String> = chart
                .series
                .iter()
                .map(|s| s.name.clone().unwrap_or_default())
                .collect();
            out.extend(axes::series_axis(chart, self, &names)?);
        }
        Ok(out)
    }
}

/// How the axes of a 3D chart's box lean on the page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Leans {
    /// The axis up the box, the one along its floor's open side and the one into its depth, along
    /// which only series in rows are named.
    pub upright: Lean,
    pub level: Lean,
    pub receding: Option<Lean>,
    /// The box's front lies flat on the page.
    pub flat_front: bool,
}

/// How the axes of `chart` lean with its box in `plot`; `None` where it draws nothing. An axis
/// along the floor that a box seen from below draws no names on leans, and takes its room, all the
/// same (`rooms` slides 65 and 74).
pub(crate) fn leans(chart: &Chart<'_, '_>, plot: Rect) -> Result<Option<Leans>, RenderError> {
    let Some(box3d) = Plot3d::of(chart, (plot.x, plot.y, plot.w, plot.h))? else {
        return Ok(None);
    };
    let (space, walls) = (&box3d.space, &box3d.walls);
    Ok(Some(Leans {
        upright: box3d.upright(),
        level: Lean::of(space, walls.level(space)),
        receding: box3d
            .layout
            .rows
            .then(|| Lean::of(space, walls.receding(space))),
        flat_front: space.front_is_flat(),
    }))
}

/// The box's width and height before the fit: the plot's, or `c:hPercent` of its width high where
/// the view states one, right-angle axes or not (`view` slides 13 and 14: hPercent 50 and 200 drew
/// boxes half and twice as high as wide). The percent is of the value axis in the category axis, so
/// the box of `horizontal` bars is that much of its height wide (`axes` slides 73 to 76).
///
/// The box of `rows`, series by categories, is as deep as its rows, and either height times the
/// mean of the two counts, a whole number, over the categories: `rows` slides 1 to 9 drew 1, 2, 3,
/// 4 and 6 series over 4 categories 0.5, 0.75, 0.75, 1 and 1.25 of the plot's shape high, 2 over 8
/// 0.625, 6 over 2 twice, and slides 24 to 26 the same under right-angle axes; hPercent 100 over 2
/// series and 4 categories drew 0.75 of the width (`rooms` slides 59 and 61).
fn box_size(
    view: &View,
    (_, _, w, h): (f64, f64, f64, f64),
    horizontal: bool,
    rows: Option<(usize, usize)>,
) -> (f64, f64) {
    let h = view.height_percent.map_or(h, |percent| {
        let share = percent / 100.0;
        if horizontal { w / share } else { w * share }
    });
    let share = rows.map_or(1.0, |(series, categories)| {
        ((series + categories) / 2) as f64 / categories.max(1) as f64
    });
    (w, h * share)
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
    pub depth: f64,
}

impl Layout {
    /// The layout of `cat_count` categories along `extent` of a box.
    fn of(chart: &Chart<'_, '_>, view: &View, extent: f64, cat_count: usize, rows: bool) -> Self {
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
        // A row is as deep as its category is wide, whatever the two gaps are, and `c:gapDepth`
        // leaves the bar its share in the row's middle (`rows` slides 10 to 15); a box of one
        // row is as deep as its bars and their gap.
        let percent = view.depth_percent / 100.0;
        let (row, bar_depth) = if rows {
            (slot * percent, slot * percent / (1.0 + gap_depth))
        } else {
            (bar * percent * (1.0 + gap_depth), bar * percent)
        };
        let depth = row * if rows { series as f64 } else { 1.0 };
        Self {
            slot,
            bar,
            gap,
            series,
            rows,
            stacked,
            row,
            bar_depth,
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
        let front = row * self.row + (self.row - self.bar_depth) / 2.0;
        (front, front + self.bar_depth)
    }
}
