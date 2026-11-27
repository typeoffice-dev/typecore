//! A z-buffered triangle rasteriser with four samples a pixel, which draws a model's picture.
//!
//! PowerPoint's picture of a model covers its edge pixels in quarters (its soft mask takes
//! 0, 64, 128 and 255 there, `model3d` probes), so each pixel holds four depth samples at
//! the standard four-sample pattern and each triangle is shaded once a pixel, at the pixel's
//! centre, for the samples it wins. The picture is drawn in bands of rows, each band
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
    /// Whether the triangle is blended over what lies behind it, not written into depth.
    pub blend: bool,
}

/// What a triangle shows at a point of it.
pub(crate) trait Shader {
    /// The colour (display RGB, 0 to 1) and alpha triangle `index` shows at the barycentric
    /// point `b` of its source triangle, seen from its front or back; `None` where it shows
    /// nothing (an alpha-masked texel).
    fn shade(&self, index: usize, b: [f64; 3], front: bool) -> Option<[f64; 4]>;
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
    shader: &dyn Shader,
) -> Picture {
    let mut rgba = vec![0u8; width * height * 4];
    // Opaque triangles first, then blended ones from the farthest.
    let mut order: Vec<usize> = (0..tris.len()).collect();
    order.sort_by(|&a, &b| {
        let (ta, tb) = (&tris[a], &tris[b]);
        ta.blend.cmp(&tb.blend).then_with(|| {
            if ta.blend {
                let ka = ta.key.iter().sum::<f64>();
                let kb = tb.key.iter().sum::<f64>();
                ka.total_cmp(&kb)
            } else {
                Ordering::Equal
            }
        })
    });
    let bands = height.div_ceil(BAND).max(1);
    let mut binned: Vec<Vec<usize>> = vec![Vec::new(); bands];
    for &i in &order {
        let t = &tris[i];
        let (y0, y1) =
            t.xy.iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p.1), hi.max(p.1))
                });
        let (y0, y1) = (y0.max(clip.1), y1.min(clip.3));
        if y0.is_nan() || y1.is_nan() || y0 > y1 {
            continue;
        }
        let first = (y0.floor().max(0.0) as usize) / BAND;
        let last = ((y1.ceil().max(0.0) as usize) / BAND).min(bands - 1);
        for band in binned.iter_mut().take(last + 1).skip(first) {
            band.push(i);
        }
    }
    let mut depth = vec![f64::NEG_INFINITY; width * BAND * 4];
    let mut colour = vec![[0.0f64; 4]; width * BAND * 4];
    for (band, list) in binned.iter().enumerate() {
        let row0 = band * BAND;
        let rows = BAND.min(height - row0);
        depth.fill(f64::NEG_INFINITY);
        colour.fill([0.0; 4]);
        for &i in list {
            raster_tri(
                &tris[i],
                shader,
                width,
                row0,
                rows,
                clip,
                &mut depth,
                &mut colour,
            );
        }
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

#[allow(clippy::too_many_arguments)]
fn raster_tri(
    t: &ScreenTri,
    shader: &dyn Shader,
    width: usize,
    row0: usize,
    rows: usize,
    clip: (f64, f64, f64, f64),
    depth: &mut [f64],
    colour: &mut [[f64; 4]],
) {
    let [a, b, c] = t.xy;
    let area = edge(a, b, c);
    if area.is_nan() || area.abs() <= 1e-12 || !area.is_finite() {
        return;
    }
    // Picture rows run down, so a triangle counter-clockwise in the scene has a negative area
    // here: that is its front.
    let front = area < 0.0;
    let x0 = a.0.min(b.0).min(c.0).max(clip.0).max(0.0).floor() as usize;
    let x1 = (a.0.max(b.0).max(c.0).min(clip.2).ceil().max(0.0) as usize).min(width);
    let y_lo = a.1.min(b.1).min(c.1).max(clip.1).max(row0 as f64).floor() as usize;
    let y_hi = (a.1.max(b.1).max(c.1).min(clip.3).ceil().max(0.0) as usize).min(row0 + rows);
    if x0 >= x1 || y_lo >= y_hi {
        return;
    }
    let inv_area = 1.0 / area;
    let weights = |p: (f64, f64)| {
        [
            edge(b, c, p) * inv_area,
            edge(c, a, p) * inv_area,
            edge(a, b, p) * inv_area,
        ]
    };
    for y in y_lo..y_hi {
        for x in x0..x1 {
            let mut won = [false; 4];
            let mut keys = [0.0; 4];
            let mut any = false;
            for (s, (sx, sy)) in SAMPLES.iter().enumerate() {
                let p = (x as f64 + sx, y as f64 + sy);
                if p.0 < clip.0 || p.0 >= clip.2 || p.1 < clip.1 || p.1 >= clip.3 {
                    continue;
                }
                let w = weights(p);
                if w.iter().any(|v| *v < 0.0) {
                    continue;
                }
                let key = w[0] * t.key[0] + w[1] * t.key[1] + w[2] * t.key[2];
                let slot = ((y - row0) * width + x) * 4 + s;
                if key > depth[slot] {
                    won[s] = true;
                    keys[s] = key;
                    any = true;
                }
            }
            if !any {
                continue;
            }
            // Shaded once, at the pixel's centre, with the projection undone.
            let w = weights((x as f64 + 0.5, y as f64 + 0.5));
            let pw = [w[0] * t.inv_w[0], w[1] * t.inv_w[1], w[2] * t.inv_w[2]];
            let total = pw[0] + pw[1] + pw[2];
            if total.is_nan() || total.abs() <= 1e-300 {
                continue;
            }
            let pw = pw.map(|v| v / total);
            let mut src = [0.0; 3];
            for (k, corner) in t.source.iter().enumerate() {
                for (s, v) in src.iter_mut().zip(corner) {
                    *s += pw[k] * v;
                }
            }
            let Some(shaded) = shader.shade(t.index, src, front) else {
                continue;
            };
            for s in 0..4 {
                if !won[s] {
                    continue;
                }
                let slot = ((y - row0) * width + x) * 4 + s;
                if t.blend {
                    let dst = colour[slot];
                    let a = shaded[3];
                    let out_a = a + dst[3] * (1.0 - a);
                    let mut out = [0.0; 4];
                    if out_a > 0.0 {
                        for k in 0..3 {
                            out[k] = (shaded[k] * a + dst[k] * dst[3] * (1.0 - a)) / out_a;
                        }
                    }
                    out[3] = out_a;
                    colour[slot] = out;
                } else {
                    depth[slot] = keys[s];
                    colour[slot] = [shaded[0], shaded[1], shaded[2], 1.0];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;
    impl Shader for Flat {
        fn shade(&self, index: usize, _b: [f64; 3], _front: bool) -> Option<[f64; 4]> {
            Some(if index == 0 {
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
            blend: false,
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
