//! Pie and doughnut charts: each point a slice, a doughnut's series each a ring.

use std::f64::consts::PI;

use typecore_draw::{Item, Path, PathBuilder};
use typecore_model::chart::ChartSeries;

use super::slice_labels::{Slice, Taken, slice_labels};
use super::wedge;
use crate::chart::common::blanks::total;
use crate::chart::common::colors::{first_slice_angle, point_explosion};
use crate::chart::context::Chart;
use crate::chart::dress::{Dresses, Figure};
use crate::chart::label_place::Host;
use crate::chart::paint::pt;
use crate::error::RenderError;

/// A pie chart in the plot `(x, y, w, h)` of a frame `frame` px that holds `taken` too.
pub(crate) fn pie_chart(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    frame: (f64, f64),
    taken: Taken,
) -> Result<Vec<Item>, RenderError> {
    let series = match chart.series.first() {
        Some(s) if !s.values.is_empty() => s,
        _ => return Ok(Vec::new()),
    };
    let total = total(&series.values);
    if total == 0.0 {
        return Ok(Vec::new());
    }
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    // The pie fills its plot area, which the layout makes square (measured in PowerPoint
    // 16.113 for Mac: the slices of an unexploded pie touched all four sides of the plot
    // area's fill).
    let radius = w.min(h) / 2.0;
    let mut labelled = Vec::with_capacity(series.values.len());
    let mut current_angle = first_slice_angle(chart);
    let mut out = Vec::new();
    let dresses = Dresses::of(chart, series)?;
    let mut shadows = Vec::new();
    let single = series.values.len() == 1;
    for (i, val) in series.values.iter().enumerate() {
        if val.is_nan() {
            continue;
        }
        let index = i as u32;
        let slice_angle = (val / total) * 2.0 * PI;
        let explosion_pct = point_explosion(series, index);
        let offset = if explosion_pct > 0.0 {
            radius * (explosion_pct / 100.0)
        } else {
            0.0
        };
        let mid = current_angle + slice_angle / 2.0;
        let ox = cx + offset * libm::cos(mid);
        let oy = cy + offset * libm::sin(mid);
        let path = if single {
            wedge(ox, oy, radius, 0.0, 2.0 * PI)?
        } else {
            wedge(ox, oy, radius, current_angle, slice_angle)?
        };
        let slice = chart.cast(&*dresses.point(index)?, Figure::Closed(path))?;
        shadows.extend(chart.env.mark(0, Some(i), "h", slice.shadow)?);
        out.extend(chart.env.mark(0, Some(i), "", slice.shape)?);
        labelled.push(Slice {
            index: i,
            value: *val,
            host: Host::Slice {
                cx: ox,
                cy: oy,
                inner: 0.0,
                outer: radius,
                mid,
                sweep: slice_angle,
            },
        });
        current_angle += slice_angle;
    }
    for (i, label) in slice_labels(chart, series, (labelled, total), taken, frame)? {
        out.extend(chart.env.mark(0, Some(i), "l", label)?);
    }
    shadows.extend(out);
    Ok(shadows)
}

/// A doughnut chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn doughnut_chart(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    // The rings fill the plot square, as a pie does.
    let outer_r = w.min(h) / 2.0;
    let hole_size = chart.hole_size.unwrap_or(50.0);
    let hole_r = outer_r * (hole_size / 100.0);
    // Each series is a ring of its own, the first innermost, the rings sharing the band
    // between the hole and the edge equally: PowerPoint for Mac 16.113 drew
    // `chart-look.pptx` slides 10 and 11 so.
    // Each ring with its series' place in plot order, which a chart build names it by.
    let rings: Vec<(usize, &ChartSeries<'_>)> = chart
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| total(&s.values) > 0.0)
        .collect();
    if rings.is_empty() {
        return Ok(Vec::new());
    }
    let band = (outer_r - hole_r) / rings.len() as f64;
    let mut drawn = Rings::default();
    for (ring, (place, ring_series)) in rings.iter().enumerate() {
        let inner_r = hole_r + band * ring as f64;
        let radii = (inner_r, inner_r + band);
        draw_ring(
            chart,
            (*place, ring_series),
            (cx, cy),
            radii,
            frame,
            &mut drawn,
        )?;
    }
    let mut out = drawn.shadows;
    out.extend(drawn.slices);
    out.extend(drawn.labels);
    Ok(out)
}

