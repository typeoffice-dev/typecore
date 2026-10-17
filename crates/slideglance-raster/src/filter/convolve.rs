//! A convolution as Filter Effects 1 states `feConvolveMatrix`, in the buffer's pixels,
//! ported from resvg's `filter/convolve_matrix.rs` (Apache-2.0 OR MIT): the kernel turned
//! half way, the sum divided and biased, colour convolved premultiplied unless alpha is
//! preserved.

use slideglance_draw::ConvolveEdge;

use super::plane::Plane;

/// The kernel and how it is applied.
pub(crate) struct Kernel<'k> {
    pub(crate) order_x: usize,
    pub(crate) order_y: usize,
    pub(crate) values: &'k [f64],
    pub(crate) divisor: f32,
    pub(crate) bias: f32,
    pub(crate) target_x: usize,
    pub(crate) target_y: usize,
    pub(crate) edge: ConvolveEdge,
    pub(crate) preserve_alpha: bool,
}

/// `plane` convolved with `kernel`, premultiplied.
pub(crate) fn convolve(plane: &Plane, kernel: &Kernel<'_>) -> Plane {
    let (w, h) = (plane.width, plane.height);
    let source: Vec<[f32; 4]> = if kernel.preserve_alpha {
        plane.px.iter().map(|p| Plane::straight(*p)).collect()
    } else {
        plane.px.clone()
    };
    let mut out = Plane::clear(w, h);
    if w == 0 || h == 0 {
        return out;
    }
    let (wi, hi) = (w as isize, h as isize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 4];
            for oy in 0..kernel.order_y {
                for ox in 0..kernel.order_x {
                    let mut tx = x as isize - kernel.target_x as isize + ox as isize;
                    let mut ty = y as isize - kernel.target_y as isize + oy as isize;
                    match kernel.edge {
                        ConvolveEdge::None => {
                            if tx < 0 || tx >= wi || ty < 0 || ty >= hi {
                                continue;
                            }
                        }
                        ConvolveEdge::Duplicate => {
                            tx = tx.clamp(0, wi - 1);
                            ty = ty.clamp(0, hi - 1);
                        }
                        ConvolveEdge::Wrap => {
                            tx = tx.rem_euclid(wi);
                            ty = ty.rem_euclid(hi);
                        }
                    }
                    let k = kernel.values
                        [(kernel.order_y - oy - 1) * kernel.order_x + (kernel.order_x - ox - 1)]
                        as f32;
                    // Kept within the plane by the edge mode above.
                    let p = source[ty as usize * w + tx as usize];
                    for c in 0..4 {
                        sum[c] += p[c] * k;
                    }
                }
            }
            let alpha = if kernel.preserve_alpha {
                plane.px[y * w + x][3]
            } else {
                sum[3] / kernel.divisor + kernel.bias
            }
            .clamp(0.0, 1.0);
            let colour = |c: f32| {
                let v = c / kernel.divisor + kernel.bias * alpha;
                if kernel.preserve_alpha {
                    v.clamp(0.0, 1.0) * alpha
                } else {
                    v.clamp(0.0, alpha)
                }
            };
            out.px[y * w + x] = [colour(sum[0]), colour(sum[1]), colour(sum[2]), alpha];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kernel(values: &[f64], edge: ConvolveEdge, preserve_alpha: bool) -> Kernel<'_> {
        Kernel {
            order_x: 3,
            order_y: 3,
            values,
            divisor: 1.0,
            bias: 0.0,
            target_x: 1,
            target_y: 1,
            edge,
            preserve_alpha,
        }
    }

    #[test]
    fn an_edge_kernel_clears_a_flat_area_and_marks_its_border() {
        let mut plane = Plane::clear(5, 5);
        for y in 1..4 {
            for x in 1..4 {
                plane.px[y * 5 + x] = [0.0, 0.0, 1.0, 1.0];
            }
        }
        let edges = [-1.0, -1.0, -1.0, -1.0, 8.0, -1.0, -1.0, -1.0, -1.0];
        let out = convolve(&plane, &kernel(&edges, ConvolveEdge::None, true));
        // The middle is flat: no colour, alpha kept.
        assert_eq!(out.px[12], [0.0, 0.0, 0.0, 1.0]);
        // A corner of the square differs from five of its neighbours.
        assert!(out.px[6][2] > 0.0);
    }

    #[test]
    fn the_kernel_is_turned_half_way() {
        // A kernel reading only its first entry reads the pixel down and right.
        let mut plane = Plane::clear(3, 3);
        plane.px[8] = [1.0; 4];
        let first = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let out = convolve(&plane, &kernel(&first, ConvolveEdge::None, false));
        assert_eq!(out.px[4], [1.0; 4]);
        assert_eq!(out.px[8], [0.0; 4]);
    }

    #[test]
    fn wrap_reads_the_other_edge() {
        let mut plane = Plane::clear(3, 1);
        plane.px[2] = [1.0; 4];
        let left = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
        let k = Kernel {
            order_y: 3,
            ..kernel(&left, ConvolveEdge::Wrap, false)
        };
        // Pixel 0 reads its left neighbour, which wraps to pixel 2.
        assert_eq!(convolve(&plane, &k).px[0], [1.0; 4]);
    }
}
