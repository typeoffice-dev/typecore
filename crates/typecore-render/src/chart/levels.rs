//! Multi-level category labels: a category axis whose labels have outer
//! levels (`<c:multiLvlStrRef>`), such as a region over a quarter over a
//! year.
//!
//! The innermost level is the chart's categories, whose names stand along the
//! axis as those of any other. Each outer level has its own row beyond them, a name
//! centred on the group it names, and dividers stand between the groups: one through the row of
//! the categories at every boundary the axis draws a tick mark at, and at each end of a group
//! through the rows of every level it ends in. An axis stating `majorTickMark none` draws
//! no divider through the row of the categories where no level starts a group.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `tiers`: a row takes
//! [`LEVEL_GAP`], what its names reach away from the axis and what they keep clear of it, on
//! whichever side of the plot the axis has its labels, from 5 pt in from the frame's edge.
//! `<c:noMultiLvlLbl val="1"/>` draws no rows: a group's name goes under its first point's, on a
//! line of its own ([`flattened`]).

use std::iter;

use typecore_draw::Item;
use typecore_model::chart::{
    ChartAxis, ChartCategoryLabel, ChartData, MAX_CATEGORY_LEVELS, TickMark,
};

use crate::chart::cartesian::axes::{category_labels_drawn, category_reversed, horizontal_bars};
use crate::chart::cartesian::grid::{CategorySlots, named_slots};
use crate::chart::common::UNSTATED_TICK_MARK;
use crate::chart::common::axis::{AxisText, Group, Names, Stand, axis_line, axis_text};
use crate::chart::context::Chart;
use crate::chart::layout::sides::axis_sides;
use crate::chart::paint::segment;
use crate::chart::snap;
use crate::error::RenderError;
use crate::spec::OutlineSpec;

/// What the row of a level keeps clear beyond its names, px: 0.75 pt at 8 to 32 pt, beside bars and along columns
/// (`testing/powerpoint-probes/chart-drawing`, `tiers`).
pub(crate) const LEVEL_GAP: f64 = 1.0;

/// The most levels a category axis draws: [`MAX_CATEGORY_LEVELS`], the
/// bound the model keeps, so a chart asks for no more rows than any chart
/// has.
pub(crate) const MAX_LEVELS: usize = MAX_CATEGORY_LEVELS;

/// The most groups one outer level draws a label and a divider for. A
/// level this wide has groups narrower than a label can be read in on any
/// plot a page holds, and the labels' number is what a document's markup, not
/// its page, decides; the groups past it are left undrawn.
pub(crate) const MAX_LEVEL_GROUPS: usize = 1024;

/// The most category boundaries a multi-level axis draws a divider at.
/// Past this the slots of a plot under 2000 px are narrower than half a
/// pixel, so a further divider falls on the pixels of the one before it;
/// the axis's far edge is drawn however many categories there are.
pub(crate) const MAX_LEVEL_POINTS: usize = 4096;

/// The most characters of one label that are drawn: a document's label can be
/// any length, and no label of an axis or a table is read past this.
pub(crate) const MAX_LABEL_CHARS: usize = 128;

/// `label` cut to [`MAX_LABEL_CHARS`] characters.
pub(crate) fn clipped_label(label: &str) -> String {
    label.chars().take(MAX_LABEL_CHARS).collect()
}

/// The outer levels `chart` draws, innermost first, each as the groups it
/// names: `(first point, label)` in point order, kept to the points the
/// chart has. Empty for an axis of one level.
pub(crate) fn outer_levels<'c>(
    chart: &'c ChartData<'_>,
    count: usize,
) -> Vec<Vec<(usize, &'c str)>> {
    chart
        .category_levels
        .iter()
        .take(MAX_LEVELS)
        .map(|level| level_groups(level, count))
        .filter(|groups| !groups.is_empty())
        .collect()
}

/// One level's groups: the labels at points the chart has, in point
/// order, one to a point and at most [`MAX_LEVEL_GROUPS`] of them.
fn level_groups(level: &[ChartCategoryLabel], count: usize) -> Vec<(usize, &str)> {
    let mut groups: Vec<(usize, &str)> = level
        .iter()
        .filter_map(|l| usize::try_from(l.idx).ok().map(|i| (i, l.label.as_str())))
        .filter(|(i, _)| *i < count)
        .collect();
    groups.sort_by_key(|(i, _)| *i);
    groups.dedup_by_key(|(i, _)| *i);
    groups.truncate(MAX_LEVEL_GROUPS);
    groups
}