/// What the rings of a doughnut draw: the shadows of all of them under every slice, the slices, and the
/// labels over them.
#[derive(Default)]
struct Rings {
    shadows: Vec<Item>,
    slices: Vec<Item>,
    labels: Vec<Item>,
}

/// One doughnut slice about `centre` between the radii `(inner, outer)` px from `start`
/// through `sweep` radians.
fn ring_slice(
    centre: (f64, f64),
    (inner, outer): (f64, f64),
    start: f64,
    sweep: f64,
) -> Result<Path, RenderError> {
    let (cx, cy) = centre;
    let on = |rad: f64, a: f64| pt(cx + rad * libm::cos(a), cy + rad * libm::sin(a));
    let large = sweep > PI;
    let o1 = on(outer, start);
    let mut b = PathBuilder::new();
    b.move_to(o1.x, o1.y)
        .arc_to((outer, outer), 0.0, large, true, on(outer, start + sweep));
    let i1 = on(inner, start + sweep);
    b.line_to(i1.x, i1.y)
        .arc_to((inner, inner), 0.0, large, false, on(inner, start));
    b.close();
    Ok(b.finish()?)
}

/// A whole ring about `centre` between the radii `(inner, outer)` px as one path. Its hole runs the other
/// way round than its rim, which leaves it open, so an inner ring shows through it.
fn ring_path(centre: (f64, f64), (inner, outer): (f64, f64)) -> Result<Path, RenderError> {
    let (cx, cy) = centre;
    let mut b = PathBuilder::new();
    for (rad, clockwise) in [(outer, true), (inner, false)] {
        b.move_to(cx - rad, cy)
            .arc_to((rad, rad), 0.0, true, clockwise, pt(cx + rad, cy))
            .arc_to((rad, rad), 0.0, true, clockwise, pt(cx - rad, cy));
        b.close();
    }
    Ok(b.finish()?)
}

/// One doughnut ring: `series`' slices about `centre` between `radii` px and their labels, added to
/// `drawn`.
fn draw_ring<'e>(
    chart: &Chart<'_, 'e>,
    (place, series): (usize, &ChartSeries<'e>),
    centre: (f64, f64),
    radii: (f64, f64),
    frame: (f64, f64),
    drawn: &mut Rings,
) -> Result<(), RenderError> {
    let (cx, cy) = centre;
    let (inner_r, outer_r) = radii;
    let total = total(&series.values);
    let mut current_angle = first_slice_angle(chart);
    let single = series.values.len() == 1;
    let mut labelled = Vec::with_capacity(series.values.len());
    let dresses = Dresses::of(chart, series)?;
    for (i, val) in series.values.iter().enumerate() {
        if val.is_nan() {
            continue;
        }
        let slice_angle = (val / total) * 2.0 * PI;
        let path = if single {
            ring_path(centre, radii)?
        } else {
            ring_slice(centre, radii, current_angle, slice_angle)?
        };
        let slice = chart.cast(&*dresses.point(i as u32)?, Figure::Closed(path))?;
        let shadow = chart.env.mark(place, Some(i), "h", slice.shadow)?;
        drawn.shadows.extend(shadow);
        let slice = chart.env.mark(place, Some(i), "", slice.shape)?;
        drawn.slices.extend(slice);
        labelled.push(Slice {
            index: i,
            value: *val,
            host: Host::Slice {
                cx,
                cy,
                inner: inner_r,
                outer: outer_r,
                mid: current_angle + slice_angle / 2.0,
                sweep: slice_angle,
            },
        });
        current_angle += slice_angle;
    }
    // A ring's labels stand on their slices, whatever else the frame holds.
    for (i, label) in slice_labels(chart, series, (labelled, total), [None; 2], frame)? {
        let label = chart.env.mark(place, Some(i), "l", label)?;
        drawn.labels.extend(label);
    }
    Ok(())
}
