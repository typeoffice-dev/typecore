//! The planes of a solid drawn into pixels.
//!
//! A pixel is looked at in sixteen places, and at each the plane nearest the viewer is found, so
//! that a plane hides what lies behind it wherever the two meet and every edge, where the solid
//! ends or one of its planes passes before another, is as smooth as sixteen shares of a pixel
//! make it. Two planes sharing an edge share the two points it runs between and so the places on
//! either side of it: no place is left between them. The planes the others are laid over are
//! found by themselves, and show at each place through what is clear in the one before them.
//!
//! A plane is lit and the drawing on it read once in a pixel, in the middle of the places it was
//! found at. The sums are written as products and additions: a fused one is a call into a library on
//! a target built without the instruction, wasm32 and plain x86-64 among them.

use std::array::from_fn;
use std::ops::Range;

use typecore_color::ResolvedColor;
use typecore_draw::{PlanePaint, Point, Shade, Shades, Shading, Solid};
use vello_cpu::Pixmap;
use vello_cpu::color::PremulRgba8;
use vello_cpu::kurbo;

use super::cells::{Reach, Source};
use crate::filter::parallel::row_chunks;

/// The rows of places in a pixel, and the places in each.
const ROWS: usize = 8;
const COLUMNS: usize = 2;
const PLACES: usize = ROWS * COLUMNS;

/// Where the first place of each row lies, in sixteenths of a pixel from the pixel's left edge;
/// the second lies half a pixel on. No two places of a pixel share a column, so an edge that
/// leans little crosses them one at a time.
const FIRST: [f64; ROWS] = [0.5, 4.5, 2.5, 6.5, 1.5, 5.5, 3.5, 7.5];

/// A place no plane was found at.
const NOTHING: u32 = u32::MAX;

/// Where the place `index` of a pixel lies in it.
fn place(index: usize) -> (f64, f64) {
    let (row, column) = (index / COLUMNS, index % COLUMNS);
    (
        FIRST[row] / PLACES as f64 + column as f64 / COLUMNS as f64,
        (row as f64 + 0.5) / ROWS as f64,
    )
}

/// One side of a plane's outline, from its upper end down.
struct Side {
    top: f64,
    bottom: f64,
    x: f64,
    slope: f64,
    winding: i32,
}

impl Side {
    /// The side from `p` to `q`; `None` for one that runs level and crosses no row. Both planes
    /// a side belongs to read it from the same end.
    fn new(p: kurbo::Point, q: kurbo::Point) -> Option<Self> {
        let (upper, lower, winding) = if p.y < q.y { (p, q, 1) } else { (q, p, -1) };
        (upper.y < lower.y).then(|| Self {
            top: upper.y,
            bottom: lower.y,
            x: upper.x,
            slope: (lower.x - upper.x) / (lower.y - upper.y),
            winding,
        })
    }

    fn across(&self, y: f64) -> f64 {
        (y - self.top) * self.slope + self.x
    }
}

/// `m` applied to the point `(x, y, 1)`.
fn row(m: &[f64; 3], x: f64, y: f64) -> f64 {
    m[0] * x + m[1] * y + m[2]
}

/// `m`, a row of a matrix that takes points of the space `from` maps into, as the row that takes
/// the points it maps.
fn behind(m: [f64; 3], from: kurbo::Affine) -> [f64; 3] {
    let [a, b, c, d, e, f] = from.as_coeffs();
    [
        m[0] * a + m[1] * b,
        m[0] * c + m[1] * d,
        m[0] * e + m[1] * f + m[2],
    ]
}

/// What a plane shows, in the 8-bit units its light is given in.
#[derive(Clone, Copy)]
enum Shown {
    Drawing,
    Colour([f64; 3], f64),
}

impl From<PlanePaint> for Shown {
    fn from(paint: PlanePaint) -> Self {
        match paint {
            PlanePaint::Drawing => Self::Drawing,
            PlanePaint::Colour(ResolvedColor { rgb, alpha }) => {
                Self::Colour([rgb.r, rgb.g, rgb.b].map(f64::from), alpha)
            }
        }
    }
}

