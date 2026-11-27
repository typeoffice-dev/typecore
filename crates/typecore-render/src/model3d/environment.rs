//! The environment PowerPoint's model renderer lights a model with, scaled by the model's
//! ambient light: its irradiance by the surface normal, as nine spherical-harmonic coefficients
//! a channel, and its reflection about the mirror direction at five roughnesses, each a table of
//! directions with the reflectance it weighs by, `f0 A(n.v) + B(n.v)`.
//!
//! Both are fitted to PowerPoint 16.114's pictures of spheres lit by an ambient light alone,
//! seen from the front and from the back (`testing/powerpoint-probes/model3d`, the `env` cases):
//! black dielectric and grey metal spheres at roughness 0.1 to 1, the reflection table and the
//! reflectance fitted together, weighted by the slope of the display curve. They reproduce the
//! pictures within 2.2 levels rms at every roughness, dielectric and metal, and a gold and a half
//! metallic sphere left out of the fit within 0.8 and 0.9.

use std::f64::consts::PI;
use std::sync::LazyLock;

use super::math::V3;

/// Nine spherical-harmonic coefficients for each of red, green and blue.
pub(crate) type Harmonics = [[f64; 9]; 3];

/// The cosines to the viewer a level's reflectance is given at.
const KNOTS: [f64; 8] = [0.0, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.0];

/// The fitted reflection tables (`environment.bin`): a header `SGENV1`, the table's width,
/// height and level count (u16), then per level its roughness, A and B at [`KNOTS`] (f32) and
/// the table, rows from straight up first, three u16 a cell, the radiance times 4096.
const TABLES: &[u8] = include_bytes!("environment.bin");

/// The environment's reflection at one roughness.
#[derive(Clone, Debug)]
pub(crate) struct Level {
    pub roughness: f64,
    /// The reflectance's part that scales with `f0`, by [`KNOTS`].
    pub scale: [f64; 8],
    /// Its part that does not.
    pub bias: [f64; 8],
    width: usize,
    height: usize,
    /// Linear RGB radiance, rows first.
    cells: Vec<[f32; 3]>,
}

/// An environment: irradiance, and reflection levels by ascending roughness.
#[derive(Clone, Debug)]
pub(crate) struct Environment {
    pub irradiance: Harmonics,
    pub levels: Vec<Level>,
}

/// The real spherical-harmonic basis of orders 0 to 2 at the unit direction `d`.
fn basis(d: V3) -> [f64; 9] {
    let (x, y, z) = (d.x, d.y, d.z);
    [
        0.282_095,
        0.488_603 * y,
        0.488_603 * z,
        0.488_603 * x,
        1.092_548 * x * y,
        1.092_548 * y * z,
        0.315_392 * (3.0 * z * z - 1.0),
        1.092_548 * x * z,
        0.546_274 * (x * x - y * y),
    ]
}

fn evaluate(h: &Harmonics, d: V3) -> V3 {
    let b = basis(d);
    let ch = |c: &[f64; 9]| c.iter().zip(&b).map(|(k, y)| k * y).sum::<f64>().max(0.0);
    V3::new(ch(&h[0]), ch(&h[1]), ch(&h[2]))
}

fn at_knots(table: &[f64; 8], n_v: f64) -> f64 {
    let n_v = n_v.clamp(0.0, 1.0);
    let k = KNOTS
        .partition_point(|x| *x <= n_v)
        .clamp(1, KNOTS.len() - 1);
    let (x0, x1) = (KNOTS[k - 1], KNOTS[k]);
    let t = (n_v - x0) / (x1 - x0);
    table[k - 1] + (table[k] - table[k - 1]) * t
}

