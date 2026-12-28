//! A z-buffered triangle rasteriser with four samples a pixel, which draws a model's picture.
//!
//! PowerPoint's picture of a model covers its edge pixels in quarters (its soft mask takes
//! 0, 64, 128 and 255 there, `model3d` probes), so each pixel holds four depth samples at
//! the standard four-sample pattern and each triangle is shaded once a pixel, at the pixel's
//! centre, for the samples it wins. An opaque triangle is shaded only where it is the nearest
//! once all of them have been seen. The picture is drawn in bands of rows, each band
//! visiting only the triangles that reach it, so memory stays bounded by the band and not by
//! the picture.

use std::cmp::Ordering;

/// Where in a pixel its four samples lie (the standard four-sample pattern).
const SAMPLES: [(f64, f64); 4] = [
    (0.375, 0.125),
    (0.875, 0.375),
    (0.125, 0.625),
    (0.625, 0.875),
];

/// Rows drawn together.
const BAND: usize = 32;

/// The sample no opaque triangle waits to colour.
const NONE: u32 = u32::MAX;

/// How a triangle covers what lies behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cover {
    /// Wholly, everywhere.
    Opaque,
    /// Wholly, where its shader shows something.
    Masked,
    /// By its alpha; it is blended over what lies behind it and not written into depth.
    Blended,
}

/// A triangle on the picture: each corner at `(x, y)` in pixels with its depth key (larger is
/// nearer, affine across the picture) and the weight that undoes the projection (1 for an
/// orthographic camera), and each corner's barycentric place in the source triangle, so a
/// triangle cut by the near plane still names points of the triangle the shader knows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScreenTri {
    pub xy: [(f64, f64); 3],
    pub key: [f64; 3],
    pub inv_w: [f64; 3],
    pub source: [[f64; 3]; 3],
    /// The source triangle's index, which the shader reads its vertices by.
    pub index: usize,
    pub cover: Cover,
}

/// What a triangle shows at a point of it.
pub(crate) trait Shader {
    /// What the shader reads of a triangle, gathered once for the pixels it shades.
    type Face;

    /// The face of source triangle `index`.
    fn face(&self, index: usize) -> Self::Face;

    /// The colour (display RGB, 0 to 1) and alpha `face` shows at the barycentric point `b` of
    /// its source triangle, seen from its front or back; `None` where it shows nothing (an
    /// alpha-masked texel).
    fn shade(&self, face: &Self::Face, b: [f64; 3], front: bool) -> Option<[f64; 4]>;
}

/// The pixels a triangle looks at: columns `x0..x1` and rows `y0..y1`.
#[derive(Clone, Copy)]
struct Pixels {
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
}

/// The pixels of a `width` by `height` picture in the box around `t`, inside `clip`; `None`
/// for none, and for a triangle of no area.
fn pixels(
    t: &ScreenTri,
    width: usize,
    height: usize,
    clip: (f64, f64, f64, f64),
) -> Option<Pixels> {
    let [a, b, c] = t.xy;
    let area = edge(a, b, c);
    if !area.is_finite() || area.abs() <= 1e-12 {
        return None;
    }
    let low =
        |a: f64, b: f64, c: f64, clip: f64| a.min(b).min(c).max(clip).max(0.0).floor() as usize;
    let high = |a: f64, b: f64, c: f64, clip: f64, side: usize| {
        (a.max(b).max(c).min(clip).ceil().max(0.0) as usize).min(side)
    };
    let of = Pixels {
        x0: low(a.0, b.0, c.0, clip.0),
        x1: high(a.0, b.0, c.0, clip.2, width),
        y0: low(a.1, b.1, c.1, clip.1),
        y1: high(a.1, b.1, c.1, clip.3, height),
    };
    (of.x0 < of.x1 && of.y0 < of.y1).then_some(of)
}

/// The pixels the triangles of a picture look at, each those of the box around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reach {
    pub opaque: u64,
    /// Those of masked and blended triangles.
    pub see_through: u64,
}

/// What `tris` reach on a `width` by `height` picture inside `clip`.
pub(crate) fn reach(
    width: usize,
    height: usize,
    clip: (f64, f64, f64, f64),
    tris: &[ScreenTri],
) -> Reach {
    let mut all = Reach::default();
    for t in tris {
        let Some(p) = pixels(t, width, height, clip) else {
            continue;
        };
        let into = match t.cover {
            Cover::Opaque => &mut all.opaque,
            Cover::Masked | Cover::Blended => &mut all.see_through,
        };
        *into = into.saturating_add(((p.x1 - p.x0) * (p.y1 - p.y0)) as u64);
    }
    all
}

