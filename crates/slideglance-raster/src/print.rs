//! Filtered SVG pictures drawn as PowerPoint draws them: the whole picture
//! drawn into a raster at 300 dpi of its box on the slide, and that raster
//! placed on the slide like any other picture.
//!
//! PowerPoint 16.114 draws a filtered SVG picture through such a raster
//! (`testing/powerpoint-probes/frames-and-pictures`: a 600 by 450 px box
//! became a 1876 by 1407 raster in its PDF). A filter's pixel kernels
//! (convolution, lighting normals, displacement, tile) are computed on that
//! raster's pixels, so they are computed here at the same resolution, not at
//! the target's.
//!
//! The raster of one picture at one size is kept between calls in a cache
//! the process shares, so redrawing a slide after an edit elsewhere does not
//! draw it again. The cache holds at most [`PRINT_CACHE_BYTES`] of pixels;
//! past that the rasters used longest ago are released first, a raster
//! larger than the whole bound is not kept, and
//! [`release_print_rasters`] releases every one.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use slideglance_draw::ImageData;
use slideglance_font::FontFace;
use slideglance_image::SvgPicture;
use vello_cpu::Pixmap;
use vello_cpu::kurbo;

use crate::MAX_PIXELS;
use crate::canvas::{Painter, Target};
use crate::error::RasterError;

/// The resolution PowerPoint draws a filtered SVG picture at, in pixels an
/// inch.
pub const PRINT_DPI: f64 = 300.0;

/// The most pixel bytes the print raster cache holds: 128 MiB, a dozen
/// full-slide rasters.
pub const PRINT_CACHE_BYTES: usize = 128 << 20;

/// Slide px an inch.
const PX_PER_INCH: f64 = 96.0;

/// Where a picture's raster lies: its first pixel on the print grid and its
/// size in pixels, and the pixels the grid holds per slide px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintBox {
    /// The column of the raster's first pixel on the grid.
    pub x: f64,
    /// The row of the raster's first pixel on the grid.
    pub y: f64,
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// Grid pixels per slide px: [`PRINT_DPI`] over 96, less when the
    /// raster would hold more than [`MAX_PIXELS`].
    pub scale: f64,
}

/// The raster PowerPoint draws a picture laid on the box `x`, `y`, `width`
/// by `height` px into: the box on a grid of [`PRINT_DPI`] from the slide's
/// origin, widened to whole grid pixels (a 600 by 450 px box at 180, 120
/// is 1876 by 1407 pixels; at 333 by 251, 1042 by 785).
#[must_use]
pub fn print_box(x: f64, y: f64, width: f64, height: f64) -> PrintBox {
    let snapped = |k: f64| {
        let (x0, y0) = ((x * k).floor(), (y * k).floor());
        let (x1, y1) = (((x + width) * k).ceil(), ((y + height) * k).ceil());
        (x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
    };
    let mut scale = PRINT_DPI / PX_PER_INCH;
    let (mut x0, mut y0, mut w, mut h) = snapped(scale);
    let max = MAX_PIXELS as f64;
    while w * h > max {
        scale *= (max / (w * h)).sqrt() * 0.999;
        (x0, y0, w, h) = snapped(scale);
    }
    PrintBox {
        x: x0,
        y: y0,
        // At least one and at most MAX_PIXELS in all, so the casts are exact.
        width: w as u32,
        height: h as u32,
        scale,
    }
}

/// Releases every raster the print raster cache holds.
pub fn release_print_rasters() {
    let mut cache = cache();
    cache.entries.clear();
    cache.bytes = 0;
}

/// How many pixel bytes the print raster cache holds now.
#[must_use]
pub fn print_raster_bytes() -> usize {
    cache().bytes
}

/// One picture laid one way: its bytes' hash and length, the raster's
/// size, the hash of where the picture lies on it, and the faces its text
/// is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    bytes: u64,
    len: usize,
    width: u32,
    height: u32,
    laid: u64,
    faces: u64,
}

struct Entry {
    pixmap: Arc<Pixmap>,
    used: u64,
}

#[derive(Default)]
struct Cache {
    entries: BTreeMap<Key, Entry>,
    bytes: usize,
    clock: u64,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache {
    entries: BTreeMap::new(),
    bytes: 0,
    clock: 0,
});