/// Whether the chart's category axis draws its outer levels as rows of
/// their own.
pub(crate) fn draws_level_rows(chart: &ChartData<'_>) -> bool {
    !chart.category_levels.is_empty()
        && chart
            .category_axis
            .as_ref()
            .and_then(|a| a.no_multi_level_labels)
            != Some(true)
}

/// The groups of each outer level the category axis of `chart` draws a row of, the innermost first: how many of its
/// slots each spans, and its name.
pub(crate) fn level_groups_of<'c>(chart: &'c Chart<'_, '_>) -> Vec<Vec<Group<'c>>> {
    if !draws_level_rows(chart) {
        return Vec::new();
    }
    let count = chart.slots().saturating_sub(chart.empty.before);
    let extent = level_extent(chart, count);
    let spans = |groups: Vec<(usize, &'c str)>| {
        let ends = groups.iter().skip(1).map(|(first, _)| *first);
        let ends: Vec<usize> = ends.chain(iter::once(extent)).collect();
        let named = groups.iter().zip(ends);
        named
            .map(|((first, name), end)| (end - first, *name))
            .collect()
    };
    outer_levels(chart, count).into_iter().map(spans).collect()
}

/// Where the last group of each outer level ends: the point count the multi-level cache
/// states where it is past the chart's `count` points, else `count`.
///
/// PowerPoint 16.114 for Mac drew five columns under a two-level cache counting 7 points
/// with its last outer label centred over points 3 to 7, at the plot's right edge, and no
/// divider at that edge (`testing/powerpoint-probes/unprobed-rows`, `charts` slides 9 and
/// 10).
fn level_extent(chart: &ChartData<'_>, count: usize) -> usize {
    chart
        .category_level_count
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n > count)
        .map_or(count, |n| n.min(count + MAX_LEVEL_POINTS))
}

/// The dividers of an axis: for each boundary that has one, from the axis's row `from` to
/// row `to` (row 0 is the leaf row, row `n` the `n`th outer level's), and how many boundaries
/// were considered (at most [`MAX_LEVEL_POINTS`]).
///
/// PowerPoint 16.114 for Mac drew with tick marks out, in or across a divider through the leaf
/// row at every boundary that stands a multiple of `c:tickMarkSkip` points from the start, and
/// with none only at the groups' edges. A group's divider through the outer rows stands
/// `skip - 1` boundaries after the group's first point, the first group's at the axis's start
/// and none past the last boundary, so the end of the axis has one only where a group's
/// shifted start falls there (`testing/powerpoint-probes/axis-readings`, `levels`,
/// `levels-skip`: with 5 points and a skip of 2 the outer dividers stood at 0 and 4, with a
/// skip of 3 at 0 and 5, with a skip of 5 at 0). The far edge of an axis whose last groups
/// reach past it (`extent`) draws none. Counted in one pass over the groups, so the work is
/// the groups and the boundaries drawn, not their product.
fn divider_spans(
    levels: &[Vec<(usize, &str)>],
    count: usize,
    extent: usize,
    leaf_dividers: bool,
    skip: usize,
) -> (Vec<(usize, usize, usize)>, usize) {
    let drawn = count.min(MAX_LEVEL_POINTS);
    let skip = skip.max(1);
    // How many outer rows each boundary's divider runs through.
    let mut outer = vec![0_usize; drawn + 1];
    for groups in levels {
        for (first, _) in groups {
            if *first == 0 {
                continue;
            }
            if let Some(rows) = outer.get_mut(first + skip - 1) {
                *rows += 1;
            }
        }
    }
    outer[0] = levels.len();
    if count <= drawn && skip == 1 {
        outer[count] = if extent > count { 0 } else { levels.len() };
    }
    let mut spans = Vec::new();
    for (boundary, rows) in outer.iter().enumerate() {
        let far_edge = boundary == count && extent > count;
        let leaf = !far_edge
            && if leaf_dividers {
                boundary.is_multiple_of(skip)
            } else {
                *rows > 0
            };
        let (from, to) = (usize::from(!leaf), 1 + rows);
        if from < to {
            spans.push((boundary, from, to));
        }
    }
    (spans, drawn)
}

/// Whether the dividers run through the leaf row at every boundary: the axis has major tick
/// marks.
fn leaf_dividers(axis: &ChartAxis<'_>) -> bool {
    axis.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK) != TickMark::None
}

/// Every how many points the axis draws a tick mark: `c:tickMarkSkip`, 1 where unstated.
fn tick_mark_skip(axis: &ChartAxis<'_>) -> usize {
    axis.tick_mark_skip.map_or(1, |n| n.max(1) as usize)
}