/// A plane as the target's pixels meet it. Its rows take a pixel's `(x, y, 1)`.
struct Placed<'s> {
    /// Its sides, the highest first.
    sides: Vec<Side>,
    /// The rows of the reach it touches, `[top, bottom)`.
    rows: [usize; 2],
    near: [f64; 3],
    /// The place in the drawing's buffer, over `depth`.
    texel: [[f64; 3]; 2],
    depth: [f64; 3],
    shown: Shown,
    beneath: bool,
    shades: &'s [(f64, Shade)],
    /// How far along them the place lies, over `depth`.
    along: [f64; 3],
}

/// The row that takes a place of the page to how far along `shading` it lies, over the plane's
/// depth there, `[u, v, w]` taking it to the drawing.
fn along(shading: Shading, [u, v, w]: &[[f64; 3]; 3]) -> [f64; 3] {
    let Shading { from, to, .. } = shading;
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx * dx + dy * dy;
    if length <= 0.0 {
        return [0.0; 3];
    }
    let (dx, dy) = (dx / length, dy / length);
    let start = -(from.x * dx + from.y * dy);
    [0, 1, 2].map(|k| dx * u[k] + dy * v[k] + start * w[k])
}

/// The shades of a plane that has no light.
const UNLIT: &[(f64, Shade)] = &[(0.0, Shade::CLEAR)];

impl<'s> Placed<'s> {
    /// The planes of `solid` within `reach`, `at` taking their space to the target's pixels and
    /// `to_buffer` the drawing's to the pixels of its buffer.
    fn all(
        solid: &'s Solid,
        at: kurbo::Affine,
        to_buffer: kurbo::Affine,
        reach: Reach,
    ) -> Vec<Self> {
        let back = at.inverse();
        if !back.is_finite() {
            return Vec::new();
        }
        let size = usize::from(reach.height);
        let mut placed: Vec<Self> = solid
            .planes()
            .iter()
            .filter_map(|plane| {
                let mut sides: Vec<Side> = plane
                    .outline
                    .polygons()
                    .flat_map(|outline| {
                        let to_target = |p: &Point| at * kurbo::Point::new(p.x, p.y);
                        let next = outline.iter().cycle().skip(1);
                        outline
                            .iter()
                            .zip(next)
                            .filter_map(move |(p, q)| Side::new(to_target(p), to_target(q)))
                    })
                    .collect();
                sides.sort_by(|a, b| a.top.total_cmp(&b.top));
                let top = sides.first()?.top;
                let bottom = sides.iter().map(|s| s.bottom).fold(top, f64::max);
                // A float cast saturates, so what lies past the reach ends at its edge.
                let within = |y: f64| (y - f64::from(reach.y)).clamp(0.0, size as f64) as usize;
                let rows = [within(top.floor()), within(bottom.ceil())];
                if rows[0] >= rows[1] {
                    return None;
                }
                let source = plane.sight.source();
                let [u, v, w] = *source;
                Some(Self {
                    sides,
                    rows,
                    near: behind(plane.sight.near(), back),
                    texel: {
                        let [a, b, c, d, e, f] = to_buffer.as_coeffs();
                        let across = |p: f64, q: f64, r: f64| {
                            behind([0, 1, 2].map(|k| p * u[k] + q * v[k] + r * w[k]), back)
                        };
                        [across(a, c, e), across(b, d, f)]
                    },
                    depth: behind(w, back),
                    shown: plane.paint.into(),
                    beneath: plane.beneath,
                    shades: plane
                        .shading
                        .and_then(|shading| solid.shades().get(shading.shades))
                        .map_or(UNLIT, Shades::all),
                    along: plane
                        .shading
                        .map_or([0.0; 3], |shading| behind(along(shading, source), back)),
                })
            })
            .collect();
        placed.sort_by_key(|plane| plane.rows[0]);
        placed
    }

    /// The light on the plane at the share `along` of its shading.
    fn shade(&self, along: f64) -> Shade {
        let next = self.shades.partition_point(|(share, _)| *share <= along);
        let Some((to, after)) = self.shades.get(next) else {
            return self.shades.last().map_or(Shade::CLEAR, |(_, shade)| *shade);
        };
        let Some((from, before)) = next.checked_sub(1).and_then(|k| self.shades.get(k)) else {
            return *after;
        };
        before.toward(*after, (along - from) / (to - from))
    }

