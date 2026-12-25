//! The box a 3D chart's series stand in: its back wall, side wall and floor, each a plane or
//! a slab as thick as its `c:thickness` states, the value gridlines across the walls, and the
//! axes along the box's front edges.

use typecore_draw::{Item, Path, PathBuilder};
use typecore_model::chart::ChartSurface;

use super::axes::{self, Edge, Run};
use super::faces::{Budget, Face, Facing, box_faces, draw, faces_viewer, quad};
use super::light::Light;
use super::picture::{Part, Picture};
use super::space::{P3, Space, View};
use crate::chart::cartesian::axes::{across_label_y, category_labels_drawn, fitted_labels};
use crate::chart::cartesian::grid::{CategorySlots, category_tick_marks_at};
use crate::chart::common::axis::{
    axis_line, axis_text, major_gridline, value_axis_options, value_axis_parts,
};
use crate::chart::context::Chart;
use crate::chart::scale::{AxisScale, draws_nth};
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};

/// How thick the walls and the floor are, px of the box before the fit.
///
/// `walls` slides 3 and 7 (`testing/powerpoint-probes/chart-3d`): a floor of `c:thickness`
/// 10 and 20 hung 10 and 20 percent of the box's height below it, its front a strip down to
/// the category axis's tick marks, and a side wall of 10 stood out 10 percent of the height
/// to the left of the value axis. The rule is the measurement.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Walls {
    pub floor: f64,
    pub side: f64,
    pub back: f64,
    /// The side wall stands at the box's right: its depth runs left (`view` slide 5).
    pub side_right: bool,
}

impl Walls {
    pub(super) fn of(chart: &Chart<'_, '_>, view: &View, h: f64) -> Self {
        let thick = |surface: Option<&ChartSurface<'_>>| {
            surface
                .and_then(|s| s.thickness)
                .map_or(0.0, |t| f64::from(t) / 100.0 * h)
        };
        Self {
            floor: thick(chart.floor.as_ref()),
            side: thick(chart.side_wall.as_ref()),
            back: thick(chart.back_wall.as_ref()),
            side_right: view.rot_y.rem_euclid(360.0) > 180.0,
        }
    }

    /// The solid the box and its slabs fill, from its lowest corner to its highest, around a
    /// box `w` by `h` by `d`.
    pub(super) fn bounds(&self, (w, h, d): (f64, f64, f64)) -> (P3, P3) {
        let (left, right) = if self.side_right {
            (0.0, w + self.side)
        } else {
            (-self.side, w)
        };
        ([left, -self.floor, 0.0], [right, h, d + self.back])
    }

    /// Where the side wall's inner face stands across the box.
    fn side_x(&self, space: &Space) -> f64 {
        if self.side_right { space.w } else { 0.0 }
    }
}