/// The line the dividers of `axis` are drawn with.
fn divider_line(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
) -> Result<Option<OutlineSpec>, RenderError> {
    let stated = chart.env.outline(axis.line)?;
    Ok(axis_line(chart, stated.as_ref()))
}

/// The rows the outer levels of a category axis stand in, laid out along it: under or over the plot, one beyond
/// another from the row of the axis's own names, or beside the plot of horizontal bars, each name turned to read
/// upward.
///
/// The axis's own line and the names of its first row are drawn by the chart; this is what the levels add to
/// them.
pub(crate) struct LevelRows<'c, 'd, 'e> {
    chart: &'c Chart<'d, 'e>,
    axis: &'c ChartAxis<'e>,
    text: AxisText,
    names: &'c Names,
    levels: Vec<Vec<(usize, &'c str)>>,
    /// The part of the plot the categories take, `(x, y, w, h)`.
    plot: (f64, f64, f64, f64),
    count: usize,
    slots: CategorySlots,
    /// Where the last group of each level ends ([`level_extent`]).
    extent: usize,
    /// The categories run from the right, or from the top.
    turned: bool,
    /// The rows stand beside the plot.
    beside: bool,
    /// Where the first row starts, and which way the rows run from there: 1 right or down, -1 left or up.
    base: f64,
    away: f64,
    /// How far from the first row's start each row starts, and where the last ends, px.
    edges: Vec<f64>,
}

impl<'c, 'd, 'e> LevelRows<'c, 'd, 'e> {
    /// The rows of the category axis of `chart` along the plot `plot` of `cat_count` categories, whose names
    /// `chart` holds as they are set; `None` where it draws none.
    pub(crate) fn of(
        chart: &'c Chart<'d, 'e>,
        plot: (f64, f64, f64, f64),
        cat_count: usize,
    ) -> Result<Option<Self>, RenderError> {
        let axis = chart.category_axis.as_ref();
        let axis = axis.filter(|axis| category_labels_drawn(Some(*axis)));
        let names = chart.names.filter(|names| !names.levels.is_empty());
        let (Some(axis), Some(names)) = (axis, names) else {
            return Ok(None);
        };
        let (beside, sides) = (horizontal_bars(chart), axis_sides(chart));
        let (x, y, w, h) = plot;
        let (near, away) = match (beside, sides) {
            (true, sides) if sides.labels_right => (x + w, 1.0),
            (true, _) => (x, -1.0),
            (false, sides) if sides.labels_top => (y, -1.0),
            (false, _) => (y + h, 1.0),
        };
        let slots = CategorySlots::of(chart, if beside { h } else { w }, cat_count);
        let (count, plot) = named_slots(chart, slots, cat_count, plot, beside);
        let text = axis_text(chart, Some(axis))?;
        let clear = text.clear_of_axis(beside);
        let extents = names.levels.iter().map(|level| level.extent);
        let extents = iter::once(names.extent).chain(extents);
        let mut end = 0.0;
        let edges = iter::once(0.0).chain(extents.map(|extent| {
            end += LEVEL_GAP + extent + clear;
            end
        }));
        Ok(Some(Self {
            edges: edges.collect(),
            axis,
            text,
            names,
            levels: outer_levels(chart, count),
            plot,
            count,
            slots,
            extent: level_extent(chart, count),
            turned: category_reversed(chart),
            beside,
            base: near + away * chart.outside.category.labels,
            away,
            chart,
        }))
    }

    /// Where the boundary `boundary` between two points stands along the axis, px.
    fn at(&self, boundary: usize) -> f64 {
        let (x, y, w, h) = self.plot;
        // A point's boundary stands at the start of its slot.
        let along = self.slots.start(boundary.min(self.extent));
        match (self.beside, self.turned) {
            (false, false) => x + along,
            (false, true) => x + w - along,
            (true, false) => y + h - along,
            (true, true) => y + along,
        }
    }

    /// [`LevelRows::at`] as a divider is drawn there, on the grid the marks of an axis stand on.
    fn drawn_at(&self, boundary: usize) -> f64 {
        let (x, y, w, h) = self.plot;
        let at = self.at(boundary);
        if self.beside {
            snap::along_y(at, y, y + h)
        } else {
            snap::along_x(at, x, x + w)
        }
    }

