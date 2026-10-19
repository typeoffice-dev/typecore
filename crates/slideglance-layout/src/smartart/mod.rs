//! SmartArt: the drawing of a diagram laid out by one of SlideGlance's own layout
//! definitions (`docs/design/model.md`, SmartArt).
//!
//! An authored SmartArt names a layout SlideGlance writes (`slideglance-registry`'s
//! `smartart.rs`): a `snake`, `lin` or `cycle` algorithm placing the item nodes, `sp`
//! for the gaps between them (it draws nothing) and `tx` for the text each node shows.
//! This module lays those definitions out the way PowerPoint for macOS does, read from
//! the drawing PowerPoint saves for them (`testing/powerpoint-probes/smartart-drawing`),
//! so the viewer can draw an authored diagram before PowerPoint has seen it. It
//! interprets no other layout definition.
//!
//! Lengths are EMU from the graphic frame's top left. A shape's box is truncated to
//! whole EMU, as PowerPoint writes it.

mod cycle;
mod lin;
mod snake;
mod tx;

pub use tx::{Paragraph, TextFit};

use crate::Frame;

/// How a layout places its item nodes, with the factors its constraints state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Algorithm {
    /// Rows of nodes, left to right and top to bottom, each row centred. A node is as
    /// wide as the frame before scaling and `node_height` of its width tall; the gap
    /// between nodes, across and down, is `space` of a node's width.
    Snake { node_height: f64, space: f64 },
    /// One row of nodes with an arrow between each two. A node is as wide as the frame
    /// before scaling and `node_height` of that width tall; an arrow is `arrow_width` of
    /// a node's width wide and `arrow_height` of its own width tall.
    Lin {
        node_height: f64,
        arrow_width: f64,
        arrow_height: f64,
    },
    /// Nodes on a circle, the first at the top, going clockwise. A node is a square
    /// `node_width` of the frame's width wide while the nodes fit on a circle without
    /// touching.
    Cycle { node_width: f64 },
}

/// A layout definition as the engine reads it: its algorithm, the preset each kind of
/// shape draws, and its text rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Definition {
    pub algorithm: Algorithm,
    pub node_preset: &'static str,
    pub arrow_preset: &'static str,
    /// The text size every node shares starts here and comes down a point at a time
    /// until every node's text fits (`primFontSz`), in points.
    pub max_font_pt: f64,
    pub min_font_pt: f64,
    /// Each of a node's four text margins, as a fraction of its text size.
    pub margin: f64,
}

/// One item of the diagram: its text and its sub-items, which its node shows as bullets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub text: String,
    pub items: Vec<Item>,
}

/// What a shape of the drawing stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The node of the item at this index.
    Node(usize),
    /// The arrow after the item at this index.
    Arrow(usize),
}

/// One shape of the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub role: Role,
    pub preset: &'static str,
    pub frame: Frame,
    /// The rectangle the text is laid out in (`dsp:txXfrm`), before the insets.
    pub text_frame: Frame,
    /// Each of the four text insets.
    pub inset: i64,
    /// Whether the text hangs from the top; otherwise it is centred.
    pub top: bool,
    pub paragraphs: Vec<Paragraph>,
}

/// A box before it is truncated to whole EMU.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub cx: f64,
    pub cy: f64,
}

impl Rect {
    pub(crate) fn frame(self) -> Frame {
        let whole = |v: f64| v.floor() as i64;
        Frame {
            x: whole(self.x),
            y: whole(self.y),
            cx: whole(self.cx),
            cy: whole(self.cy),
        }
    }
}

/// Lays `items` out by `definition` in a frame `width` by `height` EMU. `fits` answers
/// whether a node's paragraphs fit its text rectangle; the text size is the largest
/// whole point at which every node's do.
pub fn lay_out(
    definition: &Definition,
    width: f64,
    height: f64,
    items: &[Item],
    fits: &mut dyn FnMut(&TextFit<'_>) -> bool,
) -> Vec<Shape> {
    let n = items.len();
    if n == 0 || width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    // A node's width and height by its constraints, before the row is scaled.
    let constrained = match definition.algorithm {
        Algorithm::Snake { node_height, .. } | Algorithm::Lin { node_height, .. } => {
            (width, node_height * width)
        }
        Algorithm::Cycle { node_width } => (node_width * width, node_width * width),
    };
    let boxes: Vec<(Role, Rect)> = match definition.algorithm {
        Algorithm::Snake { node_height, space } => {
            snake::place(n, width, height, node_height, space)
        }
        Algorithm::Lin {
            node_height,
            arrow_width,
            arrow_height,
        } => lin::place(n, width, height, node_height, arrow_width, arrow_height),
        Algorithm::Cycle { node_width } => cycle::place(n, width, height, node_width),
    };
    tx::with_text(definition, &boxes, items, constrained, fits)
}

/// The share of the room PowerPoint leaves unused when it stops shrinking: the first
/// fitting step of its bisection under this is the one it keeps.
const SLACK: f64 = 0.001;

/// The scale PowerPoint settles on: 1 when `whole` is set and `fits(1)`, otherwise the
/// first midpoint of a bisection on [0, 1] that fits and whose `slack` (the share of
/// the binding length it leaves unused) is under [`SLACK`].
pub(crate) fn settle(whole: bool, fits: impl Fn(f64) -> bool, slack: impl Fn(f64) -> f64) -> f64 {
    if whole && fits(1.0) {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if fits(mid) {
            lo = mid;
            if slack(mid) < SLACK {
                return mid;
            }
        } else {
            hi = mid;
        }
    }
    lo
}

/// [`settle`] against a threshold: a scale fits up to `limit`, and its slack is
/// how far under `limit` it is.
pub(crate) fn settle_under(limit: f64) -> f64 {
    settle(true, |m| m <= limit, |m| (limit - m) / limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bisection_stops_at_the_first_step_within_a_thousandth() {
        // The largest scale that fits is 7021.7/8192; PowerPoint keeps 7016/8192
        // (`list-tall-3`), the first midpoint leaving under 0.1% unused.
        let limit = 6_000_000.0 / 7_000_000.0;
        assert_eq!(settle_under(limit) * 8192.0, 7016.0);
        // A scale that fits whole is kept whole; one that fits exactly is reached.
        assert_eq!(settle_under(1.5), 1.0);
        assert_eq!(settle_under(0.3125), 0.3125);
    }
}
