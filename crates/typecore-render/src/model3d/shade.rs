//! How a point of a model is lit and turned into a display colour, as PowerPoint 16.114's
//! model renderer does it (fitted to PowerPoint's pictures in `testing/powerpoint-probes/model3d`:
//! 0.65 levels rms, 2.4 at most, over 40 readings of panels under point lights, and over whole
//! spheres 1.1 rms under lights of no size and 1.9 under a point light of a radius of 1 m,
//! `rows-point`, `rows-spot` and `rows-directional-sizes`).
//!
//! Every light adds `(diffuse * base / pi + specular) * radiance * cos` at the point, the specular a
//! GGX lobe with a height-correlated Smith visibility and `F0 = mix(0.04, base, metallic)`; the
//! diffuse term stays whatever the metallic (a fully metallic grey fitted only with it). Where the light
//! or the viewer grazes what is not metal, the diffuse term falls or rises ([`grazing`]) and the
//! reflectance rises to `F0 + (1 - F0)(1 - l.h)^5`; metal keeps both, as in the picture of a metal box
//! (`metal`). Spheres that are not metal, lit from the viewer's side round to 150 degrees behind, are
//! within 3.6 levels rms (`rows-directional-turns`). A light of a radius lights a
//! surface as a point would one rougher by the radius over the light's distance, and a directional
//! light of an angular size one rougher by its degrees: a light of 1 degree or more lights every
//! surface as a fully rough one (`rows-directional-sizes`, twelve sizes on spheres of roughness 0.2
//! and four on ones of 0.5). The ambient light scales an environment, which lights the diffuse term
//! by its irradiance and the specular term by its radiance about the mirror direction. The sum is
//! exposed by `pi * 2^-0.5`, tone-mapped by `1 - 2^(-1.590579 x)`, raised to `1 / 2.2` and given the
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

/// The fifth power of what a cosine lacks of 1: how near a direction is to grazing.
fn grazes(cos: f64) -> f64 {
    libm::pow((1.0 - cos).clamp(0.0, 1.0), 5.0)
}

