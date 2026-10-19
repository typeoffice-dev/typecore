//! The Gaussian blur, as Filter Effects 1 states it for `feGaussianBlur`.
//!
//! Under [`FilterKind::Effect`] a deviation of 2 pixels or more is
//! approximated by three box blurs of the width the specification gives;
//! a smaller one is a Gaussian kernel three deviations wide on each side.
//! Under [`FilterKind::SvgPicture`] a deviation up to [`KERNEL_MAX_DEV`] is
//! such a kernel, and a larger one three box blurs whose widths make the
//! stated deviation (P. Kovesi's construction), so a pass costs the same
//! however large the deviation an untrusted picture states. A kernel
//! reaches no further than the line it blurs.
//! Pixels past the plane are transparent black. The two axes are blurred
//! one after the other.

use slideglance_draw::FilterKind;

use super::plane::Plane;

/// The largest deviation, in pixels, an SVG picture's blur draws by a
/// Gaussian kernel: PowerPoint 16.114 blurred by a Gaussian at 56.25 px
/// (`testing/powerpoint-probes/frames-and-pictures`, deck `svg`), and a
/// kernel of 64 px weighs 385 pixels for each one.
pub(crate) const KERNEL_MAX_DEV: f64 = 64.0;

/// `plane` blurred by `dev_x` and `dev_y` pixels as `shape` says; an axis of
/// no deviation is left as it is.
pub(crate) fn blur(plane: &Plane, dev_x: f64, dev_y: f64, shape: FilterKind) -> Plane {
    let mut out = plane.clone();
    let mut line = Vec::new();
    let mut scratch = Vec::new();
    if dev_x > 0.0 {
        let passes = passes(dev_x, shape, out.width);
        for y in 0..out.height {
            line.clear();
            line.extend_from_slice(&out.px[y * out.width..(y + 1) * out.width]);
            run(&mut line, &mut scratch, &passes);
            out.px[y * out.width..(y + 1) * out.width].copy_from_slice(&line);
        }
    }
    if dev_y > 0.0 {
        let passes = passes(dev_y, shape, out.height);
        for x in 0..out.width {
            line.clear();
            line.extend((0..out.height).map(|y| out.px[y * out.width + x]));
            run(&mut line, &mut scratch, &passes);
            for (y, p) in line.iter().enumerate() {
                out.px[y * out.width + x] = *p;
            }
        }
    }
    out
}

/// One pass along a line.
#[derive(Clone, Debug, PartialEq)]
enum Pass {
    /// The mean of the pixels from `left` before to `right` after.
    Box { left: usize, right: usize },
    /// A weighted sum of the pixels within `weights.len() - 1` on each
    /// side, `weights[k]` for a pixel `k` away.
    Kernel { weights: Vec<f32> },
}

/// The passes of a blur of deviation `dev` pixels along lines of `len`.
fn passes(dev: f64, shape: FilterKind, len: usize) -> Vec<Pass> {
    if dev > KERNEL_MAX_DEV && shape == FilterKind::SvgPicture {
        exact_boxes(dev)
    } else if dev >= 2.0 && shape == FilterKind::Effect {
        // d = floor(s * 3 * sqrt(2 * pi) / 4 + 0.5).
        const SQRT_TAU: f64 = 2.506_628_274_631_000_2;
        let d = (dev * 3.0 * SQRT_TAU / 4.0 + 0.5).floor().max(1.0);
        // A deviation past any plane's side blurs no further: the box is
        // as wide as a line can be.
        let d = d.min(f64::from(u16::MAX)) as usize;
        if d % 2 == 1 {
            let half = d / 2;
            vec![
                Pass::Box {
                    left: half,
                    right: half,
                };
                3
            ]
        } else {
            let half = d / 2;
            vec![
                Pass::Box {
                    left: half,
                    right: half - 1,
                },
                Pass::Box {
                    left: half - 1,
                    right: half,
                },
                Pass::Box {
                    left: half,
                    right: half,
                },
            ]
        }
    } else {
        // Within the line: a pixel farther than the line is long weighs nothing in it.
        let radius = ((dev * 3.0).ceil() as usize).min(len.max(1));
        let two_var = 2.0 * dev * dev;
        let raw: Vec<f64> = (0..=radius)
            .map(|k| libm::exp(-((k * k) as f64) / two_var))
            .collect();
        let total = raw[0] + 2.0 * raw[1..].iter().sum::<f64>();
        vec![Pass::Kernel {
            weights: raw.iter().map(|w| (w / total) as f32).collect(),
        }]
    }
}

/// Three centred boxes of odd widths `w` and `w + 2`, as many of the narrower
/// as makes their variance, `(width^2 - 1) / 12` a box, `dev` squared.
fn exact_boxes(dev: f64) -> Vec<Pass> {
    let variance = dev * dev;
    let mut narrow = (4.0 * variance + 1.0).sqrt().floor();
    if narrow % 2.0 == 0.0 {
        narrow -= 1.0;
    }
    let narrow = narrow.max(1.0);
    let count = ((12.0 * variance - 3.0 * narrow * narrow - 12.0 * narrow - 9.0)
        / (-4.0 * narrow - 4.0))
        .round()
        .clamp(0.0, 3.0) as usize;
    // As the specification's boxes: past any plane's side a box blurs no further.
    let half = |w: f64| ((w - 1.0) / 2.0).min(f64::from(u16::MAX)) as usize;
    (0..3)
        .map(|i| {
            let h = half(if i < count { narrow } else { narrow + 2.0 });
            Pass::Box { left: h, right: h }
        })
        .collect()
}

