//! The box a 3D chart's series stand in: its back wall, side wall and floor, each a plane or a
//! slab as thick as its `c:thickness` states.

use typecore_draw::Item;
use typecore_model::chart::ChartSurface;

use super::faces::{Budget, Face, Facing, box_faces, draw, faces_viewer, quad};
use super::light::Light;
use super::picture::{Part, Picture};
use super::sides::Walls;
use super::space::{P3, Space};
use crate::chart::context::Chart;
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};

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
    let (lo, hi) = walls.bounds((w, h, d));
    let (side_x, back_z) = (walls.side_x(space), walls.back_z(space));
    let parts = [
        (
            chart.back_wall.as_ref(),
            walls.back,
            if walls.from_behind {
                ([0.0, 0.0, lo[2]], [w, h, 0.0])
            } else {
                ([0.0, 0.0, d], [w, h, hi[2]])
            },
            if walls.from_behind {
                (
                    Facing::Back,
                    quad([0.0, 0.0, back_z], [w, 0.0, 0.0], [0.0, h, 0.0]),
                )
            } else {
                (
                    Facing::Front,
                    quad([0.0, 0.0, back_z], [0.0, h, 0.0], [w, 0.0, 0.0]),
                )
            },
        ),
        (
            chart.side_wall.as_ref(),
            walls.side,
            if walls.side_right {
                ([w, 0.0, lo[2]], hi)
            } else {
                ([lo[0], 0.0, lo[2]], [0.0, h, hi[2]])
            },
            if walls.side_right {
                (
                    Facing::Left,
                    quad([side_x, 0.0, 0.0], [0.0, 0.0, d], [0.0, h, 0.0]),
                )
            } else {
                (
                    Facing::Right,
                    quad([side_x, 0.0, 0.0], [0.0, h, 0.0], [0.0, 0.0, d]),
                )
            },
        ),
        // A floor seen from below is not drawn: `walls` slide 5 (rotX -20) drew none of the
        // floor stated FFE0A0, only the bars' bottoms.
        (
            chart.floor.as_ref().filter(|_| space.seen_from_above()),
            walls.floor,
            (lo, [hi[0], 0.0, hi[2]]),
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
                let options = surface.picture_options.as_ref();
                Some(Picture::new(spec.clone(), options, &chart.env.pictures))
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
    Ok((fill, line.and_then(|l| l.over(None))))
}
