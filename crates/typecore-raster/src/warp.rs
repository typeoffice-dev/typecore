//! Warps: the source drawn once into a buffer at the device's scale, then each cell a
//! triangle of that buffer drawn onto its target triangle.
//!
//! The buffer's pixels are sampled bilinearly, clamped at its edges. A pixel belongs to the
//! cell its middle lies in (`cells`), so cells sharing an edge or a corner leave no gap between
//! them and the same list gives the same pixels on every target.
//!
//! The buffer is kept in a cache the process shares, keyed by what the source draws (its
//! items, the images and faces they name) and by the buffer's size and place, so the frames of
//! a transition draw each slide once. An edit changes the source and so its key: the buffer of
//! the slide before the edit is never used again and leaves the cache as newer ones fill it,
//! the cache bounded by [`WARP_CACHE_BYTES`], the buffers used longest ago released first.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use sha2::{Digest, Sha256};
use typecore_draw::{DisplayList, ImageId, Item, Warp};
use vello_cpu::kurbo;
use vello_cpu::peniko::{Extend, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap};

use crate::MAX_PIXELS;
use crate::canvas::{Painter, Target};
use crate::error::RasterError;
use crate::print::{content_id, faces_key};

use self::cells::{Reach, laid};

mod cells;

/// The most pixel bytes the warp source cache holds: two slides at 4K, four bytes a pixel,
/// with room for a third.
pub const WARP_CACHE_BYTES: usize = 3 * 3840 * 2160 * 4;

/// A warp's source drawn one way: the SHA-256 of what it draws, the buffer's size and the
/// bits of the map from the source to the buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct WarpKey {
    content: [u8; 32],
    width: u32,
    height: u32,
    placed: [u64; 6],
}

struct Entry {
    pixmap: Arc<Pixmap>,
    used: u64,
}

struct Cache {
    entries: BTreeMap<WarpKey, Entry>,
    bytes: usize,
    clock: u64,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache {
    entries: BTreeMap::new(),
    bytes: 0,
    clock: 0,
});

/// The cache, whatever a thread that panicked holding it left: every entry is a whole buffer.
fn cache() -> MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Releases every buffer the warp source cache holds.
pub fn release_warp_sources() {
    let mut cache = cache();
    cache.entries.clear();
    cache.bytes = 0;
}

/// How many pixel bytes the warp source cache holds now.
#[must_use]
pub fn warp_source_bytes() -> usize {
    cache().bytes
}

impl Cache {
    fn get(&mut self, key: &WarpKey) -> Option<Arc<Pixmap>> {
        self.clock += 1;
        let clock = self.clock;
        self.entries.get_mut(key).map(|e| {
            e.used = clock;
            e.pixmap.clone()
        })
    }

