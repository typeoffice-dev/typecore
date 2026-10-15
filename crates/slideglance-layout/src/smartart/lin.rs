//! `lin`: one row of nodes, left to right, with an arrow (a `tx` node on the sibling
//! transition) between each two.

use super::{Rect, Role, settle};

/// The node and arrow boxes of `n` items in a `width` by `height` frame, in reading
/// order. The row keeps its size when it fits whole on both axes; otherwise only the
/// flow axis is scaled, by PowerPoint's bisection, and a node keeps the height its
/// constraint gives it up to the frame's. An arrow's height follows its own width.
/// Every box is centred on the frame's middle line and the row in the frame.
pub(super) fn place(
    n: usize,
    width: f64,
    height: f64,
    node_height: f64,
    arrow_width: f64,
    arrow_height: f64,
) -> Vec<(Role, Rect)> {
    let count = n as f64;
    let total = count + arrow_width * (count - 1.0);
    let tall = node_height * width;
    let scale = if total <= 1.0 && tall <= height {
        1.0
    } else {
        settle(false, |m| m * total <= 1.0, |m| 1.0 - m * total)
    };
    let w = scale * width;
    let h = tall.min(height);
    let aw = arrow_width * w;
    let ah = arrow_height * aw;
    let mut x = (width - (count * w + (count - 1.0) * aw)) / 2.0;
    let mut out = Vec::with_capacity(2 * n);
    for i in 0..n {
        out.push((
            Role::Node(i),
            Rect {
                x,
                y: (height - h) / 2.0,
                cx: w,
                cy: h,
            },
        ));
        x += w;
        if i + 1 < n {
            out.push((
                Role::Arrow(i),
                Rect {
                    x,
                    y: (height - ah) / 2.0,
                    cx: aw,
                    cy: ah,
                },
            ));
            x += aw;
        }
    }
    out
}
