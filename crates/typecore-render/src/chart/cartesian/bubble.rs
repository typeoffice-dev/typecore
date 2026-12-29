//! Bubble charts: each point a circle at its x and y, sized by its bubble size.

use typecore_draw::{Affine, Group, Item};
use typecore_model::chart::{BubbleSizeRepresents, ChartSeries};
use typecore_model::schema::{a::BevelPresetType, a::PresetMaterialType};

use super::axes::ValueAxes;
use super::scatter::scatter_x;
use super::{fitted_range, value_extent};
use crate::chart::common::colors::point_color;
use crate::chart::common::drawn_label::point_label;
use crate::chart::common::labels::{PointFacts, resolve_series_data_labels};
use crate::chart::context::{Chart, Sink};
use crate::chart::label_place::Host;
use crate::chart::paint::circle;
use crate::chart::scale::{AxisScale, Padding, build_scale};
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};
use crate::three_d::camera::Placing;
use crate::three_d::spec::{BevelSpec, SceneSpec, ShapeSpec};
use crate::three_d::{Solids, ThreeD, lit_face};

/// The default bubble's largest diameter, as a share of the plot's smaller side.
const BUBBLE_DIAMETER: f64 = 0.247;

/// The x axis of a bubble chart. PowerPoint for Mac 16.113 takes its automatic range over
/// the bubbles' left and right edges, not their centres: x of 1..4 ran 0 to 5, 10..40 ran 0
/// to 50 and -5..14 ran -10 to 20, where the centres alone give 4.5, 45 and 15. The y axis
/// took the centres (18..30 ran 0 to 35). An edge's value depends on the scale it widens,
/// so the range is found by taking it again over the edges the last one gives, until it
/// stops moving.
fn bubble_x_scale(
    chart: &Chart<'_, '_>,
    w: f64,
    max_bubble: f64,
    max_radius: f64,
) -> Result<AxisScale, RenderError> {
    let axis = chart.category_axis.as_ref();
    let auto = fitted_range(chart, axis, w, true, Padding::Scatter)?;
    let points: Vec<(f64, f64)> = chart
        .series
        .iter()
        .flat_map(|s| {
            let xs = s.x_values.as_deref().unwrap_or(&[]);
            let sizes = s.bubble_sizes.as_deref().unwrap_or(&[]);
            (0..s.values.len()).map(move |i| {
                let radius = bubble_radius(
                    sizes.get(i).copied().unwrap_or(1.0),
                    max_bubble,
                    max_radius,
                    chart.bubble_size_represents,
                );
                (scatter_x(xs, i), radius)
            })
        })
        .filter(|(v, radius)| v.is_finite() && radius.is_finite())
        .collect();
    let centres = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (v, _)| {
            (lo.min(*v), hi.max(*v))
        });
    if centres.0 > centres.1 {
        return Ok(build_scale(axis, 0.0, 1.0, auto));
    }
    let mut scale = build_scale(axis, centres.0, centres.1, auto);
    for _ in 0..4 {
        let per_px = (scale.max - scale.min) / w.max(1.0);
        let (lo, hi) = points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (v, rad)| {
                (lo.min(v - rad * per_px), hi.max(v + rad * per_px))
            });
        let next = build_scale(axis, lo, hi, auto);
        let settled = next.min == scale.min && next.max == scale.max;
        scale = next;
        if settled {
            break;
        }
    }
    Ok(scale)
}

/// The radius one bubble of a bubble chart is drawn at.
///
/// `c:sizeRepresents @val` says what a size value stands for. `area`, which is the
/// default, makes the value the bubble's area, so the radius goes as its square root; `w`
/// makes the value the bubble's width, so the radius goes as the value itself. A negative
/// size is drawn at the size it names, its sign having already decided whether the point is
/// drawn at all.
fn bubble_radius(
    size: f64,
    max_bubble: f64,
    max_radius: f64,
    represents: Option<BubbleSizeRepresents>,
) -> f64 {
    let share = (size.abs() / max_bubble).clamp(0.0, 1.0);
    let scaled = match represents {
        Some(BubbleSizeRepresents::Width) => share,
        Some(BubbleSizeRepresents::Area) | None => share.sqrt(),
    };
    (scaled * max_radius).max(2.0)
}

/// Whether one bubble is drawn as a sphere. `c:bubble3D` sits on the series and on a
/// `c:dPt` of its own, and the point's own statement wins over the series' for that point.
fn draws_as_sphere(series: &ChartSeries<'_>, index: u32) -> bool {
    series
        .data_point(index)
        .and_then(|dp| dp.bubble_3d)
        .or(series.bubble_3d)
        .unwrap_or(false)
}

