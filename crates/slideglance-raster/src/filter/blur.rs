//! The Gaussian blur, as Filter Effects 1 states it for `feGaussianBlur`.
//!
//! Under [`FilterKind::Effect`] a deviation of 2 pixels or more is
//! approximated by three box blurs of the width the specification gives;
//! a smaller one is a Gaussian kernel three deviations wide on each side.
//! Under [`FilterKind::SvgPicture`] a deviation up to [`KERNEL_MAX_DEV`] is
//! such a kernel, and a larger one R. Deriche's fourth-order recursive
//! Gaussian, within 0.04 levels of the kernel at any deviation, so a pass
//! costs the same however large the deviation an untrusted picture states.
//! PowerPoint 16.114 blurs an SVG picture by a Gaussian at every deviation:
//! edges blurred by 48, 75, 100, 150 and 200 raster pixels fit Gaussians of
//! 47.9, 74.8, 99.9, 149.0 and 200.1 pixels within 0.4 levels
//! (`testing/powerpoint-probes/frames-and-pictures`, deck `svg-blurs`). A
//! kernel reaches no further than the line it blurs.
//! Pixels past the plane are transparent black. The two axes are blurred
//! one after the other.

use slideglance_draw::FilterKind;

use super::parallel;
use super::plane::Plane;
use super::pool::{self, Kept};
use super::roi::TILE;

/// The largest deviation, in pixels, an SVG picture's blur draws by a
/// Gaussian kernel: PowerPoint 16.114 blurred by a Gaussian at 56.25 px
/// (`testing/powerpoint-probes/frames-and-pictures`, deck `svg`), and a
/// kernel of 64 px weighs 385 pixels for each one.
pub(crate) const KERNEL_MAX_DEV: f64 = 64.0;

/// `plane` blurred by `dev_x` and `dev_y` pixels as `shape` says; an axis of
/// no deviation is left as it is.
///
/// Each line is blurred on its own, so the lines are split among threads. Box
/// passes are slid down the columns in bands ([`box_columns`]); a kernel or the
/// recursive Gaussian blurs the columns as the rows of the plane transposed,
/// which reads memory in order. A line's arithmetic is the same whichever thread
/// runs it and however the plane is laid out, so the pixels are too. Every line
/// is blurred whole: a box's running sum carries its rounding along the line.
pub(crate) fn blur(plane: &Plane, dev_x: f64, dev_y: f64, shape: FilterKind) -> Plane {
    let along_x = (dev_x > 0.0).then(|| passes(dev_x, shape, plane.width));
    let along_y = (dev_y > 0.0).then(|| passes(dev_y, shape, plane.height));
    let (w, h) = (plane.width, plane.height);
    if boxes(along_x.as_deref()) && boxes(along_y.as_deref()) {
        return Plane {
            width: w,
            height: h,
            px: box_blur(&plane.px, w, h, along_x.as_deref(), along_y.as_deref()),
        };
    }
    let mut out = plane.clone();
    if let Some(passes) = &along_x {
        blur_rows(&mut out.px, out.width, passes);
    }
    if let Some(passes) = &along_y {
        let mut columns = parallel::transpose(&out.px, out.width, out.height);
        blur_rows(&mut columns, out.height, passes);
        out.px = parallel::transpose(&columns, out.height, out.width);
    }
    out
}

/// True when every pass is a box.
fn boxes(passes: Option<&[Pass]>) -> bool {
    passes
        .into_iter()
        .flatten()
        .all(|p| matches!(p, Pass::Box { .. }))
}

/// The farthest box `passes` carry a pixel to either side.
fn box_reach(passes: &[Pass]) -> usize {
    passes
        .iter()
        .map(|p| match p {
            Pass::Box { left, right } => (*left).max(*right),
            _ => 0,
        })
        .sum()
}

/// The alpha of a plane whose colour channels are all zero, `width` by `height`,
/// blurred as [`blur`] blurs the plane; `None` when a pass is not a box.
///
/// A channel is blurred on its own, so the alpha comes out as [`blur`] makes it,
/// and zero colour blurs to zero. A glow or a soft edge blurs its silhouette so,
/// at a quarter of the memory.
pub(crate) fn blur_alpha(
    alpha: &[f32],
    (width, height): (usize, usize),
    (dev_x, dev_y): (f64, f64),
    shape: FilterKind,
) -> Option<Vec<f32>> {
    let along_x = (dev_x > 0.0).then(|| passes(dev_x, shape, width));
    let along_y = (dev_y > 0.0).then(|| passes(dev_y, shape, height));
    if !boxes(along_x.as_deref()) || !boxes(along_y.as_deref()) {
        return None;
    }
    Some(box_blur(
        alpha,
        width,
        height,
        along_x.as_deref(),
        along_y.as_deref(),
    ))
}

