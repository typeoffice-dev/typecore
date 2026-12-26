//! A picture past the pixel budget decoded reduced: halved `k` times, `k` the
//! smallest for which `ceil(width / 2^k)` by `ceil(height / 2^k)` fits the
//! budget, each output pixel the mean of the `2^k` by `2^k` input block it
//! covers (a block at the right or bottom edge averages the pixels it holds).
//!
//! The mean is taken over straight (unpremultiplied) samples, each channel on
//! its own, alpha included: the crate hands every picture out with straight
//! alpha, and the reduced picture is the same kind of picture at a coarser
//! grid. Every sum is an integer and every mean rounds half up, so a reduced
//! picture is the same on every target.
//!
//! The accumulators hold the output, never the input: [`Rows`] takes input
//! rows top first and keeps one output row of sums; [`Grid`] takes input
//! pixels in any order (an interlaced picture's passes) and keeps one sum per
//! output sample.

use crate::{ImageError, MAX_READ_PIXELS, MAX_SIDE};

/// A sample type of 8 or 16 bits.
pub(crate) trait Level: Copy + Default {
    const MAX: Self;
    fn wide(self) -> u32;
    fn narrow(v: u32) -> Self;
}

impl Level for u8 {
    const MAX: Self = u8::MAX;
    fn wide(self) -> u32 {
        u32::from(self)
    }
    fn narrow(v: u32) -> Self {
        u8::try_from(v).unwrap_or(u8::MAX)
    }
}

impl Level for u16 {
    const MAX: Self = u16::MAX;
    fn wide(self) -> u32 {
        u32::from(self)
    }
    fn narrow(v: u32) -> Self {
        u16::try_from(v).unwrap_or(u16::MAX)
    }
}

/// What the decoding of a picture may take.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Within {
    /// The most pixels it decodes to: a larger picture is halved until it fits.
    pub(crate) made: u64,
    /// The most pixels it states: a larger picture is refused.
    pub(crate) read: u64,
}

impl From<u64> for Within {
    fn from(made: u64) -> Self {
        Self {
            made,
            read: MAX_READ_PIXELS,
        }
    }
}

/// How a picture of `width` by `height` is decoded: whole (`shift` 0) or
/// halved `shift` times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) shift: u32,
}

/// `side` halved `shift` times, rounded up.
pub(crate) fn halved(side: u32, shift: u32) -> u32 {
    let side = u64::from(side);
    u32::try_from((side + (1 << shift) - 1) >> shift).unwrap_or(u32::MAX)
}

impl Plan {
    /// Whether the picture is decoded reduced.
    pub(crate) fn reduces(self) -> bool {
        self.shift > 0
    }

    pub(crate) fn out_width(self) -> u32 {
        halved(self.width, self.shift)
    }

    pub(crate) fn out_height(self) -> u32 {
        halved(self.height, self.shift)
    }
}

/// The plan for a picture of `width` by `height`, the size its decoder reads, `within` what it
/// may take.
///
/// # Errors
///
/// [`ImageError::Empty`] for no pixels, [`ImageError::TooLarge`] for a side
/// past `MAX_SIDE` or more pixels than may be read, [`MAX_READ_PIXELS`] at most.
pub(crate) fn plan(width: u32, height: u32, within: impl Into<Within>) -> Result<Plan, ImageError> {
    let within = within.into();
    if width == 0 || height == 0 {
        return Err(ImageError::Empty);
    }
    let pixels = u64::from(width) * u64::from(height);
    if width > MAX_SIDE || height > MAX_SIDE || pixels > within.read.min(MAX_READ_PIXELS) {
        return Err(ImageError::TooLarge { width, height });
    }
    let budget = within.made.max(1);
    let mut shift = 0;
    while u64::from(halved(width, shift)) * u64::from(halved(height, shift)) > budget {
        shift += 1;
    }
    Ok(Plan {
        width,
        height,
        shift,
    })
}

/// The pixels a block of `2^shift` columns starting at output column `out`
/// covers in a row of `side` input pixels.
fn covered(side: usize, out: usize, shift: u32) -> u32 {
    let start = out << shift;
    // At most 2^shift, at most 32 by MAX_SIDE and the smallest budget.
    u32::try_from(side.saturating_sub(start).min(1 << shift)).unwrap_or(u32::MAX)
}

