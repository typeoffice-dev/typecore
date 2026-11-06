//! SVG pictures as PowerPoint prints them: the picture drawn into a
//! raster on a 300 dpi grid of the slide, which a PDF places like any other
//! picture.
//!
//! PowerPoint 16.114 writes every SVG picture into its PDF as such a raster
//! (`testing/powerpoint-probes/frames-and-pictures`: a 600 by 450 px box
//! became a 1876 by 1407 raster). Its own drawing of a slide keeps the
//! picture as vectors: a group holding one, saved as a picture at 330 dpi,
//! has edges one pixel wide. So the raster is the PDF backend's, and a PNG
//! of the slide draws the picture's items at the target's resolution.
//!
//! Only the part of the picture that can show is drawn: its box cut to the
//! area the caller says is visible, on the same grid, so the pixels are the
//! ones the whole raster holds there.
//!
//! The raster of one picture laid one way is kept between calls in a cache
//! the process shares, keyed by the SHA-256 of the picture's bytes (the
//! asset store's content id), the raster's size and place, and the SHA-256
//! of each face file its text may be set in, so equal keys mean equal
//! content. The cache holds at most [`PRINT_CACHE_BYTES`] of pixels; past
//! that the rasters used longest ago are released first, a raster larger
//! than the whole bound is not kept, and [`release_print_rasters`] releases
//! every one.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use sha2::{Digest, Sha256};
use slideglance_draw::{ImageData, Rect};
use slideglance_font::FontFace;
use slideglance_image::SvgPicture;
use vello_cpu::Pixmap;
use vello_cpu::kurbo;

use crate::MAX_PIXELS;
use crate::canvas::{Painter, Target};
use crate::error::RasterError;

/// The resolution PowerPoint prints an SVG picture at, in pixels an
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