/// `px`, `width` by `height`, run through box passes along its rows and then its
/// columns, each line by the arithmetic [`box_pass`] runs on it.
fn box_blur<L: Lanes>(
    src: &[L],
    width: usize,
    height: usize,
    along_x: Option<&[Pass]>,
    along_y: Option<&[Pass]>,
) -> Vec<L> {
    let mut out = pool::take(src.len());
    parallel::row_chunks(&mut out, width, |first, rows| {
        let (mut line, mut scratch) = (Vec::with_capacity(width), Vec::with_capacity(width));
        for (r, row) in rows.chunks_exact_mut(width).enumerate() {
            let y = first + r;
            let original = &src[y * width..(y + 1) * width];
            let Some(passes) = along_x else {
                row.copy_from_slice(original);
                continue;
            };
            line.clear();
            line.extend_from_slice(original);
            run_boxes(&mut line, &mut scratch, passes);
            row.copy_from_slice(&line);
        }
    });
    if let Some(passes) = along_y {
        let whole = vec![vec![(0, height)]; width.div_ceil(TILE)];
        box_columns(&mut out, width, height, passes, &whole);
    }
    out
}

/// `line` through box `passes`, `scratch` holding each pass's result.
fn run_boxes<L: Lanes>(line: &mut Vec<L>, scratch: &mut Vec<L>, passes: &[Pass]) {
    for pass in passes {
        if let Pass::Box { left, right } = *pass {
            scratch.clear();
            scratch.resize(line.len(), L::ZERO);
            box_pass(line, scratch, left, right);
            std::mem::swap(line, scratch);
        }
    }
}

/// A pixel's channels as a box blur sums them: each channel added, taken away
/// and divided on its own, in the same order whatever the number of channels.
trait Lanes: Kept + Sync {
    const ZERO: Self;
    fn add(&mut self, o: &Self);
    fn sub(&mut self, o: &Self);
    fn div(&self, by: f32) -> Self;
}

impl Lanes for [f32; 4] {
    const ZERO: Self = [0.0; 4];
    fn add(&mut self, o: &Self) {
        for c in 0..4 {
            self[c] += o[c];
        }
    }
    fn sub(&mut self, o: &Self) {
        for c in 0..4 {
            self[c] -= o[c];
        }
    }
    fn div(&self, by: f32) -> Self {
        self.map(|v| v / by)
    }
}

impl Lanes for f32 {
    const ZERO: Self = 0.0;
    fn add(&mut self, o: &Self) {
        *self += o;
    }
    fn sub(&mut self, o: &Self) {
        *self -= o;
    }
    fn div(&self, by: f32) -> Self {
        self / by
    }
}

/// Every column of `px`, `width` by `height`, run through box `passes` on the
/// rows `runs` names for each band.
///
/// The columns are taken in bands, each band's sums slid down its rows
/// together, so memory is read in order without transposing the plane. A
/// column's sums are added and divided in the order [`box_pass`] adds and
/// divides a line's, so the pixels are a line's blurred on its own. A run is
/// blurred from as far above and below as the passes reach, cut to the plane.
fn box_columns<L: Lanes>(
    px: &mut [L],
    width: usize,
    height: usize,
    passes: &[Pass],
    runs: &[Vec<(usize, usize)>],
) {
    parallel::down_bands(px, width, height, runs, box_reach(passes), |line, bw| {
        let mut scratch = vec![L::ZERO; line.len()];
        let mut sum = vec![L::ZERO; bw];
        for pass in passes {
            if let Pass::Box { left, right } = *pass {
                box_band(line, &mut scratch, &mut sum, bw, (left, right));
                std::mem::swap(line, &mut scratch);
            }
        }
    });
}

