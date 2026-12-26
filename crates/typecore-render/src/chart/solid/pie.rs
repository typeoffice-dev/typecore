//! 3D pie charts (`c:pie3DChart`): a disc as thick as `c:hPercent` states, tilted toward the
//! viewer by `c:rotX` and turned about its axis by `c:rotY`, each slice its top, its curved
//! rim and the cuts an exploded slice shows, lit by the way each part faces.
//!
//! `testing/powerpoint-probes/chart-3d`, `kinds` slides 4 to 7: PowerPoint 16.114 for Mac drew
//! the first slice from twelve o'clock clockwise, turned on by `c:rotY` (slide 6), the rim lit
//! as every 3D face is, and the disc half as thick at `c:hPercent` 50 as at 100 (slides 4 and
//! 7).

use std::f64::consts::TAU;

use typecore_draw::Item;

use super::faces::{Budget, Face, draw, faces_viewer, normal_of};
use super::light::Light;
use super::space::{P3, Space, View};
use crate::chart::common::colors::point_color;
use crate::chart::common::labels::resolve_series_data_labels;
use crate::chart::common::values::resolved_values;
use crate::chart::context::Chart;
use crate::chart::label_place::{Disc, Host};
use crate::chart::radial::pie::slice_label;
use crate::error::RenderError;

/// The disc's radius before the fit; the fit scales it to the plot.
const RADIUS: f64 = 1000.0;
/// The disc's thickness at `c:hPercent` 100, as a share of its diameter: PowerPoint 16.114
/// makes a pie `hPercent x 12 / 100` high (measured in PowerPoint 16.114: discs at rotX 10, 20
/// and 30 and hPercent 50 to 400, seen at perspective 0, within 0.0003 of it, `chart-3d`
/// `solid` slides 11 to 16).
const THICKNESS: f64 = 0.12;
/// The rim's facets in a whole turn.
const RIM_STEPS: f64 = 240.0;

/// Where on the disc a label stands, in its radius (`testing/powerpoint-probes/chart-3d`,
/// `pie-labels`): one at `ctr` in the middle of its slice, within 0.4 pt on 20 slices; the box of one
/// at `inEnd` reaching out to [`INSIDE`], within 1 pt on 16; and that of one at `outEnd` reaching in
/// to [`OUTSIDE`], on the slices of the far half by the disc's top and on those of the near half by
/// its foot, within 1.5 pt on 35 of 36.
const RING: f64 = 0.491;
const INSIDE: f64 = 0.957;
const OUTSIDE: Outside = Outside {
    far: 1.0505,
    near: 1.0365,
};

/// The radii labels outside the disc reach in to.
struct Outside {
    far: f64,
    near: f64,
}

/// A 3D pie chart in the plot `(x, y, w, h)` of a chart `frame` px: its first series.
pub(crate) fn pie_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let Some(series) = chart.series.first() else {
        return Ok(Vec::new());
    };
    let values: Vec<f64> = resolved_values(&series.values, chart.display_blanks_as)
        .into_iter()
        .map(|v| v.unwrap_or(0.0).abs())
        .collect();
    let total: f64 = values.iter().sum();
    if total <= 0.0 || plot.2 <= 0.0 || plot.3 <= 0.0 {
        return Ok(Vec::new());
    }
    let mut view = View::of(chart);
    let turn = view.rot_y + f64::from(chart.first_slice_angle.unwrap_or(0));
    view.rot_y = 0.0;
    view.right_angle = false;
    let thickness = 2.0 * RADIUS * THICKNESS * view.height_percent.unwrap_or(100.0) / 100.0;
    let explosion = |index: usize| {
        series
            .data_points
            .iter()
            .find(|p| p.idx as usize == index)
            .and_then(|p| p.explosion)
            .or(series.explosion)
            .unwrap_or(0.0)
            .max(0.0)
            / 100.0
    };
    let reach = (0..values.len()).map(explosion).fold(0.0, f64::max);
    let size = (2.0 * RADIUS, thickness, 2.0 * RADIUS);
    let out_by = RADIUS * reach;
    let space = Space::around(
        &view,
        plot,
        size,
        (
            [RADIUS, thickness / 2.0, RADIUS],
            &disc(RADIUS + out_by, thickness),
        ),
    );

    let light = Light::of_pie(&space);
    let settings = resolve_series_data_labels(chart, series);
    let mut labels = Vec::new();
    let mut faces = Vec::new();
    let mut budget = Budget::new();
    let mut start = turn.to_radians();
    for (index, value) in values.iter().enumerate() {
        let sweep = TAU * value / total;
        if sweep <= 0.0 {
            continue;
        }
        let end = start + sweep;
        let middle = f64::midpoint(start, end);
        let shift = RADIUS * explosion(index);
        let centre = [
            RADIUS + shift * libm::sin(middle),
            RADIUS + shift * libm::cos(middle),
        ];
        labels.extend(slice_label(
            chart,
            (series, settings.as_ref()),
            (index, *value, total),
            Host::Disc(seat(&space, centre, middle, thickness)),
            frame,
        )?);
        let color = point_color(chart, series, index as u32);
        let order = (
            space.depth([
                centre[0] + RADIUS * 0.5 * libm::sin(middle),
                0.0,
                centre[1] + RADIUS * 0.5 * libm::cos(middle),
            ]),
            0.0,
            0.0,
        );
        let pieces = slice(centre, start, end, thickness);
        if !budget.take(pieces.len()) {
            break;
        }
        for corners in pieces {
            if !faces_viewer(&space, &corners) {
                continue;
            }
            let normal = normal_of(&corners);
            faces.push(Face {
                fill: Some(light.fill(&space, &corners, normal, color)),
                corners,
                line: None,
                order,
                art: Vec::new(),
            });
        }
        start = end;
    }
    budget.report(chart);
    let mut out = draw(chart, &space, faces)?;
    out.extend(labels);
    Ok(out)
}

