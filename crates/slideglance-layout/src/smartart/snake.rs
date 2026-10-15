//! `snake`: nodes in rows, left to right and top to bottom (`grDir="tL"`,
//! `flowDir="row"`, `contDir="sameDir"`), each row centred (`off="ctr"`), with the
//! space nodes of `sp` between them.

use super::{Rect, Role, settle_under};

/// The node boxes of `n` items in a `width` by `height` frame. Every column count is
/// tried; the one whose nodes can be largest wins, the larger count on a tie (a wide
/// frame of five items takes four columns over three). The nodes are scaled by the one
/// factor PowerPoint's bisection settles on, and the block of rows is centred.
pub(super) fn place(
    n: usize,
    width: f64,
    height: f64,
    node_height: f64,
    space: f64,
) -> Vec<(Role, Rect)> {
    let mut best = (0.0, 1, 1);
    for columns in 1..=n {
        let rows = n.div_ceil(columns);
        let (c, r) = (columns as f64, rows as f64);
        let across = c * width + (c - 1.0) * space * width;
        let down = r * node_height * width + (r - 1.0) * space * width;
        let limit = (width / across).min(height / down);
        if limit >= best.0 {
            best = (limit, columns, rows);
        }
    }
    let (limit, columns, rows) = best;
    let scale = settle_under(limit, false);
    let w = scale * width;
    let h = node_height * w;
    let gap = space * w;
    let block = rows as f64 * h + (rows as f64 - 1.0) * gap;
    let top = (height - block) / 2.0;
    (0..n)
        .map(|i| {
            let (row, column) = (i / columns, i % columns);
            let in_row = columns.min(n - row * columns) as f64;
            let left = (width - (in_row * w + (in_row - 1.0) * gap)) / 2.0;
            let rect = Rect {
                x: left + column as f64 * (w + gap),
                y: top + row as f64 * (h + gap),
                cx: w,
                cy: h,
            };
            (Role::Node(i), rect)
        })
        .collect()
}