/// A drawn picture: straight RGBA, the alpha the share of samples covered.
pub(crate) struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// `tris` drawn on a `width` by `height` picture, only inside `clip` (`x0, y0, x1, y1` in
/// pixels).
pub(crate) fn draw(
    width: usize,
    height: usize,
    clip: (f64, f64, f64, f64),
    tris: &[ScreenTri],
    shader: &impl Shader,
) -> Picture {
    let mut rgba = vec![0u8; width * height * 4];
    // Triangles that hide what lies behind them first, then blended ones from the farthest.
    let mut order: Vec<u32> = (0..u32::try_from(tris.len()).unwrap_or(NONE)).collect();
    order.sort_by(|&a, &b| {
        let (ta, tb) = (&tris[a as usize], &tris[b as usize]);
        let blended = |t: &ScreenTri| t.cover == Cover::Blended;
        blended(ta).cmp(&blended(tb)).then_with(|| {
            if blended(ta) {
                let ka = ta.key.iter().sum::<f64>();
                let kb = tb.key.iter().sum::<f64>();
                ka.total_cmp(&kb)
            } else {
                Ordering::Equal
            }
        })
    });
    let bands = height.div_ceil(BAND).max(1);
    let mut binned: Vec<Vec<u32>> = vec![Vec::new(); bands];
    for &i in &order {
        let Some(p) = pixels(&tris[i as usize], width, height, clip) else {
            continue;
        };
        for band in &mut binned[p.y0 / BAND..=(p.y1 - 1) / BAND] {
            band.push(i);
        }
    }
    let mut band = Band {
        width,
        row0: 0,
        rows: 0,
        clip,
        depth: vec![f64::NEG_INFINITY; width * BAND * 4],
        colour: vec![[0.0f64; 4]; width * BAND * 4],
        nearest: vec![NONE; width * BAND * 4],
    };
    for (index, list) in binned.iter().enumerate() {
        band.row0 = index * BAND;
        band.rows = BAND.min(height - band.row0);
        band.depth.fill(f64::NEG_INFINITY);
        band.colour.fill([0.0; 4]);
        band.nearest.fill(NONE);
        let blended = list.partition_point(|&i| tris[i as usize].cover != Cover::Blended);
        for &i in &list[..blended] {
            band.see(i, tris, shader);
        }
        band.colour_nearest(tris, shader);
        for &i in &list[blended..] {
            band.see(i, tris, shader);
        }
        let (row0, rows, colour) = (band.row0, band.rows, &band.colour);
        for y in 0..rows {
            for x in 0..width {
                let base = (y * width + x) * 4;
                let mut sum = [0.0; 3];
                let mut alpha = 0.0;
                for s in &colour[base..base + 4] {
                    alpha += s[3];
                    for k in 0..3 {
                        sum[k] += s[k] * s[3];
                    }
                }
                let out = ((row0 + y) * width + x) * 4;
                if alpha > 0.0 {
                    for k in 0..3 {
                        rgba[out + k] = byte(sum[k] / alpha);
                    }
                    rgba[out + 3] = byte(alpha / 4.0);
                }
            }
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Twice the signed area of the triangle `a b c`.
fn edge(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

/// A triangle's place on the picture, as its pixels read it.
struct Placed<'a> {
    t: &'a ScreenTri,
    inv_area: f64,
    /// Whether its front is seen. Picture rows run down, so a triangle counter-clockwise in the
    /// scene has a negative area here.
    front: bool,
}

impl<'a> Placed<'a> {
    fn of(t: &'a ScreenTri) -> Self {
        let [a, b, c] = t.xy;
        let area = edge(a, b, c);
        Self {
            t,
            inv_area: 1.0 / area,
            front: area < 0.0,
        }
    }

    /// The share of each corner in the picture's point `p`; one is negative outside the
    /// triangle.
    fn weights(&self, p: (f64, f64)) -> [f64; 3] {
        let [a, b, c] = self.t.xy;
        [
            edge(b, c, p) * self.inv_area,
            edge(c, a, p) * self.inv_area,
            edge(a, b, p) * self.inv_area,
        ]
    }

    /// The point of the source triangle seen at the centre of the pixel at `x`, `y`, the
    /// projection undone; `None` where it has none.
    fn centre(&self, x: usize, y: usize) -> Option<[f64; 3]> {
        let w = self.weights((x as f64 + 0.5, y as f64 + 0.5));
        let inv_w = &self.t.inv_w;
        let pw = [w[0] * inv_w[0], w[1] * inv_w[1], w[2] * inv_w[2]];
        let total = pw[0] + pw[1] + pw[2];
        if total.is_nan() || total.abs() <= 1e-300 {
            return None;
        }
        let pw = pw.map(|v| v / total);
        let mut src = [0.0; 3];
        for (k, corner) in self.t.source.iter().enumerate() {
            for (s, v) in src.iter_mut().zip(corner) {
                *s += pw[k] * v;
            }
        }
        Some(src)
    }
}

/// The rows drawn together, four samples to a pixel.
struct Band {
    width: usize,
    /// The first row, and how many there are.
    row0: usize,
    rows: usize,
    clip: (f64, f64, f64, f64),
    depth: Vec<f64>,
    colour: Vec<[f64; 4]>,
    /// The opaque triangle nearest at a sample, which colours it once all of them are seen.
    nearest: Vec<u32>,
}

impl Band {
    /// Triangle `i` of `tris` on the band's samples: an opaque one waits in the samples it
    /// wins, the others are shaded there.
    fn see<S: Shader>(&mut self, i: u32, tris: &[ScreenTri], shader: &S) {
        let t = &tris[i as usize];
        let (width, row0, clip) = (self.width, self.row0, self.clip);
        let Some(p) = pixels(t, width, row0 + self.rows, clip) else {
            return;
        };
        let placed = Placed::of(t);
        let mut face = None;
        for y in p.y0.max(row0)..p.y1 {
            for x in p.x0..p.x1 {
                let mut won = [false; 4];
                let mut keys = [0.0; 4];
                let mut any = false;
                let base = ((y - row0) * width + x) * 4;
                for (s, (sx, sy)) in SAMPLES.iter().enumerate() {
                    let p = (x as f64 + sx, y as f64 + sy);
                    if p.0 < clip.0 || p.0 >= clip.2 || p.1 < clip.1 || p.1 >= clip.3 {
                        continue;
                    }
                    let w = placed.weights(p);
                    if w.iter().any(|v| *v < 0.0) {
                        continue;
                    }
                    let key = w[0] * t.key[0] + w[1] * t.key[1] + w[2] * t.key[2];
                    if key > self.depth[base + s] {
                        won[s] = true;
                        keys[s] = key;
                        any = true;
                    }
                }
                if !any {
                    continue;
                }
                // Shaded once, at the pixel's centre.
                let Some(centre) = placed.centre(x, y) else {
                    continue;
                };
                let samples = (0..4).filter(|s| won[*s]);
                if t.cover == Cover::Opaque {
                    for s in samples {
                        self.depth[base + s] = keys[s];
                        self.nearest[base + s] = i;
                    }
                    continue;
                }
                let face = face.get_or_insert_with(|| shader.face(t.index));
                let Some(shaded) = shader.shade(face, centre, placed.front) else {
                    continue;
                };
                for s in samples {
                    let slot = base + s;
                    if t.cover == Cover::Blended {
                        self.colour[slot] = over(shaded, self.colour[slot]);
                    } else {
                        self.depth[slot] = keys[s];
                        self.colour[slot] = [shaded[0], shaded[1], shaded[2], 1.0];
                        self.nearest[slot] = NONE;
                    }
                }
            }
        }
    }

    /// Colours each sample an opaque triangle is the nearest at.
    fn colour_nearest<S: Shader>(&mut self, tris: &[ScreenTri], shader: &S) {
        // Neighbouring pixels mostly show the same triangle.
        let mut last: Option<(u32, Placed<'_>, S::Face)> = None;
        for y in 0..self.rows {
            for x in 0..self.width {
                let base = (y * self.width + x) * 4;
                for s in 0..4 {
                    let i = self.nearest[base + s];
                    if i == NONE {
                        continue;
                    }
                    if last.as_ref().is_none_or(|(of, ..)| *of != i) {
                        let t = &tris[i as usize];
                        last = Some((i, Placed::of(t), shader.face(t.index)));
                    }
                    let Some((_, placed, face)) = &last else {
                        continue;
                    };
                    let shaded = placed
                        .centre(x, self.row0 + y)
                        .and_then(|centre| shader.shade(face, centre, placed.front));
                    for slot in base + s..base + 4 {
                        if self.nearest[slot] != i {
                            continue;
                        }
                        self.nearest[slot] = NONE;
                        if let Some([r, g, b, _]) = shaded {
                            self.colour[slot] = [r, g, b, 1.0];
                        }
                    }
                }
            }
        }
    }
}

/// `top` blended over `under`, both straight RGBA.
fn over(top: [f64; 4], under: [f64; 4]) -> [f64; 4] {
    let a = top[3];
    let alpha = a + under[3] * (1.0 - a);
    let mut out = [0.0; 4];
    if alpha > 0.0 {
        for k in 0..3 {
            out[k] = (top[k] * a + under[k] * under[3] * (1.0 - a)) / alpha;
        }
    }
    out[3] = alpha;
    out
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    struct Flat;
    impl Shader for Flat {
        type Face = usize;

        fn face(&self, index: usize) -> usize {
            index
        }

        fn shade(&self, index: &usize, _b: [f64; 3], _front: bool) -> Option<[f64; 4]> {
            Some(if *index == 0 {
                [1.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, 0.0, 1.0, 1.0]
            })
        }
    }

    fn tri(xy: [(f64, f64); 3], key: f64, index: usize) -> ScreenTri {
        ScreenTri {
            xy,
            key: [key; 3],
            inv_w: [1.0; 3],
            source: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            index,
            cover: Cover::Opaque,
        }
    }

    #[test]
    fn the_nearer_triangle_wins_whatever_the_order() {
        let square = |key, index| {
            [
                tri([(0.0, 0.0), (0.0, 8.0), (8.0, 0.0)], key, index),
                tri([(8.0, 0.0), (0.0, 8.0), (8.0, 8.0)], key, index),
            ]
        };
        let mut tris = square(1.0, 0).to_vec();
        tris.extend(square(2.0, 1));
        let p = draw(8, 8, (0.0, 0.0, 8.0, 8.0), &tris, &Flat);
        assert_eq!(&p.rgba[0..4], &[0, 0, 255, 255]);
        tris.reverse();
        let p = draw(8, 8, (0.0, 0.0, 8.0, 8.0), &tris, &Flat);
        assert_eq!(&p.rgba[0..4], &[0, 0, 255, 255]);
    }

    /// Counts the pixels it shades.
    struct Counted(Cell<usize>);
    impl Shader for Counted {
        type Face = ();

        fn face(&self, _index: usize) {}

        fn shade(&self, _face: &(), _b: [f64; 3], _front: bool) -> Option<[f64; 4]> {
            self.0.set(self.0.get() + 1);
            Some([0.5, 0.5, 0.5, 0.5])
        }
    }

    #[test]
    fn opaque_triangles_behind_one_another_are_shaded_once_a_pixel() {
        // Fifty squares over the whole picture, the farthest first.
        let stacked = |cover| -> Vec<ScreenTri> {
            (0..50)
                .flat_map(|k| {
                    [
                        tri([(0.0, 0.0), (0.0, 16.0), (16.0, 0.0)], f64::from(k), 0),
                        tri([(16.0, 0.0), (0.0, 16.0), (16.0, 16.0)], f64::from(k), 0),
                    ]
                })
                .map(|t| ScreenTri { cover, ..t })
                .collect()
        };
        let clip = (0.0, 0.0, 8.0, 8.0);
        let shades = |tris: &[ScreenTri]| {
            let shader = Counted(Cell::new(0));
            draw(8, 8, clip, tris, &shader);
            shader.0.get()
        };
        assert_eq!(shades(&stacked(Cover::Opaque)), 64);
        // What is seen through is shaded wherever it lies.
        assert_eq!(shades(&stacked(Cover::Blended)), 64 * 50);
        // Both are counted before they are drawn, each triangle by its box, which covers the
        // whole picture.
        assert_eq!(
            reach(8, 8, clip, &stacked(Cover::Opaque)),
            Reach {
                opaque: 64 * 100,
                see_through: 0
            }
        );
    }

    #[test]
    fn an_edge_pixel_is_covered_in_quarters() {
        // A half plane through the middle of a pixel column covers two of its samples.
        let tris = [
            tri([(0.0, 0.0), (0.0, 8.0), (4.5, 0.0)], 1.0, 0),
            tri([(4.5, 0.0), (0.0, 8.0), (4.5, 8.0)], 1.0, 0),
        ];
        let p = draw(8, 8, (0.0, 0.0, 8.0, 8.0), &tris, &Flat);
        let alpha = |x: usize| p.rgba[(3 * 8 + x) * 4 + 3];
        assert_eq!(alpha(3), 255);
        assert_eq!(alpha(4), 128);
        assert_eq!(alpha(5), 0);
    }

    #[test]
    fn nothing_is_drawn_outside_the_clip() {
        let tris = [tri([(0.0, 0.0), (0.0, 80.0), (80.0, 0.0)], 1.0, 0)];
        let p = draw(8, 8, (2.0, 2.0, 6.0, 6.0), &tris, &Flat);
        assert_eq!(p.rgba[3], 0);
        assert_eq!(p.rgba[(2 * 8 + 2) * 4 + 3], 255);
    }
}
