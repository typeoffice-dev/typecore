//! The box a 3D chart is drawn in, laid out once for every kind: its size and depth, the
//! value scale along it, where each category and series stands, its walls and the view it is
//! fitted into the plot with.

use typecore_draw::Item;
use typecore_model::chart::{BarDirection, ChartGrouping, ChartType, TickLabelPosition};

use super::axes::{self, Place};
use super::crossing::Crossings;
use super::lean::Lean;
use super::lines::{self, axes_of};
use super::sides::{Edge, Walls};
use super::space::{DRAWN_ROOM_PT, MEASURED_PAST_PT, MEASURED_ROOM_PT, Space, View};
use super::walls;
use crate::chart::cartesian::axes::category_reversed;
use crate::chart::cartesian::category_count;
use crate::chart::cartesian::grid::{CategorySlots, PlotScale, plot_scale};
use crate::chart::cartesian::points::points_between_categories;
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::scale::{Rect, ScaleRoom, tick_label_position};
use crate::error::RenderError;

#[cfg(test)]
mod tests;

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
    /// Where the points of a line, an area or a surface stand across the box: in the middles of
    /// their categories' slots or, under `c:crossBetween` `midCat`, on the ticks, the first on the
    /// box's left and the last on its right (`rooms` slides 52, 55 and 57, a box of the depth it
    /// has under `between`).
    points: CategorySlots,
    /// The points stand on the ticks, and their names with them.
    pub points_on_ticks: bool,
    pub layout: Layout,
    pub walls: Walls,
    pub space: Space,
    /// Where the axes cross one another.
    pub crossings: Crossings,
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

impl Plot3d {
    /// The box of `chart` in `plot`; `None` where it draws nothing.
    pub(super) fn of(
        chart: &Chart<'_, '_>,
        plot: (f64, f64, f64, f64),
    ) -> Result<Option<Self>, RenderError> {
        Self::leaving(chart, plot, DRAWN_ROOM_PT)
    }