/// [`box_pass`] down each column of a band `bw` pixels wide, rows in order.
fn box_band<L: Lanes>(
    src: &[L],
    dst: &mut [L],
    sum: &mut [L],
    bw: usize,
    (left, right): (usize, usize),
) {
    let n = src.len() / bw;
    let width = (left + right + 1) as f32;
    sum.fill(L::ZERO);
    for row in src.chunks_exact(bw).take((right + 1).min(n)) {
        for (s, p) in sum.iter_mut().zip(row) {
            s.add(p);
        }
    }
    for i in 0..n {
        for (d, s) in dst[i * bw..(i + 1) * bw].iter_mut().zip(sum.iter()) {
            *d = s.div(width);
        }
        if i >= left {
            for (s, p) in sum
                .iter_mut()
                .zip(&src[(i - left) * bw..(i - left + 1) * bw])
            {
                s.sub(p);
            }
        }
        if i + right + 1 < n {
            for (s, p) in sum
                .iter_mut()
                .zip(&src[(i + right + 1) * bw..(i + right + 2) * bw])
            {
                s.add(p);
            }
        }
    }
}

/// Every row of `px`, `width` pixels each, run through `passes`.
fn blur_rows(px: &mut [[f32; 4]], width: usize, passes: &[Pass]) {
    parallel::row_chunks(px, width, |_, rows| {
        let mut line = Vec::with_capacity(width);
        let mut scratch = Vec::with_capacity(width);
        for row in rows.chunks_exact_mut(width) {
            line.clear();
            line.extend_from_slice(row);
            run(&mut line, &mut scratch, passes);
            row.copy_from_slice(&line);
        }
    });
}

/// One pass along a line.
#[derive(Clone, Debug, PartialEq)]
enum Pass {
    /// The mean of the pixels from `left` before to `right` after.
    Box { left: usize, right: usize },
    /// A weighted sum of the pixels within `weights.len() - 1` on each
    /// side, `weights[k]` for a pixel `k` away.
    Kernel { weights: Vec<f32> },
    /// A Gaussian of deviation `dev` pixels by Deriche's recursive filter.
    Recursive { dev: f64 },
}

