//! The primitives that move, combine and reshape images: offset,
//! composite, blend, merge and morphology, on premultiplied channels as
//! Filter Effects 1 and Compositing 1 state them.

use slideglance_draw::{BlendMode, CompositeOp, MorphologyOp};

use super::plane::Plane;

/// `plane` moved by whole pixels; what moves in from past the edge is
/// transparent.
pub(crate) fn offset(plane: &Plane, dx: isize, dy: isize) -> Plane {
    let mut out = Plane::clear(plane.width, plane.height);
    let (w, h) = (plane.width as isize, plane.height as isize);
    for y in 0..h {
        let sy = y - dy;
        if sy < 0 || sy >= h {
            continue;
        }
        for x in 0..w {
            let sx = x - dx;
            if sx < 0 || sx >= w {
                continue;
            }
            out.px[(y * w + x) as usize] = plane.px[(sy * w + sx) as usize];
        }
    }
    out
}

/// `a` combined with `b` by `op`.
pub(crate) fn composite(a: &Plane, b: &Plane, op: CompositeOp) -> Plane {
    let px = a
        .px
        .iter()
        .zip(&b.px)
        .map(|(a, b)| {
            let (aa, ab) = (a[3], b[3]);
            let mix = |fa: f32, fb: f32| -> [f32; 4] {
                [
                    a[0] * fa + b[0] * fb,
                    a[1] * fa + b[1] * fb,
                    a[2] * fa + b[2] * fb,
                    a[3] * fa + b[3] * fb,
                ]
            };
            match op {
                CompositeOp::Over => mix(1.0, 1.0 - aa),
                CompositeOp::In => mix(ab, 0.0),
                CompositeOp::Out => mix(1.0 - ab, 0.0),
                CompositeOp::Atop => mix(ab, 1.0 - aa),
                CompositeOp::Xor => mix(1.0 - ab, 1.0 - aa),
                CompositeOp::Arithmetic { k1, k2, k3, k4 } => {
                    let (k1, k2, k3, k4) = (k1 as f32, k2 as f32, k3 as f32, k4 as f32);
                    let f =
                        |i: usize| (k1 * a[i] * b[i] + k2 * a[i] + k3 * b[i] + k4).clamp(0.0, 1.0);
                    let alpha = f(3);
                    [f(0).min(alpha), f(1).min(alpha), f(2).min(alpha), alpha]
                }
            }
        })
        .collect();
    Plane {
        width: a.width,
        height: a.height,
        px,
    }
}

/// `top` blended over `bottom` by `mode`.
pub(crate) fn blend(top: &Plane, bottom: &Plane, mode: BlendMode) -> Plane {
    let px = top
        .px
        .iter()
        .zip(&bottom.px)
        .map(|(s, b)| {
            let (as_, ab) = (s[3], b[3]);
            let channel = |i: usize| -> f32 {
                let (cs, cb) = (s[i], b[i]);
                match mode {
                    BlendMode::Normal => cs + cb * (1.0 - as_),
                    BlendMode::Multiply => cs * cb + cs * (1.0 - ab) + cb * (1.0 - as_),
                    BlendMode::Screen => cs + cb - cs * cb,
                    BlendMode::Darken => {
                        (cs * ab).min(cb * as_) + cs * (1.0 - ab) + cb * (1.0 - as_)
                    }
                    BlendMode::Lighten => {
                        (cs * ab).max(cb * as_) + cs * (1.0 - ab) + cb * (1.0 - as_)
                    }
                }
            };
            let alpha = as_ + ab - as_ * ab;
            [
                channel(0).clamp(0.0, alpha),
                channel(1).clamp(0.0, alpha),
                channel(2).clamp(0.0, alpha),
                alpha,
            ]
        })
        .collect();
    Plane {
        width: top.width,
        height: top.height,
        px,
    }
}

/// `layers` drawn one over another, the first at the bottom.
pub(crate) fn merge(width: usize, height: usize, layers: &[&Plane]) -> Plane {
    let mut out = Plane::clear(width, height);
    for layer in layers {
        out = composite(layer, &out, CompositeOp::Over);
    }
    out
}

