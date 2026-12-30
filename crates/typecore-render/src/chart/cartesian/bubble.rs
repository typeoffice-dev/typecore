//! Bubble charts: each point a circle at its x and y, sized by its bubble size.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `bubbles`, from below: the gridlines,
//! the axes with their marks, the error bars of every series, the bubbles of one series over those of the one
//! before, the data labels and the trendlines of every series, and the labels of the axes.

use typecore_draw::{Affine, Group, Item};
use typecore_model::chart::{BubbleSizeRepresents, ChartData, ChartSeries};
use typecore_model::schema::{a::BevelPresetType, a::PresetMaterialType};

use super::axes::ValueAxes;
use super::scatter::{numbers_across, scatter_scales};
use crate::chart::common::axis::END_MARGIN;
use crate::chart::common::blanks::held;
use crate::chart::common::colors::point_color;
use crate::chart::common::drawn_label::point_label;
use crate::chart::common::labels::{PointFacts, resolve_series_data_labels};
use crate::chart::common::pt_px;
use crate::chart::common::within::{series_box, within};
use crate::chart::context::{Chart, Sink};
use crate::chart::error_bars::{ErrorAxis, error_bars};
use crate::chart::label_place::Host;
use crate::chart::marker::inverted_look;
use crate::chart::paint::circle;
use crate::chart::scale::{Padding, Rect};
use crate::chart::trendline::trendlines;
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};
use crate::three_d::camera::Placing;
use crate::three_d::spec::{BevelSpec, SceneSpec, ShapeSpec};
use crate::three_d::{Solids, ThreeD, lit_face};

/// How much of what it leaves of the smaller side of the room of a bubble chart the largest bubble takes
/// across.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `bubbles`: the largest bubble of
/// charts in nine frames of 110 to 720 by 160 to 405 pt, under a title, beside and above a legend, with
/// axes and without and in a plot of a stated size, and at eleven scales of 0 to 300 per cent. The room
/// is that of the plot and its axes, the margin round a name along an axis with it.
const BUBBLE_SHARE: f64 = 0.3;

/// How much of the range its points cover the automatic axes of a bubble chart leave clear at each end.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `scales`: 165 charts whose bubbles were
/// drawn at 50, 100 and 200 per cent, both axes alike, in a wide frame and in a square one, whichever of the
/// points had the largest bubble.
const CLEAR_SHARE: f64 = 1.0 / 6.0;

/// How far past the edge of a bubble the outer edge of its border stands, pt: PowerPoint 16.114 for Mac,
/// `testing/powerpoint-probes/chart-drawing`, `bubbles`, borders 0.25 to 12 pt wide round bubbles 37 to 75 pt
/// across.
const BORDER_OVER_PT: f64 = 0.24;

/// How far past the edge of a bubble its label starts, pt.
const LABEL_CLEAR_PT: f64 = 2.5;

/// How large the chart states its bubbles: `c:bubbleScale` is a percentage of 0 to 300, 100 where it states
/// none.
fn stated_scale(chart: &ChartData<'_>) -> f64 {
    chart.bubble_scale.unwrap_or(100.0).clamp(0.0, 300.0) / 100.0
}

/// What the automatic axes of `chart`, a bubble chart, leave its bubbles at the ends of its range.
pub(super) fn bubble_padding(chart: &ChartData<'_>) -> Padding {
    Padding::Bubble(CLEAR_SHARE * stated_scale(chart))
}

/// How large the bubbles of a chart are.
struct Sizes<'c> {
    chart: &'c ChartData<'c>,
    /// The size of the largest of them.
    most: f64,
    /// The radius that one is drawn at, px.
    radius: f64,
}

impl<'c> Sizes<'c> {
    /// The bubbles of `chart`, whose title and legend leave `room` of the frame.
    fn of(chart: &'c ChartData<'c>, room: Rect) -> Self {
        let across = room.w.min(room.h) + 2.0 * END_MARGIN;
        let share = BUBBLE_SHARE * stated_scale(chart);
        let sizes = chart.series.iter().filter_map(|s| s.bubble_sizes.as_ref());
        let shown = sizes.flatten().filter(|size| shows(chart, **size));
        Self {
            chart,
            most: shown.fold(0.0, |most, size| most.max(size.abs())),
            radius: across * share / (1.0 + share) / 2.0,
        }
    }

    /// The size of point `index` of `series` and the radius of its bubble, px; `None` where the point has
    /// none: a blank size or none at all, a size of 0, and a negative one the chart does not show.
    ///
    /// `c:sizeRepresents` says what a size stands for: the bubble's area, which is the default, or its
    /// width. A negative size is that of its amount.
    fn of_point(&self, series: &ChartSeries<'_>, index: usize) -> Option<(f64, f64)> {
        let size = *series.bubble_sizes.as_ref()?.get(index)?;
        let share = Some(size.abs() / self.most).filter(|share| *share > 0.0)?;
        let share = match self.chart.bubble_size_represents {
            Some(BubbleSizeRepresents::Width) => share,
            Some(BubbleSizeRepresents::Area) | None => share.sqrt(),
        };
        shows(self.chart, size).then_some((size, share * self.radius))
    }
}

