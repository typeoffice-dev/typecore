//! Decoded pictures kept between raster calls by a caller that owns the cache.
//!
//! A raster call keeps nothing of its own once it returns; a caller that draws the same
//! pictures again (a viewer redrawing a slide after an edit) passes an [`ImageCache`], and a
//! picture already decoded is taken from it. A picture is keyed by the BLAKE3 hash of its bytes,
//! its format and its decoded size, so a changed picture is a new key and an edit needs no
//! invalidation. The least recently used pictures are dropped past the byte budget.
//!
//! A caller that holds a picture's pixels before any raster call decodes it (an editor that
//! made a picture it hands to the deck) keeps them under that picture's key
//! ([`ImageCache::seed`]), so the first raster of it decodes nothing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use typecore_draw::{ImageData, ImageFormat};
use typecore_image::ImageError;
use vello_cpu::Pixmap;

use crate::canvas::bytes_key;
use crate::error::RasterError;
use crate::picture::eight_bit_pixmap;

/// The byte budget of [`ImageCache::default`]: the pixels of about five 12-megapixel photos.
pub const IMAGE_CACHE_BYTES: usize = 256 << 20;

/// How many pictures' digests are remembered by where their bytes live, so bytes drawn
/// again are not hashed again; past it the memo starts over.
const DIGEST_MEMO: usize = 1024;

/// How many pictures that did not decode are remembered; past it the memo starts over. A part
/// that changes has other bytes and so another key, and its old entry goes with the memo.
pub(crate) const FAILED_MEMO: usize = 256;

/// A picture's identity: the digest of its bytes, their format and the decoded size.
type Key = ([u8; 32], ImageFormat, u32, u32);

/// Bytes by where they live, held, and their digest.
type Digested = (Arc<[u8]>, [u8; 32]);

/// Decoded pictures shared by raster calls, bounded by a byte budget. It may be shared
/// among threads; a lookup holds its lock only to find or insert, never while decoding.
#[derive(Debug)]
pub struct ImageCache {
    budget: usize,
    inner: Mutex<Inner>,
    /// How many pictures' bytes were hashed, once for each bytes' address.
    hashed: AtomicU64,
}

#[derive(Debug, Default)]
struct Inner {
    /// Digests by where the bytes live; the bytes are held, so the address is not reused
    /// by other bytes while the entry stands.
    digests: HashMap<(usize, usize), Digested>,
    /// Pictures and the use they were last taken at.
    pictures: HashMap<Key, (Arc<Pixmap>, u64)>,
    /// Pictures that did not decode and why, without the decoder's words ([`compact`]): a
    /// picture is tried once, not on every draw, and at most [`FAILED_MEMO`] are kept.
    failed: HashMap<Key, ImageError>,
    bytes: usize,
    clock: u64,
}

impl Default for ImageCache {
    fn default() -> Self {
        Self::new(IMAGE_CACHE_BYTES)
    }
}

