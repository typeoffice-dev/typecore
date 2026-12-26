//! Which way the marks and the names of an axis along an edge of the box stand, and how far, by
//! how the edge leans on the page.
//!
//! Measured in PowerPoint 16.114 (`testing/powerpoint-probes/chart-3d`, `rooms` and `sides`).

use typecore_draw::Point;
use typecore_text::drawn::label::Anchor;

use super::sides::{Edge, Stand, Walls};
use super::space::Space;
use crate::chart::common::axis::AxisText;

/// The side of an axis its marks and its names stand on, on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Under,
    Over,
    Left,
    Right,
}

/// How steeply an axis across the box or into its depth falls or climbs on the page for its names
/// to stand beside it: under it at 0.664 down the page for each point across, beside it at 0.676,
/// whatever the tilt and the turn give the slope (`rooms` slides 1 to 11), and by the slope on the
/// page in perspective too (slides 78 to 86: under at 0.636, beside at 0.741).
const STEEP: f64 = 2.0 / 3.0;

/// An axis no longer than this on the page, px, is looked at along its own length.
const END_ON: f64 = 0.5;

/// An edge of the box as it leans on the page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lean {
    /// The edge's ends on the page.
    pub from: Point,
    pub to: Point,
    /// The side its marks run to, and its names stand on.
    pub marks: Way,
    pub names: Way,
    /// The axis stands up the box.
    upright: bool,
    /// The edge is one of the box's top.
    pub top: bool,
}

impl Lean {
    /// An axis along `edge`.
    pub(super) fn of(space: &Space, edge: Edge) -> Self {
        let (from, to) = (space.page(edge.from), space.page(edge.to));
        let shallow = (to.y - from.y).abs() <= STEEP * (to.x - from.x).abs();
        let way = match edge.stand {
            Stand::Upright { right: true } => Way::Right,
            Stand::Upright { right: false } => Way::Left,
            Stand::Level { over: false } if shallow => Way::Under,
            Stand::Level { over: true } if shallow => Way::Over,
            Stand::Level { .. } => {
                let centre = space.page([space.w / 2.0, 0.0, space.d / 2.0]);
                if f64::midpoint(from.x, to.x) < centre.x {
                    Way::Left
                } else {
                    Way::Right
                }
            }
        };
        Self {
            from,
            to,
            marks: way,
            names: way,
            upright: matches!(edge.stand, Stand::Upright { .. }),
            top: matches!(edge.stand, Stand::Level { over: true }),
        }
    }

    /// The axis up the box along `edge`. One looked at along its length, from straight above, runs
    /// its marks down the page where the axis along the floor does, its names on the left of the
    /// point it shrinks to (`rooms` slides 70 to 73).
    pub(super) fn up(space: &Space, walls: &Walls, edge: Edge) -> Self {
        let lean = Self::of(space, edge);
        let length = libm::hypot(lean.to.x - lean.from.x, lean.to.y - lean.from.y);
        if length < END_ON && Self::of(space, walls.level(space, 0.0)).marks == Way::Under {
            Self {
                marks: Way::Under,
                names: Way::Left,
                ..lean
            }
        } else {
            lean
        }
    }

    /// The tick mark at `p` of the axis, `inside` it and `outside` it so long, from its inner end
    /// to its outer: `(x1, y1, x2, y2)`.
    pub(super) fn mark(&self, p: Point, inside: f64, outside: f64) -> (f64, f64, f64, f64) {
        match self.marks {
            Way::Under => (p.x, p.y - inside, p.x, p.y + outside),
            Way::Over => (p.x, p.y + inside, p.x, p.y - outside),
            Way::Left => (p.x + inside, p.y, p.x - outside, p.y),
            Way::Right => (p.x - inside, p.y, p.x + outside, p.y),
        }
    }

    /// How far down or up the page the axis runs for each px across.
    fn slope(&self) -> f64 {
        (self.to.y - self.from.y).abs() / (self.to.x - self.from.x).abs().max(1e-9)
    }

    /// Where a name `width` px long, of `lines` lines, at `p` of the axis stands: its anchor's `x`
    /// and the baseline of its first line.
    ///
    /// Under a leaning axis a name stands as far as under a level one from the point the axis
    /// passes over the name's nearer end at: half its width times the slope lower; and over one as
    /// much higher. Beside one, its near side stands a mark and the names' gap from the axis, square
    /// to it, at the height where the axis passes the line's nearer edge, half a line of text
    /// toward its outward end; at that end there is nothing to pass (`sides` slides 22 and 23: the
    /// names of a surface's last series). Every name of `rooms` stands so within 0.3 pt, at 10 and 18
    /// pt in Calibri and Arial, at `c:lblOffset` 0 to 1000 and with each kind of mark, and those of
    /// the axes at the box's top in `axes`.
    pub(crate) fn name(
        &self,
        text: &AxisText,
        (width, lines): (f64, usize),
        p: Point,
    ) -> ((f64, f64), Anchor) {
        let leaned = width / 2.0 * self.slope();
        let above = lines.saturating_sub(1) as f64 * text.line();
        match self.names {
            Way::Under => return ((p.x, text.below(p.y) + leaned), Anchor::Middle),
            Way::Over => return ((p.x, text.over(p.y) - leaned - above), Anchor::Middle),
            Way::Left | Way::Right => {}
        }
        let away = if self.upright {
            text.side_offset()
        } else {
            let slope = self.slope();
            let square = slope / libm::sqrt(1.0 + slope * slope);
            let outward = if (self.names == Way::Left) == (self.from.x < self.to.x) {
                self.from
            } else {
                self.to
            };
            let run = (p.y - outward.y).abs();
            text.clear_of_line() * square + run.min(text.line() / 2.0) / slope.max(1e-9)
        };
        let baseline = text.centred(p.y);
        if self.names == Way::Left {
            ((p.x - away, baseline), Anchor::End)
        } else {
            ((p.x + away, baseline), Anchor::Start)
        }
    }
}