/// A `c:bubble3D` bubble centred at `at`, `radius` px: the circle domed by a circle bevel as
/// deep and as wide as its radius, under a three-point rig from the top in `warmMatte`.
///
/// PowerPoint 16.114 for Mac drew a 3D bubble as a 300 ppi picture, and of an ellipse the
/// bubble's size under every rig with every material, domed so, the three-point rig in
/// `warmMatte` matched it within 0.96 levels on average, the next nearest (`plastic`) 5.3
/// off (`testing/powerpoint-probes/unprobed-rows`, `bubble-3d` and `bubble-match`).
fn sphere(
    chart: &Chart<'_, '_>,
    (x, y): (f64, f64),
    radius: f64,
    fill: &FillSpec,
    border: Option<&OutlineSpec>,
) -> Result<Vec<Item>, RenderError> {
    let path = circle(radius, radius, radius)?;
    let face: Vec<Item> = chart
        .env
        .path_item(path.clone(), Some(fill), border)?
        .into_iter()
        .collect();
    let dome = ThreeD {
        scene: SceneSpec::default(),
        shape: ShapeSpec {
            bevel_top: Some(BevelSpec {
                preset: BevelPresetType::Circle,
                width: radius,
                height: radius,
            }),
            material: PresetMaterialType::WarmMatte,
            ..ShapeSpec::default()
        },
        placing: Placing::default(),
    };
    let mut sink = chart.env.sink.borrow_mut();
    let Sink { solids, notes, .. } = &mut *sink;
    let mut group = Group::new(lit_face(
        &dome,
        &path,
        fill,
        (2.0 * radius, 2.0 * radius),
        face,
        &mut Solids {
            work: solids,
            notes,
        },
    )?);
    group.transform = Affine::translate(x - radius, y - radius);
    Ok(vec![Item::Group(group)])
}

/// A bubble chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn bubble_chart(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    let mut max_bubble = 0.0_f64;
    for s in &chart.series {
        if let Some(sizes) = &s.bubble_sizes {
            for v in sizes {
                max_bubble = max_bubble.max(v.abs());
            }
        }
    }
    if max_bubble == 0.0 {
        max_bubble = 1.0;
    }
    // `c:bubbleScale @val` is a percentage of the default bubble size, 0 to 300, and a chart
    // that states none draws at 100. At 100 PowerPoint for Mac 16.113 drew the largest
    // bubble 0.247 of the plot's smaller side across (91.2 pt in a plot 369 pt tall).
    let max_radius =
        w.min(h) * BUBBLE_DIAMETER / 2.0 * (chart.bubble_scale.unwrap_or(100.0) / 100.0);
    let (y_min, y_max) = value_extent(&chart.series);
    let scale = build_scale(
        chart.value_axis.as_ref(),
        y_min,
        y_max,
        fitted_range(chart, chart.value_axis.as_ref(), h, false, Padding::Scatter)?,
    );
    let x_scale = bubble_x_scale(chart, w, max_bubble, max_radius)?;
    let axes = ValueAxes::of(chart, &x_scale, &scale, (x, y, w, h));
    let mut out = axes.grid()?;
    out.extend(axes.lines()?);
    for (s_idx, s) in chart.series.iter().enumerate() {
        let xs = s.x_values.as_deref().unwrap_or(&[]);
        let sizes = s.bubble_sizes.as_deref().unwrap_or(&[]);
        let labels = resolve_series_data_labels(chart, s);
        for (i, y_val) in s.values.iter().enumerate() {
            let x_val = xs.get(i).copied().unwrap_or(i as f64);
            let size = sizes.get(i).copied().unwrap_or(1.0);
            // PowerPoint 16.114 drew no bubble for a point with a blank place or size.
            if y_val.is_nan() || x_val.is_nan() || size.is_nan() {
                continue;
            }
            // `c:showNegBubbles @val` defaults to true, so only a chart that states `0`
            // leaves a negative-sized point out.
            if size < 0.0 && chart.show_negative_bubbles == Some(false) {
                continue;
            }
            let px = x + x_scale.ratio(x_val) * w;
            let py = y + h - scale.ratio(*y_val) * h;
            let radius = bubble_radius(size, max_bubble, max_radius, chart.bubble_size_represents);
            let index = i as u32;
            // A bubble is drawn at its fill's own opacity, bordered by the series' line:
            // `chart-look.pptx` slide 23 drew opaque bubbles in a 2 pt black border.
            // PowerPoint for Mac 16.113 drew an automatic and an opaque fill opaque, and
            // fills at 75% and 40% alpha at exactly those alphas
            // (probes/chart-bubble.pptx slides 1 to 4).
            let border = chart.point_border(s, index)?;
            let fill = chart.point_fill(s, index, point_color(chart, s, index))?;
            let bubble = if draws_as_sphere(s, index) {
                sphere(chart, (px, py), radius, &fill, border.as_ref())?
            } else {
                chart
                    .env
                    .path_item(circle(px, py, radius)?, Some(&fill), border.as_ref())?
                    .into_iter()
                    .collect()
            };
            out.extend(chart.env.mark(s_idx, Some(i), "", bubble)?);
            // A bubble's label shows what the source asks for: its value, its size, its
            // category or its series (`chart-text.pptx` slide 11 drew the value to the right
            // of each bubble).
            let Some(point) = chart.point_label_of(labels.as_ref(), s, index) else {
                continue;
            };
            let category = chart.categories.get(i).map(String::as_str);
            let text = point.text(&PointFacts {
                value: *y_val,
                category,
                series_name: s.name.as_deref(),
                percent: None,
                bubble_size: Some(size),
                x: Some(x_val),
            });
            if let Some(text) = text {
                let label = point_label(
                    chart,
                    point,
                    &text,
                    (
                        Host::Point {
                            x: px,
                            y: py,
                            radius,
                        },
                        point_color(chart, s, index),
                    ),
                    frame,
                )?;
                out.extend(chart.env.mark(s_idx, Some(i), "l", label)?);
            }
        }
    }
    out.extend(axes.labels()?);
    Ok(out)
}