/// Reads the tables; `None` for a file that is not one (the file is the crate's own).
fn read_levels(bytes: &[u8]) -> Option<Vec<Level>> {
    let rest = bytes.strip_prefix(b"SGENV1")?;
    let u16_at = |b: &[u8], i: usize| -> Option<u16> {
        Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
    };
    let f32_at = |b: &[u8], i: usize| -> Option<f64> {
        let s = b.get(i..i + 4)?;
        Some(f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])))
    };
    let width = usize::from(u16_at(rest, 0)?);
    let height = usize::from(u16_at(rest, 2)?);
    let count = usize::from(u16_at(rest, 4)?);
    let mut at = 6;
    let mut levels = Vec::with_capacity(count);
    for _ in 0..count {
        let roughness = f32_at(rest, at)?;
        let mut scale = [0.0; 8];
        let mut bias = [0.0; 8];
        for k in 0..8 {
            scale[k] = f32_at(rest, at + 4 + 4 * k)?;
            bias[k] = f32_at(rest, at + 36 + 4 * k)?;
        }
        at += 68;
        let mut cells = Vec::with_capacity(width * height);
        for c in 0..width * height {
            let mut cell = [0.0f32; 3];
            for (k, v) in cell.iter_mut().enumerate() {
                *v = f32::from(u16_at(rest, at + (3 * c + k) * 2)?) / 4096.0;
            }
            cells.push(cell);
        }
        at += width * height * 6;
        levels.push(Level {
            roughness,
            scale,
            bias,
            width,
            height,
            cells,
        });
    }
    Some(levels)
}

impl Level {
    /// The radiance about the direction `d` (unit), interpolated between the table's cells.
    fn radiance(&self, d: V3) -> V3 {
        let (w, h) = (self.width as f64, self.height as f64);
        let u = (libm::atan2(d.x, d.z) / (2.0 * PI) + 0.5) * w - 0.5;
        let v = libm::acos(d.y.clamp(-1.0, 1.0)) / PI * h - 0.5;
        let (u0, v0) = (u.floor(), v.floor());
        let (fu, fv) = (u - u0, v - v0);
        let mut out = V3::ZERO;
        for (du, dv, weight) in [
            (0.0, 0.0, (1.0 - fu) * (1.0 - fv)),
            (1.0, 0.0, fu * (1.0 - fv)),
            (0.0, 1.0, (1.0 - fu) * fv),
            (1.0, 1.0, fu * fv),
        ] {
            let iu = (u0 + du).rem_euclid(w) as usize % self.width;
            let iv = (v0 + dv).clamp(0.0, h - 1.0) as usize;
            let c = self.cells[iv * self.width + iu];
            out = out + V3::new(f64::from(c[0]), f64::from(c[1]), f64::from(c[2])) * weight;
        }
        out
    }

    fn reflection(&self, r: V3, n_v: f64, f0: V3) -> V3 {
        let a = at_knots(&self.scale, n_v);
        let b = at_knots(&self.bias, n_v);
        self.radiance(r).scaled(f0 * a + V3::new(b, b, b))
    }
}

/// The environment of PowerPoint 16.114's model renderer.
pub(crate) static OFFICE: LazyLock<Environment> = LazyLock::new(|| Environment {
    irradiance: [
        [
            5.7242, 0.902581, -0.137423, 0.725793, 0.106392, 0.0215298, -0.104669, 0.039489,
            0.0843872,
        ],
        [
            5.40958, 0.85364, -0.151303, 0.583311, 0.0917714, 0.0257494, -0.103232, 0.0225122,
            0.0556612,
        ],
        [
            5.26382, 0.842261, -0.162227, 0.439387, 0.0700111, 0.0254764, -0.106022, 0.00958399,
            0.0611767,
        ],
    ],
    levels: read_levels(TABLES).unwrap_or_default(),
});

impl Environment {
    /// The irradiance a surface facing `n` receives, divided by pi: what an albedo of 1 sends
    /// back, before exposure.
    pub(crate) fn irradiance(&self, n: V3) -> V3 {
        evaluate(&self.irradiance, n)
    }

