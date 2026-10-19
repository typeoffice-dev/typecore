//! Lighting as Filter Effects 1 states `feDiffuseLighting` and `feSpecularLighting`: the
//! input's alpha a height map, its normals from the Sobel kernels the specification gives
//! for interior, edge and corner pixels, ported from resvg's `filter/lighting.rs`
//! (Apache-2.0 OR MIT). Lengths are the buffer's pixels: a light's position comes mapped
//! into the buffer.
//!
//! Specular lighting is drawn as PowerPoint 16.114 draws it, apart from the specification
//! (`testing/powerpoint-probes/frames-and-pictures`, deck `svg-filters`): a flat surface
//! under a red point light, read from the alpha its PDF raster holds, gives
//! `1.5 * specularConstant * (N.H)^(1.5 * specularExponent)` for exponents 5, 20 and 40,
//! constants 0.5 and 1, light heights 40, 80 and 160 and surface scales 5 and 20, within
//! 0.02 in the logarithm; its colour is straight, not premultiplied, and its alpha is the
//! brightest channel as sRGB holds it, also when the primitive works in linearRGB. Both
//! lightings read the height from the input's alpha at 8-bit levels, as PowerPoint keeps a
//! primitive's result: across a blurred edge its diffuse light steps between the levels a
//! Sobel sum of whole alpha levels gives (186, 168, 149, 130 on the probe's point light),
//! which this draws level for level.

use super::plane::{Plane, to_srgb};
use slideglance_draw::FilterSpace;

/// How much brighter PowerPoint's specular term is than the specification's, and how
/// much faster it falls off: both its constant and its exponent are taken 1.5 times.
const SPECULAR_GAIN: f32 = 1.5;

/// A light in the buffer's pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BufferLight {
    Distant {
        azimuth: f32,
        elevation: f32,
    },
    Point {
        at: [f32; 3],
    },
    Spot {
        at: [f32; 3],
        points_at: [f32; 3],
        specular_exponent: f32,
        limiting_cone_angle: Option<f32>,
    },
}

/// What the surface reflects.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Reflection {
    Diffuse { constant: f32 },
    Specular { constant: f32, exponent: f32 },
}

/// `input`'s alpha lit by `light` of colour `color` (straight, in `space`, the primitive's
/// colour space), premultiplied: a diffuse result is opaque, a specular one is its colour
/// at the alpha of its brightest channel as sRGB holds it. An input under 3 by 3 pixels
/// lights nothing.
pub(crate) fn light(
    input: &Plane,
    surface_scale: f32,
    reflection: Reflection,
    color: [f32; 3],
    light: BufferLight,
    space: FilterSpace,
) -> Plane {
    let (w, h) = (input.width, input.height);
    let mut out = Plane::clear(w, h);
    if w < 3 || h < 3 {
        return out;
    }
    let alpha = |x: usize, y: usize| (input.px[y * w + x][3] * 255.0).round() / 255.0;
    let distant = match light {
        BufferLight::Distant { azimuth, elevation } => {
            let (az, el) = (azimuth.to_radians(), elevation.to_radians());
            Some([
                libm::cosf(az) * libm::cosf(el),
                libm::sinf(az) * libm::cosf(el),
                libm::sinf(el),
            ])
        }
        _ => None,
    };
    for y in 0..h {
        for x in 0..w {
            let normal = normal_at(&alpha, w, h, x, y);
            let l = distant.unwrap_or_else(|| {
                let at = match light {
                    BufferLight::Point { at } | BufferLight::Spot { at, .. } => at,
                    BufferLight::Distant { .. } => [0.0; 3],
                };
                let z = alpha(x, y) * surface_scale;
                let v = [at[0] - x as f32, at[1] - y as f32, at[2] - z];
                normalized(v).unwrap_or(v)
            });
            let lit = light_colour(&light, color, l);
            let factor = factor(reflection, normal, surface_scale, l);
            let c = lit.map(|c| (c * factor).clamp(0.0, 1.0));
            out.px[y * w + x] = match reflection {
                Reflection::Diffuse { .. } => [c[0], c[1], c[2], 1.0],
                Reflection::Specular { .. } => {
                    let brightest = c[0].max(c[1]).max(c[2]);
                    let a = match space {
                        FilterSpace::Srgb => brightest,
                        FilterSpace::LinearRgb => to_srgb(brightest),
                    };
                    [c[0] * a, c[1] * a, c[2] * a, a]
                }
            };
        }
    }
    out
}

