//! The primitives that recolour: a colour matrix and a function per
//! channel, each reading straight colours and writing premultiplied ones,
//! as Filter Effects 1 states for `feColorMatrix` and
//! `feComponentTransfer`.

use slideglance_draw::{ColorMatrix, Transfer};

use super::parallel;
use super::plane::Plane;

/// The 4 by 5 matrix `matrix` stands for, rows R, G, B, A.
fn rows(matrix: &ColorMatrix) -> [f32; 20] {
    match matrix {
        ColorMatrix::Matrix(values) => values.map(|v| v as f32),
        ColorMatrix::Saturate(s) => {
            let s = *s as f32;
            [
                0.213 + 0.787 * s,
                0.715 - 0.715 * s,
                0.072 - 0.072 * s,
                0.0,
                0.0,
                0.213 - 0.213 * s,
                0.715 + 0.285 * s,
                0.072 - 0.072 * s,
                0.0,
                0.0,
                0.213 - 0.213 * s,
                0.715 - 0.715 * s,
                0.072 + 0.928 * s,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
            ]
        }
        ColorMatrix::HueRotate(degrees) => {
            let radians = degrees.to_radians();
            let (cos, sin) = (libm::cos(radians) as f32, libm::sin(radians) as f32);
            [
                0.213 + cos * 0.787 - sin * 0.213,
                0.715 - cos * 0.715 - sin * 0.715,
                0.072 - cos * 0.072 + sin * 0.928,
                0.0,
                0.0,
                0.213 - cos * 0.213 + sin * 0.143,
                0.715 + cos * 0.285 + sin * 0.140,
                0.072 - cos * 0.072 - sin * 0.283,
                0.0,
                0.0,
                0.213 - cos * 0.213 - sin * 0.787,
                0.715 - cos * 0.715 + sin * 0.715,
                0.072 + cos * 0.928 + sin * 0.072,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
            ]
        }
        ColorMatrix::LuminanceToAlpha => [
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2125,
            0.7154, 0.0721, 0.0, 0.0,
        ],
    }
}

/// `plane` through `matrix` on the spans `spans` gives for each row of tiles;
/// past them a pixel is any finite value.
pub(crate) fn color_matrix(
    plane: &Plane,
    matrix: &ColorMatrix,
    spans: &[Vec<(usize, usize)>],
) -> Plane {
    let m = rows(matrix);
    let px = parallel::generate_in(plane.px.len(), plane.width, spans, |i| {
        let p = &plane.px[i];
        let s = Plane::straight(*p);
        let row = |r: usize| {
            m[r * 5] * s[0]
                + m[r * 5 + 1] * s[1]
                + m[r * 5 + 2] * s[2]
                + m[r * 5 + 3] * s[3]
                + m[r * 5 + 4]
        };
        Plane::premultiplied([row(0), row(1), row(2), row(3)])
    });
    Plane {
        width: plane.width,
        height: plane.height,
        px,
    }
}

/// `plane` with each channel through its function, on the spans `spans` gives for
/// each row of tiles; past them a pixel is any finite value.
pub(crate) fn component_transfer(
    plane: &Plane,
    functions: [&Transfer; 4],
    spans: &[Vec<(usize, usize)>],
) -> Plane {
    let px = parallel::generate_in(plane.px.len(), plane.width, spans, |i| {
        let p = &plane.px[i];
        let s = Plane::straight(*p);
        let mut out = [0.0; 4];
        for (c, f) in functions.iter().enumerate() {
            out[c] = apply(f, s[c]);
        }
        Plane::premultiplied(out)
    });
    Plane {
        width: plane.width,
        height: plane.height,
        px,
    }
}

/// `f` of the channel value `c`, from 0 to 1.
pub(crate) fn apply(f: &Transfer, c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    match f {
        Transfer::Identity => c,
        Transfer::Table(values) => {
            let n = values.len() - 1;
            if n == 0 {
                return values[0] as f32;
            }
            let at = c * n as f32;
            // Within 0..=n by the clamp above, so the cast is exact.
            let k = (at.floor() as usize).min(n - 1);
            let (v0, v1) = (values[k] as f32, values[k + 1] as f32);
            v0 + (at - k as f32) * (v1 - v0)
        }
        Transfer::Discrete(values) => {
            let n = values.len();
            let k = ((c * n as f32).floor() as usize).min(n - 1);
            values[k] as f32
        }
        Transfer::Linear { slope, intercept } => (*slope as f32) * c + *intercept as f32,
        Transfer::Gamma {
            amplitude,
            exponent,
            offset,
        } => (*amplitude as f32) * libm::powf(c, *exponent as f32) + *offset as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::super::roi::Roi;
    use super::*;

    fn whole(plane: &Plane) -> Vec<Vec<(usize, usize)>> {
        Roi::all(plane.width, plane.height).spans()
    }

    #[test]
    fn a_saturate_of_zero_greys_by_luminance() {
        let red = Plane::filled(1, 1, [1.0, 0.0, 0.0, 1.0]);
        let grey = color_matrix(&red, &ColorMatrix::Saturate(0.0), &whole(&red));
        let [r, g, b, a] = grey.px[0];
        assert!((r - 0.213).abs() < 1e-6 && (g - 0.213).abs() < 1e-6 && (b - 0.213).abs() < 1e-6);
        assert_eq!(a, 1.0);
    }

    #[test]
    fn a_hue_turn_of_a_full_circle_changes_nothing() {
        let colour = Plane::filled(1, 1, [0.2, 0.4, 0.6, 1.0]);
        let turned = color_matrix(&colour, &ColorMatrix::HueRotate(360.0), &whole(&colour));
        for (a, b) in turned.px[0].iter().zip(colour.px[0]) {
            assert!((a - b).abs() < 1e-3);
        }
    }

    #[test]
    fn channel_functions_follow_their_definitions() {
        let table = Transfer::Table(vec![0.0, 1.0, 0.0]);
        assert!((apply(&table, 0.25) - 0.5).abs() < 1e-6);
        assert_eq!(apply(&table, 1.0), 0.0);
        let steps = Transfer::Discrete(vec![0.2, 0.8]);
        assert_eq!(apply(&steps, 0.49), 0.2);
        assert_eq!(apply(&steps, 0.5), 0.8);
        let gamma = Transfer::Gamma {
            amplitude: 1.0,
            exponent: 2.0,
            offset: 0.0,
        };
        assert!((apply(&gamma, 0.5) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn colours_are_read_straight_and_written_premultiplied() {
        // Half-transparent white, inverted by a linear function, is
        // half-transparent black.
        let white = Plane::filled(1, 1, [0.5, 0.5, 0.5, 0.5]);
        let invert = Transfer::Linear {
            slope: -1.0,
            intercept: 1.0,
        };
        let out = component_transfer(
            &white,
            [&invert, &invert, &invert, &Transfer::Identity],
            &whole(&white),
        );
        assert_eq!(out.px[0], [0.0, 0.0, 0.0, 0.5]);
    }
}
