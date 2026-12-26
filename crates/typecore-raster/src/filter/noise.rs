//! Perlin noise as Filter Effects 1 states `feTurbulence`: the reference implementation's
//! lattice, gradients and octave sum, ported from resvg's `filter/turbulence.rs`
//! (Apache-2.0 OR MIT), each pixel sampled at its user space point.

use typecore_draw::NoiseKind;
use vello_cpu::kurbo::{self, Point};

use super::plane::Plane;

const RAND_M: i32 = 2_147_483_647; // 2**31 - 1
const RAND_A: i32 = 16_807; // 7**5; primitive root of m
const RAND_Q: i32 = 127_773; // m / a
const RAND_R: i32 = 2_836; // m % a
const B_SIZE: usize = 0x100;
const B_SIZE_32: i32 = 0x100;
const B_LEN: usize = B_SIZE + B_SIZE + 2;
const BM: i32 = 0xff;
const PERLIN_N: i32 = 0x1000;

/// The noise's settings.
pub(crate) struct Noise {
    pub(crate) kind: NoiseKind,
    pub(crate) base_frequency_x: f64,
    pub(crate) base_frequency_y: f64,
    pub(crate) octaves: u32,
    pub(crate) seed: i32,
    pub(crate) stitch_tiles: bool,
}

#[derive(Clone, Copy)]
struct Stitch {
    width: i32,
    height: i32,
    wrap_x: i32,
    wrap_y: i32,
}

/// A `width` by `height` plane of `noise`, its pixel (x, y) sampled at `to_user` of (x, y),
/// premultiplied; `(x0, y0, x1, y1)` the pixels it fills, the rest transparent.
pub(crate) fn turbulence(
    noise: &Noise,
    width: usize,
    height: usize,
    to_user: kurbo::Affine,
    area: (usize, usize, usize, usize),
) -> Plane {
    let (lattice, gradient) = init(noise.seed);
    let mut out = Plane::clear(width, height);
    let (x0, y0, x1, y1) = area;
    let tile = (x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = to_user * Point::new(x as f64, y as f64);
            let channel = |c: usize| {
                let n = sum(
                    noise,
                    c,
                    p.x,
                    p.y,
                    (x as f64, y as f64),
                    tile,
                    &lattice,
                    &gradient,
                );
                let n = match noise.kind {
                    NoiseKind::FractalNoise => (n + 1.0) / 2.0,
                    NoiseKind::Turbulence => n,
                };
                // As the reference does, each value rounded to an 8-bit level.
                let level = (n * 255.0).clamp(0.0, 255.0) + 0.5;
                (level.floor() / 255.0) as f32
            };
            let a = channel(3);
            out.px[y * width + x] = [channel(0) * a, channel(1) * a, channel(2) * a, a];
        }
    }
    out
}

fn init(mut seed: i32) -> (Vec<usize>, Vec<[[f64; 2]; B_LEN]>) {
    let mut lattice = vec![0; B_LEN];
    let mut gradient = vec![[[0.0; 2]; B_LEN]; 4];
    if seed <= 0 {
        seed = -(seed % (RAND_M - 1)) + 1;
    }
    if seed > RAND_M - 1 {
        seed = RAND_M - 1;
    }
    for g in &mut gradient {
        for (i, entry) in lattice.iter_mut().enumerate().take(B_SIZE) {
            *entry = i;
            for value in &mut g[i] {
                seed = random(seed);
                *value =
                    f64::from((seed % (B_SIZE_32 + B_SIZE_32)) - B_SIZE_32) / f64::from(B_SIZE_32);
            }
            let s = (g[i][0] * g[i][0] + g[i][1] * g[i][1]).sqrt();
            g[i][0] /= s;
            g[i][1] /= s;
        }
    }
    for i in (1..B_SIZE).rev() {
        let k = lattice[i];
        seed = random(seed);
        // `random` answers within 1 to RAND_M - 1, so the remainder is not negative.
        let j = (seed % B_SIZE_32) as usize;
        lattice[i] = lattice[j];
        lattice[j] = k;
    }
    for i in 0..B_SIZE + 2 {
        lattice[B_SIZE + i] = lattice[i];
        for g in &mut gradient {
            g[B_SIZE + i] = g[i];
        }
    }
    (lattice, gradient)
}

#[allow(clippy::too_many_arguments)]
fn sum(
    noise: &Noise,
    channel: usize,
    x: f64,
    y: f64,
    tile_at: (f64, f64),
    tile: (f64, f64, f64, f64),
    lattice: &[usize],
    gradient: &[[[f64; 2]; B_LEN]],
) -> f64 {
    let (mut fx, mut fy) = (noise.base_frequency_x, noise.base_frequency_y);
    let (_, _, tile_w, tile_h) = tile;
    let mut stitch = if noise.stitch_tiles {
        // The frequencies are moved so the tile's borders meet.
        if fx != 0.0 {
            let lo = (tile_w * fx).floor() / tile_w;
            let hi = (tile_w * fx).ceil() / tile_w;
            fx = if fx / lo < hi / fx { lo } else { hi };
        }
        if fy != 0.0 {
            let lo = (tile_h * fy).floor() / tile_h;
            let hi = (tile_h * fy).ceil() / tile_h;
            fy = if fy / lo < hi / fy { lo } else { hi };
        }
        // Whole numbers of lattice cells; the casts truncate as the reference does.
        let width = (tile_w * fx + 0.5) as i32;
        let height = (tile_h * fy + 0.5) as i32;
        Some(Stitch {
            width,
            height,
            wrap_x: (tile_at.0 * fx + f64::from(PERLIN_N) + f64::from(width)) as i32,
            wrap_y: (tile_at.1 * fy + f64::from(PERLIN_N) + f64::from(height)) as i32,
        })
    } else {
        None
    };
    let (mut x, mut y) = (x * fx, y * fy);
    let mut total = 0.0;
    let mut ratio = 1.0;
    for _ in 0..noise.octaves {
        let n = noise2(channel, x, y, lattice, gradient, stitch);
        total += match noise.kind {
            NoiseKind::FractalNoise => n,
            NoiseKind::Turbulence => n.abs(),
        } / ratio;
        x *= 2.0;
        y *= 2.0;
        ratio *= 2.0;
        if let Some(s) = stitch.as_mut() {
            // Only the low bits of a lattice cell are read, so the numbers of a frequency far
            // past the picture's pixels may wrap.
            let wrap = |at: i32| at.wrapping_mul(2).wrapping_sub(PERLIN_N);
            s.width = s.width.wrapping_mul(2);
            s.wrap_x = wrap(s.wrap_x);
            s.height = s.height.wrapping_mul(2);
            s.wrap_y = wrap(s.wrap_y);
        }
    }
    total
}

