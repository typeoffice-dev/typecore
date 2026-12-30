//! Multi-level category labels: a category axis whose labels have outer
//! levels (`<c:multiLvlStrRef>`), such as a region over a quarter over a
//! year.
//!
//! The innermost level is the chart's categories, one label per point on
//! the first label row. Each outer level has its own row under it, a label
//! centred on the group it names, and the axis's tick marks become
//! dividers: one at every boundary between points, reaching down through
//! the rows of every level that starts a group there, and at both ends of
//! the axis through all of them. An axis stating `majorTickMark none` draws
//! no divider through the leaf row where no level starts a group.
//!
//! Measured in PowerPoint 16.113 for Mac on
//! `SlideGlance/slideglance:testing/corpus/decks/probes/chart-combo.pptx` slides 11 to 16: the
//! label rows stood 26 px apart under 10 pt labels, the dividers of a
//! two-level axis ran 26 px from the axis line between points and 52 px at
//! the groups' edges, and the plot's foot rose 24.5 px for the second
//! level and 26 px more for the third. `<c:noMultiLvlLbl val="1"/>` draws
//! no rows: a group's label goes under its first point's label, on a line
//! of its own ([`flattened`]).

use typecore_draw::Item;
use typecore_model::chart::{
    ChartAxis, ChartCategoryLabel, ChartData, MAX_CATEGORY_LEVELS, TickMark,
};
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::axes::{category_labels_drawn, category_reversed, horizontal_bars};
use crate::chart::cartesian::grid::{CategorySlots, named_slots};
use crate::chart::common::UNSTATED_TICK_MARK;
use crate::chart::common::axis::{axis_line, axis_text};
use crate::chart::context::Chart;
use crate::chart::layout::sides::axis_sides;
use crate::chart::paint::segment;
use crate::error::RenderError;
use crate::spec::OutlineSpec;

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