/// The back wall, the side wall and the floor, each in the fill and line it states, lit by
/// the way its seen face faces; one stating neither draws nothing.
///
/// `walls` slide 2: a back wall filled D0FFD0 drew D1FFD1 as a box's front does, a side wall
/// A0E0FF drew 668FA3 as a box's right side does, and a floor FFE0A0 drew C1AB7A as a box's
/// top does.
pub(super) fn walls(
    chart: &Chart<'_, '_>,
    space: &Space,
    walls: &Walls,
) -> Result<Vec<Item>, RenderError> {
    let (w, h, d) = (space.w, space.h, space.d);
    let (side_lo, side_hi) = if walls.side_right {
        ([w, 0.0, 0.0], [w + walls.side, h, d + walls.back])
    } else {
        ([-walls.side, 0.0, 0.0], [0.0, h, d + walls.back])
    };
    let (floor_lo, floor_hi) = walls.bounds((w, h, d));
    let floor_hi = [floor_hi[0], 0.0, floor_hi[2]];
    let parts = [
        (
            chart.back_wall.as_ref(),
            walls.back,
            ([0.0, 0.0, d], [w, h, d + walls.back]),
            (
                Facing::Front,
                quad([0.0, 0.0, d], [0.0, h, 0.0], [w, 0.0, 0.0]),
            ),
        ),
        (
            chart.side_wall.as_ref(),
            walls.side,
            (side_lo, side_hi),
            if walls.side_right {
                (
                    Facing::Left,
                    quad([w, 0.0, 0.0], [0.0, 0.0, d], [0.0, h, 0.0]),
                )
            } else {
                (
                    Facing::Right,
                    quad([0.0, 0.0, 0.0], [0.0, h, 0.0], [0.0, 0.0, d]),
                )
            },
        ),
        // A floor seen from below is not drawn: `walls` slide 5 (rotX -20) drew none of the
        // floor stated FFE0A0, only the bars' bottoms.
        (
            chart.floor.as_ref().filter(|_| space.seen_from_above()),
            walls.floor,
            (floor_lo, floor_hi),
            (
                Facing::Top,
                quad([0.0, 0.0, 0.0], [0.0, 0.0, d], [w, 0.0, 0.0]),
            ),
        ),
    ];
    let light = Light::of_box(space);
    let mut out = Vec::new();
    // The walls' own faces are at most eighteen; their pictures' copies take a budget of
    // their own.
    let mut budget = Budget::new();
    for (surface, thickness, (lo, hi), (plane_facing, plane)) in parts {
        let Some(surface) = surface else { continue };
        let (fill, line) = surface_look(chart, surface)?;
        if fill.is_none() && line.is_none() {
            continue;
        }
        let faces: Vec<(Facing, Vec<P3>)> = if thickness > 0.0 {
            box_faces(lo, hi)
                .into_iter()
                .filter(|(_, corners)| faces_viewer(space, corners))
                .collect()
        } else {
            vec![(plane_facing, plane)]
        };
        let picture = match &fill {
            Some(FillSpec::Picture(spec)) => {
                Some(Picture::new(spec.clone(), surface.picture_options.as_ref()))
            }
            _ => None,
        };
        let mut drawn = Vec::new();
        for (facing, corners) in faces {
            let art = match &picture {
                Some(picture) => {
                    // A face of no thickness spans the plane its corners hold.
                    let (lo, hi) = if thickness > 0.0 {
                        (lo, hi)
                    } else {
                        corner_bounds(&corners)
                    };
                    let normal = facing.normal();
                    picture.face(
                        chart,
                        (space, &light),
                        (&corners, normal, wall_part(normal, plane_facing)),
                        (lo, hi, false),
                        &mut budget,
                    )?
                }
                None => Vec::new(),
            };
            drawn.push(Face {
                fill: fill
                    .as_ref()
                    .map(|f| lit_fill(f, (space, &light), facing, &corners)),
                corners,
                line: line.clone(),
                order: (0.0, 0.0, 0.0),
                art,
            });
        }
        out.extend(draw(chart, space, drawn)?);
    }
    budget.report(chart);
    Ok(out)
}

/// Which part of a wall or the floor whose broad face faces `broad` the face with outward
/// `normal` is, for `c:pictureOptions`: `pictures` slide 10 (thickness 10, `c:applyToFront`
/// 0) drew the broad faces of the back wall, the side wall and the floor in the picture's
/// mean colour and their edges in the picture, so the broad faces are the front; an edge
/// facing up or down is taken as an end and any other as a side.
fn wall_part(normal: P3, broad: Facing) -> Part {
    let axis = broad.normal();
    if (normal[0] * axis[0] + normal[1] * axis[1] + normal[2] * axis[2]).abs() > 0.5 {
        Part::Front
    } else if normal[1].abs() > 0.5 {
        Part::End
    } else {
        Part::Side
    }
}

/// The least and the greatest corner of `corners` along each axis.
fn corner_bounds(corners: &[P3]) -> (P3, P3) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for c in corners {
        for k in 0..3 {
            lo[k] = lo[k].min(c[k]);
            hi[k] = hi[k].max(c[k]);
        }
    }
    (lo, hi)
}

/// `fill` as a face facing `facing` draws it: a solid fill lit, any other as it is.
fn lit_fill(
    fill: &FillSpec,
    (space, light): (&Space, &Light),
    facing: Facing,
    corners: &[P3],
) -> FillSpec {
    match fill {
        FillSpec::Solid(color) => light.fill(space, corners, facing.normal(), *color),
        other => other.clone(),
    }
}

/// What a wall or the floor fills and outlines itself with.
fn surface_look(
    chart: &Chart<'_, '_>,
    surface: &ChartSurface<'_>,
) -> Result<(Option<FillSpec>, Option<OutlineSpec>), RenderError> {
    let (fill, line) = chart.env.look(&surface.look)?;
    Ok((fill, line.and_then(|l| l.spec())))
}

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
    let (w, h, d) = (space.w, space.h, space.d);
    let side_x = walls.side_x(space);
    let mut out = Vec::new();
    for &tick in &scale.ticks {
        let ratio = scale.ratio(tick);
        if !(-0.001..=1.001).contains(&ratio) {
            continue;
        }
        let points = if horizontal {
            let x = ratio * w;
            [[x, 0.0, 0.0], [x, 0.0, d], [x, h, d]]
        } else {
            let y = ratio * h;
            [[side_x, y, 0.0], [side_x, y, d], [w - side_x, y, d]]
        };
        let path = polyline(space, &points)?;
        out.extend(chart.env.path_item(path, None, Some(&line))?);
    }
    Ok(out)
}