/// `plane` grown or shrunk by `rx` and `ry` pixels: each channel the
/// largest or smallest within the window, pixels past the edge transparent.
pub(crate) fn morphology(plane: &Plane, op: MorphologyOp, rx: usize, ry: usize) -> Plane {
    let pick = |a: f32, b: f32| match op {
        MorphologyOp::Erode => a.min(b),
        MorphologyOp::Dilate => a.max(b),
    };
    let (w, h) = (plane.width, plane.height);
    let window = |line: &[[f32; 4]], r: usize| -> Vec<[f32; 4]> {
        let n = line.len();
        (0..n)
            .map(|i| {
                let mut acc = line[i];
                for k in 1..=r {
                    let before = i.checked_sub(k).map_or([0.0; 4], |j| line[j]);
                    let after = line.get(i + k).copied().unwrap_or([0.0; 4]);
                    for c in 0..4 {
                        acc[c] = pick(pick(acc[c], before[c]), after[c]);
                    }
                }
                acc
            })
            .collect()
    };
    let mut out = plane.clone();
    if rx > 0 {
        for y in 0..h {
            let row = window(&out.px[y * w..(y + 1) * w], rx);
            out.px[y * w..(y + 1) * w].copy_from_slice(&row);
        }
    }
    if ry > 0 {
        for x in 0..w {
            let column: Vec<[f32; 4]> = (0..h).map(|y| out.px[y * w + x]).collect();
            for (y, p) in window(&column, ry).into_iter().enumerate() {
                out.px[y * w + x] = p;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(p: [f32; 4]) -> Plane {
        Plane::filled(1, 1, p)
    }

    #[test]
    fn composite_operators_follow_porter_duff() {
        let red = one([0.5, 0.0, 0.0, 0.5]);
        let blue = one([0.0, 0.0, 1.0, 1.0]);
        assert_eq!(
            composite(&red, &blue, CompositeOp::Over).px[0],
            [0.5, 0.0, 0.5, 1.0]
        );
        assert_eq!(
            composite(&red, &blue, CompositeOp::In).px[0],
            [0.5, 0.0, 0.0, 0.5]
        );
        assert_eq!(composite(&red, &blue, CompositeOp::Out).px[0], [0.0; 4]);
        let sum = CompositeOp::Arithmetic {
            k1: 0.0,
            k2: 1.0,
            k3: 1.0,
            k4: 0.0,
        };
        assert_eq!(composite(&red, &blue, sum).px[0], [0.5, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_merge_draws_the_last_input_on_top() {
        let red = one([1.0, 0.0, 0.0, 1.0]);
        let blue = one([0.0, 0.0, 1.0, 1.0]);
        assert_eq!(merge(1, 1, &[&red, &blue]).px[0], [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_multiply_of_white_keeps_the_other_colour() {
        let white = one([1.0; 4]);
        let grey = one([0.5, 0.5, 0.5, 1.0]);
        assert_eq!(
            blend(&white, &grey, BlendMode::Multiply).px[0],
            [0.5, 0.5, 0.5, 1.0]
        );
        assert_eq!(
            blend(&white, &grey, BlendMode::Darken).px[0],
            [0.5, 0.5, 0.5, 1.0]
        );
    }

    #[test]
    fn a_dilate_grows_a_dot_into_its_window_and_an_erode_removes_it() {
        let mut plane = Plane::clear(5, 5);
        plane.px[12] = [1.0; 4];
        let grown = morphology(&plane, MorphologyOp::Dilate, 1, 1);
        assert_eq!(grown.px.iter().filter(|p| p[3] > 0.0).count(), 9);
        let shrunk = morphology(&plane, MorphologyOp::Erode, 1, 0);
        assert!(shrunk.px.iter().all(|p| p[3] == 0.0));
    }

    #[test]
    fn an_offset_moves_by_whole_pixels_and_clears_behind() {
        let mut plane = Plane::clear(3, 1);
        plane.px[0] = [1.0; 4];
        let moved = offset(&plane, 2, 0);
        assert_eq!(moved.px[2], [1.0; 4]);
        assert_eq!(moved.px[0], [0.0; 4]);
    }
}