    /// What the plane shows at a place of the target, premultiplied, in 8-bit units.
    fn colour(&self, (x, y): (f64, f64), drawing: Option<&Source<'_>>) -> [f64; 4] {
        let nearer = 1.0 / row(&self.depth, x, y);
        let (colour, alpha, opacity) = match self.shown {
            Shown::Colour(colour, alpha) => (colour, alpha, alpha),
            Shown::Drawing => {
                let Some(drawing) = drawing else {
                    return [0.0; 4];
                };
                let [u, v] = &self.texel;
                let (u, v) = (row(u, x, y) * nearer, row(v, x, y) * nearer);
                let [r, g, b, a] = drawing.at(u, v).map(f64::from);
                if a <= 0.0 {
                    return [0.0; 4];
                }
                if a < 255.0 {
                    let opacity = f64::from(drawing.opacity(u, v)) / 255.0;
                    ([r, g, b].map(|c| c * 255.0 / a), a / 255.0, opacity)
                } else {
                    ([r, g, b], 1.0, 1.0)
                }
            }
        };
        let shade = match self.shades {
            [(_, shade)] => *shade,
            _ => self.shade(row(&self.along, x, y) * nearer),
        }
        .over(opacity);
        let alpha = alpha * shade.alpha;
        let channel =
            |c: usize| (colour[c] * shade.gain[c] + shade.added[c]).clamp(0.0, 255.0) * alpha;
        [channel(0), channel(1), channel(2), 255.0 * alpha]
    }
}

/// The plane found at each place of a row of pixels, and how near it is: one line of places after
/// another.
struct Layer {
    found: Vec<u32>,
    near: Vec<f32>,
    /// The pixels a plane was found in, `[left, right)`.
    touched: [usize; 2],
}

impl Layer {
    fn new(width: usize) -> Self {
        Self {
            found: vec![NOTHING; width * PLACES],
            near: vec![f32::NEG_INFINITY; width * PLACES],
            touched: [width, 0],
        }
    }

    /// The places of the pixels touched, a line of a row `width` pixels wide after another.
    fn lines(&self, width: usize) -> impl Iterator<Item = Range<usize>> + use<> {
        let [left, right] = self.touched;
        let across = width * COLUMNS;
        (0..if left < right { ROWS } else { 0 })
            .map(move |line| line * across + left * COLUMNS..line * across + right * COLUMNS)
    }

    fn clear(&mut self, width: usize) {
        for line in self.lines(width) {
            self.found[line.clone()].fill(NOTHING);
            self.near[line].fill(f32::NEG_INFINITY);
        }
        self.touched = [width, 0];
    }

    /// Puts the plane `index` at `places` where it is nearer than what was found there: as near as
    /// `near` at the first and by `step` nearer at each after it.
    fn put(&mut self, places: Range<usize>, index: u32, near: f32, step: f32) {
        let found = &mut self.found[places.clone()];
        for (at, (nearest, found)) in self.near[places].iter_mut().zip(found).enumerate() {
            let near = near + step * at as f32;
            let nearer = near > *nearest;
            *nearest = if nearer { near } else { *nearest };
            *found = if nearer { index } else { *found };
        }
    }

    /// Sets bits of `mixed`, one for each pixel, where a pixel's places hold more than one plane.
    fn mixed(&self, width: usize, mixed: &mut [u32]) {
        let [left, right] = self.touched;
        if left >= right {
            return;
        }
        let mixed = &mut mixed[left..right];
        let first = self.found[left * COLUMNS..right * COLUMNS]
            .as_chunks::<COLUMNS>()
            .0;
        for line in self.lines(width) {
            let places = self.found[line].as_chunks::<COLUMNS>().0;
            for ((mixed, places), first) in mixed.iter_mut().zip(places).zip(first) {
                for found in places {
                    *mixed |= found ^ first[0];
                }
            }
        }
    }
}