/// Whether `chart` draws a bubble of `size`: a negative one unless `c:showNegBubbles` is stated off.
fn shows(chart: &ChartData<'_>, size: f64) -> bool {
    size >= 0.0 || (size < 0.0 && chart.show_negative_bubbles != Some(false))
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

/// A flat bubble centred at `at`, `radius` px, its border inside its edge but for [`BORDER_OVER_PT`].
fn disc(
    chart: &Chart<'_, '_>,
    (x, y): (f64, f64),
    radius: f64,
    fill: &FillSpec,
    border: Option<OutlineSpec>,
) -> Result<Vec<Item>, RenderError> {
    let env = &chart.env;
    let mut out: Vec<Item> = Vec::new();
    out.extend(env.path_item(circle(x, y, radius)?, Some(fill), None)?);
    if let Some(mut border) = border {
        let edge = radius + pt_px(BORDER_OVER_PT);
        border.width = border.width.min(edge);
        let line = circle(x, y, edge - border.width / 2.0)?;
        out.extend(env.path_item(line, None, Some(&border))?);
    }
    Ok(out)
}

/// A bubble chart in the plot `plot_rect` of a frame `frame` px whose title and legend leave `room`.
pub(crate) fn bubble_chart(
    chart: &Chart<'_, '_>,
    plot_rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    room: Rect,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot_rect;
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    let sizes = Sizes::of(chart, room);
    let (x_scale, scale) = scatter_scales(chart)?;
    let to_x = |value: f64| x + x_scale.ratio(value) * w;
    let to_y = |value: f64| y + h - scale.ratio(value) * h;
    let axes = ValueAxes::of(chart, &x_scale, &scale, plot_rect);
    let mut out = axes.grid()?;
    out.extend(axes.lines()?);
    let (mut drawn, mut words) = (Vec::new(), Vec::new());
    for (s_idx, s) in chart.series.iter().enumerate() {
        let across = numbers_across(s);
        let placed: Vec<Option<(f64, f64)>> = held(&s.values)
            .iter()
            .zip(&across)
            .enumerate()
            .map(|(i, (value, across))| {
                let value = (*value)?;
                // PowerPoint 16.114 drew no bubble for a point with a blank place or size.
                sizes.of_point(s, i)?;
                (!across.is_nan()).then(|| (to_x(*across), to_y(value)))
            })
            .collect();
        let ends_x = |value: f64| x + x_scale.place(value) * w;
        let ends_y = |value: f64| y + h - scale.place(value) * h;
        let value_axis = ErrorAxis::of(false, &s.values, &ends_y);
        let across_axis = ErrorAxis::beside(true, &across, &ends_x);
        out.extend(error_bars(
            chart,
            (s_idx, s),
            &placed,
            [&value_axis, &across_axis],
            plot_rect,
        )?);
        let cut_at = series_box(plot_rect);
        let mut bubbles = Vec::new();
        for (i, at) in placed.iter().enumerate() {
            let (Some(at), Some(size)) = (*at, sizes.of_point(s, i)) else {
                continue;
            };
            let bubble = bubble(chart, (s, i as u32), at, size)?;
            bubbles.extend(chart.mark_within((s_idx, Some(i), ""), bubble, cut_at)?);
            words.extend(bubble_label(chart, (s_idx, s, i), at, size, frame)?);
        }
        drawn.extend(within(bubbles, cut_at)?);
        let points: Vec<(f64, f64)> = across
            .iter()
            .copied()
            .zip(s.values.iter().copied())
            .collect();
        let mut place = |across: f64, up: f64| (to_x(across), to_y(up));
        let boxes = (frame, plot_rect);
        let trends = trendlines(chart, &s.trendlines, &points, boxes, &mut place)?;
        words.extend(chart.env.mark(s_idx, None, "t", trends)?);
    }
    out.extend(drawn);
    out.extend(words);
    out.extend(axes.labels()?);
    Ok(out)
}

/// The bubble of point `index` of `series` at `at`, its size and its radius given.
///
/// A bubble is drawn at its fill's own opacity, bordered by the series' line: `chart-look.pptx` slide 23
/// drew opaque bubbles in a 2 pt black border. PowerPoint for Mac 16.113 drew an automatic and an opaque fill
/// opaque, and fills at 75% and 40% alpha at exactly those alphas (probes/chart-bubble.pptx slides 1 to 4).
fn bubble(
    chart: &Chart<'_, '_>,
    (series, index): (&ChartSeries<'_>, u32),
    at: (f64, f64),
    (size, radius): (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let border = chart.point_border(series, index)?;
    let (fill, border) = if size < 0.0 {
        inverted_look(chart, border)
    } else {
        let color = point_color(chart, series, index);
        (chart.point_fill(series, index, color)?, border)
    };
    if draws_as_sphere(series, index) {
        sphere(chart, at, radius, &fill, border.as_ref())
    } else {
        disc(chart, at, radius, &fill, border)
    }
}

/// The label of a bubble, which shows what the source asks for: its value, its size, its category or its
/// series (`chart-text.pptx` slide 11 drew the value to the right of each bubble).
fn bubble_label<'e>(
    chart: &Chart<'_, 'e>,
    (s_idx, series, index): (usize, &ChartSeries<'e>, usize),
    (x, y): (f64, f64),
    (size, radius): (f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let labels = resolve_series_data_labels(chart, series);
    let Some(point) = chart.point_label_of(labels.as_ref(), series, index as u32) else {
        return Ok(Vec::new());
    };
    let stated = series.x_values.as_deref().and_then(|xs| xs.get(index));
    let text = point.text(&PointFacts {
        value: series.values[index],
        category: chart.categories.get(index).map(String::as_str),
        series_name: series.name.as_deref(),
        percent: None,
        bubble_size: Some(size),
        x: stated.copied().or(Some((index + 1) as f64)),
    });
    let Some(text) = text else {
        return Ok(Vec::new());
    };
    let host = Host::Point {
        x,
        y,
        radius: radius + pt_px(LABEL_CLEAR_PT),
    };
    let color = point_color(chart, series, index as u32);
    let label = point_label(chart, point, &text, (host, color), frame)?;
    chart.env.mark(s_idx, Some(index), "l", label)
}
