//! A 3D chart's gridlines across the walls and its axes along the box's edges.
//!
//! Each tick mark and name of a turned box stands at its own point of the edge on the page, so an
//! edge leaning under the view carries its marks along it, as PowerPoint 16.114 drew them
//! (`testing/powerpoint-probes/chart-3d`, `view` slides 7 to 10, 14 and 15, `sides`, `rooms`).

use typecore_draw::{Item, Path, PathBuilder};
use typecore_model::chart::{ChartAxis, ChartType, TickLabelPosition, TickMark};

use super::lean::{Lean, Way};
use super::plot::Plot3d;
use super::sides::{Edge, Walls};
use super::space::{P3, Space};
use crate::chart::cartesian::axes::{across_label_y, category_labels_drawn, fitted_labels};
use crate::chart::cartesian::grid::{CategorySlots, category_tick_marks_at};
use crate::chart::common::axis::{
    axis_line, axis_text, major_gridline, value_axis_options, value_axis_parts,
};
use crate::chart::common::values::value_text;
use crate::chart::common::{UNSTATED_TICK_MARK, tick_extent, unit_divisor};
use crate::chart::context::Chart;
use crate::chart::paint::segment;
use crate::chart::scale::{AxisScale, axis_is_deleted, draws_nth, tick_label_position};
use crate::error::RenderError;

/// The value axis's gridlines across the back wall and along the side wall's inner face, or
/// along the floor where the values run across (`horizontal`, `bars` slide 5).
pub(super) fn gridlines(
    chart: &Chart<'_, '_>,
    space: &Space,
    walls: &Walls,
    scale: &AxisScale,
    horizontal: bool,
) -> Result<Vec<Item>, RenderError> {
    let axis = chart.value_axis.as_ref();
    if !axis.is_none_or(|a| a.major_gridlines) {
        return Ok(Vec::new());
    }
    let Some(line) = major_gridline(chart, axis)? else {
        return Ok(Vec::new());
    };
    let (w, h) = (space.w, space.h);
    let (side_x, open_x) = (walls.side_x(space), walls.open_x(space));
    let (back_z, open_z) = (walls.back_z(space), walls.open_z(space));
    let mut out = Vec::new();
    for &tick in &scale.ticks {
        let ratio = scale.ratio(tick);
        if !(-0.001..=1.001).contains(&ratio) {
            continue;
        }
        let points = if horizontal {
            let x = ratio * w;
            [[x, 0.0, open_z], [x, 0.0, back_z], [x, h, back_z]]
        } else {
            let y = ratio * h;
            [
                [side_x, y, open_z],
                [side_x, y, back_z],
                [open_x, y, back_z],
            ]
        };
        let path = polyline(space, &points)?;
        out.extend(chart.env.path_item(path, None, Some(&line))?);
    }
    Ok(out)
}

/// The line of the axis up the box and the one along the floor's two open sides, at the foot of
/// the floor's slab. A box seen from below has no axis along its floor: `view` slide 6 and
/// `sides` slides 33 to 35 (rotX -20) drew neither its line nor its marks nor its names.
pub(super) fn axis_lines(
    chart: &Chart<'_, '_>,
    space: &Space,
    walls: &Walls,
    horizontal: bool,
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    let (upright, level) = axes_of(chart, horizontal);
    let up = walls.upright(space);
    let (foot, open_z) = (-walls.floor, walls.open_z(space));
    let corner = [walls.open_x(space), foot, open_z];
    let floor = vec![
        [walls.side_x(space), foot, open_z],
        corner,
        [corner[0], foot, walls.back_z(space)],
    ];
    for (axis, points) in [
        (upright, Some(vec![up.from, up.to])),
        (level, space.seen_from_above().then_some(floor)),
    ] {
        let Some(points) = points.filter(|_| axis.is_none_or(|a| a.delete != Some(true))) else {
            continue;
        };
        let stated = chart.env.outline(axis.and_then(|a| a.line))?;
        if let Some(line) = axis_line(chart, stated.as_ref()) {
            out.extend(
                chart
                    .env
                    .path_item(polyline(space, &points)?, None, Some(&line))?,
            );
        }
    }
    Ok(out)
}

/// The axis up the box and the one along its foot: the values' and the categories', and the other
/// way round where the values run across (`horizontal`).
fn axes_of<'c, 'a>(
    chart: &'c Chart<'_, 'a>,
    horizontal: bool,
) -> (Option<&'c ChartAxis<'a>>, Option<&'c ChartAxis<'a>>) {
    let (value, category) = (chart.value_axis.as_ref(), chart.category_axis.as_ref());
    if horizontal {
        (category, value)
    } else {
        (value, category)
    }
}