/// What a surface's diffuse term is multiplied by where the light and the viewer stand `n_l` and
/// `n_v` (cosines) over it, `l_h` the cosine between the light and the half vector:
/// `(1 + (g - 1)(1 - n_l)^5)(1 + (g - 1)(1 - n_v)^5)` with `g = 0.25 + 2.25 rough l_h^2`, so a
/// smooth surface darkens at grazing angles and a rough one brightens (0.4 levels rms over a
/// sphere of roughness 0.5 under a directional light, 0.5 at 0.2 and 0.8 at 1).
fn grazing(rough: f64, n_l: f64, n_v: f64, l_h: f64) -> f64 {
    let g = 0.25 + 2.25 * rough * l_h * l_h - 1.0;
    (1.0 + g * grazes(n_l)) * (1.0 + g * grazes(n_v))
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
    let white = V3::new(1.0, 1.0, 1.0);
    let f0 = (white * DIELECTRIC_F0).lerp(s.base, s.metallic.clamp(0.0, 1.0));
    let n_v = n.dot(v).max(1e-4);
    let diffuse = s.base * (1.0 / PI);
    let not_metal = 1.0 - s.metallic.clamp(0.0, 1.0);
    let mut out = s.emissive;
    for light in lights {
        // The direction of the light, what it gives here, and how much rougher its size makes the
        // surface: by the radius over the distance, and by one a degree of a directional light's.
        let (l, rad, wider) = match *light {
            Light::Point {
                pos,
                radiance,
                radius,
            } => {
                let to = pos - p;
                let d2 = to.dot(to).max(1e-12);
                let Some(l) = to.normalized() else { continue };
                (l, radiance * (1.0 / d2), radius / d2.sqrt())
            }
            Light::Spot {
                pos,
                dir,
                radiance,
                radius,
                cos_half,
            } => {
                let to = pos - p;
                let d2 = to.dot(to).max(1e-12);
                let Some(l) = to.normalized() else { continue };
                let kappa = SPOT_CONCENTRATION / (1.0 - cos_half).max(1e-6);
                let falloff = libm::exp2(kappa * ((-l).dot(dir) - 1.0));
                (l, radiance * (falloff / d2), radius / d2.sqrt())
            }
            Light::Directional {
                towards,
                radiance,
                size,
            } => (towards, radiance, size),
        };
        let n_l = n.dot(l);
        if n_l <= 0.0 {
            continue;
        }
        let Some(h) = (l + v).normalized() else {
            continue;
        };
        let rough = (s.roughness + wider).min(1.0);
        let alpha = (rough * rough).clamp(1e-4, 1.0);
        let spec = specular(alpha, n.dot(h).max(0.0), n_l, n_v);
        let l_h = l.dot(h);
        let grazed = grazing(rough, n_l, n_v, l_h);
        let diffuse = diffuse * (1.0 + not_metal * (grazed - 1.0));
        let reflectance = f0.lerp(white, not_metal * grazes(l_h));
        out = out + (diffuse + reflectance * spec).scaled(rad) * n_l;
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
            radius: 0.0,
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

    /// PowerPoint 16.114's picture of a red metal box (`model3d`, `metal`): the face the lights graze
    /// keeps the whole diffuse term, which a plain surface of the same roughness loses a part of.
    #[test]
    fn a_metal_keeps_its_diffuse_term_at_grazing_angles() {
        let (n, v) = (V3::new(0.0, 0.0, 1.0), V3::new(0.8, 0.0, 0.6));
        let towards = V3::new(-0.96, 0.0, 0.28);
        let light = Light::Directional {
            towards,
            radiance: V3::new(1.0, 1.0, 1.0),
            size: 0.0,
        };
        let h = (towards + v).normalized().expect("a direction");
        // What the surface sends back over the highlight of its reflectance, for each part of its colour.
        let diffuse = |metallic: f64, reflectance: f64| {
            let s = Surface {
                base: V3::new(0.5, 0.5, 0.5),
                metallic,
                roughness: 0.3,
                occlusion: 1.0,
                emissive: V3::ZERO,
            };
            let highlight = reflectance * specular(0.09, n.dot(h), n.dot(towards), n.dot(v));
            let out = radiance(&s, V3::ZERO, n, v, &[light], V3::ZERO, &OFFICE);
            (out.x / n.dot(towards) - highlight) * PI / 0.5
        };
        let risen = DIELECTRIC_F0 + (1.0 - DIELECTRIC_F0) * grazes(towards.dot(h));
        let (metal, plain) = (diffuse(1.0, 0.5), diffuse(0.0, risen));
        assert!((metal - 1.0).abs() < 1e-9, "{metal}");
        assert!(plain < 0.9, "{plain}");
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
            radius: 0.0,
            cos_half: libm::cos(15f64.to_radians()),
        };
        let point = Light::Point {
            pos: z,
            radiance: V3::new(1.0, 1.0, 1.0),
            radius: 0.0,
        };
        let at = V3::new(libm::tan(15f64.to_radians()), 0.0, 0.0);
        let a = radiance(&s, at, z, z, &[spot], V3::ZERO, &OFFICE).x;
        let b = radiance(&s, at, z, z, &[point], V3::ZERO, &OFFICE).x;
        assert!((a / b - 0.01).abs() < 1e-6, "{}", a / b);
    }

    /// Twelve places on the picture of a sphere 350 pixels across, pixels from its middle.
    const PLACES: [(i32, i32); 12] = [
        (-70, -40),
        (-90, 30),
        (-40, -70),
        (0, 0),
        (20, 60),
        (44, 44),
        (62, 62),
        (80, 80),
        (100, 20),
        (20, 140),
        (140, -60),
        (110, 110),
    ];

    /// Eight places on the same picture, towards the side a light from the right comes from.
    const LIT_SIDE: [(i32, i32); 8] = [
        (60, 40),
        (20, 140),
        (120, -70),
        (140, 30),
        (150, -60),
        (160, 20),
        (165, -30),
        (110, 120),
    ];

    /// The levels at `places` of a grey sphere (0.5), half a metre in radius, seen straight on under
    /// `light`.
    fn sphere<const N: usize>(
        (metallic, roughness): (f64, f64),
        light: Light,
        places: [(i32, i32); N],
    ) -> [f64; N] {
        let surface = Surface {
            base: V3::new(0.5, 0.5, 0.5),
            metallic,
            roughness,
            occlusion: 1.0,
            emissive: V3::ZERO,
        };
        places.map(|(right, up)| {
            // The middle of the pixel whose corner stands there.
            let x = (f64::from(right) + 0.5) / 175.0;
            let y = (f64::from(up) - 0.5) / 175.0;
            let n = V3::new(x, y, (1.0 - x * x - y * y).sqrt());
            let towards = V3::new(0.0, 0.0, 1.0);
            let out = radiance(&surface, n * 0.5, n, towards, &[light], V3::ZERO, &OFFICE);
            display(out.x) * 255.0
        })
    }

    /// The places where the levels `got` are more than `within` from the ones `read`.
    fn misses<const N: usize>(
        what: &str,
        within: f64,
        places: [(i32, i32); N],
        got: [f64; N],
        read: [u8; N],
    ) -> Vec<String> {
        places
            .iter()
            .zip(got.iter().zip(read))
            .filter(|(_, (got, read))| (*got - f64::from(*read)).abs() > within)
            .map(|(place, (got, read))| format!("{what} at {place:?}: {got:.1}, {read}"))
            .collect()
    }

    /// The places of the pictures of spheres (metallic, roughness) under a directional light so many
    /// degrees round from the viewer's side where they are more than `within` levels from ours.
    fn misses_turned(within: f64, read: &[((f64, f64), f64, [u8; 8])]) -> Vec<String> {
        read.iter()
            .flat_map(|&(surface, turn, read)| {
                let turn_rad = turn.to_radians();
                let light = Light::Directional {
                    towards: V3::new(libm::sin(turn_rad), 0.0, libm::cos(turn_rad)),
                    radiance: V3::new(1.0, 1.0, 1.0),
                    size: 0.0,
                };
                misses(
                    &format!("{surface:?}, {turn} degrees round"),
                    within,
                    LIT_SIDE,
                    sphere(surface, light, LIT_SIDE),
                    read,
                )
            })
            .collect()
    }

    /// PowerPoint 16.114's pictures of spheres lit from behind (`model3d`, `rows-directional-turns`):
    /// what is not metal nears a mirror where the light grazes it, so its lit rim is bright.
    #[test]
    fn a_light_from_behind_brightens_the_rim_as_powerpoints_does() {
        let missed = misses_turned(
            6.5,
            &[
                ((0.0, 0.2), 120.0, [0, 0, 80, 108, 118, 138, 130, 90]),
                ((0.0, 0.2), 150.0, [0, 0, 0, 0, 40, 130, 156, 4]),
                ((0.0, 0.5), 120.0, [0, 0, 89, 142, 135, 175, 159, 95]),
                ((0.0, 0.5), 150.0, [0, 0, 0, 0, 91, 192, 225, 5]),
                ((0.0, 1.0), 120.0, [0, 0, 86, 104, 124, 129, 138, 98]),
                ((1.0, 0.6), 120.0, [0, 0, 140, 216, 200, 237, 227, 123]),
            ],
        );
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }

    /// PowerPoint 16.114's pictures of a sphere of roughness 0.2 under a light at 1, 1, 2 m of a
    /// radius of 0, 0.1 and 1 m (`model3d`, `rows-point` and `rows-spot`). A wider light's highlight
    /// pales and widens, and the sides turned from it brighten.
    #[test]
    fn a_light_of_a_radius_widens_its_highlight_as_powerpoints_does() {
        let point: [(f64, [u8; 12]); 3] = [
            (
                0.0,
                [87, 107, 86, 163, 188, 254, 194, 193, 185, 169, 115, 174],
            ),
            (
                0.1,
                [87, 107, 86, 163, 190, 253, 196, 193, 185, 170, 115, 175],
            ),
            (
                1.0,
                [95, 112, 93, 167, 191, 194, 198, 196, 188, 172, 121, 179],
            ),
        ];
        let spot: [(f64, [u8; 12]); 3] = [
            (0.0, [11, 15, 11, 37, 63, 198, 77, 76, 60, 42, 17, 47]),
            (0.1, [12, 15, 11, 37, 64, 166, 78, 76, 60, 42, 17, 47]),
            (1.0, [13, 16, 12, 38, 64, 71, 79, 78, 62, 43, 18, 49]),
        ];
        let pos = V3::new(1.0, 1.0, 2.0);
        let mut missed = Vec::new();
        for (radius, read) in point {
            let light = Light::Point {
                pos,
                radiance: V3::new(6.0, 6.0, 6.0),
                radius,
            };
            missed.extend(misses(
                &format!("point, {radius} m"),
                3.5,
                PLACES,
                sphere((0.0, 0.2), light, PLACES),
                read,
            ));
        }
        for (radius, read) in spot {
            let light = Light::Spot {
                pos,
                dir: (-pos).normalized().expect("a direction"),
                radiance: V3::new(1.0, 1.0, 1.0),
                radius,
                cos_half: libm::cos(20f64.to_radians()),
            };
            missed.extend(misses(
                &format!("spot, {radius} m"),
                3.5,
                PLACES,
                sphere((0.0, 0.2), light, PLACES),
                read,
            ));
        }
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }

    /// PowerPoint 16.114's pictures of spheres of roughness 0.2 and 0.5 under a directional light from
    /// the viewer's side of angular sizes from none to 45 degrees (`model3d`,
    /// `rows-directional-sizes`): a degree makes any surface a fully rough one, and a part of one adds
    /// that part.
    #[test]
    fn a_directional_light_of_a_size_roughens_what_it_lights() {
        let rough = [154, 150, 153, 162, 157, 157, 152, 143, 147, 128, 119, 117];
        let read = [
            (
                0.2,
                0.0,
                [152, 148, 152, 255, 156, 156, 150, 141, 145, 123, 110, 105],
            ),
            (
                0.2,
                0.1,
                [152, 148, 152, 236, 156, 156, 150, 141, 145, 124, 111, 107],
            ),
            (
                0.2,
                0.5,
                [155, 150, 154, 166, 159, 159, 152, 143, 147, 126, 116, 113],
            ),
            (0.2, 1.0, rough),
            (0.2, 45.0, rough),
            (
                0.5,
                0.0,
                [154, 149, 153, 180, 159, 159, 151, 142, 146, 125, 113, 110],
            ),
            (0.5, 45.0, rough),
        ];
        let missed: Vec<String> = read
            .into_iter()
            .flat_map(|(roughness, size, read)| {
                let light = Light::Directional {
                    towards: V3::new(0.0, 0.0, 1.0),
                    radiance: V3::new(1.0, 1.0, 1.0),
                    size,
                };
                misses(
                    &format!("roughness {roughness}, {size} degrees"),
                    1.5,
                    PLACES,
                    sphere((0.0, roughness), light, PLACES),
                    read,
                )
            })
            .collect();
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }
}
