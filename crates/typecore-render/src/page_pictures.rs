//! The picture files one page has read.
//!
//! A file is one part however many elements name it, and what a picture takes lies in its
//! reading: a metafile is played to an SVG, an SVG is written again as PowerPoint draws it, a
//! colour change is made at every pixel. Each is done once and its answer handed to every element
//! that asks for the same, and the pixels computed for a page are taken from an amount it has once.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_color::ResolvedColor;
use typecore_draw::{ImageData, SvgOrigin};
use typecore_image::MAX_PIXELS;

use crate::page_work::PageWork;
use crate::picture_data::PictureData;
use crate::pixels::{ColourChange, colour_changed, mean_colour};

/// The pixels the pictures of one page have computed together: four pictures of the most pixels
/// one is decoded at, which hold 192 MiB where each is held changed.
const PAGE_PIXELS: u64 = 4 * MAX_PIXELS;

/// The bytes the records of a page's metafiles draw together: twice what those of one may.
const PAGE_RECORDS: u64 = 512 << 20;

/// What opening a picture takes, in the pixels computed in the same time.
const OPENING: u64 = 1 << 12;

/// Where the bytes of a file stand. The bytes are held with the answer, so no other file takes
/// their place.
type At = usize;

fn at(bytes: &Arc<[u8]>) -> At {
    Arc::as_ptr(bytes).cast::<u8>().addr()
}

/// How a file is read as a picture.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reading {
    Raster,
    Metafile,
    Svg,
}

/// A colour change by what it computes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Change([(u8, u8, u8, u64); 2], bool);

impl Change {
    fn of(change: &ColourChange) -> Self {
        let bits = |c: &ResolvedColor| (c.rgb.r, c.rgb.g, c.rgb.b, c.alpha.to_bits());
        Self([bits(&change.from), bits(&change.to)], change.use_alpha)
    }
}

/// An answer about the file it is held with.
type About<A> = (Arc<[u8]>, A);

struct Kept {
    read: BTreeMap<(At, Reading), About<Option<PictureData>>>,
    changed: BTreeMap<(At, Change), About<Option<ImageData>>>,
    means: BTreeMap<At, About<Option<ResolvedColor>>>,
    pixels: PageWork,
    records: PageWork,
}

/// The pictures of one page, each read once.
pub struct PagePictures(RefCell<Kept>);

impl Default for PagePictures {
    fn default() -> Self {
        Self::holding(PAGE_PIXELS)
    }
}

impl PagePictures {
    /// Pictures with `pixels` pixels left to compute.
    fn holding(pixels: u64) -> Self {
        Self(RefCell::new(Kept {
            read: BTreeMap::new(),
            changed: BTreeMap::new(),
            means: BTreeMap::new(),
            pixels: PageWork::new(pixels),
            records: PageWork::new(PAGE_RECORDS),
        }))
    }

    fn reading(
        &self,
        bytes: &Arc<[u8]>,
        how: Reading,
        read: impl FnOnce(&mut PageWork) -> Option<PictureData>,
    ) -> Option<PictureData> {
        let kept = &mut *self.0.borrow_mut();
        let (_, data) = kept
            .read
            .entry((at(bytes), how))
            .or_insert_with(|| (Arc::clone(bytes), read(&mut kept.records)));
        data.clone()
    }

    /// [`PictureData::read_shared`] of `bytes`.
    pub fn raster(&self, bytes: &Arc<[u8]>) -> Option<PictureData> {
        self.reading(bytes, Reading::Raster, |_| PictureData::read_shared(bytes))
    }

    /// [`PictureData::metafile`] of `bytes`, played within what the page has left.
    pub fn metafile(&self, bytes: &Arc<[u8]>) -> Option<PictureData> {
        self.reading(bytes, Reading::Metafile, |records| {
            PictureData::metafile(bytes, records)
        })
    }

    /// [`PictureData::svg`] of `bytes`, the SVG original of a blip.
    pub fn svg(&self, bytes: &Arc<[u8]>) -> Option<PictureData> {
        self.reading(bytes, Reading::Svg, |_| {
            PictureData::svg(bytes, SvgOrigin::Blip)
        })
    }

