//! A shape's line covered as PowerPoint 16.114 covers it in its pictures:
//! each pixel counts which of eight sample points the stroke's outline
//! holds, one on each of eight rows and columns a sixteenth of a pixel
//! apart, the `i`-th at `((2i + 1) / 16, (2 * ((3i + 3) mod 8) + 1) / 16)`,
//! and is painted at `32` levels a sample, all eight painting it whole
//! (`testing/powerpoint-probes/axis-edges`, `coverage`: 99.4 % of the
//! pixels a slanted line's edge crosses, at five angles).

use vello_cpu::kurbo::{self, BezPath, PathEl};

/// The samples of a pixel: on its `j`-th row of sixteenths `(2j + 1) / 16`
/// down, the one sample's place across, in sixteenths of a pixel.
const ACROSS: [f64; 8] = sample_columns();

const fn sample_columns() -> [f64; 8] {
    let mut out = [0.0; 8];
    let mut i = 0;
    while i < 8 {
        let row = (3 * i + 3) % 8;
        out[row] = (2 * i + 1) as f64 / 16.0;
        i += 1;
    }
    out
}

/// How finely the outline's curves are flattened, in pixels.
const FLATNESS: f64 = 0.01;

/// The most segments a flattened outline is scanned with. An outline the
/// deck makes larger is covered by area instead, so the work a line costs
/// stays bounded whatever its geometry.
pub(crate) const MAX_SEGMENTS: usize = 1_000_000;

/// The most dashes a sampled line is stroked with before its outline is
/// built; a pattern the deck makes denser along the line is covered by
/// area instead.
pub(crate) const MAX_DASHES: f64 = 100_000.0;

/// True when `path` stroked with `style` stays within [`MAX_DASHES`]: the
/// line's length over the pattern's, times the pattern's dashes, for a
/// dashed line; every solid line does.
pub(crate) fn dashes_bounded(path: &BezPath, style: &kurbo::Stroke) -> bool {
    if style.dash_pattern.is_empty() {
        return true;
    }
    let period: f64 = style.dash_pattern.iter().sum();
    if !(period > 0.0 && period.is_finite()) {
        return false;
    }
    // The control polygon bounds the length from above.
    let mut length = 0.0;
    let mut pen = kurbo::Point::ZERO;
    for el in path.elements() {
        let points: &[kurbo::Point] = match el {
            PathEl::MoveTo(p) => {
                pen = *p;
                continue;
            }
            PathEl::LineTo(p) => std::slice::from_ref(p),
            PathEl::QuadTo(a, b) => &[*a, *b],
            PathEl::CurveTo(a, b, c) => &[*a, *b, *c],
            PathEl::ClosePath => continue,
        };
        for p in points {
            length += pen.distance(*p);
            pen = *p;
        }
    }
    let dashes = length / period * style.dash_pattern.len() as f64;
    dashes.is_finite() && dashes <= MAX_DASHES
}

/// The share of `style`'s dash pattern its dashes cover, from 0 to 1; 1
/// for a solid line.
pub(crate) fn duty(style: &kurbo::Stroke) -> f64 {
    let period: f64 = style.dash_pattern.iter().sum();
    if !(period > 0.0 && period.is_finite()) {
        return 1.0;
    }
    let on: f64 = style.dash_pattern.iter().step_by(2).sum();
    (on / period).clamp(0.0, 1.0)
}

