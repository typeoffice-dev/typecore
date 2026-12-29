//! 3D column charts (`c:bar3DChart` with `c:barDir val="col"`): boxes standing on the floor of
//! the box the chart is seen in, with its walls, gridlines and axes.

use typecore_draw::Item;
use typecore_model::chart::BarShape;

use super::faces::{Budget, Face, draw, faces_viewer};
use super::labels::SeriesLabels;
use super::light::Light;
use super::picture::{Picture, Pictures, part_of, point_picture};
use super::plot::Plot3d;
use super::shapes::solid;
use super::space::P3;
use crate::chart::common::blanks::held;
use crate::chart::common::colors::point_color;
use crate::chart::context::Chart;
use crate::error::RenderError;

/// A 3D column or bar chart in the plot `(x, y, w, h)` of a chart `frame` px: a bar chart's values
/// run across the box and its categories up it (`bars` slide 5).
pub(crate) fn bar_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let Some(box3d) = Plot3d::of(chart, plot)? else {
        return Ok(Vec::new());
    };
    let Plot3d {
        horizontal,
        along_values,
        ref scale,
        ref layout,
        ref space,
        ..
    } = box3d;
    let mut out = box3d.behind(chart)?;

    let shape = bar_shape(chart);
    let to_max = matches!(shape, BarShape::ConeToMax | BarShape::PyramidToMax);
    let foot = scale.scale.ratio(scale.baseline).clamp(0.0, 1.0) * along_values;
    // The top of each category's stack, where a stacked cone or pyramid points.
    let stack_tops = scale.stack.as_ref().map(|layout| {
        let mut tops: Vec<f64> = Vec::new();
        for row in &layout.tops {
            tops.resize(tops.len().max(row.len()), foot);
            for (top, &v) in tops.iter_mut().zip(row) {
                *top = top.max(scale.scale.ratio(v).clamp(0.0, 1.0) * along_values);
            }
        }
        tops
    });
    let stack_top = |c: usize| {
        let tops = stack_tops.as_ref()?;
        Some(tops.get(c).copied().unwrap_or(foot))
    };
    let mut faces = Vec::new();
    let mut labels = Vec::new();
    let right_first = space.x_recedes();
    let seen_from_above = space.seen_from_above();
    let light = Light::of_box(space);
    let mut budget = Budget::new();
    let mut pictures = Pictures::default();
    'series: for (s_idx, s) in chart.series.iter().enumerate() {
        let picture = chart
            .picture_fill(&s.look)?
            .map(|spec| Picture::new(spec, s.picture_options.as_ref(), &chart.env.pictures));
        let series_labels = SeriesLabels::of(chart, s, frame);
        let values = held(&s.values);
        for (c, slot) in values.iter().enumerate() {
            let Some(val) = *slot else {
                continue;
            };
            let (base_v, top_v) = scale.segment(s_idx, c, val);
            let (b, t) = (scale.scale.ratio(base_v), scale.scale.ratio(top_v));
            let (v0, v1) = (
                b.min(t).clamp(0.0, 1.0) * along_values,
                b.max(t).clamp(0.0, 1.0) * along_values,
            );
            let (c0, c1) = layout.across(c, s_idx);
            let (z0, z1) = layout.along(s_idx);
            labels.extend(series_labels.point(
                chart,
                (c, val),
                box3d.bar_host(
                    (
                        b.clamp(0.0, 1.0) * along_values,
                        t.clamp(0.0, 1.0) * along_values,
                    ),
                    (c0, c1),
                    z0,
                    scale.stack.is_some(),
                ),
            )?);
            if v1 <= v0 {
                continue;
            }
            let ((x0, x1), (y0, y1)) = if horizontal {
                ((v0, v1), (c0, c1))
            } else {
                ((c0, c1), (v0, v1))
            };
            let color = point_color(chart, s, c as u32);
            let centre = [
                f64::midpoint(x0, x1),
                f64::midpoint(y0, y1),
                f64::midpoint(z0, z1),
            ];
            // A taller box stands no nearer than the box beside it: boxes are ordered by
            // where they stand on the floor, then side by side, then up a stack.
            let order = (
                space.depth([centre[0], 0.0, centre[2]]),
                if right_first { centre[0] } else { -centre[0] },
                if seen_from_above {
                    -centre[1]
                } else {
                    centre[1]
                },
            );
            // A `*ToMax` shape points at the value axis's maximum, at the box's top or right.
            let narrowing = match (stack_top(c), to_max) {
                (_, true) => (stack_top(c).map_or(v0, |_| foot), along_values),
                (Some(top), false) => (foot, top),
                (None, false) => (v0, v1),
            };
            // The bar's faces are taken from the budget before its picture is resolved.
            let solid_faces = standing(shape, [x0, y0, z0], [x1, y1, z1], narrowing, horizontal);
            if !budget.take(solid_faces.len()) {
                break 'series;
            }
            // A point with a `c:spPr` or picture options of its own draws them.
            let own = point_picture(chart, s, c as u32, &mut pictures)?;
            let picture = match &own {
                Some(own) => own.as_ref(),
                None => picture.as_ref(),
            };
            for (normal, corners) in solid_faces {
                if !faces_viewer(space, &corners) {
                    continue;
                }
                let art = match picture {
                    Some(picture) => picture.face(
                        chart,
                        (space, &light),
                        (&corners, normal, part_of(normal, shape == BarShape::Box)),
                        ([x0, y0, z0], [x1, y1, z1], shape != BarShape::Box),
                        &mut budget,
                    )?,
                    None => Vec::new(),
                };
                faces.push(Face {
                    fill: Some(light.fill(space, &corners, normal, color)),
                    corners,
                    line: None,
                    order,
                    art,
                });
            }
        }
    }
    budget.report(chart);
    out.extend(draw(chart, space, faces)?);
    out.extend(box3d.over(chart)?);
    out.extend(labels);
    Ok(out)
}

/// The faces of the solid `shape` filling the bar from `lo` to `hi`, pointed along the values:
/// up the box, or across it for a bar chart, whose solid is the column's turned onto its side.
fn standing(
    shape: BarShape,
    lo: P3,
    hi: P3,
    narrowing: (f64, f64),
    horizontal: bool,
) -> Vec<(P3, Vec<P3>)> {
    if !horizontal {
        return solid(shape, lo, hi, narrowing);
    }
    let swap = |p: P3| [p[1], p[0], p[2]];
    // Swapping two axes mirrors the solid, so each face's corners run the other way round.
    solid(shape, swap(lo), swap(hi), narrowing)
        .into_iter()
        .map(|(normal, corners)| (swap(normal), corners.into_iter().rev().map(swap).collect()))
        .collect()
}

/// The solid every bar is drawn as: the first series' `c:shape` that states one, else the
/// chart's, else a box. `bars` slide 21 (the chart's box and the second series' cylinder)
/// drew every bar a cylinder, as slide 11 (the chart's cylinder) did.
fn bar_shape(chart: &Chart<'_, '_>) -> BarShape {
    chart
        .series
        .iter()
        .find_map(|s| s.bar_shape)
        .or(chart.bar_shape)
        .unwrap_or(BarShape::Box)
}