/// The raster for a picture laid on `laid` (slide px) of which only
/// `visible` can show: the box [`print_box`] gives for the part of `laid`
/// inside `visible`, on the same grid; `None` when nothing of it shows.
#[must_use]
pub fn print_area(laid: Rect, visible: Rect) -> Option<PrintBox> {
    let x0 = laid.x.max(visible.x);
    let y0 = laid.y.max(visible.y);
    let x1 = (laid.x + laid.width).min(visible.x + visible.width);
    let y1 = (laid.y + laid.height).min(visible.y + visible.height);
    (x1 > x0 && y1 > y0).then(|| print_box(x0, y0, x1 - x0, y1 - y0))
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

/// One picture laid one way: the SHA-256 of its bytes, the raster's size,
/// the bits of the transform from the picture to the raster, and the
/// SHA-256 of the faces its text may be set in. Equal keys draw equal
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrintKey {
    bytes: [u8; 32],
    width: u32,
    height: u32,
    laid: [u64; 6],
    faces: [u8; 32],
}

/// The SHA-256 of `bytes`, which keys a picture in the print raster cache (not the asset
/// store's identity, which is a BLAKE3 hash).
pub(crate) fn content_id(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

struct Entry {
    pixmap: Arc<Pixmap>,
    used: u64,
}

#[derive(Default)]
struct Cache {
    entries: BTreeMap<PrintKey, Entry>,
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
    fn get(&mut self, key: &PrintKey) -> Option<Arc<Pixmap>> {
        self.clock += 1;
        let clock = self.clock;
        self.entries.get_mut(key).map(|e| {
            e.used = clock;
            e.pixmap.clone()
        })
    }

    fn insert(&mut self, key: PrintKey, pixmap: Arc<Pixmap>) {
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

/// The content ids of the face files seen so far, by the file they were
/// read from: a file is hashed once while it lives, and its entry goes when
/// it is released.
static FACE_IDS: Mutex<Vec<FaceId>> = Mutex::new(Vec::new());

/// A face file, held weakly, and its content id.
type FaceId = (Weak<Vec<u8>>, [u8; 32]);

/// The content id of `file`, hashed on first sight.
fn face_file_id(file: &Arc<Vec<u8>>) -> [u8; 32] {
    let mut ids = FACE_IDS.lock().unwrap_or_else(PoisonError::into_inner);
    ids.retain(|(weak, _)| weak.strong_count() > 0);
    if let Some((_, id)) = ids
        .iter()
        .find(|(weak, _)| weak.upgrade().is_some_and(|f| Arc::ptr_eq(&f, file)))
    {
        return *id;
    }
    let id = content_id(file);
    ids.push((Arc::downgrade(file), id));
    id
}

/// What the faces a picture's text is set in are: the SHA-256 over each
/// face's file content id, its index in the file and its weight at its
/// variation.
pub(crate) fn faces_key(faces: &[Arc<FontFace>]) -> [u8; 32] {
    let mut h = Sha256::new();
    for face in faces {
        h.update(face_file_id(&face.shared_data()));
        h.update(face.face_index().to_le_bytes());
        h.update(face.effective_weight().to_le_bytes());
    }
    h.finalize().into()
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
    ) -> Result<(Arc<Pixmap>, PrintKey), RasterError> {
        let to_raster = kurbo::Affine::translate((-print.x, -print.y))
            * kurbo::Affine::scale(print.scale)
            * place;
        let key = PrintKey {
            bytes: content_id(&image.bytes),
            width: print.width,
            height: print.height,
            laid: to_raster.as_coeffs().map(f64::to_bits),
            faces: faces_key(self.faces()),
        };
        // The lookup is its own statement, so the lock is released before a
        // raster is drawn or kept.
        let found = cache().get(&key);
        if let Some(pixmap) = found {
            self.printed.1 += 1;
            return Ok((pixmap, key));
        }
        let mut target = Target::new(print.width, print.height)?;
        self.items(&mut target, &svg.list, &svg.list.items, to_raster)?;
        let pixmap = Arc::new(target.finish());
        self.printed.0 += 1;
        cache().insert(key, pixmap.clone());
        Ok((pixmap, key))
    }
}

#[cfg(test)]
mod tests {
    use std::slice::from_ref;

    use super::*;

    fn key(n: u8) -> PrintKey {
        PrintKey {
            bytes: [n; 32],
            width: 0,
            height: 0,
            laid: [0; 6],
            faces: [0; 32],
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
        for n in 0..fit as u8 {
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

    #[test]
    fn a_picture_is_keyed_by_the_sha256_of_its_bytes() {
        // Two pictures of one length: only their content tells them apart.
        let (a, b) = (b"<svg a/>", b"<svg b/>");
        assert_eq!(
            content_id(a),
            <[u8; 32]>::from(Sha256::digest(a)),
            "the SHA-256 of the bytes"
        );
        assert_ne!(content_id(a), content_id(b));
    }

    #[test]
    fn faces_of_one_name_and_size_but_other_content_key_apart() {
        let bytes = include_bytes!("../../../testing/fixtures/fonts/DejaVuSans.ttf").to_vec();
        let mut other = bytes.clone();
        // The file's last byte: the same name, index, weight and length.
        let last = other.len() - 1;
        other[last] ^= 0xFF;
        let face = |data: Vec<u8>| Arc::new(FontFace::from_bytes(data, 0).expect("a face"));
        let (a, b) = (face(bytes), face(other));
        assert_eq!(a.family_name(), b.family_name());
        assert_ne!(faces_key(from_ref(&a)), faces_key(&[b]));
        assert_eq!(faces_key(from_ref(&a)), faces_key(&[a]));
    }

    #[test]
    fn only_the_visible_part_of_a_box_is_rastered() {
        // A box of 10000 px a side of which 100 by 100 px can show.
        let laid = Rect::new(-5000.0, -5000.0, 10_000.0, 10_000.0);
        let print = print_area(laid, Rect::new(0.0, 0.0, 100.0, 100.0)).expect("it shows");
        assert_eq!(
            (print.x, print.y, print.width, print.height),
            (0.0, 0.0, 313, 313)
        );
        assert_eq!(
            print.scale,
            PRINT_DPI / PX_PER_INCH,
            "the grid PowerPoint prints on"
        );
        assert!(print_area(laid, Rect::new(6000.0, 0.0, 10.0, 10.0)).is_none());
    }
}