    /// The light the environment reflects off a surface of `roughness` and reflectance `f0`
    /// whose mirror direction is `r`, `n_v` the cosine to the viewer; interpolated between
    /// the fitted roughnesses.
    pub(crate) fn reflection(&self, r: V3, roughness: f64, n_v: f64, f0: V3) -> V3 {
        let Some(first) = self.levels.first() else {
            return V3::ZERO;
        };
        if roughness <= first.roughness {
            return first.reflection(r, n_v, f0);
        }
        for pair in self.levels.windows(2) {
            let (lo, hi) = (&pair[0], &pair[1]);
            if roughness <= hi.roughness {
                let t = (roughness - lo.roughness) / (hi.roughness - lo.roughness);
                return lo.reflection(r, n_v, f0).lerp(hi.reflection(r, n_v, f0), t);
            }
        }
        self.levels
            .last()
            .map_or(V3::ZERO, |l| l.reflection(r, n_v, f0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model3d::shade::display;

    #[test]
    fn the_tables_read_whole() {
        let levels = read_levels(TABLES).expect("the crate's tables read");
        assert_eq!(levels.len(), 5);
        assert!(levels.windows(2).all(|p| p[0].roughness < p[1].roughness));
        assert!(levels.iter().all(|l| l.cells.len() == l.width * l.height));
    }

    /// The display level of `x`, linear RGB before exposure.
    fn level(x: V3) -> [i32; 3] {
        [x.x, x.y, x.z].map(|c| (display(c) * 255.0).round() as i32)
    }

    #[test]
    fn spheres_facing_the_camera_match_powerpoint() {
        // The centre pixels of PowerPoint's pictures of the `env` spheres: grey 0.5 fully rough
        // under illuminance 0.5; black glossy (roughness 0.1) under illuminance 1; grey metal at
        // roughness 0.5 under illuminance 0.5, which keeps its diffuse term.
        let z = V3::new(0.0, 0.0, 1.0);
        let env = &*OFFICE;
        let dielectric = V3::new(0.04, 0.04, 0.04);
        let grey = (env.irradiance(z) * 0.5 + env.reflection(z, 1.0, 1.0, dielectric)) * 0.5;
        let glossy = env.reflection(z, 0.1, 1.0, dielectric);
        let metal =
            (env.irradiance(z) * 0.5 + env.reflection(z, 0.5, 1.0, V3::new(0.5, 0.5, 0.5))) * 0.5;
        for (got, want) in [
            (level(grey), [221, 217, 216]),
            (level(glossy), GLOSSY_CENTRE),
            (level(metal), METAL_CENTRE),
        ] {
            for (g, w) in got.iter().zip(want) {
                assert!((g - w).abs() <= 3, "{got:?} vs {want:?}");
            }
        }
    }

    #[test]
    fn a_dielectric_seen_at_a_grazing_angle_matches_powerpoint() {
        // PowerPoint's pixel (1130, 612) of the black sphere at roughness 0.1 and 0.5, the
        // sphere's centre at 612.5 and its radius 545.5 pixels: the normal 0.95 across, where
        // the reflectance's own part (B) is most of the reflection.
        let u = (1130.5 - 612.5) / 545.5;
        let n = V3::new(u, 0.0, (1.0 - u * u).sqrt());
        let v = V3::new(0.0, 0.0, 1.0);
        let n_v = n.dot(v);
        let r = n * (2.0 * n_v) - v;
        let dielectric = V3::new(0.04, 0.04, 0.04);
        for (roughness, want) in [(0.1, [132, 127, 123]), (0.5, [163, 158, 154])] {
            let got = level(OFFICE.reflection(r, roughness, n_v, dielectric));
            for (g, w) in got.iter().zip(want) {
                assert!(
                    (g - w).abs() <= 3,
                    "roughness {roughness}: {got:?} vs {want:?}"
                );
            }
        }
    }

    const GLOSSY_CENTRE: [i32; 3] = [61, 60, 58];
    const METAL_CENTRE: [i32; 3] = [239, 238, 236];
}