/// The rounded mean of `sum` over `count` samples.
fn mean<T: Level>(sum: u32, count: u32) -> T {
    T::narrow((sum + count / 2) / count.max(1))
}

/// Input rows in, top first, four samples (RGBA) a pixel; the reduced picture
/// out. Holds one output row of sums: with `shift` at most 5 (a 65535 pixel
/// side into a 2048 pixel one), a block sums at most 1024 samples of 65535,
/// which fits a `u32`.
pub(crate) struct Rows<T: Level> {
    width: usize,
    height: usize,
    shift: u32,
    out_width: usize,
    sums: Vec<u32>,
    filled: usize,
    seen: usize,
    out: Vec<T>,
}

impl<T: Level> Rows<T> {
    pub(crate) fn new(plan: Plan) -> Self {
        let out_width = plan.out_width() as usize;
        let out_height = plan.out_height() as usize;
        Self {
            width: plan.width as usize,
            height: plan.height as usize,
            shift: plan.shift,
            out_width,
            sums: vec![0; out_width * 4],
            filled: 0,
            seen: 0,
            out: Vec::with_capacity(out_width * out_height * 4),
        }
    }

    /// Adds the next input row, `width` RGBA pixels; a row past the picture's
    /// last is ignored.
    pub(crate) fn push(&mut self, row: &[T]) {
        if self.seen >= self.height {
            return;
        }
        for (x, px) in row.as_chunks::<4>().0.iter().take(self.width).enumerate() {
            let at = (x >> self.shift) * 4;
            for (sum, sample) in self.sums[at..at + 4].iter_mut().zip(px) {
                *sum += sample.wide();
            }
        }
        self.seen += 1;
        self.filled += 1;
        if self.filled == 1 << self.shift || self.seen == self.height {
            self.flush();
        }
    }

    /// Adds `count` input rows of the one pixel `px`, as many pushes of such a row would, in
    /// work that grows with the output's rows, not the input's: each output row's share of
    /// them is summed once. Rows past the picture's last are ignored.
    pub(crate) fn push_repeated(&mut self, px: [T; 4], count: usize) {
        let mut left = count.min(self.height - self.seen);
        while left > 0 {
            let room = (1usize << self.shift) - self.filled;
            let n = left.min(room);
            let rows = u32::try_from(n).unwrap_or(u32::MAX);
            for ox in 0..self.out_width {
                let pixels = covered(self.width, ox, self.shift) * rows;
                for (sum, sample) in self.sums[ox * 4..ox * 4 + 4].iter_mut().zip(px) {
                    *sum += sample.wide() * pixels;
                }
            }
            self.seen += n;
            self.filled += n;
            left -= n;
            if self.filled == 1 << self.shift || self.seen == self.height {
                self.flush();
            }
        }
    }

    fn flush(&mut self) {
        let rows = u32::try_from(self.filled).unwrap_or(u32::MAX);
        for ox in 0..self.out_width {
            let count = covered(self.width, ox, self.shift) * rows;
            for sum in &mut self.sums[ox * 4..ox * 4 + 4] {
                self.out.push(mean(*sum, count));
                *sum = 0;
            }
        }
        self.filled = 0;
    }

    /// The reduced picture's samples.
    ///
    /// # Errors
    ///
    /// [`ImageError::Malformed`] when fewer rows came than the picture has.
    pub(crate) fn finish(self) -> Result<Vec<T>, ImageError> {
        if self.seen < self.height {
            return Err(ImageError::Malformed(String::from(
                "the picture ends before its last row",
            )));
        }
        Ok(self.out)
    }
}

/// A sum of samples of one output sample's block.
pub(crate) trait Sum: Copy + Default {
    fn add(&mut self, v: u32);
    fn get(self) -> u32;
}

impl Sum for u16 {
    fn add(&mut self, v: u32) {
        // Chosen only where a block's sum fits (see `Grid::new`).
        *self = self.saturating_add(u16::try_from(v).unwrap_or(u16::MAX));
    }
    fn get(self) -> u32 {
        u32::from(self)
    }
}