    /// The dividers between the groups, those of the first row first, each a line of its own, and before each of
    /// the first row the axis's tick mark there.
    ///
    /// PowerPoint 16.114 for Mac draws them with the line of the axis, over which the series of a line chart
    /// stand (`testing/powerpoint-probes/chart-drawing`, `dates` slides 37 and 38). Where the axis states marks that
    /// cross it, every row's dividers start a mark's length before the row (`tiers`: at 50.12 pt for a row from
    /// 44.41 to 5).
    pub(crate) fn dividers(&self) -> Result<Vec<Item>, RenderError> {
        let (axis, count) = (self.axis, self.count);
        let line = divider_line(self.chart, axis)?;
        let rows = 1 + self.levels.len();
        let marks = leaf_dividers(axis);
        let (mut spans, drawn) = divider_spans(
            &self.levels,
            count,
            self.extent,
            marks,
            tick_mark_skip(axis),
        );
        if count > drawn && self.extent == count {
            spans.push((count, 0, rows));
        }
        let mark = axis.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK);
        let (inside, outside) = self.text.major_marks(mark);
        let before = if mark == TickMark::Cross { inside } else { 0.0 };
        let mut out = Vec::new();
        for (row, edges) in self.edges.windows(2).enumerate() {
            let through = |(_, first, end): &&(usize, usize, usize)| (*first..*end).contains(&row);
            for (boundary, ..) in spans.iter().filter(through) {
                let at = self.drawn_at(*boundary);
                if row == 0 && marks {
                    out.extend(self.divider(at, (-inside, outside), line.as_ref())?);
                }
                out.extend(self.divider(at, (edges[0] - before, edges[1]), line.as_ref())?);
            }
        }
        Ok(out)
    }

    /// The line across the rows at `at` between two distances from where the first of them starts.
    fn divider(
        &self,
        at: f64,
        (from, to): (f64, f64),
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        let (from, to) = (self.base + self.away * from, self.base + self.away * to);
        let path = if self.beside {
            segment(from, at, to, at)?
        } else {
            segment(at, from, at, to)?
        };
        self.chart.env.path_item(path, None, line)
    }

    /// The names of the groups, each in the middle of its own.
    ///
    /// Beside bars the lines of a name stand towards the axis in a row that holds more: PowerPoint 16.114 for Mac,
    /// `testing/powerpoint-probes/chart-drawing`, `tiers`, stood "Clothing" of 18 pt 44.71 pt in from the frame beside
    /// a name of two lines, whose first stood 22.75 in. Right of the plot the first line stands [`LEVEL_GAP`] past
    /// the row's start.
    pub(crate) fn names(&self) -> Result<Vec<Item>, RenderError> {
        let text = AxisText {
            align: None,
            ..self.text.clone()
        };
        let mut out = Vec::new();
        for (row, (groups, set)) in self.levels.iter().zip(&self.names.levels).enumerate() {
            let start = self.edges[row + 1];
            for (at_group, ((first, _), lines)) in groups.iter().zip(&set.lines).enumerate() {
                let next = groups.get(at_group + 1);
                let last = next.map_or(self.extent, |(next, _)| *next);
                let (from, to) = (self.at(*first), self.at(last));
                let middle = f64::midpoint(from, to);
                out.extend(if self.beside {
                    let left = if self.away > 0.0 {
                        self.base + start + LEVEL_GAP
                    } else {
                        let (high, _) = text.group_lines(self.chart, lines);
                        self.base - start - text.clear_of_axis(true) - high
                    };
                    text.set_upward(self.chart, lines, (left, middle))?
                } else {
                    let stand = if self.away > 0.0 {
                        Stand::Under(self.base + start)
                    } else {
                        Stand::Over(self.base - start)
                    };
                    let slot = (middle, (to - from).abs());
                    text.set_along(self.chart, (0.0, lines), slot, stand)?
                });
            }
        }
        Ok(out)
    }
}

/// `names`, the names of the first `count` categories, each followed by the outer levels' names that
/// start at it, a line of its own for each: what a flattened axis (`noMultiLvlLbl`) names a point.
///
/// Beside bars a name no group starts at is followed by a space: PowerPoint 16.114 for Mac stood those of 18 pt
/// 4.1 pt further from the axis than the names with a group's under them
/// (`testing/powerpoint-probes/chart-drawing`, `tiers` slide 47).
pub(crate) fn flattened(chart: &ChartData<'_>, names: &mut [String]) {
    let levels = outer_levels(chart, names.len());
    if horizontal_bars(chart) && !levels.is_empty() {
        let mut starts = vec![false; names.len()];
        for (first, _) in levels.iter().flatten() {
            starts[*first] = true;
        }
        let alone = names.iter_mut().zip(starts).filter(|(_, starts)| !starts);
        alone.for_each(|(name, _)| name.push(' '));
    }
    for (first, label) in levels.into_iter().flatten() {
        if let Some(name) = names.get_mut(first) {
            name.push('\n');
            name.push_str(&clipped_label(label));
        }
    }
}

#[cfg(test)]
mod tests;
