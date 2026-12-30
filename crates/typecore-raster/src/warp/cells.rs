//! The cells of a warp laid into pixels: each pixel is the cell's its middle lies in.
//!
//! Two cells that share an edge read the same line between the same two points, and a middle
//! on that line goes to one side of it by one rule, so a mesh covers every pixel within it
//! once, at its corners too, where no single cell covers half of a pixel.

use typecore_draw::{Rect, WarpCell};
use vello_cpu::Pixmap;
use vello_cpu::color::PremulRgba8;
use vello_cpu::kurbo;

use crate::convert;
use crate::filter::parallel::row_chunks;

/// The part of a target the cells reach, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Reach {
    pub(super) x: u16,
    pub(super) y: u16,
    pub(super) width: u16,
    pub(super) height: u16,
}

impl Reach {
    /// The pixels of a target `width` by `height` that `bounds`, mapped by `at`, touches;
    /// `None` when it touches none.
    pub(super) fn of(bounds: Rect, at: kurbo::Affine, width: u16, height: u16) -> Option<Self> {
        let around = at.transform_rect_bbox(kurbo::Rect::new(
            bounds.x,
            bounds.y,
            bounds.right(),
            bounds.bottom(),
        ));
        // A float cast saturates, so a box past the target ends at its edge.
        let low = |v: f64| v.floor().max(0.0) as u16;
        let high = |v: f64, most: u16| (v.ceil().max(0.0) as u16).min(most);
        let (x, y) = (low(around.x0), low(around.y0));
        let (right, bottom) = (high(around.x1, width), high(around.y1, height));
        (x < right && y < bottom).then(|| Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        })
    }
}

/// A line between two corners, read the same from the cells on both sides of it.
struct Edge {
    a: kurbo::Point,
    dx: f64,
    dy: f64,
    /// Whether the cell lies on the side where the line's value is positive.
    positive: bool,
}

impl Edge {
    /// The edge from `p` to `q` of a cell whose third corner is `third`; `None` for an edge
    /// without length or a cell without area.
    fn new(p: kurbo::Point, q: kurbo::Point, third: kurbo::Point) -> Option<Self> {
        let (a, b) = if (p.x, p.y) <= (q.x, q.y) {
            (p, q)
        } else {
            (q, p)
        };
        let mut edge = Edge {
            a,
            dx: b.x - a.x,
            dy: b.y - a.y,
            positive: true,
        };
        let side = edge.value(third.x, third.y);
        edge.positive = side > 0.0;
        (side != 0.0).then_some(edge)
    }

    fn value(&self, x: f64, y: f64) -> f64 {
        self.dx * (y - self.a.y) - self.dy * (x - self.a.x)
    }

    /// Whether the cell's side holds the point. A point on the line stands where a step to the
    /// right of it, and then down, would.
    fn holds(&self, x: f64, y: f64) -> bool {
        let value = self.value(x, y);
        let positive = if value != 0.0 {
            value > 0.0
        } else if self.dy != 0.0 {
            self.dy < 0.0
        } else {
            self.dx > 0.0
        };
        positive == self.positive
    }
}

/// A cell as the target's pixels meet it.
struct Placed {
    edges: [Edge; 3],
    /// The box around it, `[left, right)` by `[top, bottom)` in pixels of the reach.
    columns: [usize; 2],
    rows: [usize; 2],
    /// From the target's pixels to the source's.
    to_source: kurbo::Affine,
    shade: f32,
}

impl Placed {
    /// `cell` within `reach`; `None` for one without area.
    fn new(
        cell: &WarpCell,
        at: kurbo::Affine,
        to_source: kurbo::Affine,
        reach: Reach,
    ) -> Option<Self> {
        let map = cell.map()?;
        let [a, b, c] = cell.to.map(|p| at * kurbo::Point::new(p.x, p.y));
        let edges = [
            Edge::new(a, b, c)?,
            Edge::new(b, c, a)?,
            Edge::new(c, a, b)?,
        ];
        // A float cast saturates, so what lies past the reach ends at its edge.
        let ends = |[a, b, c]: [f64; 3], start: u16, size: u16| {
            let within = |v: f64| (v - f64::from(start)).clamp(0.0, f64::from(size)) as usize;
            [
                within(a.min(b).min(c).floor()),
                within(a.max(b).max(c).ceil()),
            ]
        };
        Some(Self {
            edges,
            columns: ends([a.x, b.x, c.x], reach.x, reach.width),
            rows: ends([a.y, b.y, c.y], reach.y, reach.height),
            to_source: to_source * (at * convert::affine(map)).inverse(),
            shade: cell.shade as f32,
        })
    }