fn run(line: &mut Vec<[f32; 4]>, scratch: &mut Vec<[f32; 4]>, passes: &[Pass]) {
    for pass in passes {
        scratch.clear();
        scratch.resize(line.len(), [0.0; 4]);
        match pass {
            Pass::Box { left, right } => box_pass(line, scratch, *left, *right),
            Pass::Kernel { weights } => kernel_pass(line, scratch, weights),
        }
        std::mem::swap(line, scratch);
    }
}

/// A running sum over the window, divided by the box's width.
fn box_pass(src: &[[f32; 4]], dst: &mut [[f32; 4]], left: usize, right: usize) {
    let n = src.len();
    let width = (left + right + 1) as f32;
    let mut sum = [0.0f32; 4];
    // The window of pixel 0: from -left to right.
    for p in src.iter().take((right + 1).min(n)) {
        for c in 0..4 {
            sum[c] += p[c];
        }
    }
    for i in 0..n {
        for c in 0..4 {
            dst[i][c] = sum[c] / width;
        }
        // Slide: pixel i - left leaves, pixel i + right + 1 enters.
        if i >= left {
            let leaving = src[i - left];
            for c in 0..4 {
                sum[c] -= leaving[c];
            }
        }
        if let Some(entering) = src.get(i + right + 1) {
            for c in 0..4 {
                sum[c] += entering[c];
            }
        }
    }
}

fn kernel_pass(src: &[[f32; 4]], dst: &mut [[f32; 4]], weights: &[f32]) {
    let n = src.len() as isize;
    let radius = weights.len() as isize - 1;
    for i in 0..n {
        let mut acc = [0.0f32; 4];
        // Only the pixels of the line: past it is transparent black.
        for j in (i - radius).max(0)..=(i + radius).min(n - 1) {
            let w = weights[(j - i).unsigned_abs()];
            let p = src[j as usize];
            for c in 0..4 {
                acc[c] += p[c] * w;
            }
        }
        dst[i as usize] = acc;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn the_box_width_is_the_specifications() {
        // s = 2: d = floor(2 * 1.88 + 0.5) = 4, even: two offset boxes of 4
        // and one centred box of 5.
        assert_eq!(
            passes(2.0, FilterKind::Effect, 100),
            vec![
                Pass::Box { left: 2, right: 1 },
                Pass::Box { left: 1, right: 2 },
                Pass::Box { left: 2, right: 2 },
            ]
        );
        // s = 3: d = floor(5.64 + 0.5) = 6. s = 2.5: d = floor(4.7 + 0.5) = 5, odd.
        assert_eq!(
            passes(2.5, FilterKind::Effect, 100),
            vec![Pass::Box { left: 2, right: 2 }; 3]
        );
    }

    #[test]
    fn an_exact_blur_is_a_gaussian_kernel_at_any_deviation() {
        // 56.25 px, a 6 unit blur at 300 dpi: a kernel 169 pixels to each side, where the
        // specification's boxes are three of 106 (53.0 px).
        let Pass::Kernel { weights } = &passes(56.25, FilterKind::SvgPicture, 2000)[0] else {
            panic!("a kernel");
        };
        assert_eq!(weights.len(), 170);
        assert_eq!(
            passes(56.25, FilterKind::Effect, 2000)[2],
            Pass::Box {
                left: 53,
                right: 53
            }
        );
    }

    #[test]
    fn a_huge_deviation_blurs_in_bounded_time() {
        // An untrusted picture may state any deviation: past KERNEL_MAX_DEV it is three
        // boxes of the stated deviation, and a kernel never reaches past its line.
        let passes_huge = passes(1.0e7, FilterKind::SvgPicture, 2000);
        assert!(
            matches!(passes_huge[0], Pass::Box { .. }),
            "{passes_huge:?}"
        );
        let Pass::Kernel { weights } = &passes(60.0, FilterKind::SvgPicture, 50)[0] else {
            panic!("a kernel");
        };
        assert_eq!(weights.len(), 51);
        let mut plane = Plane::clear(2000, 2);
        plane.px[1000] = [1.0; 4];
        let start = Instant::now();
        let out = blur(&plane, 1.0e7, 1.0e7, FilterKind::SvgPicture);
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        assert!(out.px.iter().all(|p| p[3].is_finite()));
        // Three boxes of the stated deviation spread the dot over the line.
        assert!(out.px[0][3] > 0.0);
    }

    #[test]
    fn exact_boxes_make_the_stated_deviation() {
        for dev in [65.0, 100.0, 1000.0] {
            let variance: f64 = exact_boxes(dev)
                .iter()
                .map(|p| match p {
                    Pass::Box { left, right } => {
                        let w = (left + right + 1) as f64;
                        (w * w - 1.0) / 12.0
                    }
                    Pass::Kernel { .. } => unreachable!("boxes only"),
                })
                .sum();
            assert!(
                (variance.sqrt() - dev).abs() < 0.01 * dev,
                "{dev}: {}",
                variance.sqrt()
            );
        }
    }

    #[test]
    fn a_blur_keeps_the_total_and_spreads_it() {
        let mut plane = Plane::clear(21, 1);
        plane.px[10] = [1.0; 4];
        for dev in [0.8, 3.0] {
            let out = blur(&plane, dev, 0.0, FilterKind::Effect);
            let total: f32 = out.px.iter().map(|p| p[3]).sum();
            assert!((total - 1.0).abs() < 1e-4, "{dev}: {total}");
            assert!(out.px[10][3] < 1.0 && out.px[9][3] > 0.0);
            // Symmetric about the source pixel.
            assert!((out.px[8][3] - out.px[12][3]).abs() < 1e-6);
        }
    }
}