/// The value axis line up the box's front left edge (its back left edge where the depth
/// runs left) and the category axis line along the floor's front and near side, at the foot
/// of a floor's slab.
pub(super) fn axis_lines(
    chart: &Chart<'_, '_>,
    space: &Space,
    walls: &Walls,
    horizontal: bool,
) -> Result<Vec<Item>, RenderError> {
    let (w, h, d) = (space.w, space.h, space.d);
    let mut out = Vec::new();
    let value_z = if walls.side_right { d } else { 0.0 };
    let near_x = if walls.side_right { 0.0 } else { w };
    let foot = -walls.floor;
    let (upright, level) = if horizontal {
        (chart.category_axis.as_ref(), chart.value_axis.as_ref())
    } else {
        (chart.value_axis.as_ref(), chart.category_axis.as_ref())
    };
    for (axis, points) in [
        (upright, vec![[0.0, 0.0, value_z], [0.0, h, value_z]]),
        (
            level,
            if near_x > 0.0 {
                vec![[0.0, foot, 0.0], [w, foot, 0.0], [w, foot, d]]
            } else {
                vec![[0.0, foot, d], [0.0, foot, 0.0], [w, foot, 0.0]]
            },
        ),
    ] {
        if axis.is_some_and(|a| a.delete == Some(true)) {
            continue;
        }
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

/// The value labels and tick marks up the value axis line, and the category labels and tick
/// marks under the front edge (the floor slab's foot), laid out on the box's front as a flat
/// chart's are on its plot.
pub(super) fn axes(
    chart: &Chart<'_, '_>,
    space: &Space,
    walls: &Walls,
    scale: &AxisScale,
    cat_count: usize,
    horizontal: bool,
) -> Result<Vec<Item>, RenderError> {
    if !space.front_is_flat() || horizontal {
        return edge_axes(chart, space, walls, scale, cat_count, horizontal);
    }
    let value_z = if walls.side_right { space.d } else { 0.0 };
    let foot = space.page([0.0, 0.0, value_z]);
    let head = space.page([0.0, space.h, value_z]);
    let mut options = value_axis_options(chart, 0.0);
    options.plot_w = None;
    options.gridlines = false;
    options.line_x = Some(foot.x);
    let (labels, marks) = value_axis_parts(scale, foot.x, head.y, foot.y - head.y, options)?;
    let mut out = marks;
    out.extend(labels);

    let left = space.page([0.0, -walls.floor, 0.0]);
    let right = space.page([space.w, -walls.floor, 0.0]);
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
/// across: each axis along its edge ([`axes::value_axis`], [`axes::category_axis`]).
fn edge_axes(
    chart: &Chart<'_, '_>,
    space: &Space,
    walls: &Walls,
    scale: &AxisScale,
    cat_count: usize,
    horizontal: bool,
) -> Result<Vec<Item>, RenderError> {
    let (w, h) = (space.w, space.h);
    let value_z = if walls.side_right { space.d } else { 0.0 };
    let foot = -walls.floor;
    let upright = Edge {
        from: [0.0, 0.0, value_z],
        to: [0.0, h, value_z],
        run: Run::Upright,
    };
    let level = Edge {
        from: [0.0, foot, 0.0],
        to: [w, foot, 0.0],
        run: Run::Level,
    };
    let (value_edge, category_edge) = if horizontal {
        (level, upright)
    } else {
        (upright, level)
    };
    let names: Vec<String> = (0..cat_count)
        .map(|c| chart.categories.get(c).cloned().unwrap_or_default())
        .collect();
    let mut out = axes::value_axis(chart, space, chart.value_axis.as_ref(), value_edge, scale)?;
    out.extend(axes::category_axis(
        chart,
        space,
        chart.category_axis.as_ref(),
        category_edge,
        &names,
    )?);
    Ok(out)
}

/// The series axis of a chart whose series stand in rows into the depth, along the floor's
/// near side, the first series' name in front (`bars` slide 4).
pub(super) fn series_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    walls: &Walls,
    names: &[String],
    at_points: bool,
) -> Result<Vec<Item>, RenderError> {
    let near_x = if walls.side_right { 0.0 } else { space.w };
    let edge = Edge {
        from: [near_x, -walls.floor, 0.0],
        to: [near_x, -walls.floor, space.d],
        run: Run::Receding,
    };
    if at_points {
        axes::point_axis(chart, space, chart.series_axis.as_ref(), edge, names)
    } else {
        axes::category_axis(chart, space, chart.series_axis.as_ref(), edge, names)
    }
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