impl Sum for u32 {
    fn add(&mut self, v: u32) {
        *self += v;
    }
    fn get(self) -> u32 {
        self
    }
}

pub(crate) struct Sums<S: Sum> {
    width: usize,
    height: usize,
    shift: u32,
    out_width: usize,
    out_height: usize,
    sums: Vec<S>,
}

impl<S: Sum> Sums<S> {
    fn new(plan: Plan) -> Self {
        let out_width = plan.out_width() as usize;
        let out_height = plan.out_height() as usize;
        Self {
            width: plan.width as usize,
            height: plan.height as usize,
            shift: plan.shift,
            out_width,
            out_height,
            sums: vec![S::default(); out_width * out_height * 4],
        }
    }

    fn put<T: Level>(&mut self, x: usize, y: usize, px: [T; 4]) {
        if x >= self.width || y >= self.height {
            return;
        }
        let at = ((y >> self.shift) * self.out_width + (x >> self.shift)) * 4;
        for (sum, sample) in self.sums[at..at + 4].iter_mut().zip(px) {
            sum.add(sample.wide());
        }
    }

    fn finish<T: Level>(self) -> Vec<T> {
        let mut out = Vec::with_capacity(self.sums.len());
        for oy in 0..self.out_height {
            let rows = covered(self.height, oy, self.shift);
            for ox in 0..self.out_width {
                let count = covered(self.width, ox, self.shift) * rows;
                let at = (oy * self.out_width + ox) * 4;
                out.extend(
                    self.sums[at..at + 4]
                        .iter()
                        .map(|s| mean::<T>(s.get(), count)),
                );
            }
        }
        out
    }
}

/// Input pixels in, in any order, each at most once; the reduced picture out.
/// A pixel never put counts as transparent black. Holds one sum per output
/// sample: two bytes where a block's sum fits (8-bit samples, `shift` at most
/// 4), four otherwise.
pub(crate) enum Grid {
    Narrow(Sums<u16>),
    Wide(Sums<u32>),
}

impl Grid {
    pub(crate) fn new<T: Level>(plan: Plan) -> Self {
        if u64::from(T::MAX.wide()) << (2 * plan.shift) <= u64::from(u16::MAX) {
            Self::Narrow(Sums::new(plan))
        } else {
            Self::Wide(Sums::new(plan))
        }
    }

    pub(crate) fn put<T: Level>(&mut self, x: usize, y: usize, px: [T; 4]) {
        match self {
            Self::Narrow(s) => s.put(x, y, px),
            Self::Wide(s) => s.put(x, y, px),
        }
    }

    pub(crate) fn finish<T: Level>(self) -> Vec<T> {
        match self {
            Self::Narrow(s) => s.finish(),
            Self::Wide(s) => s.finish(),
        }
    }
}

/// Samples of `channels` per pixel (grey, grey and alpha, RGB or RGBA)
/// widened to RGBA into `out`, `opaque` the alpha of a pixel that states
/// none.
pub(crate) fn widen_into<T: Copy>(samples: &[T], channels: usize, opaque: T, out: &mut Vec<T>) {
    out.clear();
    for px in samples.chunks_exact(channels) {
        match *px {
            [g] => out.extend_from_slice(&[g, g, g, opaque]),
            [g, a] => out.extend_from_slice(&[g, g, g, a]),
            [r, g, b] => out.extend_from_slice(&[r, g, b, opaque]),
            [r, g, b, a] => out.extend_from_slice(&[r, g, b, a]),
            _ => {}
        }
    }
}