/// What the planes `[under, over]`, the second laid over the first, show at a place by what `look`
/// tells of each.
fn both(
    [under, over]: [u32; 2],
    at: (f64, f64),
    look: impl Fn(u32, (f64, f64)) -> [f64; 4],
) -> [f64; 4] {
    let mut color = [0.0; 4];
    for index in [over, under] {
        let clear = 1.0 - color[3] / 255.0;
        if index != NOTHING && clear > 0.0 {
            let of = look(index, at);
            color = from_fn(|c| of[c] * clear + color[c]);
        }
    }
    color
}

/// One row of pixels: the planes found at its places.
struct Row {
    width: usize,
    /// The planes the others are laid over, and the others.
    layers: [Layer; 2],
    mixed: Vec<u32>,
    crossings: Vec<(f64, i32)>,
}

impl Row {
    /// A row `width` pixels wide, some of whose planes lie `beneath` the others or none.
    fn new(width: usize, beneath: bool) -> Self {
        Self {
            width,
            layers: [
                Layer::new(if beneath { width } else { 0 }),
                Layer::new(width),
            ],
            mixed: vec![0; width],
            crossings: Vec::new(),
        }
    }

    fn clear(&mut self) {
        for layer in &mut self.layers {
            layer.clear(self.width);
        }
    }

    /// Lays `plane` into the row whose upper left pixel starts at `(left, top)` of the target.
    fn lay(&mut self, plane: &Placed<'_>, index: u32, (left, top): (f64, f64)) {
        let across = self.width * COLUMNS;
        let layer = &mut self.layers[usize::from(!plane.beneath)];
        let step = plane.near[0] / COLUMNS as f64;
        for (line, first) in FIRST.iter().enumerate() {
            let y = top + (line as f64 + 0.5) / ROWS as f64;
            self.crossings.clear();
            for side in plane.sides.iter().take_while(|side| side.top <= y) {
                if y < side.bottom {
                    self.crossings.push((side.across(y), side.winding));
                }
            }
            self.crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            // The places of this line in the order they lie in: the first right of `x`.
            let first = first / ROWS as f64;
            let after = |x: f64| {
                (((x - left) * COLUMNS as f64 - first).ceil().max(0.0) as usize).min(across)
            };
            let (mut winding, mut start) = (0, 0.0);
            for &(x, turn) in &self.crossings {
                let outside = winding == 0;
                winding += turn;
                if outside {
                    start = x;
                    continue;
                }
                if winding != 0 {
                    continue;
                }
                let (low, high) = (after(start), after(x));
                if low >= high {
                    continue;
                }
                layer.touched[0] = layer.touched[0].min(low / COLUMNS);
                layer.touched[1] = layer.touched[1].max((high - 1) / COLUMNS + 1);
                let at = left + (low as f64 + first) / COLUMNS as f64;
                let places = line * across + low..line * across + high;
                layer.put(places, index, row(&plane.near, at, y) as f32, step as f32);
            }
        }
    }

    /// Draws the row, whose upper left pixel starts at `(left, top)` of the target, into `pixels`,
    /// `look` telling what a plane shows at a place.
    fn draw(
        &mut self,
        pixels: &mut [PremulRgba8],
        (left, top): (f64, f64),
        look: impl Fn(u32, (f64, f64)) -> [f64; 4],
    ) {
        let [under, over] = &self.layers;
        let first = over.touched[0].min(under.touched[0]);
        let last = over.touched[1].max(under.touched[1]);
        if first >= last {
            return;
        }
        self.mixed[first..last].fill(0);
        for layer in &self.layers {
            layer.mixed(self.width, &mut self.mixed);
        }
        for (x, pixel) in pixels.iter_mut().enumerate().take(last).skip(first) {
            let corner = (left + x as f64, top);
            let color = match self.whole(x) {
                Some([NOTHING, NOTHING]) => continue,
                Some(found) => both(found, (corner.0 + 0.5, corner.1 + 0.5), &look),
                None => self.shares(x, corner, &look),
            };
            let [r, g, b, a] = color.map(|v| (v + 0.5) as u8);
            *pixel = PremulRgba8 { r, g, b, a };
        }
    }