/// The passes of a blur of deviation `dev` pixels along lines of `len`.
fn passes(dev: f64, shape: FilterKind, len: usize) -> Vec<Pass> {
    if dev > KERNEL_MAX_DEV && shape == FilterKind::SvgPicture {
        vec![Pass::Recursive { dev }]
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

/// Deriche's fourth-order fit of the Gaussian ("Recursively implementing the
/// Gaussian and its derivatives", 1993): for x of at least 0 in deviations,
/// `(a cos(w x) + b sin(w x)) e^(-c x)` summed over the two rows, as `(a, b, c, w)`.
const DERICHE: [(f64, f64, f64, f64); 2] = [
    (1.680, 3.735, 1.783, 0.6318),
    (-0.6803, -0.2598, 1.723, 1.997),
];

/// A complex number as the recursion needs it.
#[derive(Clone, Copy)]
struct Complex(f64, f64);

impl Complex {
    fn mul(self, o: Self) -> Self {
        Self(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }

    fn add(self, o: Self) -> Self {
        Self(self.0 + o.0, self.1 + o.1)
    }

    fn scale(self, k: f64) -> Self {
        Self(self.0 * k, self.1 * k)
    }
}

/// `src` blurred by a Gaussian of `dev` pixels into `dst`: each row of
/// [`DERICHE`] is the real part of a complex first-order recursion
/// `s = alpha x + z s` run forward (the centre and the pixels before it) and
/// backward (the pixels after it), divided by the filter's total weight.
/// Pixels past the line are zero, so each recursion starts from rest.
fn recursive_pass(src: &[[f32; 4]], dst: &mut [[f32; 4]], dev: f64) {
    let n = src.len();
    let mut acc = vec![[0.0f64; 4]; n];
    let mut total = 0.0;
    for (a, b, c, w) in DERICHE {
        // z = e^((-c + i w) / dev), alpha = a - i b.
        let r = libm::exp(-c / dev);
        let z = Complex(r * libm::cos(w / dev), r * libm::sin(w / dev));
        let alpha = Complex(a, -b);
        // alpha (1 + z) / (1 - z): the weight of every pixel, the centre once.
        let (num, den) = (alpha.mul(Complex(1.0 + z.0, z.1)), Complex(1.0 - z.0, -z.1));
        let d2 = den.0 * den.0 + den.1 * den.1;
        total += (num.0 * den.0 + num.1 * den.1) / d2;
        for ch in 0..4 {
            let mut state = Complex(0.0, 0.0);
            for (k, p) in src.iter().enumerate() {
                state = alpha.scale(f64::from(p[ch])).add(z.mul(state));
                acc[k][ch] += state.0;
            }
            let mut state = Complex(0.0, 0.0);
            for (k, p) in src.iter().enumerate().rev() {
                acc[k][ch] += state.0;
                state = z.mul(alpha.scale(f64::from(p[ch])).add(state));
            }
        }
    }
    for (d, a) in dst.iter_mut().zip(&acc) {
        *d = a.map(|v| (v / total) as f32);
    }
}

fn run(line: &mut Vec<[f32; 4]>, scratch: &mut Vec<[f32; 4]>, passes: &[Pass]) {
    for pass in passes {
        scratch.clear();
        scratch.resize(line.len(), [0.0; 4]);
        match pass {
            Pass::Box { left, right } => box_pass(line, scratch, *left, *right),
            Pass::Kernel { weights } => kernel_pass(line, scratch, weights),
            Pass::Recursive { dev } => recursive_pass(line, scratch, *dev),
        }
        std::mem::swap(line, scratch);
    }
}

/// A running sum over the window, divided by the box's width.
fn box_pass<L: Lanes>(src: &[L], dst: &mut [L], left: usize, right: usize) {
    let n = src.len();
    let width = (left + right + 1) as f32;
    let mut sum = L::ZERO;
    // The window of pixel 0: from -left to right.
    for p in src.iter().take((right + 1).min(n)) {
        sum.add(p);
    }
    for i in 0..n {
        dst[i] = sum.div(width);
        // Slide: pixel i - left leaves, pixel i + right + 1 enters.
        if i >= left {
            sum.sub(&src[i - left]);
        }
        if let Some(entering) = src.get(i + right + 1) {
            sum.add(entering);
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
        // An untrusted picture may state any deviation: past KERNEL_MAX_DEV it is the
        // recursive Gaussian, and a kernel never reaches past its line.
        let passes_huge = passes(1.0e7, FilterKind::SvgPicture, 2000);
        assert!(
            matches!(passes_huge[0], Pass::Recursive { .. }),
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
        // A deviation far past the line spreads the dot over all of it.
        assert!(out.px[0][3] > 0.0);
    }

    #[test]
    fn a_large_plane_blurs_as_line_by_line() {
        // Split among threads and the columns transposed, each line is blurred by the
        // arithmetic a line read in place gets.
        let (w, h) = (613, 419);
        let mut plane = Plane::clear(w, h);
        for (i, p) in plane.px.iter_mut().enumerate() {
            let v = ((i * 7919) % 1000) as f32 / 1000.0;
            *p = [v * 0.5, v * 0.25, v, v];
        }
        for (dev, shape) in [
            (1.5, FilterKind::Effect),
            (6.0, FilterKind::Effect),
            (9.0, FilterKind::SvgPicture),
            (80.0, FilterKind::SvgPicture),
        ] {
            let mut want = plane.clone();
            let (mut line, mut scratch) = (Vec::new(), Vec::new());
            let passes_x = passes(dev, shape, w);
            for y in 0..h {
                line.clear();
                line.extend_from_slice(&want.px[y * w..(y + 1) * w]);
                run(&mut line, &mut scratch, &passes_x);
                want.px[y * w..(y + 1) * w].copy_from_slice(&line);
            }
            let passes_y = passes(dev, shape, h);
            for x in 0..w {
                line.clear();
                line.extend((0..h).map(|y| want.px[y * w + x]));
                run(&mut line, &mut scratch, &passes_y);
                for (y, p) in line.iter().enumerate() {
                    want.px[y * w + x] = *p;
                }
            }
            assert!(blur(&plane, dev, dev, shape) == want, "{dev} {shape:?}");
        }
    }

    /// The cumulative normal distribution.
    fn phi(x: f64) -> f64 {
        0.5 * (1.0 + libm::erf(x / core::f64::consts::SQRT_2))
    }

    #[test]
    fn a_large_svg_blur_is_a_gaussian() {
        // An edge blurred by 100 and 200 px, as PowerPoint drew it: within half a level of
        // the Gaussian at every pixel (three boxes of the deviation are 2.4 levels off).
        for dev in [100.0, 200.0] {
            let n = (dev * 12.0) as usize;
            let edge = n / 2;
            let mut plane = Plane::clear(n, 1);
            for p in &mut plane.px[edge..] {
                *p = [1.0; 4];
            }
            let out = blur(&plane, dev, 0.0, FilterKind::SvgPicture);
            let worst = (edge - 3 * dev as usize..edge + 3 * dev as usize)
                .map(|x| {
                    let want = phi((x as f64 + 0.5 - edge as f64) / dev);
                    (f64::from(out.px[x][3]) - want).abs() * 255.0
                })
                .fold(0.0, f64::max);
            assert!(worst < 0.5, "{dev}: {worst} levels");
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