/// Where the label of the slice about `centre` looks for it, the slice's middle at the angle
/// `middle`.
fn seat(space: &Space, centre: [f64; 2], middle: f64, thickness: f64) -> Disc {
    let at = |radius: f64, height: f64| {
        let on = space.page([
            centre[0] + RADIUS * radius * libm::sin(middle),
            height,
            centre[1] + RADIUS * radius * libm::cos(middle),
        ]);
        (on.x, on.y)
    };
    // The face the viewer sees, and the other one, whose rim lies outmost on the near side.
    let (face, back) = if space.seen_from_above() {
        (thickness, 0.0)
    } else {
        (0.0, thickness)
    };
    let (outmost, outside) = if libm::cos(middle) < 0.0 {
        (back, OUTSIDE.near)
    } else {
        (face, OUTSIDE.far)
    };
    let (from, rim) = (at(0.0, outmost), at(1.0, outmost));
    Disc {
        ring: at(RING, face),
        inside: at(INSIDE, face),
        outside: at(outside, outmost),
        rim,
        way: (rim.0 - from.0, rim.1 - from.1),
    }
}

/// The points round the foot and the top of the disc of `radius` and `thickness` that holds every
/// slice, however far it is pulled out.
fn disc(radius: f64, thickness: f64) -> Vec<P3> {
    (0..RIM_STEPS as usize)
        .map(|k| TAU * k as f64 / RIM_STEPS)
        .flat_map(|a| {
            [0.0, thickness].map(|y| {
                [
                    RADIUS + radius * libm::sin(a),
                    y,
                    RADIUS + radius * libm::cos(a),
                ]
            })
        })
        .collect()
}

/// The faces of the slice about `centre` (across and into the box) from the angle `start` to
/// `end`, clockwise from twelve o'clock seen from above, `thickness` deep: its top, its
/// bottom, its rim and its two cuts.
fn slice(centre: [f64; 2], start: f64, end: f64, thickness: f64) -> Vec<Vec<P3>> {
    let steps = ((end - start) / TAU * RIM_STEPS).ceil().max(1.0) as usize;
    let at = |a: f64, y: f64| -> P3 {
        [
            centre[0] + RADIUS * libm::sin(a),
            y,
            centre[1] + RADIUS * libm::cos(a),
        ]
    };
    let angles: Vec<f64> = (0..=steps)
        .map(|k| start + (end - start) * k as f64 / steps as f64)
        .collect();
    let middle_top = [centre[0], thickness, centre[1]];
    let middle_foot = [centre[0], 0.0, centre[1]];
    let mut faces = Vec::new();
    // The top: the middle, then the arc running with the clock seen from above; the foot the
    // other way round.
    let mut top = vec![middle_top];
    top.extend(angles.iter().map(|a| at(*a, thickness)));
    faces.push(top);
    let mut foot = vec![middle_foot];
    foot.extend(angles.iter().rev().map(|a| at(*a, 0.0)));
    faces.push(foot);
    for pair in angles.windows(2) {
        faces.push(vec![
            at(pair[0], 0.0),
            at(pair[1], 0.0),
            at(pair[1], thickness),
            at(pair[0], thickness),
        ]);
    }
    faces.push(vec![
        middle_foot,
        at(start, 0.0),
        at(start, thickness),
        middle_top,
    ]);
    faces.push(vec![
        middle_foot,
        middle_top,
        at(end, thickness),
        at(end, 0.0),
    ]);
    faces
}

#[cfg(test)]
mod tests;
