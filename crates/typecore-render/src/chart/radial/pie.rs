//! Pie and doughnut charts: each point a slice, a doughnut's series each a ring.

use std::f64::consts::{FRAC_PI_2, PI};

use typecore_color::ResolvedColor;
use typecore_draw::{FillRule, Item, Path, PathBuilder};
use typecore_model::chart::{ChartData, ChartDataLabels, ChartSeries};

use super::wedge;
use crate::chart::common::bars::{ShadowPiece, clipped_to};
use crate::chart::common::colors::{
    automatic_color, first_slice_angle, pie_slice_color, point_explosion, varies_by_point,
};
use crate::chart::common::labels::{
    PointFacts, point_label, resolve_point_label, resolve_series_data_labels,
};
use crate::chart::context::Chart;
use crate::chart::label_place::Host;
use crate::chart::paint::{pt, solid};
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// The box of a pie or doughnut slice about `centre` between the radii `(inner, radius)`
/// px (`inner` 0 for a pie), from angle `start` through `sweep` radians (clockwise on the
/// page): the ends of its inner arc (the centre, for a pie), the ends of its outer arc and
/// every quarter point the outer arc passes. A whole pie's or ring's one slice is the
/// circle's box.
fn slice_box(centre: (f64, f64), radii: (f64, f64), start: f64, sweep: f64, whole: bool) -> Rect {
    let (cx, cy) = centre;
    let (inner, radius) = radii;
    if whole {
        return Rect::new(cx - radius, cy - radius, 2.0 * radius, 2.0 * radius);
    }
    let on = |rad: f64, a: f64| (cx + rad * libm::cos(a), cy + rad * libm::sin(a));
    let at = |a: f64| on(radius, a);
    let mut points = vec![
        on(inner, start),
        on(inner, start + sweep),
        at(start),
        at(start + sweep),
    ];
    // Whole quarter turns, small by the angles' range.
    let first_quarter = (start / FRAC_PI_2).ceil() as i64;
    let last_quarter = ((start + sweep) / FRAC_PI_2).floor() as i64;
    for q in first_quarter..=last_quarter {
        points.push(at(q as f64 * FRAC_PI_2));
    }
    let (lo_x, lo_y, hi_x, hi_y) = points.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(a, b, c, d), p| (a.min(p.0), b.min(p.1), c.max(p.0), d.max(p.1)),
    );
    Rect::new(lo_x, lo_y, hi_x - lo_x, hi_y - lo_y)
}

/// One slice's label, `value` of `total` being its share, at `host`.
pub(crate) fn slice_label<'e>(
    chart: &Chart<'_, 'e>,
    (series, labels): (&ChartSeries<'e>, Option<&ChartDataLabels<'e>>),
    (index, value, total): (usize, f64, f64),
    host: Host,
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let Some(point) = resolve_point_label(labels, series, index as u32) else {
        return Ok(Vec::new());
    };
    let category = chart.categories.get(index).map(String::as_str);
    let text = point.text(&PointFacts {
        value,
        category,
        series_name: series.name.as_deref(),
        percent: Some(value / total),
        bubble_size: None,
        x: None,
    });
    match text {
        Some(text) => point_label(
            chart,
            &point,
            &text,
            (host, pie_slice_color(index, chart)),
            frame,
        ),
        None => Ok(Vec::new()),
    }
}

/// The series' own shadow copies of `pieces`, cut at the chart's frame, and its shadow and
/// glow under `slices`: what goes under a pie or a doughnut. A slice's copy is cut at the
/// chart's frame, not at the plot: PowerPoint 16.113.2 drew a flipped slice shadow down to
/// the frame's bottom, past the pie's.
fn under_slices(
    chart: &Chart<'_, '_>,
    series: &ChartSeries<'_>,
    slices: &[Item],
    pieces: &[ShadowPiece],
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let copies = chart.series_shadow_copies(series, pieces)?;
    let mut out = clipped_to(copies, Rect::new(0.0, 0.0, frame.0, frame.1))?;
    out.extend(chart.series_under_layer(series, slices)?);
    Ok(out)
}