impl ImageCache {
    /// An empty cache holding at most `budget` bytes of pixels.
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            inner: Mutex::new(Inner::default()),
            hashed: AtomicU64::new(0),
        }
    }

    /// How many times the cache hashed a picture's bytes: once for the bytes at an address, however
    /// often the picture is drawn, while the memo of addresses holds it.
    pub fn hashed(&self) -> u64 {
        self.hashed.load(Ordering::Relaxed)
    }

    /// The bytes of pixels the cache holds.
    pub fn bytes(&self) -> usize {
        self.lock().bytes
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A panic while holding the lock leaves the maps consistent: every change is one
        // insert or remove.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The key of `image`, its digest computed once for the bytes it points at.
    pub(crate) fn key(&self, image: &ImageData) -> Key {
        let at = bytes_key(&image.bytes);
        if let Some((_, digest)) = self.lock().digests.get(&at) {
            return (*digest, image.format, image.width, image.height);
        }
        let digest: [u8; 32] = *blake3::hash(&image.bytes).as_bytes();
        self.hashed.fetch_add(1, Ordering::Relaxed);
        let mut inner = self.lock();
        if inner.digests.len() >= DIGEST_MEMO {
            inner.digests.clear();
        }
        inner.digests.insert(at, (image.bytes.clone(), digest));
        (digest, image.format, image.width, image.height)
    }

    /// Keeps `rgba` as the decoded pixels of `image`, as a raster call would keep them once it
    /// decoded it: straight RGBA, eight bits a channel, `image`'s width and height. The pixels
    /// must be what decoding `image` gives; the entry is kept and dropped like any other, under
    /// the cache's budget, and a picture of other bytes has another key.
    ///
    /// # Errors
    ///
    /// [`RasterError::Pixels`] when `rgba` is not `image`'s size, and
    /// [`RasterError::TooLarge`] for a size the engine cannot hold.
    pub fn seed(&self, image: &ImageData, rgba: Vec<u8>) -> Result<(), RasterError> {
        let expected = u64::from(image.width) * u64::from(image.height) * 4;
        if rgba.len() as u64 != expected {
            return Err(RasterError::Pixels {
                given: rgba.len(),
                width: image.width,
                height: image.height,
            });
        }
        let pixmap = eight_bit_pixmap(rgba, image.width, image.height)?;
        let key = self.key(image);
        self.put(key, Arc::new(pixmap));
        Ok(())
    }

    /// Why the picture under `key` did not decode, when a raster call tried it before.
    pub(crate) fn failed(&self, key: &Key) -> Option<ImageError> {
        self.lock().failed.get(key).cloned()
    }

    /// Keeps that the picture under `key` does not decode, and why ([`compact`]). The bytes
    /// that failed are held under their digest, so the entry stands for them alone.
    pub(crate) fn fail(&self, key: Key, error: ImageError) {
        let mut inner = self.lock();
        if inner.failed.len() >= FAILED_MEMO {
            inner.failed.clear();
        }
        inner.failed.insert(key, compact(error));
    }

    /// How many pictures that did not decode the cache remembers.
    #[cfg(test)]
    pub(crate) fn failed_count(&self) -> usize {
        self.lock().failed.len()
    }

    /// The picture under `key`, if the cache holds it.
    pub(crate) fn get(&self, key: &Key) -> Option<Arc<Pixmap>> {
        let mut inner = self.lock();
        inner.clock += 1;
        let now = inner.clock;
        inner.pictures.get_mut(key).map(|(pixmap, used)| {
            *used = now;
            pixmap.clone()
        })
    }

    /// Keeps `pixmap` under `key`, dropping the least recently used pictures past the
    /// budget; a picture larger than the whole budget is not kept.
    pub(crate) fn put(&self, key: Key, pixmap: Arc<Pixmap>) {
        let size = pixmap.data().len() * 4;
        if size > self.budget {
            return;
        }
        let mut inner = self.lock();
        inner.clock += 1;
        let now = inner.clock;
        if let Some((old, _)) = inner.pictures.insert(key, (pixmap, now)) {
            inner.bytes -= old.data().len() * 4;
        }
        inner.bytes += size;
        while inner.bytes > self.budget {
            let Some(oldest) = inner
                .pictures
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| *k)
            else {
                break;
            };
            if let Some((gone, _)) = inner.pictures.remove(&oldest) {
                inner.bytes -= gone.data().len() * 4;
            }
        }
    }
}

/// `error` without the decoder's own words, the kind a raster reports for a picture that does
/// not decode: every report of the same picture is the same, and an entry holds no text.
pub(crate) fn compact(error: ImageError) -> ImageError {
    match error {
        ImageError::Malformed(_) => ImageError::Malformed(String::new()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However many distinct pictures fail, the cache keeps at most `FAILED_MEMO` of them, each
    /// without the decoder's words.
    #[test]
    fn the_failed_pictures_stay_within_their_cap_and_hold_no_text() {
        let cache = ImageCache::default();
        for i in 0..(FAILED_MEMO * 4) as u32 {
            let mut digest = [0u8; 32];
            digest[..4].copy_from_slice(&i.to_le_bytes());
            let key = (digest, ImageFormat::Png, 1, 1);
            cache.fail(key, ImageError::Malformed("x".repeat(4096)));
            assert!(cache.failed_count() <= FAILED_MEMO, "{i}");
            assert_eq!(
                cache.failed(&key),
                Some(ImageError::Malformed(String::new()))
            );
        }
    }
}
