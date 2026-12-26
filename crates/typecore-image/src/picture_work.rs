//! What the pictures of one page take together.
//!
//! Each picture file is bounded by itself, and a page holds as many of them as its document
//! carries: a file of one colour is a kilobyte that decodes to fifty megabytes, and an SVG
//! document of a kilobyte can ask for millions of steps. What a backend reads and holds for the
//! pictures of a page is therefore taken from one amount, in the order they are drawn. It is
//! taken by the size a file states and whether or not a cache holds the picture already, so a
//! page drawn again leaves out what it left out before.
//!
//! The amount stands with the backends and not with the page's other amounts, because a picture is
//! decoded when a page is drawn, after its display list is made.

use typecore_draw::ImageData;

use crate::svg::{STEPS, SvgPicture};
use crate::{MAX_PIXELS, MAX_READ_PIXELS, read_pixels};

/// The most input pixels the pictures of a page are read from together: 341 pictures of
/// [`MAX_PIXELS`].
const READ: u64 = 8 * MAX_READ_PIXELS;

/// The most pixels they decode to together, 768 MiB of them.
const HELD: u64 = 16 * MAX_PIXELS;

/// The part of the pixels left that one picture may take, so that a page of many large pictures
/// draws the later ones at a coarser size before it leaves one out.
const SHARE: u64 = 8;

/// The fewest pixels a picture is decoded within: 256 by 256. A block of a reduced picture then
/// holds at most 256 by 256 input pixels, whose sums fit their accumulators.
const LEAST: u64 = 1 << 16;

/// What opening a picture takes, in the pixels read in the same time.
const OPENING: u64 = 1 << 12;

/// The most steps the SVG pictures of a page take together, to be read ([`crate::read_svg`]) and
/// to be drawn once more for each element past the first that names one.
const PAGE_STEPS: u64 = 4 * STEPS;

/// What is left to the pictures of a page not read yet.
#[derive(Clone, Debug)]
pub struct PictureWork {
    read: u64,
    held: u64,
    steps: u64,
}

impl Default for PictureWork {
    fn default() -> Self {
        Self {
            read: READ,
            held: HELD,
            steps: PAGE_STEPS,
        }
    }
}

impl PictureWork {
    /// A page with room for `pixels` decoded pixels.
    #[cfg(test)]
    pub(crate) fn holding(pixels: u64) -> Self {
        Self {
            held: pixels,
            ..Self::default()
        }
    }

    /// A page whose SVG documents have `steps` left.
    #[cfg(test)]
    pub(crate) fn stepping(steps: u64) -> Self {
        Self {
            steps,
            ..Self::default()
        }
    }

    /// Takes the reading of `image`, and gives the most pixels it may decode to: [`MAX_PIXELS`]
    /// while the page has room. `None`, with nothing taken, when the page has not as many pixels
    /// left to read as the picture states, or as the frame, the strips or the tiles inside it do;
    /// `None` as well when it holds no more.
    pub fn open(&mut self, image: &ImageData) -> Option<u64> {
        self.take(read_pixels(image))
    }

    /// Takes the reading of a picture that goes through `pixels`.
    fn take(&mut self, pixels: u64) -> Option<u64> {
        self.read = self.read.checked_sub(OPENING.saturating_add(pixels))?;
        let most = (self.held / SHARE).min(MAX_PIXELS);
        (most >= LEAST).then_some(most)
    }

    /// Counts a picture of `width` by `height` decoded pixels, which the page holds from now on.
    pub fn hold(&mut self, width: u32, height: u32) {
        let pixels = u64::from(width) * u64::from(height);
        self.held = self.held.saturating_sub(pixels);
    }

    /// Goes on from `other`, which had what this has and read more of it for a raster of its own:
    /// what it read is taken here too, what it held is released with it.
    pub fn go_on_from(&mut self, other: &Self) {
        self.read = self.read.min(other.read);
        self.steps = self.steps.min(other.steps);
    }

    /// The most steps the next SVG document may take.
    pub(crate) fn steps(&self) -> u64 {
        self.steps.min(STEPS)
    }

    /// Takes the steps of drawing `picture` once more; whether the page has them left.
    pub fn draw_again(&mut self, picture: &SvgPicture) -> bool {
        let left = self.steps.checked_sub(picture.steps);
        self.steps = left.unwrap_or(self.steps);
        left.is_some()
    }

    /// Counts the `steps` a document took, whether it was read or refused.
    pub(crate) fn step(&mut self, steps: u64) {
        self.steps = self.steps.saturating_sub(steps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the pictures of a page of `count` pictures of `width` by `height` decode: whole,
    /// reduced and not at all.
    fn page(count: usize, width: u32, height: u32) -> [usize; 3] {
        let mut work = PictureWork::default();
        let stated = u64::from(width) * u64::from(height);
        let mut out = [0; 3];
        for _ in 0..count {
            let Some(most) = work.take(stated) else {
                out[2] += 1;
                continue;
            };
            let mut sides = (width, height);
            while u64::from(sides.0) * u64::from(sides.1) > most {
                sides = (sides.0.div_ceil(2), sides.1.div_ceil(2));
            }
            work.hold(sides.0, sides.1);
            out[usize::from(u64::from(sides.0) * u64::from(sides.1) < stated)] += 1;
        }
        out
    }

    #[test]
    fn a_page_of_photos_is_whole_and_one_of_thousands_is_held_within_its_amount() {
        assert_eq!(page(9, 4096, 3072), [9, 0, 0]);
        assert_eq!(page(25, 3000, 2000), [25, 0, 0]);
        assert_eq!(page(2_000, 64, 64), [2_000, 0, 0]);
        let [whole, reduced, none] = page(5_000, 4096, 3072);
        assert!(whole >= 9 && reduced >= 50 && none >= 4_000);
    }

    #[test]
    fn pictures_that_reduce_to_little_are_bounded_by_what_they_state() {
        // Each decodes to 2897 by 2897 pixels at most and reads 23,170 by 23,170.
        let [whole, reduced, none] = page(100, 23_170, 23_170);
        assert_eq!((whole, reduced + none), (0, 100));
        assert!(reduced <= 8);
        // One too large for what is left leaves the others drawn.
        let mut work = PictureWork {
            read: 3 * OPENING,
            ..PictureWork::default()
        };
        assert_eq!(work.take(4_096 * 3_072), None);
        assert_eq!(work.take(64 * 64), Some(MAX_PIXELS));
    }
}
