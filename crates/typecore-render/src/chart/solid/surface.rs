//! Surface charts (`c:surface3DChart`, and `c:surfaceChart` seen from the top): a sheet over
//! the grid of categories and series, its height the values, coloured in bands of the value
//! axis's major unit, each band in its `c:bandFmt` fill or the automatic colour of its index.
//!
//! `testing/powerpoint-probes/chart-3d`, `kinds` slides 8 to 13: PowerPoint 16.114 for Mac
//! drew each cell of the grid as two triangles split along the diagonal joining the two
//! corners of the larger sum (the top view of slide 11, read at 300 dpi: one cell split from
//! its 30 to its 35 corner, its neighbour from its 25 to its 35), every triangle flat, cut
//! where it crosses a band's edge, each piece lit by the way the triangle faces; the
//! categories at their slots' middles and the series from the front to the back; a top view
//! (`c:surfaceChart` under `c:rotX` 90) the same sheet seen from above, a square, and
//! `c:wireframe` the pieces' edges alone in their bands' colours.

use slideglance_color::ResolvedColor;
use slideglance_draw::Item;

use super::faces::{
    Budget, Face, Light, SURFACE_AMBIENT, SURFACE_DIFFUSE, SURFACE_VIEW_LIGHT, draw, lit_by,
    normal_of,
};
use super::plot::Plot3d;
use super::space::P3;
use crate::chart::common::colors::automatic_color;
use crate::chart::context::Chart;
use crate::chart::paint::plain_line;
use crate::error::RenderError;
use crate::spec::FillSpec;

/// The most bands a surface is cut into: a slide is some thousand px tall, so bands past this
/// are thinner than a pixel and only multiply the pieces.
const MAX_BANDS: usize = 256;

/// What a surface chart whose triangles times its bands pass the piece budget approximates:
/// it is cut at fewer band edges, every few of the value axis's ticks, each merged band in the
/// colour of its lowest.
pub(crate) const BANDS_MERGED: &str =
    "a surface chart of more bands than its faces allow, drawn with fewer bands";
/// The width of a wireframe's edges, px.
const WIRE_PX: f64 = 1.0;

/// A surface chart in the plot `(x, y, w, h)`.
pub(crate) fn surface_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let Some(box3d) = Plot3d::of(chart, plot, true)? else {
        return Ok(Vec::new());
    };
    let rows = chart.series.len();
    let cols = box3d.cat_count;
    if rows == 0 || cols == 0 {
        return Ok(Vec::new());
    }
    let mut budget = Budget::new();
    let mut out = box3d.behind(chart)?;
    let scale = &box3d.scale.scale;
    let (w, h, d) = (box3d.space.w, box3d.along_values, box3d.space.d);
    let span = |n: usize| if n > 1 { (n - 1) as f64 } else { 1.0 };
    let vertex = |r: usize, c: usize| -> P3 {
        let value = chart
            .series
            .get(r)
            .and_then(|s| s.values.get(c))
            .copied()
            .unwrap_or(0.0);
        [
            (c as f64 + 0.5) / cols as f64 * w,
            box3d.ratio(value) * h,
            r as f64 / span(rows) * d,
        ]
    };
    // The band edges: the value axis's ticks, as heights in the box.
    let ticks: Vec<f64> = scale
        .ticks
        .iter()
        .map(|&t| box3d.ratio(t) * h)
        .take(MAX_BANDS + 1)
        .collect();
    let triangles = 2 * rows.saturating_sub(1).max(1) * cols.saturating_sub(1).max(1);
    // Each triangle visited is charged before it is cut, whether or not it yields a piece, so
    // the visit is bounded too; the pieces share what is left.
    let (edges, step) = band_edges(&ticks, triangles, budget.left().saturating_sub(triangles));
    if step > 1 {
        chart.env.note(BANDS_MERGED);
    }
    // Each band's colour, resolved once: a merged band takes its lowest band's.
    let all_bands = ticks.len().saturating_sub(1);
    let band_colors: Vec<Option<ResolvedColor>> = (0..edges.len().saturating_sub(1))
        .map(|band| {
            let k = band * step;
            let stated = chart.band_formats.iter().find(|b| b.idx as usize == k);
            match stated.and_then(|b| b.look.fill) {
                Some(fill) => match chart.env.fill(Some(fill)) {
                    Ok(Some(FillSpec::Solid(c))) => Ok(Some(c)),
                    Ok(_) => Ok(None),
                    Err(e) => Err(e),
                },
                None => Ok(Some(automatic_color(chart, k, all_bands))),
            }
        })
        .collect::<Result<_, RenderError>>()?;
    let wireframe = chart.wireframe == Some(true);
    let light = Light {
        ambient: SURFACE_AMBIENT,
        diffuse: SURFACE_DIFFUSE,
        toward: box3d.space.box_direction(SURFACE_VIEW_LIGHT),
    };
    let mut faces = Vec::new();
    'cells: for r in 0..rows.saturating_sub(1).max(1) {
        for c in 0..cols.saturating_sub(1).max(1) {
            let (r1, c1) = ((r + 1).min(rows - 1), (c + 1).min(cols - 1));
            let corners = [vertex(r, c), vertex(r, c1), vertex(r1, c1), vertex(r1, c)];
            // The diagonal joins the two corners of the larger sum.
            let triangles = if corners[0][1] + corners[2][1] >= corners[1][1] + corners[3][1] {
                [
                    [corners[0], corners[1], corners[2]],
                    [corners[0], corners[2], corners[3]],
                ]
            } else {
                [
                    [corners[0], corners[1], corners[3]],
                    [corners[1], corners[2], corners[3]],
                ]
            };
            for triangle in triangles {
                if !budget.take(1) {
                    break 'cells;
                }
                let middle = [
                    triangle.iter().map(|p| p[0]).sum::<f64>() / 3.0,
                    triangle.iter().map(|p| p[1]).sum::<f64>() / 3.0,
                    triangle.iter().map(|p| p[2]).sum::<f64>() / 3.0,
                ];
                let mut normal = normal_of(&triangle);
                // The sheet is lit on the side that faces up.
                if normal[1] < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }
                let order = (box3d.space.depth(middle), 0.0, 0.0);
                for (band, piece) in cut(&triangle, &edges) {
                    let Some(color) = band_colors.get(band).copied().flatten() else {
                        continue;
                    };
                    if !budget.take(1) {
                        break 'cells;
                    }
                    let shade = lit_by(&light, normal, color);
                    let (fill, line) = if wireframe {
                        (None, Some(plain_line(color, WIRE_PX)))
                    } else {
                        (Some(FillSpec::Solid(shade)), None)
                    };
                    faces.push(Face {
                        corners: piece,
                        fill,
                        line,
                        order,
                        art: Vec::new(),
                    });
                }
            }
        }
    }
    budget.report(chart);
    // A surface is built as one part: PowerPoint 16.114 drew the whole surface at the first
    // series' step of a surface chart built by series and nothing more at the others
    // (`testing/powerpoint-probes/timing-tree`). It is keyed with the first series.
    let surface = draw(chart, &box3d.space, faces)?;
    out.extend(chart.env.mark(0, None, "", surface)?);
    out.extend(box3d.over(chart)?);
    Ok(out)
}