    /// The columns of the row whose middle is at `y` that are the cell's, `start` the
    /// target's column the reach starts at.
    fn span(&self, start: f64, y: f64) -> (usize, usize) {
        let [mut low, mut high] = self.columns;
        for edge in &self.edges {
            if edge.dy == 0.0 {
                continue;
            }
            // Where the edge's line crosses the row, a pixel to either side to be asked below.
            let across = edge.a.x + edge.dx * (y - edge.a.y) / edge.dy - start - 0.5;
            // The line's value falls to the right where it runs down.
            if edge.positive == (edge.dy < 0.0) {
                low = low.max((across - 1.0).max(0.0) as usize);
            } else {
                high = high.min((across + 2.0).max(0.0) as usize);
            }
        }
        let holds = |column: usize| {
            let x = start + column as f64 + 0.5;
            self.edges.iter().all(|edge| edge.holds(x, y))
        };
        low = low.min(high);
        while low < high && !holds(low) {
            low += 1;
        }
        while low < high && !holds(high - 1) {
            high -= 1;
        }
        (low, high)
    }
}

/// The source's pixels, read between their middles.
pub(super) struct Source<'p> {
    pixels: &'p [PremulRgba8],
    width: usize,
    /// The last places a pixel's middle is read at.
    right: f64,
    bottom: f64,
}

impl<'p> Source<'p> {
    pub(super) fn new(pixmap: &'p Pixmap) -> Self {
        Self {
            pixels: pixmap.data(),
            width: usize::from(pixmap.width()),
            right: f64::from(pixmap.width()) - 1.0,
            bottom: f64::from(pixmap.height()) - 1.0,
        }
    }

    /// The colour at `x`, `y`, the source's edge pixels going on past its edges.
    pub(super) fn at(&self, x: f64, y: f64) -> [f32; 4] {
        let x = (x - 0.5).clamp(0.0, self.right);
        let y = (y - 0.5).clamp(0.0, self.bottom);
        let (left, top) = (x as usize, y as usize);
        let (fx, fy) = ((x - left as f64) as f32, (y - top as f64) as f32);
        let beside = usize::from(x < self.right);
        let below = if y < self.bottom { self.width } else { 0 };
        let first = top * self.width + left;
        let of = |at: usize| {
            let p = self.pixels[at];
            [p.r, p.g, p.b, p.a].map(f32::from)
        };
        let mixed = |p: [f32; 4], q: [f32; 4], share: f32| {
            [0, 1, 2, 3].map(|c| p[c] + (q[c] - p[c]) * share)
        };
        let upper = mixed(of(first), of(first + beside), fx);
        let lower = mixed(of(first + below), of(first + below + beside), fx);
        mixed(upper, lower, fy)
    }

    /// The largest alpha within a pixel of `x`, `y`, 0 to 255: how opaque what is drawn there is,
    /// where a smooth edge covers part of the pixel.
    pub(super) fn opacity(&self, x: f64, y: f64) -> u8 {
        let around = |at: f64, last: f64| {
            let middle = (at - 0.5).clamp(0.0, last);
            ((middle - 1.0).max(0.0) as usize)..=((middle + 1.0).ceil().min(last) as usize)
        };
        around(y, self.bottom)
            .flat_map(|row| around(x, self.right).map(move |column| row * self.width + column))
            .map(|at| self.pixels[at].a)
            .max()
            .unwrap_or(0)
    }
}

/// Lays `cells` over one another into `reach` of a target, `at` taking their space to the
/// target's pixels and `to_source` the source's space to the pixels of `source`.
pub(super) fn laid(
    cells: &[WarpCell],
    source: &Pixmap,
    at: kurbo::Affine,
    to_source: kurbo::Affine,
    reach: Reach,
) -> Pixmap {
    let mut out = Pixmap::new(reach.width, reach.height);
    let across = usize::from(reach.width);
    let placed: Vec<Placed> = cells
        .iter()
        .filter_map(|cell| Placed::new(cell, at, to_source, reach))
        .collect();
    let source = Source::new(source);
    let start = f64::from(reach.x);
    row_chunks(out.data_mut(), across, |first, rows| {
        let last = first + rows.len() / across;
        for cell in &placed {
            for row in cell.rows[0].max(first)..cell.rows[1].min(last) {
                let y = f64::from(reach.y) + row as f64 + 0.5;
                let (low, high) = cell.span(start, y);
                let line = (row - first) * across;
                for (column, under) in (low..high).zip(&mut rows[line + low..line + high]) {
                    let x = start + column as f64 + 0.5;
                    let of = cell.to_source * kurbo::Point::new(x, y);
                    *under = over(source.at(of.x, of.y), cell.shade, *under);
                }
            }
        }
    });
    out
}