/// The rows an outer-level axis stands in, under the plot: the number of
/// levels drawn, `0` when the chart has none or flattens them.
pub(crate) fn level_rows(chart: &ChartData<'_>) -> usize {
    if draws_level_rows(chart) {
        chart.category_levels.len().min(MAX_LEVELS)
    } else {
        0
    }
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

/// The rows the outer levels of a category axis stand in, laid out along it: under the plot, one under another
/// from the row of the axis's own names, or left of the plot of horizontal bars, each name turned to read
/// upward (`chart-combo.pptx` slide 14).
///
/// The axis's own line and the names of its first row are drawn by the chart; this is what the levels add to
/// them.
pub(crate) struct LevelRows<'c, 'd, 'e> {
    chart: &'c Chart<'d, 'e>,
    axis: &'c ChartAxis<'e>,
    levels: Vec<Vec<(usize, &'c str)>>,
    /// The part of the plot the categories take, `(x, y, w, h)`.
    plot: (f64, f64, f64, f64),
    count: usize,
    slots: CategorySlots,
    /// Where the last group of each level ends ([`level_extent`]).
    extent: usize,
    /// The categories run from the right, or from the top.
    turned: bool,
    /// The rows stand left of the plot.
    beside: bool,
}

impl<'c, 'd, 'e> LevelRows<'c, 'd, 'e> {
    /// The rows of the category axis of `chart` along the plot `plot` of `cat_count` categories; `None` where it
    /// draws none, or its names on the other side.
    pub(crate) fn of(
        chart: &'c Chart<'d, 'e>,
        plot: (f64, f64, f64, f64),
        cat_count: usize,
    ) -> Option<Self> {
        let axis = chart.category_axis.as_ref();
        let axis = axis.filter(|axis| category_labels_drawn(Some(*axis)))?;
        let (beside, sides) = (horizontal_bars(chart), axis_sides(chart));
        let far = if beside {
            sides.labels_right
        } else {
            sides.labels_top
        };
        if far || !draws_level_rows(chart) {
            return None;
        }
        let along = if beside { plot.3 } else { plot.2 };
        let slots = CategorySlots::of(chart, along, cat_count);
        let (count, plot) = named_slots(chart, slots, cat_count, plot, beside);
        let levels = outer_levels(chart, count);
        (!levels.is_empty()).then(|| Self {
            chart,
            axis,
            levels,
            plot,
            count,
            slots,
            extent: level_extent(chart, count),
            turned: category_reversed(chart),
            beside,
        })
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

    /// How far from the plot row `row` starts, px: the first is that of the axis's own names.
    fn depth(&self, row: usize) -> Result<f64, RenderError> {
        if row == 0 {
            return Ok(0.0);
        }
        // The first row is as much higher as its names are than one line (`axis-readings`, `grouped`).
        let higher = match self.chart.names.filter(|_| !self.beside) {
            Some(names) => names.extent - axis_text(self.chart, Some(self.axis))?.line(),
            None => 0.0,
        };
        Ok(higher.max(0.0) + self.chart.level_step(self.axis) * row as f64)
    }

    /// The dividers between the groups, those of the first row first, each a line of its own.
    ///
    /// PowerPoint 16.114 for Mac draws them with the line of the axis, over which the series of a line chart
    /// stand (`testing/powerpoint-probes/chart-drawing`, `dates` slides 37 and 38).
    pub(crate) fn dividers(&self) -> Result<Vec<Item>, RenderError> {
        let (chart, axis, count) = (self.chart, self.axis, self.count);
        let line = divider_line(chart, axis)?;
        let rows = 1 + self.levels.len();
        let (mut spans, drawn) = divider_spans(
            &self.levels,
            count,
            self.extent,
            leaf_dividers(axis),
            tick_mark_skip(axis),
        );
        if count > drawn && self.extent == count {
            spans.push((count, 0, rows));
        }
        let (x, y, _, h) = self.plot;
        let mut out = Vec::new();
        for row in 0..rows {
            let (from, to) = (self.depth(row)?, self.depth(row + 1)?);
            let through = |(_, first, end): &&(usize, usize, usize)| (*first..*end).contains(&row);
            for (boundary, ..) in spans.iter().filter(through) {
                let at = self.at(*boundary);
                let path = if self.beside {
                    segment(x - from, at, x - to, at)?
                } else {
                    segment(at, y + h + from, at, y + h + to)?
                };
                out.extend(chart.env.path_item(path, None, line.as_ref())?);
            }
        }
        Ok(out)
    }

    /// The names of the groups, each in the middle of its own.
    pub(crate) fn names(&self) -> Result<Vec<Item>, RenderError> {
        let (x, y, _, h) = self.plot;
        let text = axis_text(self.chart, Some(self.axis))?;
        let mut out = Vec::new();
        for (index, groups) in self.levels.iter().enumerate() {
            let (from, to) = (self.depth(index + 1)?, self.depth(index + 2)?);
            // The baseline a turned name of this size stands on to be centred in its row.
            let base_x = x - f64::midpoint(from, to) + 0.32 * text.size;
            for (at_group, (first, label)) in groups.iter().enumerate() {
                let last = groups
                    .get(at_group + 1)
                    .map_or(self.extent, |(next, _)| *next);
                let middle = f64::midpoint(self.at(*first), self.at(last));
                let (at, turned) = if self.beside {
                    ((base_x, middle), Some((-90.0, base_x, middle)))
                } else {
                    ((middle, text.below(y + h + from)), None)
                };
                let label = clipped_label(label);
                let label = self
                    .chart
                    .label(&text.look, &label, at, Anchor::Middle, turned)?;
                out.extend(label);
            }
        }
        Ok(out)
    }
}

/// `names`, the names of the first `count` categories, each followed by the outer levels' names that
/// start at it, a line of its own for each: what a flattened axis (`noMultiLvlLbl`) names a point.
pub(crate) fn flattened(chart: &ChartData<'_>, names: &mut [String]) {
    for groups in outer_levels(chart, names.len()) {
        for (first, label) in groups {
            if let Some(name) = names.get_mut(first) {
                name.push('\n');
                name.push_str(&clipped_label(label));
            }
        }
    }
}

#[cfg(test)]
mod tests;
