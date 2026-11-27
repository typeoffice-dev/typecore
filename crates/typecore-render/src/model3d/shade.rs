//! How a point of a model is lit and turned into a display colour, as PowerPoint 16.114's
//! model renderer does it (fitted to PowerPoint's pictures in `testing/powerpoint-probes/model3d`:
//! 0.65 levels rms, 2.4 at most, over 40 readings of point lights).
//!
//! Every light adds `(base / pi + specular) * radiance * cos` at the point, the specular a GGX
//! lobe with a height-correlated Smith visibility and `F0 = mix(0.04, base, metallic)`; the
//! diffuse term stays whatever the metallic (a fully metallic grey fitted only with it). The
//! ambient light scales an environment, which lights the diffuse term by its irradiance and the
//! specular term by its radiance about the mirror direction. The sum is exposed by
//! `pi * 2^-0.5`, tone-mapped by `1 - 2^(-1.590579 x)`, raised to `1 / 2.2` and given the
//! contrast 1.66 (`c + 0.66 (c^2 (3 - 2c) - c)`).

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use super::environment::Environment;
#[cfg(test)]
use super::environment::OFFICE;
use super::math::V3;
use super::scene::Light;

/// The exposure the renderer applies before its tone curve: the photometric scale `pi` times
/// `2^-EV` for an exposure value of 0.5 (fitted 2.2307, 0.4% from this).
const EXPOSURE: f64 = PI * FRAC_1_SQRT_2;

/// The calibration of the exponential tone curve.
const TONE_CALIBRATION: f64 = 1.590_579;

/// The renderer's contrast.
const CONTRAST: f64 = 1.66;

/// The concentration of a spot light's cone: its falloff at the cone's edge is
/// `2^-6.64385618977`, one percent.
const SPOT_CONCENTRATION: f64 = 6.643_856_189_77;

/// The reflectance of a dielectric at normal incidence.
const DIELECTRIC_F0: f64 = 0.04;

/// An sRGB-encoded channel in linear light.
pub(crate) fn linear_of_srgb(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

/// The display value of a linear channel: exposure, tone curve, gamma, contrast.
pub(crate) fn display(x: f64) -> f64 {
    let toned = 1.0 - libm::exp2(-TONE_CALIBRATION * EXPOSURE * x.max(0.0));
    let g = libm::pow(toned.clamp(0.0, 1.0), 1.0 / 2.2);
    let high = g * g * (3.0 - 2.0 * g);
    (g + (CONTRAST - 1.0) * (high - g)).clamp(0.0, 1.0)
}

/// What a point's surface is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Surface {
    /// Linear RGB.
    pub base: V3,
    pub metallic: f64,
    pub roughness: f64,
    /// Ambient occlusion, 1 for none.
    pub occlusion: f64,
    /// Linear RGB light the surface gives off.
    pub emissive: V3,
}

/// The GGX specular lobe times the height-correlated Smith visibility.
fn specular(alpha: f64, n_h: f64, n_l: f64, n_v: f64) -> f64 {
    let a2 = alpha * alpha;
    let d_den = n_h * n_h * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * d_den * d_den);
    let gv = n_l * (n_v * n_v * (1.0 - a2) + a2).sqrt();
    let gl = n_v * (n_l * n_l * (1.0 - a2) + a2).sqrt();
    let v = if gv + gl > 0.0 { 0.5 / (gv + gl) } else { 0.0 };
    d * v
}

