//! Lighting as Filter Effects 1 states `feDiffuseLighting` and `feSpecularLighting`: the
//! input's alpha a height map, its normals from the Sobel kernels the specification gives
//! for interior, edge and corner pixels, ported from resvg's `filter/lighting.rs`
//! (Apache-2.0 OR MIT). Lengths are the buffer's pixels: a light's position comes mapped
//! into the buffer.

use super::plane::Plane;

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

/// `input`'s alpha lit by `light` of colour `color` (straight, in the primitive's colour
/// space), premultiplied: a diffuse result is opaque, a specular one takes its brightest
/// channel as its alpha. An input under 3 by 3 pixels lights nothing.
pub(crate) fn light(
    input: &Plane,
    surface_scale: f32,
    reflection: Reflection,
    color: [f32; 3],
    light: BufferLight,
) -> Plane {
    let (w, h) = (input.width, input.height);
    let mut out = Plane::clear(w, h);
    if w < 3 || h < 3 {
        return out;
    }
    let alpha = |x: usize, y: usize| input.px[y * w + x][3];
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
                Reflection::Specular { .. } => [c[0], c[1], c[2], c[0].max(c[1]).max(c[2])],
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
            let k = if exponent == 1.0 {
                n_dot_h
            } else {
                libm::powf(n_dot_h, exponent)
            };
            constant * k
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
            )
            .px[12][0]
        };
        assert!(from(180.0) > from(0.0), "{} {}", from(180.0), from(0.0));
    }

    #[test]
    fn a_specular_result_takes_its_brightest_channel_as_alpha() {
        let flat = Plane::filled(3, 3, [0.0, 0.0, 0.0, 1.0]);
        let lit = light(
            &flat,
            1.0,
            Reflection::Specular {
                constant: 1.0,
                exponent: 1.0,
            },
            [1.0, 0.5, 0.0],
            BufferLight::Distant {
                azimuth: 0.0,
                elevation: 90.0,
            },
        );
        let p = lit.px[4];
        assert!((p[3] - p[0]).abs() < 1e-6 && p[1] < p[0], "{p:?}");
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
        );
        assert!(lit.px[4 * 9 + 4][0] > 0.5);
        assert_eq!(lit.px[0][0], 0.0);
    }
}