/// The cache, whatever a thread that panicked holding it left: every entry
/// is a whole raster, so none is half written.
fn cache() -> MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Cache {
    fn get(&mut self, key: &Key) -> Option<Arc<Pixmap>> {
        self.clock += 1;
        let clock = self.clock;
        self.entries.get_mut(key).map(|e| {
            e.used = clock;
            e.pixmap.clone()
        })
    }

    fn insert(&mut self, key: Key, pixmap: Arc<Pixmap>) {
        let size = pixmap.data_as_u8_slice().len();
        if size > PRINT_CACHE_BYTES {
            return;
        }
        self.clock += 1;
        if let Some(old) = self.entries.insert(
            key,
            Entry {
                pixmap,
                used: self.clock,
            },
        ) {
            self.bytes -= old.pixmap.data_as_u8_slice().len();
        }
        self.bytes += size;
        while self.bytes > PRINT_CACHE_BYTES {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| *k)
            else {
                break;
            };
            if let Some(e) = self.entries.remove(&oldest) {
                self.bytes -= e.pixmap.data_as_u8_slice().len();
            }
        }
    }
}

/// A hash of what the faces a picture's text is set in are: each face's
/// family, index, weight (at its variation) and file length.
fn faces_key(faces: &[Arc<FontFace>]) -> u64 {
    let mut h = DefaultHasher::new();
    for face in faces {
        face.family_name().hash(&mut h);
        face.face_index().hash(&mut h);
        face.effective_weight().hash(&mut h);
        face.data().len().hash(&mut h);
    }
    h.finish()
}

impl Painter<'_> {
    /// `svg`, the picture `image` holds, drawn into the raster `print`
    /// through `place` (the image's pixels to slide px): from the cache, or
    /// drawn and kept there.
    pub(crate) fn print_pixmap(
        &mut self,
        image: &ImageData,
        svg: &SvgPicture,
        place: kurbo::Affine,
        print: PrintBox,
    ) -> Result<Arc<Pixmap>, RasterError> {
        let to_raster = kurbo::Affine::translate((-print.x, -print.y))
            * kurbo::Affine::scale(print.scale)
            * place;
        let mut h = DefaultHasher::new();
        image.bytes.hash(&mut h);
        let bytes = h.finish();
        let mut h = DefaultHasher::new();
        to_raster.as_coeffs().map(f64::to_bits).hash(&mut h);
        let key = Key {
            bytes,
            len: image.bytes.len(),
            width: print.width,
            height: print.height,
            laid: h.finish(),
            faces: faces_key(self.faces()),
        };
        // The lookup is its own statement, so the lock is released before a
        // raster is drawn or kept.
        let found = cache().get(&key);
        if let Some(pixmap) = found {
            self.printed.1 += 1;
            return Ok(pixmap);
        }
        let mut target = Target::new(print.width, print.height)?;
        self.items(&mut target, &svg.list, &svg.list.items, to_raster)?;
        let pixmap = Arc::new(target.finish());
        self.printed.0 += 1;
        cache().insert(key, pixmap.clone());
        Ok(pixmap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u64) -> Key {
        Key {
            bytes: n,
            len: 0,
            width: 0,
            height: 0,
            laid: 0,
            faces: 0,
        }
    }

    /// A raster of `side` by `side` pixels.
    fn pixmap(side: u16) -> Arc<Pixmap> {
        Arc::new(Pixmap::new(side, side))
    }

    #[test]
    fn the_cache_releases_the_rasters_used_longest_ago_past_its_bound() {
        let mut cache = Cache::default();
        // 2048 by 2048 by 4 bytes is 16 MiB, an eighth of the bound.
        let side = 2048;
        let each = usize::from(side) * usize::from(side) * 4;
        let fit = PRINT_CACHE_BYTES / each;
        for n in 0..fit as u64 {
            cache.insert(key(n), pixmap(side));
        }
        assert_eq!(cache.bytes, fit * each);
        // The first is used again, so the second is the oldest.
        assert!(cache.get(&key(0)).is_some());
        cache.insert(key(100), pixmap(side));
        assert!(cache.bytes <= PRINT_CACHE_BYTES);
        assert!(cache.get(&key(0)).is_some());
        assert!(cache.get(&key(1)).is_none());
        assert!(cache.get(&key(100)).is_some());
    }

    #[test]
    fn a_raster_past_the_whole_bound_is_not_kept() {
        let mut cache = Cache::default();
        cache.insert(key(1), pixmap(8192));
        assert_eq!(cache.bytes, 0);
        assert!(cache.get(&key(1)).is_none());
    }
}