/// A pie chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn pie_chart(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let series = match chart.series.first() {
        Some(s) if !s.values.is_empty() => s,
        _ => return Ok(Vec::new()),
    };
    let total: f64 = series.values.iter().sum();
    if total == 0.0 {
        return Ok(Vec::new());
    }
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    // The pie fills its plot area, which the layout makes square (measured in PowerPoint
    // 16.113 for Mac: the slices of an unexploded pie touched all four sides of the plot
    // area's fill).
    let radius = w.min(h) / 2.0;
    let labels = resolve_series_data_labels(chart, series);
    let mut current_angle = first_slice_angle(chart);
    let mut out = Vec::new();
    // The slices alone, for the series' own shadow and glow drawn under the whole pie, and
    // each with its box for a shadow that scales or skews, which is drawn slice by slice.
    let mut slices = Vec::new();
    let mut pieces = Vec::new();
    let single = series.values.len() == 1;
    for (i, val) in series.values.iter().enumerate() {
        let index = i as u32;
        let slice_angle = (val / total) * 2.0 * PI;
        let color = pie_slice_color(i, chart);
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
        let border = chart.point_border(series, index)?;
        let slice: Vec<Item> = chart
            .env
            .path_item(path, Some(&solid(color)), border.as_ref())?
            .into_iter()
            .collect();
        slices.extend(slice.iter().cloned());
        pieces.push(ShadowPiece {
            body: slice.clone(),
            rect: slice_box((ox, oy), (0.0, radius), current_angle, slice_angle, single),
        });
        out.extend(chart.env.mark(0, Some(i), "", slice)?);
        let label = slice_label(
            chart,
            (series, labels.as_ref()),
            (i, *val, total),
            Host::Slice {
                cx: ox,
                cy: oy,
                inner: 0.0,
                outer: radius,
                mid,
                sweep: slice_angle,
            },
            frame,
        )?;
        out.extend(chart.env.mark(0, Some(i), "l", label)?);
        current_angle += slice_angle;
    }
    let mut drawn = under_slices(chart, series, &slices, &pieces, frame)?;
    drawn.extend(out);
    Ok(drawn)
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
        .filter(|(_, s)| s.values.iter().sum::<f64>() > 0.0)
        .collect();
    let Some(series) = rings.first().map(|(_, s)| *s) else {
        return Ok(Vec::new());
    };
    let band = (outer_r - hole_r) / rings.len() as f64;
    let mut out = Vec::new();
    // The labels, drawn over the rings and outside their shadow.
    let mut labels = Vec::new();
    // Each slice with its box, for a shadow that scales or skews.
    let mut pieces = Vec::new();
    for (ring, (place, ring_series)) in rings.iter().enumerate() {
        let inner_r = hole_r + band * ring as f64;
        let ring_outer = inner_r + band;
        draw_ring(
            chart,
            (*place, ring_series),
            (cx, cy),
            (inner_r, ring_outer),
            frame,
            (&mut out, &mut pieces, &mut labels),
        )?;
    }
    // The series' own shadow and glow go under the whole ring, as a pie's go under the
    // whole pie: PowerPoint 16.113.2 drew a doughnut series' shadow outside the ring and
    // inside its hole alike. A shadow that scales or skews is one copy per slice on that
    // slice's own box, cut at the chart's frame, as a pie's is: PowerPoint 16.113.2 drew a
    // doughnut's flipped slice shadows down to the frame's bottom and its scaled ones as
    // slices standing inside the hole.
    // The slices as drawn, outside the groups a chart build draws them in, so a copy under
    // the rings carries no key of a point.
    let bodies: Vec<Item> = pieces.iter().flat_map(|p| p.body.iter().cloned()).collect();
    let mut drawn = under_slices(chart, series, &bodies, &pieces, frame)?;
    drawn.extend(out);
    drawn.extend(labels);
    Ok(drawn)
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