    /// The plane beneath and the one over it that the pixel `x` shows; `None` where its places show
    /// different ones.
    fn whole(&self, x: usize) -> Option<[u32; 2]> {
        if self.mixed[x] != 0 {
            return None;
        }
        let [under, over] = &self.layers;
        let first = x * COLUMNS;
        let beneath = under.found.get(first).copied().unwrap_or(NOTHING);
        let above = over.found[first];
        if beneath == NOTHING || above == NOTHING {
            return Some([beneath, above]);
        }
        let hidden = |line: usize| {
            let at = line * self.width * COLUMNS + first;
            let near = over.near[at..at + COLUMNS]
                .iter()
                .zip(&under.near[at..at + COLUMNS]);
            near.filter(|(over, under)| over < under).count()
        };
        match (0..ROWS).map(hidden).sum() {
            0 => Some([beneath, above]),
            PLACES => Some([beneath, NOTHING]),
            _ => None,
        }
    }

    /// What the pixel `x`, whose corner lies at `corner` of the target, shows of the planes found
    /// at its places, each by its share of them.
    fn shares(
        &self,
        x: usize,
        corner: (f64, f64),
        look: impl Fn(u32, (f64, f64)) -> [f64; 4],
    ) -> [f64; 4] {
        let [under, over] = &self.layers;
        let found: [[u32; 2]; PLACES] = from_fn(|k| {
            let at = (k / COLUMNS * self.width + x) * COLUMNS + k % COLUMNS;
            let beneath = under.found.get(at).copied().unwrap_or(NOTHING);
            let hidden = beneath != NOTHING && over.near[at] < under.near[at];
            [beneath, if hidden { NOTHING } else { over.found[at] }]
        });
        let mut sum = [0.0; 4];
        let mut seen = [false; PLACES];
        for first in 0..PLACES {
            if seen[first] || found[first] == [NOTHING; 2] {
                continue;
            }
            let (mut count, mut across, mut down) = (0.0, 0.0, 0.0);
            for other in first..PLACES {
                if found[other] == found[first] {
                    seen[other] = true;
                    let (dx, dy) = place(other);
                    count += 1.0;
                    across += dx;
                    down += dy;
                }
            }
            let middle = (corner.0 + across / count, corner.1 + down / count);
            let of = both(found[first], middle, &look);
            for (sum, of) in sum.iter_mut().zip(of) {
                *sum += of * count / PLACES as f64;
            }
        }
        sum
    }
}

/// `solid` as it shows in `reach` of a target, `at` taking its space to the target's pixels;
/// `drawing` holds what lies over it, `to_buffer` taking the drawing's space to its pixels.
pub(super) fn seen(
    solid: &Solid,
    drawing: Option<&Pixmap>,
    at: kurbo::Affine,
    to_buffer: kurbo::Affine,
    reach: Reach,
) -> Pixmap {
    let mut out = Pixmap::new(reach.width, reach.height);
    let width = usize::from(reach.width);
    let placed = Placed::all(solid, at, to_buffer, reach);
    let drawing = drawing.map(Source::new);
    row_chunks(out.data_mut(), width, |first, rows| {
        let mut row = Row::new(width, placed.iter().any(|plane| plane.beneath));
        // The planes that reach this row or a later one, taken up as their first row comes.
        let mut next = 0;
        let mut open: Vec<u32> = Vec::new();
        for (r, line) in rows.chunks_exact_mut(width).enumerate() {
            let y = first + r;
            while let Some(plane) = placed.get(next).filter(|plane| plane.rows[0] <= y) {
                if plane.rows[1] > y {
                    open.push(next as u32);
                }
                next += 1;
            }
            open.retain(|index| placed[*index as usize].rows[1] > y);
            row.clear();
            let corner = (f64::from(reach.x), f64::from(reach.y) + y as f64);
            for index in &open {
                row.lay(&placed[*index as usize], *index, corner);
            }
            row.draw(line, corner, |index, at| {
                placed[index as usize].colour(at, drawing.as_ref())
            });
        }
    });
    out
}
