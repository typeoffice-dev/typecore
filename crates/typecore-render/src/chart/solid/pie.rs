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
use crate::chart::common::values::resolved_values;
use crate::chart::context::Chart;
use crate::chart::label_place::{Disc, Fit, Host, Level, Rim};
use crate::chart::radial::slice_labels::{Slice, Taken, slice_labels};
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
/// `pie-labels`): one at `ctr` in the middle of its slice, within 1.2 pt on 12 slices; the box of one
/// at `inEnd` reaching out to [`INSIDE`], and that of one at `outEnd` reaching in to [`OUTSIDE`], on the
/// slices of the far half by the disc's top and on those of the near half by its foot, both within
/// 1.7 pt on 12 slices each.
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

/// A 3D pie chart in the plot `(x, y, w, h)` of a chart `frame` px that holds `taken` too: its first
/// series.
pub(crate) fn pie_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
    taken: Taken,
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
    let (space, thickness) = stand(&view, plot, reach);

    let light = Light::of_pie(&space);
    let mut labelled = Vec::new();
    let mut faces = Vec::new();
    let mut budget = Budget::new();
    let seats = Seats::of(&space, thickness);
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
        labelled.push(Slice {
            index,
            value: *value,
            host: Host::Disc(Box::new(seats.of_slice(centre, (start, end)))),
        });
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
    for (_, label) in slice_labels(chart, series, (labelled, total), taken, frame)? {
        out.extend(label);
    }
    Ok(out)
}

/// The disc seen from `view` and fitted into `plot`, its slices pulled out by `reach` of its radius at
/// most, and its thickness.
fn stand(view: &View, plot: (f64, f64, f64, f64), reach: f64) -> (Space, f64) {
    let thickness = 2.0 * RADIUS * THICKNESS * view.height_percent.unwrap_or(100.0) / 100.0;
    let space = Space::around(
        view,
        plot,
        (2.0 * RADIUS, thickness, 2.0 * RADIUS),
        (
            [RADIUS, thickness / 2.0, RADIUS],
            &disc(RADIUS * (1.0 + reach), thickness),
        ),
    );
    (space, thickness)
}

/// Where the labels of a disc's slices look for them.
struct Seats<'a> {
    space: &'a Space,
    /// The height of the face the viewer sees, and of the other one, whose rim lies outmost on the
    /// near side.
    face: f64,
    back: f64,
    /// The rims of the face the viewer sees and of the other one, no slice pulled out, and how the page
    /// lies on the face seen.
    rims: [Rim; 2],
    level: Option<Level>,
}

impl<'a> Seats<'a> {
    fn of(space: &'a Space, thickness: f64) -> Self {
        let (face, back) = if space.seen_from_above() {
            (thickness, 0.0)
        } else {
            (0.0, thickness)
        };
        let rim = |height: f64| {
            let (mut low, mut high) = (
                (f64::INFINITY, f64::INFINITY),
                (f64::NEG_INFINITY, f64::NEG_INFINITY),
            );
            for at in disc(RADIUS, height) {
                let on = space.page([at[0], height, at[2]]);
                low = (low.0.min(on.x), low.1.min(on.y));
                high = (high.0.max(on.x), high.1.max(on.y));
            }
            Rim {
                middle: (f64::midpoint(low.0, high.0), f64::midpoint(low.1, high.1)),
                half: ((high.0 - low.0) / 2.0, (high.1 - low.1) / 2.0),
            }
        };
        Self {
            space,
            face,
            back,
            rims: [rim(face), rim(back)],
            level: space.level(face),
        }
    }

    /// Where `radius` along `angle` from the slice's point `centre` lands on the page, at `height`.
    fn page(&self, centre: [f64; 2], (angle, radius): (f64, f64), height: f64) -> (f64, f64) {
        let on = self.space.page([
            centre[0] + RADIUS * radius * libm::sin(angle),
            height,
            centre[1] + RADIUS * radius * libm::cos(angle),
        ]);
        (on.x, on.y)
    }

    /// The label of the slice about `centre` between the angles `cuts`.
    fn of_slice(&self, centre: [f64; 2], cuts: (f64, f64)) -> Disc {
        let middle = f64::midpoint(cuts.0, cuts.1);
        let at = |radius: f64, height: f64| self.page(centre, (middle, radius), height);
        let (outmost, outside) = if libm::cos(middle) < 0.0 {
            (self.back, OUTSIDE.near)
        } else {
            (self.face, OUTSIDE.far)
        };
        let (from, rim) = (at(0.0, outmost), at(1.0, outmost));
        // A slice pulled out takes its part of the rims with it.
        let pulled = |rim: Rim, height: f64| {
            let (still, moved) = (self.page([RADIUS; 2], (0.0, 0.0), height), at(0.0, height));
            Rim {
                middle: (
                    rim.middle.0 + moved.0 - still.0,
                    rim.middle.1 + moved.1 - still.1,
                ),
                half: rim.half,
            }
        };
        let rims = [
            pulled(self.rims[0], self.face),
            pulled(self.rims[1], self.back),
        ];
        let fit = self.level.map(|level| Fit {
            rim: rims[0],
            level,
            point: (centre[0], centre[1]),
            cuts,
            ends: [cuts.0, middle, cuts.1].map(|cut| self.page(centre, (cut, 1.0), self.face)),
        });
        Disc {
            ring: at(RING, self.face),
            inside: at(INSIDE, self.face),
            outside: at(outside, outmost),
            rim,
            rims,
            way: (rim.0 - from.0, rim.1 - from.1),
            fit,
        }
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
