//! A treemap's tiles: squarified rows (Bruls, Huizing and van Wijk) with the row aspect
//! limit PowerPoint's treemap shows.

use super::look::Area;

/// The worst aspect ratio a row may reach and still take the next tile when that makes the
/// row worse. Standard squarifying stops at the first tile that worsens the row;
/// PowerPoint's treemap took Support (140) into the row of Monitors (180) in a 209 x 316 px
/// remainder, which worsens the row from 1.80 to 2.26, and stopped at 2.70 (Laptops with
/// Monitors) and above (`chartex-treemap#1`, `sales-dashboard#1`). The limit is bracketed by
/// those two, not pinned.
const ROW_ASPECT_LIMIT: f64 = 2.5;

/// The tiles squarified layout gives `values` (largest first) in `rect` (Bruls, Huizing and
/// van Wijk): each row is laid along the rectangle's shorter side and grows while its worst
/// aspect ratio improves.
pub(super) fn squarify(values: &[f64], rect: Area) -> Vec<Area> {
    let total: f64 = values.iter().filter(|v| **v > 0.0).sum();
    let mut out = Vec::with_capacity(values.len());
    if total <= 0.0 || rect.w <= 0.0 || rect.h <= 0.0 {
        out.resize(
            values.len(),
            Area {
                w: 0.0,
                h: 0.0,
                ..rect
            },
        );
        return out;
    }
    let scale = rect.w * rect.h / total;
    let areas: Vec<f64> = values.iter().map(|v| v.max(0.0) * scale).collect();
    let mut remaining = rect;
    let mut start = 0;
    while let Some(&first) = areas.get(start) {
        let side = remaining.w.min(remaining.h);
        let mut end = start + 1;
        // The row's sum, largest and smallest are kept as it grows, so each candidate is
        // judged in constant time and a layout of n tiles is linear in n.
        let (mut sum, mut max, mut min) = (first, first, first);
        while let Some(&next) = areas.get(end) {
            let grown = (sum + next, max.max(next), min.min(next));
            let grown_worst = worst(grown.0, grown.1, grown.2, side);
            if grown_worst > worst(sum, max, min, side) && grown_worst > ROW_ASPECT_LIMIT {
                break;
            }
            (sum, max, min) = grown;
            end += 1;
        }
        let row = areas.get(start..end).unwrap_or(&[]);
        if remaining.w >= remaining.h {
            // A column at the left, its tiles stacked down.
            let width = if remaining.h > 0.0 {
                sum / remaining.h
            } else {
                0.0
            };
            let mut y = remaining.y;
            for a in row {
                let h = if width > 0.0 { a / width } else { 0.0 };
                out.push(Area {
                    x: remaining.x,
                    y,
                    w: width,
                    h,
                });
                y += h;
            }
            remaining.cut_left(width);
        } else {
            // A row at the top, its tiles side by side.
            let height = if remaining.w > 0.0 {
                sum / remaining.w
            } else {
                0.0
            };
            let mut x = remaining.x;
            for a in row {
                let w = if height > 0.0 { a / height } else { 0.0 };
                out.push(Area {
                    x,
                    y: remaining.y,
                    w,
                    h: height,
                });
                x += w;
            }
            remaining.cut_top(height);
        }
        start = end;
    }
    out
}

/// The worst aspect ratio of a row of areas with this `sum`, `max` and `min`, laid along a
/// side `side` long.
fn worst(sum: f64, max: f64, min: f64, side: f64) -> f64 {
    if sum <= 0.0 || side <= 0.0 {
        return f64::INFINITY;
    }
    let s2 = side * side;
    let sum2 = sum * sum;
    (s2 * max / sum2).max(sum2 / (s2 * min))
}