/// A whole decoded RGBA picture of `plan`'s size reduced by its shift.
///
/// # Errors
///
/// [`ImageError::Malformed`] when `samples` holds fewer rows than the picture.
pub(crate) fn whole<T: Level>(samples: &[T], plan: Plan) -> Result<Vec<T>, ImageError> {
    let mut rows = Rows::new(plan);
    for row in samples.chunks_exact(plan.width as usize * 4) {
        rows.push(row);
    }
    rows.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_PIXELS;

    fn size(width: u32, height: u32) -> (u32, u32) {
        let plan = plan(width, height, MAX_PIXELS).expect("a plan");
        (plan.out_width(), plan.out_height())
    }

    #[test]
    fn the_sizes_powerpoint_holds_a_picture_at() {
        // testing/powerpoint-probes/pictures-text, deck `big`: the picture's
        // size in PowerPoint 16.114's saved PDF.
        for (input, held) in [
            ((6000, 6000), (3000, 3000)),
            ((6000, 4000), (3000, 2000)),
            ((4097, 4097), (2049, 2049)),
            ((4096, 4096), (2048, 2048)),
            ((9000, 1000), (9000, 1000)),
            ((12_500, 900), (12_500, 900)),
            ((5000, 200), (5000, 200)),
            ((9000, 6000), (2250, 1500)),
        ] {
            assert_eq!(size(input.0, input.1), held, "{input:?}");
        }
    }

    #[test]
    fn the_budget_keeps_4096_by_3072_whole_and_halves_one_row_more() {
        assert_eq!(size(4096, 3072), (4096, 3072));
        assert_eq!(size(4096, 3073), (2048, 1537));
        assert_eq!(size(23_170, 23_170), (2897, 2897));
        assert_eq!(size(65_535, 8_192), (8192, 1024));
    }

    #[test]
    fn a_side_or_a_picture_past_the_largest_is_refused_and_no_pixels_are_empty() {
        assert_eq!(
            plan(65_535, 8_193, MAX_PIXELS),
            Err(ImageError::TooLarge {
                width: 65_535,
                height: 8_193
            })
        );
        assert_eq!(
            plan(65_536, 1, MAX_PIXELS),
            Err(ImageError::TooLarge {
                width: 65_536,
                height: 1
            })
        );
        assert_eq!(plan(0, 5, MAX_PIXELS), Err(ImageError::Empty));
    }

    #[test]
    fn rows_and_grid_average_each_block_and_its_edge() {
        // 5 by 3 pixels halved: blocks of 2 by 2, the right column and the
        // bottom row averaging what they hold.
        let plan = Plan {
            width: 5,
            height: 3,
            shift: 1,
        };
        let px = |x: usize, y: usize| [(x * 10 + y) as u8, (y * 50) as u8, 7, 255];
        let mut rows = Rows::new(plan);
        let mut grid = Grid::new::<u8>(plan);
        for y in 0..3 {
            let row: Vec<u8> = (0..5).flat_map(|x| px(x, y)).collect();
            rows.push(&row);
        }
        // The grid takes the pixels bottom row first.
        for y in (0..3).rev() {
            for x in 0..5 {
                grid.put(x, y, px(x, y));
            }
        }
        let expected: Vec<u8> = vec![
            // (0..2, 0..2): reds 0, 10, 1, 11 -> 5.5 -> 6; greens 0, 0, 50, 50 -> 25.
            6, 25, 7, 255, 26, 25, 7, 255, 41, 25, 7, 255, //
            // The bottom row: one input row, greens 100.
            7, 100, 7, 255, 27, 100, 7, 255, 42, 100, 7, 255,
        ];
        assert_eq!(rows.finish().expect("all rows"), expected);
        assert_eq!(grid.finish::<u8>(), expected);
    }

    #[test]
    fn rows_refuse_a_picture_that_ends_early() {
        let mut rows = Rows::<u8>::new(Plan {
            width: 2,
            height: 4,
            shift: 1,
        });
        rows.push(&[0; 8]);
        assert!(matches!(rows.finish(), Err(ImageError::Malformed(_))));
    }

    #[test]
    fn a_wide_grid_holds_sixteen_bit_sums() {
        let plan = Plan {
            width: 2,
            height: 2,
            shift: 1,
        };
        let mut grid = Grid::new::<u16>(plan);
        assert!(matches!(grid, Grid::Wide(_)));
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            grid.put(x, y, [u16::MAX, 1, 2, 3]);
        }
        assert_eq!(grid.finish::<u16>(), vec![u16::MAX, 1, 2, 3]);
    }
}