/// The premultiplied `color` under black of the opacity `shade`, over `under`.
fn over(mut color: [f32; 4], shade: f32, under: PremulRgba8) -> PremulRgba8 {
    if shade > 0.0 {
        color = color.map(|v| v * (1.0 - shade));
        color[3] += 255.0 * shade;
    }
    if color[3] < 255.0 {
        let clear = 1.0 - color[3] / 255.0;
        let under = [under.r, under.g, under.b, under.a].map(f32::from);
        color = [0, 1, 2, 3].map(|c| color[c] + under[c] * clear);
    }
    let [r, g, b, a] = color.map(|v| (v + 0.5) as u8);
    PremulRgba8 { r, g, b, a }
}

#[cfg(test)]
mod tests {
    use typecore_draw::Point;

    use super::*;

    /// A mesh of `n` by `n` squares, two cells each, over `side` by `side`, its corners moved
    /// by `moved`.
    fn mesh(n: u32, side: f64, moved: impl Fn(Point) -> Point) -> Vec<WarpCell> {
        let corner = |i: u32, j: u32| {
            Point::new(
                side * f64::from(i) / f64::from(n),
                side * f64::from(j) / f64::from(n),
            )
        };
        let cell = |from: [Point; 3]| WarpCell {
            from,
            to: from.map(&moved),
            shade: 0.0,
        };
        (0..n)
            .flat_map(|j| (0..n).map(move |i| (i, j)))
            .flat_map(|(i, j)| {
                let [a, b, c, d] =
                    [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(x, y)| corner(i + x, j + y));
                [cell([a, b, c]), cell([a, c, d])]
            })
            .collect()
    }

    /// Half clear white: a pixel two cells cover is more opaque than one covered once.
    fn half_white(side: u16) -> Pixmap {
        let mut source = Pixmap::new(side, side);
        source.data_as_u8_slice_mut().fill(128);
        source
    }

    fn all_once(cells: &[WarpCell], side: u16) -> bool {
        let reach = Reach {
            x: 0,
            y: 0,
            width: side,
            height: side,
        };
        let still = kurbo::Affine::IDENTITY;
        let out = laid(cells, &half_white(side), still, still, reach);
        out.data_as_u8_slice().iter().all(|v| *v == 128)
    }

    #[test]
    fn a_mesh_covers_every_pixel_once() {
        // Corners on pixels' edges, on their middles, and anywhere.
        for n in [1, 4, 7, 32, 64] {
            assert!(all_once(&mesh(n, 64.0, |p| p), 64), "{n}");
        }
        let turned = kurbo::Affine::rotate_about(0.3, kurbo::Point::new(32.0, 32.0))
            * kurbo::Affine::scale_about(2.0, kurbo::Point::new(32.0, 32.0));
        let bent = |p: Point| {
            let p = turned * kurbo::Point::new(p.x, p.y);
            Point::new(p.x + p.y * p.y / 900.0, p.y - p.x * p.x / 1100.0)
        };
        for n in [1, 5, 16, 40] {
            assert!(all_once(&mesh(n, 64.0, bent), 64), "bent {n}");
        }
        let half = |p: Point| Point::new(p.x * 1.5 - 0.5, p.y * 1.5 - 0.5);
        assert!(all_once(&mesh(64, 64.0, half), 64), "on the middles");
    }

    #[test]
    fn a_reach_ends_at_the_target() {
        let still = kurbo::Affine::IDENTITY;
        let of = |x, y, w, h| Reach::of(Rect::new(x, y, w, h), still, 40, 20);
        assert_eq!(
            of(-5.0, 3.2, 10.0, 90.0),
            Some(Reach {
                x: 0,
                y: 3,
                width: 5,
                height: 17
            })
        );
        assert_eq!(of(40.0, 0.0, 10.0, 10.0), None);
        assert_eq!(of(-9.0, 0.0, 8.0, 10.0), None);
    }
}