/// The light leaving `p` towards the viewer `v` (unit, from `p`), linear RGB before exposure.
pub(crate) fn radiance(
    s: &Surface,
    p: V3,
    n: V3,
    v: V3,
    lights: &[Light],
    ambient: V3,
    env: &Environment,
) -> V3 {
    let f0 = V3::new(DIELECTRIC_F0, DIELECTRIC_F0, DIELECTRIC_F0)
        .lerp(s.base, s.metallic.clamp(0.0, 1.0));
    let alpha = (s.roughness * s.roughness).clamp(1e-4, 1.0);
    let n_v = n.dot(v).max(1e-4);
    let diffuse = s.base * (1.0 / PI);
    let mut out = s.emissive;
    for light in lights {
        let (l, rad) = match *light {
            Light::Point { pos, radiance } => {
                let to = pos - p;
                let d2 = to.dot(to).max(1e-12);
                let Some(l) = to.normalized() else { continue };
                (l, radiance * (1.0 / d2))
            }
            Light::Spot {
                pos,
                dir,
                radiance,
                cos_half,
            } => {
                let to = pos - p;
                let d2 = to.dot(to).max(1e-12);
                let Some(l) = to.normalized() else { continue };
                let kappa = SPOT_CONCENTRATION / (1.0 - cos_half).max(1e-6);
                let falloff = libm::exp2(kappa * ((-l).dot(dir) - 1.0));
                (l, radiance * (falloff / d2))
            }
            Light::Directional { towards, radiance } => (towards, radiance),
        };
        let n_l = n.dot(l);
        if n_l <= 0.0 {
            continue;
        }
        let Some(h) = (l + v).normalized() else {
            continue;
        };
        let spec = specular(alpha, n.dot(h).max(0.0), n_l, n_v);
        out = out + (diffuse + f0 * spec).scaled(rad) * n_l;
    }
    if ambient != V3::ZERO {
        let r = n * (2.0 * n.dot(v)) - v;
        let spec = env.reflection(r, s.roughness, n_v, f0);
        let diff = env.irradiance(n).scaled(s.base);
        out = out + (diff + spec).scaled(ambient) * s.occlusion;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(base: f64, roughness: f64, metallic: f64, intensity: f64, distance: f64) -> u8 {
        let s = Surface {
            base: V3::new(base, base, base),
            metallic,
            roughness,
            occlusion: 1.0,
            emissive: V3::ZERO,
        };
        let light = Light::Point {
            pos: V3::new(0.0, 0.0, distance),
            radiance: V3::new(intensity, intensity, intensity),
        };
        let z = V3::new(0.0, 0.0, 1.0);
        let out = radiance(&s, V3::ZERO, z, z, &[light], V3::ZERO, &OFFICE);
        (display(out.x) * 255.0).round() as u8
    }

    #[test]
    fn a_panel_under_a_point_light_matches_powerpoint() {
        // PowerPoint 16.114's picture of a 1 m panel facing a point light on its axis
        // (`model3d` probes lt/, centre pixel).
        for (base, rough, metal, i, d, expect) in [
            (0.5, 1.0, 0.0, 1.0, 1.0, 163u8),
            (0.5, 1.0, 0.0, 0.25, 1.0, 76),
            (0.5, 1.0, 0.0, 4.0, 1.0, 242),
            (0.5, 1.0, 0.0, 1.0, 2.0, 76),
            (0.18, 1.0, 0.0, 1.0, 1.0, 97),
            (1.0, 1.0, 0.0, 1.0, 1.0, 210),
            (0.5, 0.5, 0.0, 1.0, 1.0, 181),
            (0.5, 0.5, 1.0, 1.0, 1.0, 247),
        ] {
            let got = panel(base, rough, metal, i, d);
            assert!(
                got.abs_diff(expect) <= 2,
                "base {base} rough {rough} metal {metal} I {i} d {d}: {got} vs {expect}"
            );
        }
    }

    #[test]
    fn a_spot_light_fades_to_a_hundredth_at_its_edge() {
        let s = Surface {
            base: V3::new(0.5, 0.5, 0.5),
            metallic: 0.0,
            roughness: 1.0,
            occlusion: 1.0,
            emissive: V3::ZERO,
        };
        let z = V3::new(0.0, 0.0, 1.0);
        let spot = Light::Spot {
            pos: z,
            dir: -z,
            radiance: V3::new(1.0, 1.0, 1.0),
            cos_half: libm::cos(15f64.to_radians()),
        };
        let point = Light::Point {
            pos: z,
            radiance: V3::new(1.0, 1.0, 1.0),
        };
        let at = V3::new(libm::tan(15f64.to_radians()), 0.0, 0.0);
        let a = radiance(&s, at, z, z, &[spot], V3::ZERO, &OFFICE).x;
        let b = radiance(&s, at, z, z, &[point], V3::ZERO, &OFFICE).x;
        assert!((a / b - 0.01).abs() < 1e-6, "{}", a / b);
    }
}
