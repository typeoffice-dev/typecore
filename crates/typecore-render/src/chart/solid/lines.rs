//! The lines of a 3D chart's box: the gridlines across its walls and the lines of its axes, those
//! behind the series and those over them.

use typecore_draw::{Item, Path, PathBuilder};
use typecore_model::chart::ChartAxis;

use super::plot::Plot3d;
use super::sides::Walls;
use super::space::{P3, Space};
use crate::chart::common::axis::{axis_line, major_gridline};
use crate::chart::context::Chart;
use crate::chart::scale::{AxisScale, axis_is_deleted};
use crate::error::RenderError;
use crate::spec::OutlineSpec;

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
        out.extend(line_through(chart, space, &points, &line)?);
    }
    Ok(out)
}

/// The two sides of a plane `y` up the box that the viewer is nearer to, or the two at the walls.
fn plane_edges(space: &Space, walls: &Walls, y: f64, near: bool) -> [P3; 3] {
    let (side_x, open_x) = (walls.side_x(space), walls.open_x(space));
    let (back_z, open_z) = (walls.back_z(space), walls.open_z(space));
    let corner = if near {
        [open_x, y, open_z]
    } else {
        [side_x, y, back_z]
    };
    [[side_x, y, open_z], corner, [open_x, y, back_z]]
}

/// The lines of the axes that stand behind the series.
///
/// The axis up the box runs along its edge. The one across the box draws the floor's two open sides,
/// at the foot of the floor's slab, wherever it stands itself, and where it crosses the values off
/// the floor the plane it crosses them at is outlined too, its sides at the walls here
/// (`testing/powerpoint-probes/chart-3d`, `axes` slides 4, 5, 11, 12, 17, 18, 41 and 42). An axis into
/// the depth at the box's top draws its own edge along the side wall (slides 15 and 16).
///
/// A box seen from below has no axis along its floor: `view` slide 6 and `sides` slides 33 to 35
/// (rotX -20) drew neither its line nor its marks nor its names.
pub(super) fn behind(chart: &Chart<'_, '_>, box3d: &Plot3d) -> Result<Vec<Item>, RenderError> {
    let (space, walls) = (&box3d.space, &box3d.walls);
    let (upright, level) = axes_of(chart, box3d.horizontal);
    let crossings = &box3d.crossings;
    let up = walls.upright(space, crossings.upright.line, crossings.upright.low);
    let mut out = line_along(chart, space, upright, &[up.from, up.to])?;
    if space.seen_from_above() {
        let floor = plane_edges(space, walls, walls.plane(space, 0.0), true);
        out.extend(line_along(chart, space, level, &floor)?);
    }
    if crossings.level.line > 0.0 {
        let y = walls.plane(space, crossings.level.line);
        let far = plane_edges(space, walls, y, false);
        out.extend(line_along(chart, space, level, &far)?);
    }
    if box3d.own_receding_line() && crossings.receding.line >= 1.0 {
        let edge = walls.receding(space, crossings.receding.line);
        let axis = chart.series_axis.as_ref();
        out.extend(line_along(chart, space, axis, &[edge.from, edge.to])?);
    }
    Ok(out)
}

/// The lines of the axes that stand over the series: the open sides of the plane inside the box an
/// axis crosses the values at.
pub(super) fn over(chart: &Chart<'_, '_>, box3d: &Plot3d) -> Result<Vec<Item>, RenderError> {
    let (space, walls) = (&box3d.space, &box3d.walls);
    let (_, level) = axes_of(chart, box3d.horizontal);
    let crossings = &box3d.crossings;
    let mut out = Vec::new();
    if crossings.level.line > 0.0 {
        let y = walls.plane(space, crossings.level.line);
        let near = plane_edges(space, walls, y, true);
        out.extend(line_along(chart, space, level, &near)?);
    }
    if box3d.own_receding_line() && crossings.receding.line < 1.0 {
        let edge = walls.receding(space, crossings.receding.line);
        let axis = chart.series_axis.as_ref();
        out.extend(line_along(chart, space, axis, &[edge.from, edge.to])?);
    }
    Ok(out)
}

/// The axis up the box and the one along its foot: the values' and the categories', and the other
/// way round where the values run across (`horizontal`).
pub(super) fn axes_of<'c, 'a>(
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

/// The line of `axis` through `points` of the box, none for a deleted one.
fn line_along(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    points: &[P3],
) -> Result<Vec<Item>, RenderError> {
    if axis_is_deleted(axis) {
        return Ok(Vec::new());
    }
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    let Some(line) = axis_line(chart, stated.as_ref()) else {
        return Ok(Vec::new());
    };
    Ok(line_through(chart, space, points, &line)?
        .into_iter()
        .collect())
}

/// `line` drawn through `points` of the box, as wide as it is seen there.
fn line_through(
    chart: &Chart<'_, '_>,
    space: &Space,
    points: &[P3],
    line: &OutlineSpec,
) -> Result<Option<Item>, RenderError> {
    let line = OutlineSpec {
        width: space.line_width(line.width, points),
        ..line.clone()
    };
    let path = polyline(space, points)?;
    chart.env.path_item_as_stated(path, None, Some(&line))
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
