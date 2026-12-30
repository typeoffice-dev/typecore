//! Warps: the source drawn once into a buffer at the device's scale, then read by each cell of a
//! sheet or each plane of a solid.
//!
//! The buffer's pixels are sampled bilinearly, clamped at its edges. A pixel belongs to the
//! cell its middle lies in (`cells`), so cells sharing an edge or a corner leave no gap between
//! them and the same list gives the same pixels on every target. The planes of a solid are found
//! at several places of a pixel, the nearest at each (`solid`).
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
use typecore_draw::{DisplayList, ImageId, Item, Rect, Surface, Warp};
use vello_cpu::kurbo;
use vello_cpu::peniko::{Extend, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap};

use crate::MAX_PIXELS;
use crate::canvas::{Painter, Target};
use crate::error::RasterError;
use crate::print::{content_id, faces_key};

use self::cells::{Reach, laid};
use self::solid::seen;

mod cells;
mod solid;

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

/// Where a warp's source is drawn: its buffer's size, and the map taking the source's space to
/// the buffer's pixels.
struct Grid {
    width: u32,
    height: u32,
    to_buffer: kurbo::Affine,
}

impl Grid {
    /// The source units of `area` along each axis as the target's pixels, no more of them than the
    /// buffer may hold; `None` for a map that leaves nothing of it.
    fn scales(area: Rect, at: kurbo::Affine, target: &Target) -> Option<[f64; 2]> {
        let [a, b, c, d, _, _] = at.as_coeffs();
        let scales = [libm::hypot(a, b), libm::hypot(c, d)];
        let budget = (f64::from(target.width) * f64::from(target.height) * BUFFER_TARGETS)
            .min(MAX_PIXELS as f64);
        let pixels = area.width * scales[0] * area.height * scales[1];
        if !(pixels.is_finite() && pixels > 0.0) {
            return None;
        }
        let less = (budget / pixels).sqrt().min(1.0);
        Some(scales.map(|s| s * less))
    }

    /// The buffer of a sheet: the same scale along both axes, the larger of the two.
    fn even(area: Rect, at: kurbo::Affine, target: &Target) -> Option<Self> {
        let [a, b, c, d, _, _] = at.as_coeffs();
        let mut scale = libm::hypot(a, b).max(libm::hypot(c, d));
        let budget = (f64::from(target.width) * f64::from(target.height) * BUFFER_TARGETS)
            .min(MAX_PIXELS as f64);
        let pixels = area.width * area.height * scale * scale;
        if !(pixels.is_finite() && scale > 0.0) {
            return None;
        }
        if pixels > budget {
            scale *= (budget / pixels).sqrt();
        }
        // Within the budget, so each side fits the engine's.
        Some(Self {
            width: (area.width * scale).ceil().max(1.0) as u32,
            height: (area.height * scale).ceil().max(1.0) as u32,
            to_buffer: kurbo::Affine::scale(scale) * kurbo::Affine::translate((-area.x, -area.y)),
        })
    }

    /// The buffer of a solid seen from any side: the edges of `area` on its own, so that what is
    /// drawn up to them covers its outermost pixels whole and a plane reads them up to its edge.
    fn whole(area: Rect, at: kurbo::Affine, target: &Target) -> Option<Self> {
        let [sx, sy] = Self::scales(area, at, target)?;
        let (width, height) = (
            (area.width * sx).ceil().max(1.0),
            (area.height * sy).ceil().max(1.0),
        );
        Some(Self {
            width: width as u32,
            height: height as u32,
            to_buffer: kurbo::Affine::scale_non_uniform(width / area.width, height / area.height)
                * kurbo::Affine::translate((-area.x, -area.y)),
        })
    }

    /// The buffer of a drawing seen where it lies, turned with its group or not: the target's own
    /// pixels, as many of them as `area` covers.
    fn in_place(area: Rect, at: kurbo::Affine, target: &Target) -> Option<Self> {
        let reach = Reach::of(area, at, target.width, target.height)?;
        Some(Self {
            width: u32::from(reach.width),
            height: u32::from(reach.height),
            to_buffer: kurbo::Affine::translate((-f64::from(reach.x), -f64::from(reach.y))) * at,
        })
    }
}

impl Painter<'_> {
    pub(crate) fn warp(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        warp: &Warp,
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        let Some(reach) = warp
            .bounds()
            .and_then(|b| Reach::of(b, at, target.width, target.height))
        else {
            return Ok(());
        };
        let area = warp.area();
        let drawn = match warp.surface() {
            Surface::Sheet(cells) => {
                let Some(grid) = Grid::even(area, at, target) else {
                    return Ok(());
                };
                let pixels = self.warp_source(list, warp, &grid)?;
                laid(cells, &pixels, at, grid.to_buffer, reach)
            }
            Surface::Solid(solid) => {
                let grid = if !solid.shows_drawing() {
                    None
                } else if solid.is_flat() {
                    Grid::in_place(area, at, target)
                } else {
                    Grid::whole(area, at, target)
                };
                let pixels = match &grid {
                    Some(grid) => Some(self.warp_source(list, warp, grid)?),
                    None => None,
                };
                let to_buffer = grid.map_or(kurbo::Affine::IDENTITY, |grid| grid.to_buffer);
                seen(solid, pixels.as_deref(), at, to_buffer, reach)
            }
        };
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

    /// The source of `warp` drawn into the buffer `grid` gives it, or the one kept from drawing it
    /// so before.
    fn warp_source(
        &mut self,
        list: &DisplayList,
        warp: &Warp,
        grid: &Grid,
    ) -> Result<Arc<Pixmap>, RasterError> {
        let key = WarpKey {
            content: content_key(warp, list, faces_key(self.faces())),
            width: grid.width,
            height: grid.height,
            placed: grid.to_buffer.as_coeffs().map(f64::to_bits),
        };
        // The lookup is its own statement, so the lock is released before a buffer is drawn.
        let found = cache().get(&key);
        if let Some(pixels) = found {
            self.warped.1 += 1;
            return Ok(pixels);
        }
        let mut buffer = Target::new(grid.width, grid.height)?;
        self.group(&mut buffer, list, warp.source(), grid.to_buffer)?;
        let pixels = Arc::new(buffer.finish());
        self.warped.0 += 1;
        cache().insert(key, pixels.clone());
        Ok(pixels)
    }
}
