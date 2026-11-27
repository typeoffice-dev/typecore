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
//! of its own.

use slideglance_draw::Item;
use typecore_model::chart::{
    ChartAxis, ChartCategoryLabel, ChartData, MAX_CATEGORY_LEVELS, TickMark,
};
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::grid::CategorySlots;
use crate::chart::common::UNSTATED_TICK_MARK;
use crate::chart::common::axis::{axis_line, axis_text};
use crate::chart::context::Chart;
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

/// The dividers and the outer-level labels of a category axis along the bottom of the plot
/// `(x, y, w, h)`, over `count` points laid out in `slots`. `reversed` runs the axis from
/// the right.
///
/// The axis's own line and the first label row are drawn by the chart; this is what a
/// multi-level axis adds to them.
pub(crate) fn levels(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    plot: (f64, f64, f64, f64),
    count: usize,
    slots: CategorySlots,
    reversed: bool,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot;
    let levels = outer_levels(chart, count);
    if levels.is_empty() || count == 0 {
        return Ok(Vec::new());
    }
    let step = chart.level_step(axis);
    let text = axis_text(chart, Some(axis))?;
    let line = divider_line(chart, axis)?;
    // A point's boundary stands at the start of its slot.
    let extent = level_extent(chart, count);
    let at = |boundary: usize| {
        let along = slots.start(boundary.min(extent));
        if reversed { x + w - along } else { x + along }
    };
    let mut out = Vec::new();
    let (spans, drawn) = divider_spans(
        &levels,
        count,
        extent,
        leaf_dividers(axis),
        tick_mark_skip(axis),
    );
    let full = 1 + levels.len();
    let mut divider = |boundary: usize, from: usize, to: usize| -> Result<(), RenderError> {
        let line_x = at(boundary);
        out.extend(chart.env.path_item(
            segment(
                line_x,
                y + h + step * from as f64,
                line_x,
                y + h + step * to as f64,
            )?,
            None,
            line.as_ref(),
        )?);
        Ok(())
    };
    for (boundary, from, to) in spans {
        divider(boundary, from, to)?;
    }
    if count > drawn && extent == count {
        divider(count, 0, full)?;
    }
    for (index, groups) in levels.iter().enumerate() {
        let row = (index + 1) as f64;
        for (at_group, (first, label)) in groups.iter().enumerate() {
            let last = groups.get(at_group + 1).map_or(extent, |(next, _)| *next);
            let middle = f64::midpoint(at(*first), at(last));
            out.extend(chart.label(
                &text.look,
                &clipped_label(label),
                (middle, text.below(y + h + step * row)),
                Anchor::Middle,
                None,
            )?);
        }
    }
    Ok(out)
}

/// The dividers and the outer-level labels of a horizontal bar chart's category axis, up
/// the left side of the plot `(x, y, w, h)`: the same rows as [`levels`] stand left of the
/// axis, each label turned to read upward (`chart-combo.pptx` slide 14). `top_down` runs
/// the axis from the top.
pub(crate) fn levels_side(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    plot: (f64, f64, f64, f64),
    count: usize,
    slots: CategorySlots,
    top_down: bool,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, _, h) = plot;
    let levels = outer_levels(chart, count);
    if levels.is_empty() || count == 0 {
        return Ok(Vec::new());
    }
    let step = chart.level_step(axis);
    let text = axis_text(chart, Some(axis))?;
    let size = text.size;
    let line = divider_line(chart, axis)?;
    // The first category is the bottom row unless the axis runs top down.
    let extent = level_extent(chart, count);
    let at = |boundary: usize| {
        let along = slots.start(boundary.min(extent));
        if top_down { y + along } else { y + h - along }
    };
    let mut out = Vec::new();
    let (spans, drawn) = divider_spans(
        &levels,
        count,
        extent,
        leaf_dividers(axis),
        tick_mark_skip(axis),
    );
    let full = 1 + levels.len();
    let mut divider = |boundary: usize, from: usize, to: usize| -> Result<(), RenderError> {
        let line_y = at(boundary);
        out.extend(chart.env.path_item(
            segment(x - step * from as f64, line_y, x - step * to as f64, line_y)?,
            None,
            line.as_ref(),
        )?);
        Ok(())
    };
    for (boundary, from, to) in spans {
        divider(boundary, from, to)?;
    }
    if count > drawn && extent == count {
        divider(count, 0, full)?;
    }
    for (index, groups) in levels.iter().enumerate() {
        // The row's middle, and the baseline a turned label of this size stands on to be
        // centred in it.
        let middle_x = x - step * (index as f64 + 1.5);
        let base_x = middle_x + 0.32 * size;
        for (at_group, (first, label)) in groups.iter().enumerate() {
            let last = groups.get(at_group + 1).map_or(extent, |(next, _)| *next);
            let middle_y = f64::midpoint(at(*first), at(last));
            out.extend(chart.label(
                &text.look,
                &clipped_label(label),
                (base_x, middle_y),
                Anchor::Middle,
                Some((-90.0, base_x, middle_y)),
            )?);
        }
    }
    Ok(out)
}

/// The labels a flattened axis (`noMultiLvlLbl`) adds under the points that start a group,
/// one line for each level that starts one there.
pub(crate) fn flattened(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    plot: (f64, f64, f64, f64),
    count: usize,
    slots: CategorySlots,
    reversed: bool,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot;
    let text = axis_text(chart, Some(axis))?;
    let line = chart.flattened_level_line(axis);
    let mut out = Vec::new();
    for (index, groups) in outer_levels(chart, count).iter().enumerate() {
        for (first, label) in groups {
            let along = slots.middle(*first);
            let line_x = if reversed { x + w - along } else { x + along };
            out.extend(chart.label(
                &text.look,
                &clipped_label(label),
                (line_x, text.below(y + h) + line * (index + 1) as f64),
                Anchor::Middle,
                None,
            )?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