/// The normal's two Sobel sums at a pixel, each with its factor.
struct Normal {
    factor: [f32; 2],
    n: [f32; 2],
}

fn normal_at(
    alpha: &dyn Fn(usize, usize) -> f32,
    w: usize,
    h: usize,
    x: usize,
    y: usize,
) -> Normal {
    let a = |dx: isize, dy: isize| {
        // Each kernel reads only pixels inside the plane for its position.
        alpha((x as isize + dx) as usize, (y as isize + dy) as usize)
    };
    let (left, right, top, bottom) = (x == 0, x == w - 1, y == 0, y == h - 1);
    let (fx, fy, nx, ny) = match (left, right, top, bottom) {
        (true, _, true, _) => (
            2.0 / 3.0,
            2.0 / 3.0,
            -2.0 * a(0, 0) + 2.0 * a(1, 0) - a(0, 1) + a(1, 1),
            -2.0 * a(0, 0) - a(1, 0) + 2.0 * a(0, 1) + a(1, 1),
        ),
        (_, true, true, _) => (
            2.0 / 3.0,
            2.0 / 3.0,
            -2.0 * a(-1, 0) + 2.0 * a(0, 0) - a(-1, 1) + a(0, 1),
            -a(-1, 0) - 2.0 * a(0, 0) + a(-1, 1) + 2.0 * a(0, 1),
        ),
        (true, _, _, true) => (
            2.0 / 3.0,
            2.0 / 3.0,
            -a(0, -1) + a(1, -1) - 2.0 * a(0, 0) + 2.0 * a(1, 0),
            -2.0 * a(0, -1) - a(1, -1) + 2.0 * a(0, 0) + a(1, 0),
        ),
        (_, true, _, true) => (
            2.0 / 3.0,
            2.0 / 3.0,
            -a(-1, -1) + a(0, -1) - 2.0 * a(-1, 0) + 2.0 * a(0, 0),
            -a(-1, -1) - 2.0 * a(0, -1) + a(-1, 0) + 2.0 * a(0, 0),
        ),
        (_, _, true, _) => (
            1.0 / 3.0,
            1.0 / 2.0,
            -2.0 * a(-1, 0) + 2.0 * a(1, 0) - a(-1, 1) + a(1, 1),
            -a(-1, 0) - 2.0 * a(0, 0) - a(1, 0) + a(-1, 1) + 2.0 * a(0, 1) + a(1, 1),
        ),
        (_, _, _, true) => (
            1.0 / 3.0,
            1.0 / 2.0,
            -a(-1, -1) + a(1, -1) - 2.0 * a(-1, 0) + 2.0 * a(1, 0),
            -a(-1, -1) - 2.0 * a(0, -1) - a(1, -1) + a(-1, 0) + 2.0 * a(0, 0) + a(1, 0),
        ),
        (true, _, _, _) => (
            1.0 / 2.0,
            1.0 / 3.0,
            -a(0, -1) + a(1, -1) - 2.0 * a(0, 0) + 2.0 * a(1, 0) - a(0, 1) + a(1, 1),
            -2.0 * a(0, -1) - a(1, -1) + 2.0 * a(0, 1) + a(1, 1),
        ),
        (_, true, _, _) => (
            1.0 / 2.0,
            1.0 / 3.0,
            -a(-1, -1) + a(0, -1) - 2.0 * a(-1, 0) + 2.0 * a(0, 0) - a(-1, 1) + a(0, 1),
            -a(-1, -1) - 2.0 * a(0, -1) + a(-1, 1) + 2.0 * a(0, 1),
        ),
        _ => (
            1.0 / 4.0,
            1.0 / 4.0,
            -a(-1, -1) + a(1, -1) - 2.0 * a(-1, 0) + 2.0 * a(1, 0) - a(-1, 1) + a(1, 1),
            -a(-1, -1) - 2.0 * a(0, -1) - a(1, -1) + a(-1, 1) + 2.0 * a(0, 1) + a(1, 1),
        ),
    };
    Normal {
        factor: [fx, fy],
        n: [-nx, -ny],
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(v: [f32; 3]) -> f32 {
    dot(v, v).sqrt()
}

fn normalized(v: [f32; 3]) -> Option<[f32; 3]> {
    let l = length(v);
    (l != 0.0).then(|| v.map(|c| c / l))
}

/// The surface normal at a pixel, scaled by the surface's height, as a vector.
fn surface(normal: &Normal, surface_scale: f32) -> Option<[f32; 3]> {
    if normal.n == [0.0, 0.0] {
        return None;
    }
    Some([
        normal.n[0] * surface_scale * normal.factor[0],
        normal.n[1] * surface_scale * normal.factor[1],
        1.0,
    ])
}

fn factor(reflection: Reflection, normal: Normal, surface_scale: f32, l: [f32; 3]) -> f32 {
    let n = surface(&normal, surface_scale);
    match reflection {
        Reflection::Diffuse { constant } => {
            let k = n.map_or(l[2], |n| dot(n, l) / length(n));
            constant * k
        }
        Reflection::Specular { constant, exponent } => {
            let half = [l[0], l[1], l[2] + 1.0];
            let half_length = length(half);
            if half_length == 0.0 {
                return 0.0;
            }
            let n_dot_h = n.map_or(half[2] / half_length, |n| {
                dot(n, half) / length(n) / half_length
            });
            SPECULAR_GAIN * constant * libm::powf(n_dot_h.max(0.0), SPECULAR_GAIN * exponent)
        }
    }
}

/// The light's colour reaching a pixel whose light vector is `l`: a spot light's falls off
/// away from its axis and is black outside its cone.
fn light_colour(light: &BufferLight, color: [f32; 3], l: [f32; 3]) -> [f32; 3] {
    let BufferLight::Spot {
        at,
        points_at,
        specular_exponent,
        limiting_cone_angle,
    } = *light
    else {
        return color;
    };
    let d = [
        points_at[0] - at[0],
        points_at[1] - at[1],
        points_at[2] - at[2],
    ];
    let d = normalized(d).unwrap_or(d);
    let minus_l_dot_s = -dot(l, d);
    if minus_l_dot_s <= 0.0 {
        return [0.0; 3];
    }
    if let Some(angle) = limiting_cone_angle
        && minus_l_dot_s < libm::cosf(angle.to_radians())
    {
        return [0.0; 3];
    }
    let f = libm::powf(minus_l_dot_s, specular_exponent);
    color.map(|c| (c * f).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane whose alpha is a ramp rising to the right.
    fn ramp() -> Plane {
        let mut plane = Plane::clear(5, 5);
        for y in 0..5 {
            for x in 0..5 {
                let a = x as f32 / 4.0;
                plane.px[y * 5 + x] = [0.0, 0.0, 0.0, a];
            }
        }
        plane
    }

    #[test]
    fn a_flat_surface_under_a_light_overhead_is_lit_by_its_constant() {
        let flat = Plane::filled(4, 4, [0.0, 0.0, 0.0, 1.0]);
        let lit = light(
            &flat,
            5.0,
            Reflection::Diffuse { constant: 0.5 },
            [1.0, 1.0, 1.0],
            BufferLight::Distant {
                azimuth: 0.0,
                elevation: 90.0,
            },
            FilterSpace::Srgb,
        );
        for p in &lit.px {
            assert!((p[0] - 0.5).abs() < 1e-5 && p[3] == 1.0, "{p:?}");
        }
    }

    #[test]
    fn a_slope_facing_the_light_is_brighter_than_one_facing_away() {
        // A ramp rising to the right faces left: a light from the left (azimuth 180) lights
        // it more than one from the right.
        let from = |azimuth: f32| {
            light(
                &ramp(),
                10.0,
                Reflection::Diffuse { constant: 1.0 },
                [1.0, 1.0, 1.0],
                BufferLight::Distant {
                    azimuth,
                    elevation: 30.0,
                },
                FilterSpace::Srgb,
            )
            .px[12][0]
        };
        assert!(from(180.0) > from(0.0), "{} {}", from(180.0), from(0.0));
    }

    #[test]
    fn a_specular_result_is_its_straight_colour_at_its_brightest_channel() {
        let flat = Plane::filled(3, 3, [0.0, 0.0, 0.0, 1.0]);
        let lit = light(
            &flat,
            1.0,
            Reflection::Specular {
                constant: 0.5,
                exponent: 1.0,
            },
            [1.0, 0.5, 0.0],
            BufferLight::Distant {
                azimuth: 0.0,
                elevation: 90.0,
            },
            FilterSpace::Srgb,
        );
        // Straight under the light: red 0.75, green half of it, the alpha red's.
        let p = Plane::straight(lit.px[4]);
        assert!((p[3] - 0.75).abs() < 1e-5, "{p:?}");
        assert!(
            (p[0] - 0.75).abs() < 1e-5 && (p[1] - 0.375).abs() < 1e-5,
            "{p:?}"
        );
    }

    /// The specular alpha of a flat surface 75 units below a point light, `offset`
    /// units across from the point under it, as `light` draws it in `space`.
    fn flat_specular(offset: f32, exponent: f32, space: FilterSpace) -> f32 {
        let flat = Plane::filled(3, 3, [0.0, 0.0, 0.0, 1.0]);
        let lit = light(
            &flat,
            5.0,
            Reflection::Specular {
                constant: 1.0,
                exponent,
            },
            [1.0, 0.0, 0.0],
            BufferLight::Point {
                at: [1.0 + offset, 1.0, 80.0],
            },
            space,
        );
        lit.px[4][3]
    }

    #[test]
    fn specular_light_falls_off_as_powerpoint_draws_it() {
        // PowerPoint 16.114, sRGB, exponent 20, a light 75 units up: 32.2 units across
        // (theta 23.2 degrees) the alpha read 0.81, 47.3 units 0.46, 77.3 units 0.13;
        // the specification's cos(theta/2)^20 gives 0.66, 0.45 and 0.19.
        for (offset, read) in [(32.2, 0.808), (47.3, 0.455), (77.3, 0.125)] {
            let a = flat_specular(offset, 20.0, FilterSpace::Srgb);
            assert!((a - read).abs() < 0.02, "{offset}: {a} against {read}");
        }
        // Read saturated 23 units across.
        assert_eq!(flat_specular(23.0, 20.0, FilterSpace::Srgb), 1.0);
    }

    #[test]
    fn a_linear_specular_alpha_is_its_brightest_channel_in_srgb() {
        // Read 47.3 units across in linearRGB: 0.70, the sRGB of the linear term's 0.45.
        let a = flat_specular(47.3, 20.0, FilterSpace::LinearRgb);
        assert!((a - 0.702).abs() < 0.02, "{a}");
    }

    #[test]
    fn a_height_is_read_at_8_bit_levels() {
        // Alphas 0.5, 0.5015 and 0.503 are all level 128 of 255: the surface is flat, and a
        // light overhead lights it by its constant however steep the scale.
        let mut plane = Plane::clear(3, 3);
        for y in 0..3 {
            for x in 0..3 {
                plane.px[y * 3 + x] = [0.0, 0.0, 0.0, 0.5 + 0.0015 * x as f32];
            }
        }
        let lit = light(
            &plane,
            1000.0,
            Reflection::Diffuse { constant: 1.0 },
            [1.0, 1.0, 1.0],
            BufferLight::Distant {
                azimuth: 0.0,
                elevation: 90.0,
            },
            FilterSpace::Srgb,
        );
        assert!((lit.px[4][0] - 1.0).abs() < 1e-6, "{:?}", lit.px[4]);
    }

    #[test]
    fn a_spot_light_is_black_outside_its_cone() {
        let flat = Plane::filled(9, 9, [0.0, 0.0, 0.0, 1.0]);
        let lit = light(
            &flat,
            1.0,
            Reflection::Diffuse { constant: 1.0 },
            [1.0, 1.0, 1.0],
            BufferLight::Spot {
                at: [4.0, 4.0, 3.0],
                points_at: [4.0, 4.0, 0.0],
                specular_exponent: 1.0,
                limiting_cone_angle: Some(20.0),
            },
            FilterSpace::Srgb,
        );
        assert!(lit.px[4 * 9 + 4][0] > 0.5);
        assert_eq!(lit.px[0][0], 0.0);
    }
}