/// The band edges a surface of `triangles` is cut at within `budget` pieces, and how many of
/// `ticks`' bands each merged band spans: every tick while each triangle's pieces in every band
/// fit, else every `step`-th, the last kept. A triangle crossing every band is cut into one
/// piece a band.
fn band_edges(ticks: &[f64], triangles: usize, budget: usize) -> (Vec<f64>, usize) {
    let bands = ticks.len().saturating_sub(1);
    if bands == 0 || triangles.saturating_mul(bands) <= budget {
        return (ticks.to_vec(), 1);
    }
    let fit = (budget / triangles.max(1)).max(1);
    let step = bands.div_ceil(fit);
    let mut edges: Vec<f64> = ticks.iter().step_by(step).copied().collect();
    if let Some(&last) = ticks.last()
        && edges.last() != Some(&last)
    {
        edges.push(last);
    }
    (edges, step)
}

/// `triangle` cut at the heights `edges` (ascending): each piece between two edges, with the
/// index of the band below it.
fn cut(triangle: &[P3; 3], edges: &[f64]) -> Vec<(usize, Vec<P3>)> {
    let mut out = Vec::new();
    for (band, pair) in edges.windows(2).enumerate() {
        let (lo, hi) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
        let piece = clip_above(&clip_below(triangle, hi), lo);
        if piece.len() >= 3 {
            out.push((band, piece));
        }
    }
    out
}

/// The part of `polygon` at or under the height `level`.
fn clip_below(polygon: &[P3], level: f64) -> Vec<P3> {
    clip(polygon, |p| level - p[1])
}

/// The part of `polygon` at or over the height `level`.
fn clip_above(polygon: &[P3], level: f64) -> Vec<P3> {
    clip(polygon, |p| p[1] - level)
}

/// The part of `polygon` where `inside` is not negative, cut along where it is zero.
fn clip(polygon: &[P3], inside: impl Fn(&P3) -> f64) -> Vec<P3> {
    let mut out = Vec::new();
    for (k, a) in polygon.iter().enumerate() {
        let b = &polygon[(k + 1) % polygon.len()];
        let (da, db) = (inside(a), inside(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push([
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{band_edges, cut};

    /// Ten bands over 40 000 triangles pass a budget of 200 000 pieces: every second edge is
    /// kept, five bands of two, so no triangle can be cut into more pieces than fit.
    #[test]
    fn bands_past_the_budget_are_merged() {
        let ticks: Vec<f64> = (0..=10).map(f64::from).collect();
        let (edges, step) = band_edges(&ticks, 40_000, 200_000);
        assert_eq!(step, 2);
        assert_eq!(edges, [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert!(40_000 * (edges.len() - 1) <= 200_000);
        // Within the budget every edge stays.
        assert_eq!(band_edges(&ticks, 20_000, 200_000), (ticks.clone(), 1));
        // Nine bands merged by two keep the last edge.
        let (edges, _) = band_edges(&ticks[..10], 40_000, 200_000);
        assert_eq!(edges, [0.0, 2.0, 4.0, 6.0, 8.0, 9.0]);
    }

    /// A triangle rising from 0 to 30 cut at 10 and 20 makes three pieces, one per band.
    #[test]
    fn a_triangle_is_cut_into_its_bands() {
        let triangle = [[0.0, 0.0, 0.0], [10.0, 30.0, 0.0], [0.0, 0.0, 10.0]];
        let pieces = cut(&triangle, &[0.0, 10.0, 20.0, 30.0]);
        assert_eq!(
            pieces.iter().map(|(b, _)| *b).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        for (band, piece) in &pieces {
            let lo = *band as f64 * 10.0;
            assert!(
                piece
                    .iter()
                    .all(|p| p[1] >= lo - 1e-9 && p[1] <= lo + 10.0 + 1e-9)
            );
        }
    }
}