fn noise2(
    channel: usize,
    x: f64,
    y: f64,
    lattice: &[usize],
    gradient: &[[[f64; 2]; B_LEN]],
    stitch: Option<Stitch>,
) -> f64 {
    // The reference truncates toward zero; the noise's offset keeps the values positive.
    let t = x + f64::from(PERLIN_N);
    let mut bx0 = t as i32;
    let mut bx1 = bx0.wrapping_add(1);
    let rx0 = t - (t as i64) as f64;
    let rx1 = rx0 - 1.0;
    let t = y + f64::from(PERLIN_N);
    let mut by0 = t as i32;
    let mut by1 = by0.wrapping_add(1);
    let ry0 = t - (t as i64) as f64;
    let ry1 = ry0 - 1.0;
    if let Some(s) = stitch {
        if bx0 >= s.wrap_x {
            bx0 = bx0.wrapping_sub(s.width);
        }
        if bx1 >= s.wrap_x {
            bx1 = bx1.wrapping_sub(s.width);
        }
        if by0 >= s.wrap_y {
            by0 = by0.wrapping_sub(s.height);
        }
        if by1 >= s.wrap_y {
            by1 = by1.wrapping_sub(s.height);
        }
    }
    // Masked to 0..=255, so the casts are exact.
    let (bx0, bx1, by0, by1) = (
        (bx0 & BM) as usize,
        (bx1 & BM) as usize,
        (by0 & BM) as usize,
        (by1 & BM) as usize,
    );
    let i = lattice[bx0];
    let j = lattice[bx1];
    let b00 = lattice[i + by0];
    let b10 = lattice[j + by0];
    let b01 = lattice[i + by1];
    let b11 = lattice[j + by1];
    let sx = s_curve(rx0);
    let sy = s_curve(ry0);
    let g = &gradient[channel];
    let u = rx0 * g[b00][0] + ry0 * g[b00][1];
    let v = rx1 * g[b10][0] + ry0 * g[b10][1];
    let a = lerp(sx, u, v);
    let u = rx0 * g[b01][0] + ry1 * g[b01][1];
    let v = rx1 * g[b11][0] + ry1 * g[b11][1];
    let b = lerp(sx, u, v);
    lerp(sy, a, b)
}

fn random(seed: i32) -> i32 {
    let mut result = RAND_A * (seed % RAND_Q) - RAND_R * (seed / RAND_Q);
    if result <= 0 {
        result += RAND_M;
    }
    result
}

fn s_curve(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(kind: NoiseKind) -> Noise {
        Noise {
            kind,
            base_frequency_x: 0.05,
            base_frequency_y: 0.05,
            octaves: 2,
            seed: 3,
            stitch_tiles: false,
        }
    }

    #[test]
    fn the_lattice_is_the_references_for_its_seed() {
        // The reference's generator: 16807 times the seed modulo 2^31 - 1.
        assert_eq!(random(1), 16_807);
        assert_eq!(random(16_807), 282_475_249);
        let (lattice, gradient) = init(3);
        let mut sorted = lattice[..B_SIZE].to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..B_SIZE).collect::<Vec<_>>(), "a permutation");
        let g = gradient[0][7];
        assert!(
            (g[0] * g[0] + g[1] * g[1] - 1.0).abs() < 1e-12,
            "unit gradients"
        );
    }

    #[test]
    fn noise_fills_its_area_only_and_depends_on_the_user_point() {
        let plane = turbulence(
            &noise(NoiseKind::Turbulence),
            8,
            8,
            kurbo::Affine::IDENTITY,
            (2, 2, 6, 6),
        );
        assert_eq!(plane.px[0], [0.0; 4]);
        assert!(plane.px[2 * 8 + 2..2 * 8 + 6].iter().any(|p| p[3] > 0.0));
        let moved = turbulence(
            &noise(NoiseKind::Turbulence),
            8,
            8,
            kurbo::Affine::translate((10.0, 0.0)),
            (0, 0, 8, 8),
        );
        let here = turbulence(
            &noise(NoiseKind::Turbulence),
            8,
            8,
            kurbo::Affine::IDENTITY,
            (0, 0, 8, 8),
        );
        assert_ne!(moved.px, here.px);
    }

    #[test]
    fn fractal_noise_centres_on_a_half() {
        let plane = turbulence(
            &noise(NoiseKind::FractalNoise),
            16,
            16,
            kurbo::Affine::IDENTITY,
            (0, 0, 16, 16),
        );
        let mean: f32 = plane.px.iter().map(|p| p[3]).sum::<f32>() / 256.0;
        assert!((mean - 0.5).abs() < 0.1, "{mean}");
    }
}