/// The value labels and tick marks up the value axis line, and the category labels and tick
/// marks under the front edge (the floor slab's foot), laid out on the box's front as a flat
/// chart's are on its plot.
pub(super) fn axes(chart: &Chart<'_, '_>, box3d: &Plot3d) -> Result<Vec<Item>, RenderError> {
    let (space, walls) = (&box3d.space, &box3d.walls);
    let (scale, cat_count) = (&box3d.scale.scale, box3d.cat_count);
    if !space.front_is_flat() || box3d.horizontal {
        let names: Vec<String> = (0..cat_count)
            .map(|c| chart.categories.get(c).cloned().unwrap_or_default())
            .collect();
        return edge_axes(chart, box3d, &names);
    }
    let up = walls.upright(space);
    let (foot, head) = (space.page(up.from), space.page(up.to));
    let mut options = value_axis_options(chart, 0.0);
    options.plot_w = None;
    options.gridlines = false;
    options.line_x = Some(foot.x);
    options.on_box = true;
    let (labels, marks) = value_axis_parts(scale, foot.x, head.y, foot.y - head.y, options)?;
    let mut out = marks;
    out.extend(labels);

    if !space.seen_from_above() {
        return Ok(out);
    }
    let level = walls.level(space);
    let (left, right) = (space.page(level.from), space.page(level.to));
    let front = (left.x, head.y, right.x - left.x, left.y - head.y);
    out.extend(category_tick_marks_at(
        chart, front, cat_count, false, None,
    )?);
    if category_labels_drawn(chart.category_axis.as_ref()) {
        let cats = CategorySlots::of(chart, front.2, cat_count);
        let label = axis_text(chart, chart.category_axis.as_ref())?;
        let label = fitted_labels(chart, label, cats.size);
        let skip = chart.category_axis.as_ref().and_then(|a| a.tick_label_skip);
        for c in 0..cat_count {
            if !draws_nth(c, skip) {
                continue;
            }
            let text = chart.categories.get(c).map_or("", String::as_str);
            out.extend(label.across(
                chart,
                text,
                (front.0 + cats.middle(c), cats.size),
                across_label_y(chart, &label, front.1, front.3, None),
            )?);
        }
    }
    Ok(out)
}

/// [`axes`] under a turned view, whose front edges lean on the page, and where the values run
/// across: each axis along its edge.
fn edge_axes(
    chart: &Chart<'_, '_>,
    box3d: &Plot3d,
    names: &[String],
) -> Result<Vec<Item>, RenderError> {
    let (space, walls) = (&box3d.space, &box3d.walls);
    let upright = Some((walls.upright(space), box3d.upright()));
    let level = space.seen_from_above().then(|| {
        let edge = walls.level(space);
        (edge, Lean::of(space, edge))
    });
    let (value, category) = if box3d.horizontal {
        (level, upright)
    } else {
        (upright, level)
    };
    let mut out = Vec::new();
    if let Some((edge, lean)) = value {
        out = value_axis(chart, space, (edge, lean), &box3d.scale.scale)?;
    }
    if let Some((edge, lean)) = category {
        let axis = chart.category_axis.as_ref();
        let marks = if box3d.points_on_ticks {
            at_points(names)
        } else {
            in_slots(axis, names)
        };
        out.extend(named_axis(chart, space, axis, (edge, lean), &marks)?);
    }
    Ok(out)
}

/// The series axis of a chart whose series stand in rows into the depth, along the floor's
/// open side, the first series' name in front (`bars` slide 4), and none seen from below. A
/// surface's series stand at the axis's points, the first at its front end and the last at its
/// back one (`kinds` slides 8 to 13: R1 to R4 at the four ticks from the front to the back).
pub(super) fn series_axis(
    chart: &Chart<'_, '_>,
    box3d: &Plot3d,
    names: &[String],
) -> Result<Vec<Item>, RenderError> {
    let space = &box3d.space;
    if !space.seen_from_above() {
        return Ok(Vec::new());
    }
    let edge = box3d.walls.receding(space);
    let axis = chart.series_axis.as_ref();
    let marks = if chart.chart_type == ChartType::Surface {
        at_points(names)
    } else {
        in_slots(axis, names)
    };
    named_axis(chart, space, axis, (edge, Lean::of(space, edge)), &marks)
}

/// The tick marks and the labels of an axis along an edge, each at its share of the way along it.
struct Marks<'n> {
    marks: Vec<f64>,
    labels: Vec<(f64, &'n str)>,
    /// How much of the edge a label has to itself.
    slot: f64,
}

