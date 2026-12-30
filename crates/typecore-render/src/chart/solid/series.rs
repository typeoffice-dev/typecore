//! 3D line and area charts (`c:line3DChart`, `c:area3DChart`): a line is a ribbon through its
//! points as deep as a row, an area a slab whose front is the flat chart's area.
//!
//! `testing/powerpoint-probes/chart-3d`, `kinds` slides 1 to 3: PowerPoint 16.114 for Mac drew a
//! line series stating only a 2.25 pt line as a ribbon filled with the series' automatic
//! colour and edged with that line, each strip lit by the way it faces; an area series as a
//! slab, its front in its fill, its top strips and its near end lit.

use typecore_color::ResolvedColor;
use typecore_draw::Item;

use super::faces::{Budget, Face, draw, faces_viewer, normal_of, quad};
use super::labels::SeriesLabels;
use super::light::Light;
use super::plot::Plot3d;
use super::space::{P3, Space};
use crate::chart::common::blanks::held;
use crate::chart::common::colors::point_color;
use crate::chart::context::Chart;
use crate::error::RenderError;
use crate::spec::OutlineSpec;

/// What a series of a 3D line or area chart is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Line,
    Area,
}

/// A 3D line or area chart in the plot `(x, y, w, h)` of a chart `frame` px. Its series stand in
/// rows into the depth unless they are stacked.
pub(crate) fn line_or_area_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
    kind: Kind,
) -> Result<Vec<Item>, RenderError> {
    let Some(box3d) = Plot3d::of(chart, plot)? else {
        return Ok(Vec::new());
    };
    let mut out = box3d.behind(chart)?;
    let h = box3d.along_values;
    let mut faces = Vec::new();
    let mut labels = Vec::new();
    let light = Light::of_box(&box3d.space);
    let mut budget = Budget::new();
    // The series of a stack are drawn top first, so a lower one's top strips cover none of
    // the upper ones'.
    for (s_idx, s) in chart.series.iter().enumerate() {
        let mut at: Vec<Option<(f64, f64, f64)>> = held(&s.values)
            .iter()
            .enumerate()
            .map(|(c, v)| {
                let (base, top) = box3d.scale.segment(s_idx, c, (*v)?);
                Some((
                    box3d.point_across(chart.slot_of(c)),
                    box3d.ratio(base) * h,
                    box3d.ratio(top) * h,
                ))
            })
            .collect();
        // A row is a strip between each two points, and an area adds its two ends and its
        // front. They are taken from the budget before the points are labelled.
        let strips = at.iter().flatten().count().saturating_sub(1);
        let more = if kind == Kind::Area { 3 } else { 0 };
        if strips > 0 && !budget.take(strips + more) {
            break;
        }
        let depths = box3d.layout.along(s_idx);
        let series_labels = SeriesLabels::of(chart, s, frame);
        for (c, v) in s.values.iter().enumerate() {
            let Some(Some((across, base, top))) = at.get(c) else {
                continue;
            };
            let host = match kind {
                Kind::Line => box3d.point_host(*across, *top, depths),
                Kind::Area => box3d.band_host(*across, (*base, *top), depths),
            };
            labels.extend(series_labels.point(chart, (c, *v), host)?);
        }
        // The strips are drawn from the box's left to its right, whichever way the categories run.
        if box3d.layout.categories_turned {
            at.reverse();
        }
        let points: Vec<(f64, f64, f64)> = at.iter().flatten().copied().collect();
        if points.len() < 2 {
            continue;
        }
        let (z0, z1) = depths;
        let row_depth = box3d.space.depth([0.0, 0.0, f64::midpoint(z0, z1)]);
        let order = |k: f64| (row_depth, -k, 0.0);
        let fill = Some(s.color);
        let line = chart.env.outline(s.look.line)?.and_then(|o| o.over(None));
        let mut series_faces = Vec::new();
        // The strips along a line, or along the side of an area the viewer sees: its top, which is
        // its base where its values run down from it. Each is two-sided, and none runs past a blank.
        for (k, pair) in at.windows(2).enumerate() {
            let (Some(a), Some(b)) = (pair[0], pair[1]) else {
                continue;
            };
            let (left, right) = match kind {
                Kind::Line => (a.2, b.2),
                Kind::Area if box3d.space.seen_from_above() => (a.1.max(a.2), b.1.max(b.2)),
                Kind::Area => (a.1.min(a.2), b.1.min(b.2)),
            };
            let corners = quad_between([a.0, left, z0], [b.0, right, z0], z1 - z0);
            series_faces.push((corners, k));
        }
        match kind {
            Kind::Line => {
                for (corners, k) in series_faces {
                    let corners = toward_viewer(&box3d, corners);
                    // A strip takes the colour of the point it ends at, as the segment of a flat line
                    // does (PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`).
                    let end = if box3d.layout.categories_turned {
                        at.len() - 1 - k
                    } else {
                        k + 1
                    };
                    let edge = match s.data_point(end as u32).and_then(|p| p.look) {
                        Some(own) => chart.env.outline(own.line)?.and_then(|o| o.over(None)),
                        None => line.clone(),
                    };
                    faces.push(face(
                        (&box3d.space, &light),
                        corners,
                        Some(point_color(chart, s, end as u32)),
                        edge,
                        order(k as f64),
                    ));
                }
            }
            Kind::Area => {
                let first = points[0];
                let last = points[points.len() - 1];
                // The near end and the far end, upright from the base to the top.
                for (p, k) in [(first, -1.0), (last, points.len() as f64)] {
                    let corners = quad([p.0, p.1, z0], [0.0, p.2 - p.1, 0.0], [0.0, 0.0, z1 - z0]);
                    let corners = toward_viewer(&box3d, corners);
                    faces.push(face((&box3d.space, &light), corners, fill, None, order(k)));
                }
                for (corners, k) in series_faces {
                    let corners = toward_viewer(&box3d, corners);
                    let order = order(k as f64);
                    faces.push(face((&box3d.space, &light), corners, fill, None, order));
                }
                // The side the viewer sees of the front and the back (`sides` slides 18 and 19):
                // along the top, then back along the base.
                let near = if box3d.walls.from_behind { z1 } else { z0 };
                let mut front: Vec<P3> = points.iter().map(|p| [p.0, p.2, near]).collect();
                front.extend(points.iter().rev().map(|p| [p.0, p.1, near]));
                let front = toward_viewer(&box3d, front);
                faces.push(face(
                    (&box3d.space, &light),
                    front,
                    fill,
                    line.clone(),
                    (row_depth, f64::NEG_INFINITY, 0.0),
                ));
            }
        }
    }
    budget.report(chart);
    out.extend(draw(chart, &box3d.space, faces)?);
    out.extend(box3d.over(chart)?);
    out.extend(labels);
    Ok(out)
}

/// The strip from `a` to `b` reaching `depth` into the box, wound so its outward side faces up.
fn quad_between(a: P3, b: P3, depth: f64) -> Vec<P3> {
    vec![a, [a[0], a[1], a[2] + depth], [b[0], b[1], b[2] + depth], b]
}

/// `corners` wound so the face's outward side is the one the viewer sees.
fn toward_viewer(box3d: &Plot3d, mut corners: Vec<P3>) -> Vec<P3> {
    if !faces_viewer(&box3d.space, &corners) {
        corners.reverse();
    }
    corners
}

/// A face of `corners` in `color` lit by the way it faces, edged with `line`.
fn face(
    (space, light): (&Space, &Light),
    corners: Vec<P3>,
    color: Option<ResolvedColor>,
    line: Option<OutlineSpec>,
    order: (f64, f64, f64),
) -> Face {
    let normal = normal_of(&corners);
    Face {
        fill: color.map(|c| light.fill(space, &corners, normal, c)),
        corners,
        line,
        order,
        art: Vec::new(),
    }
}