    /// [`colour_changed`]; `None` as well where the page has no pixels left for it, which the
    /// caller draws with the change's filter instead.
    pub(crate) fn changed(&self, image: &ImageData, change: &ColourChange) -> Option<ImageData> {
        let kept = &mut *self.0.borrow_mut();
        let (_, answer) = kept
            .changed
            .entry((at(&image.bytes), Change::of(change)))
            .or_insert_with(|| {
                let left = opened(&mut kept.pixels, image);
                let changed = left.then(|| colour_changed(image, change)).flatten();
                (Arc::clone(&image.bytes), changed)
            });
        answer.clone()
    }

    /// [`mean_colour`]; `None` as well where the page has no pixels left for it.
    pub(crate) fn mean(&self, image: &ImageData) -> Option<ResolvedColor> {
        let kept = &mut *self.0.borrow_mut();
        let (_, answer) = kept.means.entry(at(&image.bytes)).or_insert_with(|| {
            let left = opened(&mut kept.pixels, image);
            let mean = left.then(|| mean_colour(image)).flatten();
            (Arc::clone(&image.bytes), mean)
        });
        *answer
    }
}

/// Takes the pixels of `image` from `pixels`: whether they were left.
fn opened(pixels: &mut PageWork, image: &ImageData) -> bool {
    pixels.take(OPENING + u64::from(image.width) * u64::from(image.height))
}

#[cfg(test)]
mod tests {
    use typecore_color::Rgb;
    use typecore_draw::Alpha;

    use super::*;
    use crate::test_support::png;

    fn grey(level: u8) -> ResolvedColor {
        ResolvedColor::opaque(Rgb::new(level, level, level))
    }

    fn change(to: u8) -> ColourChange {
        ColourChange {
            from: grey(0),
            to: grey(to),
            use_alpha: false,
        }
    }

    fn black(side: u32) -> ImageData {
        let pixels = [0, 0, 0, 255].repeat((side * side) as usize);
        ImageData::rgba8(side, side, Alpha::Straight, Arc::from(pixels)).expect("an image")
    }

    /// The answer is the same file, not another copy of it, however many elements ask.
    #[test]
    fn a_file_is_read_once_for_every_element_that_names_it() {
        let pictures = PagePictures::default();
        let svg: Arc<[u8]> =
            Arc::from(&br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="4"/>"#[..]);
        let first = pictures.svg(&svg).expect("an SVG");
        for _ in 0..1_000 {
            let again = pictures.svg(&svg).expect("an SVG");
            assert!(Arc::ptr_eq(&again.image.bytes, &first.image.bytes));
        }
        assert_eq!(pictures.0.borrow().read.len(), 1);
        // The same bytes read otherwise are another answer, and one that is no picture is kept.
        assert_eq!(pictures.raster(&svg), None);
        assert_eq!(pictures.metafile(&svg), None);
        assert_eq!(pictures.0.borrow().read.len(), 3);
        let file: Arc<[u8]> = Arc::from(png(8, 8, 8, 2, None));
        let raster = pictures.raster(&file).expect("a PNG");
        assert!(Arc::ptr_eq(&raster.image.bytes, &file));
    }

    /// Each change of a picture's colours holds the picture again, uncompressed.
    #[test]
    fn the_colours_of_a_page_s_pictures_are_changed_within_its_pixels() {
        let image = black(8);
        let each = OPENING + 64;
        let pictures = PagePictures::holding(2 * each + 100);
        let first = pictures.changed(&image, &change(9)).expect("a change");
        assert_eq!(first.bytes[..4], [9, 9, 9, 255]);
        for _ in 0..1_000 {
            let again = pictures.changed(&image, &change(9)).expect("a change");
            assert!(Arc::ptr_eq(&again.bytes, &first.bytes));
        }
        let drawn = (10..100)
            .filter(|to| pictures.changed(&image, &change(*to)).is_some())
            .count();
        assert_eq!(drawn, 1);
        assert_eq!(pictures.mean(&image), None);
        let mean = PagePictures::holding(each);
        assert_eq!(
            (mean.mean(&image), mean.mean(&image)),
            (Some(grey(0)), Some(grey(0)))
        );
    }
}
