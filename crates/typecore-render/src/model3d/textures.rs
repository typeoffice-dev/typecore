//! A model's textures: its pictures decoded, each once, and how each texture samples one.

use std::collections::HashMap;
use std::sync::Arc;

// glTF's Texture shares its name with this module's own, so it stays written as `gltf::Texture`.
use gltf::texture::{MagFilter, WrappingMode};
use typecore_draw::{ImageData, ImageFormat};
use typecore_image::{MAX_HELD_PIXELS, MAX_READ_PIXELS};

use super::file::{File, data_uri};
use crate::picture_data::picture_size;

/// The most pixels one model's pictures hold once decoded, all images together; an image
/// past it is drawn without (its materials draw their factors alone).
pub(crate) const MAX_DECODED_PIXELS: u64 = 2 * 4096 * 4096;

/// How a texture repeats past its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wrap {
    Clamp,
    Mirror,
    Repeat,
}

/// A decoded picture a material reads, with how it repeats.
#[derive(Clone, Debug)]
pub(crate) struct Texture {
    pub width: u32,
    pub height: u32,
    /// Four bytes per pixel, straight alpha, rows top first.
    pub rgba: Arc<[u8]>,
    pub wrap_s: Wrap,
    pub wrap_t: Wrap,
    /// Whether texels are read nearest rather than blended.
    pub nearest: bool,
}

fn wrap(mode: WrappingMode) -> Wrap {
    match mode {
        WrappingMode::ClampToEdge => Wrap::Clamp,
        WrappingMode::MirroredRepeat => Wrap::Mirror,
        WrappingMode::Repeat => Wrap::Repeat,
    }
}

/// An image's pixels, decoded once and shared by every texture naming it.
#[derive(Debug)]
struct Decoded {
    width: u32,
    height: u32,
    /// Four bytes per pixel, straight alpha, rows top first.
    rgba: Arc<[u8]>,
}

/// A model's pictures, each decoded once however many textures and images name it.
pub(super) struct Images<'a> {
    file: &'a File<'a>,
    /// What each image named so far decoded to.
    decoded: HashMap<usize, Option<Arc<Decoded>>>,
    /// What each buffer view named so far decoded to.
    viewed: HashMap<usize, Option<Arc<Decoded>>>,
    /// The decoded pixels still to be held.
    pub(super) held_left: u64,
    /// The pixels still to be read, as the pictures' files state them.
    pub(super) read_left: u64,
    /// The bytes still to be taken out of the buffers: a file keeps no picture in the bytes of
    /// another.
    bytes_left: usize,
}

impl<'a> Images<'a> {
    /// The pictures of `file`, held within `held` pixels.
    pub(super) fn of(file: &'a File<'a>, held: u64) -> Self {
        Self {
            file,
            decoded: HashMap::new(),
            viewed: HashMap::new(),
            held_left: held,
            read_left: MAX_READ_PIXELS,
            bytes_left: file.buffer_bytes(),
        }
    }

    /// Texture `t`: its image and how it is sampled; `None` where its image is drawn without.
    pub(super) fn texture(&mut self, t: &gltf::Texture<'_>) -> Option<Texture> {
        let image = self.get(t.source().index())?;
        let sampler = t.sampler();
        Some(Texture {
            width: image.width,
            height: image.height,
            rgba: Arc::clone(&image.rgba),
            wrap_s: wrap(sampler.wrap_s()),
            wrap_t: wrap(sampler.wrap_t()),
            nearest: matches!(sampler.mag_filter(), Some(MagFilter::Nearest)),
        })
    }

    /// The pixels of image `index`; `None` for one that cannot be read or would pass a bound,
    /// which its materials then draw without.
    fn get(&mut self, index: usize) -> Option<Arc<Decoded>> {
        if let Some(decoded) = self.decoded.get(&index) {
            return decoded.clone();
        }
        let image = self.file.document.as_json().images.get(index)?;
        let mime = image.mime_type.as_ref().map(|m| m.0.as_str());
        let decoded = match (&image.buffer_view, &image.uri) {
            (Some(view), _) => self.viewed(view.value(), mime),
            (None, Some(uri)) => data_uri(uri).and_then(|bytes| self.decode(bytes.into(), mime)),
            (None, None) => None,
        };
        self.decoded.insert(index, decoded.clone());
        decoded
    }

    /// The pixels of the picture file in buffer view `index`.
    fn viewed(&mut self, index: usize, mime: Option<&str>) -> Option<Arc<Decoded>> {
        if let Some(decoded) = self.viewed.get(&index) {
            return decoded.clone();
        }
        let file = self.file;
        let view = file.document.views().nth(index)?;
        let decoded = file.view(&view).and_then(|bytes| {
            self.bytes_left = self.bytes_left.checked_sub(bytes.len())?;
            self.decode(bytes.into(), mime)
        });
        self.viewed.insert(index, decoded.clone());
        decoded
    }

    /// The picture file `bytes`, of the type `mime` where the model states one, decoded.
    fn decode(&mut self, bytes: Arc<[u8]>, mime: Option<&str>) -> Option<Arc<Decoded>> {
        let stated = picture_size(&bytes).map_or(MAX_HELD_PIXELS, |size| {
            u64::from(size.pixels.0) * u64::from(size.pixels.1)
        });
        self.read_left = self.read_left.checked_sub(stated)?;
        let format = match mime {
            Some("image/jpeg") => ImageFormat::Jpeg,
            Some("image/png") => ImageFormat::Png,
            Some("image/webp") => ImageFormat::Webp,
            _ if bytes.starts_with(&[0xFF, 0xD8]) => ImageFormat::Jpeg,
            _ => ImageFormat::Png,
        };
        let data = ImageData {
            format,
            bytes,
            width: 0,
            height: 0,
        };
        let pixels = typecore_image::decode(&data).ok()?;
        let (width, height) = (pixels.width, pixels.height);
        let count = u64::from(width) * u64::from(height);
        self.held_left = self.held_left.checked_sub(count)?;
        (count > 0).then(|| {
            Arc::new(Decoded {
                width,
                height,
                rgba: pixels.to_rgba8().into(),
            })
        })
    }
}