/// The pixels `outline` (a stroke's outline on the target, filled by the
/// non-zero rule) covers within `width` by `height` pixels, as runs on
/// each row: `(level, y, x0, x1)`, `level` the samples held, 1 to 8, and
/// `x0..x1` the pixels of the run. Runs of no sample are left out. `None`
/// when the flattened outline holds more than [`MAX_SEGMENTS`] segments.
///
/// Each sample row meets only the segments spanning it: the segments are
/// sorted by their top once and kept active from the row they start on to
/// the row they end on, so a row costs its active segments, not all.
pub(crate) fn runs(outline: &BezPath, width: u16, height: u16) -> Option<Vec<(u8, u32, u32, u32)>> {
    let bounds = kurbo::Shape::bounding_box(outline);
    let (w, h) = (f64::from(width), f64::from(height));
    if !(bounds.x1 > 0.0 && bounds.y1 > 0.0 && bounds.x0 < w && bounds.y0 < h) {
        return Some(Vec::new());
    }
    // The segments of the flattened outline, each from top to bottom with
    // its winding.
    let mut segments: Vec<(f64, f64, f64, f64, i32)> = Vec::new();
    let mut start = kurbo::Point::ZERO;
    let mut pen = kurbo::Point::ZERO;
    let mut push = |a: kurbo::Point, b: kurbo::Point| {
        if segments.len() > MAX_SEGMENTS {
            return;
        }
        if a.y < b.y {
            segments.push((a.x, a.y, b.x, b.y, 1));
        } else if b.y < a.y {
            segments.push((b.x, b.y, a.x, a.y, -1));
        }
    };
    kurbo::flatten(outline, FLATNESS, |el| match el {
        PathEl::MoveTo(p) => {
            if pen != start {
                push(pen, start);
            }
            start = p;
            pen = p;
        }
        PathEl::LineTo(p) => {
            push(pen, p);
            pen = p;
        }
        PathEl::ClosePath => {
            push(pen, start);
            pen = start;
        }
        // `flatten` yields lines only.
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
    });
    if pen != start {
        push(pen, start);
    }
    if segments.len() > MAX_SEGMENTS {
        return None;
    }
    segments.sort_by(|a, b| a.1.total_cmp(&b.1));
    let y_lo = bounds.y0.floor().max(0.0) as u32;
    let y_hi = bounds.y1.ceil().min(h) as u32;
    let x_lo = bounds.x0.floor().max(0.0);
    let x_hi = bounds.x1.ceil().min(w);
    let span = (x_hi - x_lo).max(0.0) as usize;
    let mut out = Vec::new();
    let mut counts = vec![0u8; span];
    let mut crossings: Vec<(f64, i32)> = Vec::new();
    // The segments spanning the current sample row, and the next segment
    // by top not yet taken in. Sample rows only go down.
    let mut active: Vec<usize> = Vec::new();
    let mut next = 0;
    for y in y_lo..y_hi {
        counts.iter_mut().for_each(|c| *c = 0);
        for (row, across) in ACROSS.iter().enumerate() {
            let sy = f64::from(y) + (2 * row + 1) as f64 / 16.0;
            while next < segments.len() && segments[next].1 <= sy {
                active.push(next);
                next += 1;
            }
            active.retain(|&i| segments[i].3 > sy);
            crossings.clear();
            for &i in &active {
                let (x0, y0, x1, y1, dir) = segments[i];
                if y0 <= sy {
                    crossings.push((x0 + (sy - y0) * (x1 - x0) / (y1 - y0), dir));
                }
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            for pair in crossings.windows(2) {
                winding += pair[0].1;
                if winding == 0 {
                    continue;
                }
                // The samples of this row within [a, b): pixel x holds one
                // when a <= x + across < b.
                let first = (pair[0].0 - across).ceil().max(x_lo);
                let end = (pair[1].0 - across).ceil().min(x_hi);
                let mut x = first;
                while x < end {
                    counts[(x - x_lo) as usize] += 1;
                    x += 1.0;
                }
            }
        }
        let mut i = 0;
        while i < span {
            let level = counts[i];
            let mut j = i + 1;
            while j < span && counts[j] == level {
                j += 1;
            }
            if level > 0 {
                let x0 = x_lo as u32 + i as u32;
                out.push((level, y, x0, x_lo as u32 + j as u32));
            }
            i = j;
        }
    }
    Some(out)
}

/// The opacity a pixel holding `level` of the eight samples is painted at:
/// 32 levels of 255 a sample, all eight painting it whole.
pub(crate) fn opacity(level: u8) -> f32 {
    if level >= 8 {
        1.0
    } else {
        f32::from(32 * u16::from(level)) / 255.0
    }
}