/// `names` in the middles of as many slots along the edge, the marks at the slots' bounds.
fn in_slots<'n>(axis: Option<&ChartAxis<'_>>, names: &'n [String]) -> Marks<'n> {
    let slot = 1.0 / names.len().max(1) as f64;
    let skip = axis.and_then(|a| a.tick_label_skip);
    Marks {
        marks: (0..=names.len()).map(|k| k as f64 * slot).collect(),
        labels: names
            .iter()
            .enumerate()
            .filter(|(k, _)| draws_nth(*k, skip))
            .map(|(k, name)| ((k as f64 + 0.5) * slot, name.as_str()))
            .collect(),
        slot,
    }
}

/// `names` at the edge's points, the first at its start and the last at its end, each at a mark.
fn at_points(names: &[String]) -> Marks<'_> {
    let slot = 1.0 / names.len().saturating_sub(1).max(1) as f64;
    let share = |k: usize| k as f64 * slot;
    Marks {
        marks: (0..names.len()).map(share).collect(),
        labels: names
            .iter()
            .enumerate()
            .map(|(k, name)| (share(k), name.as_str()))
            .collect(),
        slot,
    }
}

/// The marks and labels of the value axis along an edge, by `scale`.
fn value_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    edge: (Edge, Lean),
    scale: &AxisScale,
) -> Result<Vec<Item>, RenderError> {
    let axis = chart.value_axis.as_ref();
    if axis_is_deleted(axis) {
        return Ok(Vec::new());
    }
    let format = axis
        .and_then(|a| a.number_format.as_ref())
        .map(|f| f.format_code.as_str());
    let divisor = unit_divisor(axis);
    let ticks: Vec<(f64, String)> = scale
        .ticks
        .iter()
        .map(|&tick| (scale.ratio(tick), value_text(tick / divisor, format)))
        .filter(|(ratio, _)| (-0.001..=1.001).contains(ratio))
        .collect();
    let labelled = tick_label_position(axis) != Some(TickLabelPosition::None);
    let marks = Marks {
        marks: ticks.iter().map(|(share, _)| *share).collect(),
        labels: ticks
            .iter()
            .filter(|_| labelled)
            .map(|(share, label)| (*share, label.as_str()))
            .collect(),
        slot: 1.0,
    };
    marks_along(chart, space, axis, edge, &marks, TickMark::Out)
}

/// The marks and labels of an axis of names, the categories' or the series'.
fn named_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    edge: (Edge, Lean),
    marks: &Marks<'_>,
) -> Result<Vec<Item>, RenderError> {
    if axis_is_deleted(axis) || marks.marks.is_empty() {
        return Ok(Vec::new());
    }
    let labels = if category_labels_drawn(axis) {
        marks.labels.clone()
    } else {
        Vec::new()
    };
    let marks = Marks {
        marks: marks.marks.clone(),
        labels,
        slot: marks.slot,
    };
    marks_along(chart, space, axis, edge, &marks, UNSTATED_TICK_MARK)
}

/// `marks` along `edge` as it leans on the page.
fn marks_along(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    (edge, lean): (Edge, Lean),
    marks: &Marks<'_>,
    unstated: TickMark,
) -> Result<Vec<Item>, RenderError> {
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    let line = axis_line(chart, stated.as_ref());
    let kind = axis.map_or(unstated, |a| {
        a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let text = axis_text(chart, axis)?;
    let mut out = Vec::new();
    if !matches!(kind, TickMark::None) {
        let (inside, outside) = tick_extent(kind, text.mark_length());
        for share in &marks.marks {
            let (x1, y1, x2, y2) = lean.mark(space.page(edge.at(*share)), inside, outside);
            let path = segment(x1, y1, x2, y2)?;
            out.extend(chart.env.path_item(path, None, line.as_ref())?);
        }
    }
    let slot = marks.slot * (lean.to.x - lean.from.x).abs();
    for (share, label) in &marks.labels {
        let lines = if lean.names == Way::Under {
            text.lines_in(chart, label, slot)
        } else {
            vec![(*label).to_owned()]
        };
        let width = lines
            .iter()
            .map(|line| chart.measure(&text.look, line))
            .fold(0.0, f64::max);
        let ((x, baseline), anchor) = lean.name(&text, width, space.page(edge.at(*share)));
        for (k, line) in lines.iter().enumerate() {
            let at = (x, baseline + k as f64 * text.line());
            out.extend(chart.label(&text.look, line, at, anchor, None)?);
        }
    }
    Ok(out)
}

/// The open path through `points` of the box on the page.
fn polyline(space: &Space, points: &[P3]) -> Result<Path, RenderError> {
    let mut path = PathBuilder::new();
    for (i, p) in points.iter().enumerate() {
        let at = space.page(*p);
        if i == 0 {
            path.move_to(at.x, at.y);
        } else {
            path.line_to(at.x, at.y);
        }
    }
    Ok(path.finish()?)
}