/// A whole ring about `centre` between the radii `(inner, outer)` px as one path, its hole
/// left open (even-odd), so an inner ring shows through it.
fn ring_path(centre: (f64, f64), (inner, outer): (f64, f64)) -> Result<Path, RenderError> {
    let (cx, cy) = centre;
    let mut b = PathBuilder::new();
    for rad in [outer, inner] {
        b.move_to(cx - rad, cy)
            .arc_to((rad, rad), 0.0, true, false, pt(cx + rad, cy))
            .arc_to((rad, rad), 0.0, true, false, pt(cx - rad, cy));
        b.close();
    }
    Ok(b.finish()?)
}

/// One doughnut ring: `series`' slices about `centre` between `radii` px, appended to the
/// slices, each with its box pushed to the pieces, and its labels to the labels.
fn draw_ring<'e>(
    chart: &Chart<'_, 'e>,
    (place, series): (usize, &ChartSeries<'e>),
    centre: (f64, f64),
    radii: (f64, f64),
    frame: (f64, f64),
    (out, pieces, labels_out): (&mut Vec<Item>, &mut Vec<ShadowPiece>, &mut Vec<Item>),
) -> Result<(), RenderError> {
    let (cx, cy) = centre;
    let (inner_r, outer_r) = radii;
    let total: f64 = series.values.iter().sum();
    let mut current_angle = first_slice_angle(chart);
    let single = series.values.len() == 1;
    let labels = resolve_series_data_labels(chart, series);
    for (i, val) in series.values.iter().enumerate() {
        let index = i as u32;
        let slice_angle = (val / total) * 2.0 * PI;
        let color = ring_slice_color(chart, series, i);
        let border = chart.point_border(series, index)?;
        let mut slice: Vec<Item> = if single {
            chart
                .env
                .path_item(
                    ring_path(centre, radii)?,
                    Some(&solid(color)),
                    border.as_ref(),
                )?
                .into_iter()
                .collect()
        } else {
            chart
                .env
                .path_item(
                    ring_slice(centre, radii, current_angle, slice_angle)?,
                    Some(&solid(color)),
                    border.as_ref(),
                )?
                .into_iter()
                .collect()
        };
        if single {
            for item in &mut slice {
                if let Item::Path(p) = item
                    && let Some(fill) = p.fill.as_mut()
                {
                    fill.rule = FillRule::EvenOdd;
                }
            }
        }
        pieces.push(ShadowPiece {
            body: slice.clone(),
            rect: slice_box(centre, radii, current_angle, slice_angle, single),
        });
        out.extend(chart.env.mark(place, Some(i), "", slice)?);
        let label = slice_label(
            chart,
            (series, labels.as_ref()),
            (i, *val, total),
            Host::Slice {
                cx,
                cy,
                inner: inner_r,
                outer: outer_r,
                mid: current_angle + slice_angle / 2.0,
                sweep: slice_angle,
            },
            frame,
        )?;
        labels_out.extend(chart.env.mark(place, Some(i), "l", label)?);
        current_angle += slice_angle;
    }
    Ok(())
}

/// The colour of slice `index` of a doughnut ring: the point's own, else the series' when it
/// states one or its slices do not vary, else the automatic colour for the slice's place.
fn ring_slice_color(
    chart: &ChartData<'_>,
    series: &ChartSeries<'_>,
    index: usize,
) -> ResolvedColor {
    if let Some(color) = series
        .data_points
        .iter()
        .find(|p| p.idx as usize == index)
        .and_then(|p| p.color)
    {
        return color;
    }
    if !varies_by_point(chart, series) {
        return series.color;
    }
    automatic_color(chart, index, series.values.len())
}