    fn insert(&mut self, key: WarpKey, pixmap: Arc<Pixmap>) {
        let size = pixmap.data_as_u8_slice().len();
        if size > WARP_CACHE_BYTES {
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
        while self.bytes > WARP_CACHE_BYTES {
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

/// The content ids of the image files seen so far, by the bytes they were read from: hashed
/// once while they live.
static IMAGE_IDS: Mutex<Vec<ImageContent>> = Mutex::new(Vec::new());

/// An image file's bytes, held weakly, and their content id.
type ImageContent = (Weak<[u8]>, [u8; 32]);

fn image_content_id(bytes: &Arc<[u8]>) -> [u8; 32] {
    let mut ids = IMAGE_IDS.lock().unwrap_or_else(PoisonError::into_inner);
    ids.retain(|(weak, _)| weak.strong_count() > 0);
    if let Some((_, id)) = ids
        .iter()
        .find(|(weak, _)| weak.upgrade().is_some_and(|b| Arc::ptr_eq(&b, bytes)))
    {
        return *id;
    }
    let id = content_id(bytes);
    ids.push((Arc::downgrade(bytes), id));
    id
}

/// A writer feeding a hash.
struct Hashing<'h>(&'h mut Sha256);

impl fmt::Write for Hashing<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.update(s.as_bytes());
        Ok(())
    }
}

/// What a warp's source draws, as a SHA-256: its items as written out, and the content of
/// every image they name and of the faces the painter draws glyphs from, so equal ids draw
/// equal pixels.
fn content_key(warp: &Warp, list: &DisplayList, faces: [u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    // Writing into a hash cannot fail.
    let _ = write!(Hashing(&mut h), "{:?}", warp.source());
    let mut images: Vec<ImageId> = Vec::new();
    let source = warp.source();
    let masks = source.mask.iter().flat_map(|m| m.items.iter());
    for item in source.items.iter().chain(masks) {
        let _ = item.visit(&mut |item| {
            if let Item::Picture(p) = item {
                images.push(p.image());
            }
            Ok(())
        });
    }
    images.sort();
    images.dedup();
    for id in images {
        if let Some(image) = list.image(id) {
            h.update(image_content_id(&image.bytes));
        }
    }
    h.update(faces);
    h.finalize().into()
}

/// How many times the target's pixels a warp's buffer may hold: a source seen at its full
/// size and turned keeps its detail, and a source scaled far past the target is drawn at
/// the scale that fits.
const BUFFER_TARGETS: f64 = 4.0;

impl Painter<'_> {
    pub(crate) fn warp(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        warp: &Warp,
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        if warp.cells().is_empty() {
            return Ok(());
        }
        let area = warp.area();
        // The device pixels a source unit takes, along the larger axis.
        let [a, b, c, d, _, _] = at.as_coeffs();
        let mut scale = libm::hypot(a, b).max(libm::hypot(c, d));
        let budget = (f64::from(target.width) * f64::from(target.height) * BUFFER_TARGETS)
            .min(MAX_PIXELS as f64);
        let pixels = area.width * area.height * scale * scale;
        if !(pixels.is_finite() && scale > 0.0) {
            return Ok(());
        }
        if pixels > budget {
            scale *= (budget / pixels).sqrt();
        }
        // Within the budget, so each side fits the engine's.
        let (w, h) = (
            (area.width * scale).ceil().max(1.0) as u32,
            (area.height * scale).ceil().max(1.0) as u32,
        );
        let to_buffer = kurbo::Affine::scale(scale) * kurbo::Affine::translate((-area.x, -area.y));
        let key = WarpKey {
            content: content_key(warp, list, faces_key(self.faces())),
            width: w,
            height: h,
            placed: to_buffer.as_coeffs().map(f64::to_bits),
        };
        // The lookup is its own statement, so the lock is released before a buffer is drawn.
        let found = cache().get(&key);
        let pixels = if let Some(pixels) = found {
            self.warped.1 += 1;
            pixels
        } else {
            let mut buffer = Target::new(w, h)?;
            self.group(&mut buffer, list, warp.source(), to_buffer)?;
            let pixels = Arc::new(buffer.finish());
            self.warped.0 += 1;
            cache().insert(key, pixels.clone());
            pixels
        };
        let Some(reach) = warp
            .bounds()
            .and_then(|b| Reach::of(b, at, target.width, target.height))
        else {
            return Ok(());
        };
        let drawn = laid(warp.cells(), &pixels, at, to_buffer, reach);
        let (x, y) = (f64::from(reach.x), f64::from(reach.y));
        let ctx = &mut target.ctx;
        ctx.set_transform(kurbo::Affine::IDENTITY);
        ctx.set_paint_transform(kurbo::Affine::translate((x, y)));
        ctx.set_paint(Image {
            image: ImageSource::Pixmap(Arc::new(drawn)),
            sampler: ImageSampler {
                x_extend: Extend::Pad,
                y_extend: Extend::Pad,
                quality: ImageQuality::Low,
                alpha: 1.0,
            },
        });
        ctx.fill_rect(&kurbo::Rect::new(
            x,
            y,
            x + f64::from(reach.width),
            y + f64::from(reach.height),
        ));
        ctx.reset_paint_transform();
        Ok(())
    }
}