    /// The box of `chart` in `plot`, which under right-angle axes leaves `room` pt of it free
    /// ([`DRAWN_ROOM_PT`]).
    fn leaving(
        chart: &Chart<'_, '_>,
        plot: (f64, f64, f64, f64),
        room: f64,
    ) -> Result<Option<Self>, RenderError> {
        let cat_count = chart.slots();
        let rows = in_rows(chart);
        if chart.series.is_empty() || cat_count == 0 || plot.2 <= 0.0 || plot.3 <= 0.0 {
            return Ok(None);
        }
        let view = View::of(chart);
        let horizontal = chart.bar_direction == Some(BarDirection::Bar);
        let categories = category_count(chart).max(1);
        let counts = rows.then_some((chart.series.len(), categories));
        let (w, h) = box_size(&view, plot, horizontal, counts);
        let (along_values, along_categories) = if horizontal { (w, h) } else { (h, w) };
        let Some(scale) = plot_scale(chart, cat_count, horizontal)? else {
            return Ok(None);
        };
        let layout = Layout::of(
            chart,
            &view,
            along_categories,
            (cat_count, categories),
            rows,
        );
        let walls = Walls::of(chart, &view, h);
        let size = (w, h, layout.depth);
        let space = Space::fit(&view, plot, size, walls.bounds(size), pt_px(room));
        Ok(Some(Self {
            crossings: Crossings::of(chart, &scale.scale, horizontal),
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
    pub(super) fn upright(&self) -> Place {
        let at = self.crossings.upright;
        let leaning = |share: f64| {
            let edge = self.walls.upright(&self.space, share, at.low);
            let lean = if self.contour {
                Lean::of(&self.space, edge)
            } else {
                Lean::up(&self.space, &self.walls, edge)
            };
            (edge, lean)
        };
        Place {
            line: leaning(at.line),
            names: leaning(at.names),
        }
    }

    /// The axis across the box; `None` along the floor of a box seen from below.
    pub(super) fn level(&self) -> Option<Place> {
        let at = self.crossings.level;
        self.seen([at.line, at.names], |share| {
            self.walls.level(&self.space, share)
        })
    }

    /// The axis into the depth; `None` along the floor of a box seen from below.
    pub(super) fn receding(&self) -> Option<Place> {
        let at = self.crossings.receding;
        self.seen([at.line, at.names], |share| {
            self.walls.receding(&self.space, share)
        })
    }

    /// An axis whose line and names stand at the shares `at` up the box, along the edges `edge`
    /// gives.
    fn seen(&self, at: [f64; 2], edge: impl Fn(f64) -> Edge) -> Option<Place> {
        if at.contains(&0.0) && !self.space.seen_from_above() {
            return None;
        }
        let [line, names] = at.map(|share| {
            let edge = edge(share);
            (edge, Lean::of(&self.space, edge))
        });
        Some(Place { line, names })
    }

    /// Whether the axis into the depth draws a line of its own: one of rows that crosses the values
    /// off the floor and off the plane the categories' axis outlines.
    pub(super) fn own_receding_line(&self) -> bool {
        let line = self.crossings.receding.line;
        self.layout.rows && line > 0.0 && (line - self.crossings.level.line).abs() > 1e-9
    }

    /// Where the points of category `c` stand across the box, from its left.
    pub(super) fn point_across(&self, c: usize) -> f64 {
        let middle = self.points.middle(c);
        if self.layout.categories_turned {
            self.space.w - middle
        } else {
            middle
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
        out.extend(lines::gridlines(
            chart,
            &self.space,
            &self.walls,
            &self.scale.scale,
            self.horizontal,
        )?);
        out.extend(lines::behind(chart, self)?);
        Ok(out)
    }

    /// What stands over the series: the open sides of the planes inside the box, the axes' marks
    /// and labels, and the series axis of a box of rows.
    pub(super) fn over(&self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let mut out = lines::over(chart, self)?;
        out.extend(axes::axes(chart, self)?);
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
    /// The axis up the box, the one across it and the one into its depth, along which only series
    /// in rows are named: each as the edge its names stand at leans.
    pub upright: Lean,
    pub level: Lean,
    pub receding: Option<Lean>,
    /// The names of the axis up the box stand over the box, beside an axis seen from behind.
    pub upright_over_box: bool,
    /// The names of the axis across the box and of the one into its depth stand inside the box,
    /// beside an axis there.
    pub level_inside: bool,
    pub receding_inside: bool,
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
    let (space, walls, crossings) = (&box3d.space, &box3d.walls, &box3d.crossings);
    let inside = |share: f64| share > 0.0 && share < 1.0;
    Ok(Some(Leans {
        upright: box3d.upright().names.1,
        level: Lean::of(space, walls.level(space, crossings.level.names)),
        receding: box3d
            .layout
            .rows
            .then(|| Lean::of(space, walls.receding(space, crossings.receding.names))),
        upright_over_box: walls.from_behind
            && tick_label_position(axes_of(chart, box3d.horizontal).0)
                .is_none_or(|at| at == TickLabelPosition::NextTo),
        level_inside: inside(crossings.level.names),
        receding_inside: inside(crossings.receding.names),
        flat_front: space.front_is_flat(),
    }))
}

/// The lengths the value axis of a 3D `chart` chooses its automatic unit by: what it measures on the page in a
/// box fitted into `room` as if no labels stood beside it ([`MEASURED_ROOM_PT`]). `None` for a flat chart and
/// for one that draws nothing.
pub(crate) fn scale_room(
    chart: &Chart<'_, '_>,
    room: Rect,
) -> Result<Option<ScaleRoom>, RenderError> {
    if !chart.three_d || chart.is_combo {
        return Ok(None);
    }
    let past = if View::of(chart).right_angle {
        pt_px(MEASURED_PAST_PT)
    } else {
        0.0
    };
    let plot = (
        room.x - past,
        room.y - past,
        room.w + 2.0 * past,
        room.h + 2.0 * past,
    );
    let Some(box3d) = Plot3d::leaving(chart, plot, MEASURED_ROOM_PT)? else {
        return Ok(None);
    };
    let along = |edge: Edge| {
        let (from, to) = (box3d.space.page(edge.from), box3d.space.page(edge.to));
        libm::hypot(to.x - from.x, to.y - from.y)
    };
    let crossings = &box3d.crossings;
    Ok(Some(ScaleRoom {
        across: along(box3d.walls.level(&box3d.space, crossings.level.names)),
        up: along(box3d.walls.upright(
            &box3d.space,
            crossings.upright.names,
            crossings.upright.low,
        )),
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
    /// The length of the box along its categories.
    extent: f64,
    /// The categories run from the box's far end, and the series from its back.
    pub categories_turned: bool,
    pub series_turned: bool,
}

impl Layout {
    /// The layout of `categories` along `extent` of a box divided into `slots`.
    ///
    /// A date axis may have more slots than categories, whose bars are as wide as the slots leave them. The box is
    /// as deep as that of the categories side by side: PowerPoint 16.114 for Mac drew columns and a line over four
    /// of nine days in boxes as deep as those of four categories (`testing/powerpoint-probes/chart-drawing`,
    /// `dates`).
    fn of(
        chart: &Chart<'_, '_>,
        view: &View,
        extent: f64,
        (slots, categories): (usize, usize),
        rows: bool,
    ) -> Self {
        let series = chart.series.len();
        let gap = chart.gap_width.unwrap_or(GAP_WIDTH).max(0.0) / 100.0;
        let gap_depth = chart.gap_depth.unwrap_or(GAP_DEPTH).max(0.0) / 100.0;
        let stacked = matches!(
            chart.grouping,
            Some(ChartGrouping::Stacked | ChartGrouping::PercentStacked)
        );
        let slot = extent / slots as f64;
        let across = if rows || stacked { 1.0 } else { series as f64 };
        let bar = slot / (across + gap);
        let wide = extent / categories as f64;
        // A row is as deep as its category is wide, whatever the two gaps are, and `c:gapDepth`
        // leaves the bar its share in the row's middle (`rows` slides 10 to 15); a box of one
        // row is as deep as its bars and their gap.
        let percent = view.depth_percent / 100.0;
        let (row, bar_depth) = if rows {
            (wide * percent, wide * percent / (1.0 + gap_depth))
        } else {
            let deep = wide / (across + gap) * percent;
            (deep * (1.0 + gap_depth), deep)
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
            extent,
            categories_turned: category_reversed(chart),
            series_turned: rows
                && chart.series_axis.as_ref().and_then(|a| a.reverse_order) == Some(true),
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
        if self.categories_turned {
            (self.extent - left - self.bar, self.extent - left)
        } else {
            (left, left + self.bar)
        }
    }

    /// How far into the box series `s` of `count` at the axis's points stands.
    pub(super) fn point_into(&self, s: usize, count: usize) -> f64 {
        let share = s as f64 / count.saturating_sub(1).max(1) as f64;
        self.depth
            * if self.series_turned {
                1.0 - share
            } else {
                share
            }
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
        if self.series_turned {
            (self.depth - front - self.bar_depth, self.depth - front)
        } else {
            (front, front + self.bar_depth)
        }
    }
}
