//! TIFF: the file's first image, stripped or tiled, chunky or planar,
//! uncompressed or compressed with PackBits, LZW, Deflate or CCITT fax.
//!
//! Grey at 1, 2, 4, 8 or 16 bits, grey with alpha, RGB and RGBA at 8 or 16
//! bits, and CMYK at 8 or 16 bits (with or without alpha) converted to RGB.
//! An associated (premultiplied) alpha is divided back out. A palette TIFF
//! is expanded through its colour map ([`crate::tiff_palette`]) and a
//! JPEG-compressed one is decoded stream by stream on the workspace's scalar
//! JPEG path ([`crate::tiff_jpeg`]). Refused: YCbCr and Lab samples outside
//! JPEG, and signed or floating-point samples.
//!
//! A picture past the budget is read one row of strips or tiles at a time
//! ([`Bands`]) into the reduction's sums; a row of strips or tiles of more
//! than [`MAX_HELD_PIXELS`] pixels (a picture stored as one strip) is
//! refused, and so is a picture whose strips or tiles unpack to far more
//! than it shows ([`check_unpacked`]).

use std::io::{Cursor, Read, Seek};

use tiff::decoder::{ChunkType, Decoder, DecodingResult, Limits};
use tiff::tags::Tag;
use tiff::{ColorType, TiffError};

use crate::reduce::{self, Plan, Rows, Within};
use crate::{
    ImageError, MAX_HELD_PIXELS, MAX_PIXELS, MAX_READ_PIXELS, Pixels, Samples, tiff_jpeg,
    tiff_palette, unpremultiply,
};

/// `PlanarConfiguration` 2: each sample in a plane of its own.
const PLANAR: u16 = 2;
/// `ExtraSamples` 1: the extra sample is an associated (premultiplied) alpha.
const ASSOCIATED_ALPHA: u16 = 1;

/// The most bytes a picture's strips or tiles unpack to: eight bytes a pixel, 16-bit RGBA, of the
/// largest picture that is read.
const MAX_UNPACKED: u64 = MAX_READ_PIXELS * 8;

/// What a strip or tile takes besides its bytes, counted with them: its decompressor's tables and
/// window are made anew for each, so a picture in tiles of a few pixels is bounded by their
/// number.
const CHUNK_OVERHEAD: u64 = 16 * 1024;

pub(crate) fn malformed(e: TiffError) -> ImageError {
    ImageError::Malformed(e.to_string())
}

pub(crate) fn decode(bytes: &[u8], budget: Within) -> Result<Pixels, ImageError> {
    let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(malformed)?;
    let (width, height) = decoder.dimensions().map_err(malformed)?;
    let plan = reduce::plan(width, height, budget)?;
    if decoder
        .find_tag_unsigned::<u16>(Tag::Compression)
        .map_err(malformed)?
        == Some(tiff_jpeg::JPEG)
    {
        return tiff_jpeg::decode(bytes, plan);
    }
    if decoder
        .find_tag_unsigned::<u16>(Tag::PhotometricInterpretation)
        .map_err(malformed)?
        == Some(tiff_palette::RGB_PALETTE)
    {
        return tiff_palette::decode(bytes, budget);
    }
    let mut decoder = decoder.with_limits(limits(plan));
    check_unpacked(&mut decoder, plan)?;
    let colour = decoder.colortype().map_err(malformed)?;
    let planar = decoder
        .find_tag_unsigned::<u16>(Tag::PlanarConfiguration)
        .map_err(malformed)?
        == Some(PLANAR);
    let associated = decoder
        .find_tag_unsigned_vec::<u16>(Tag::ExtraSamples)
        .map_err(malformed)?
        .is_some_and(|extra| extra.first() == Some(&ASSOCIATED_ALPHA));
    if plan.reduces() {
        return reduced(&mut decoder, plan, colour, planar, associated);
    }
    let mut result = DecodingResult::U8(Vec::new());
    let layout = decoder
        .read_image_to_buffer(&mut result)
        .map_err(malformed)?;
    let layout_of = Layout {
        pixels: width as usize * height as usize,
        width: width as usize,
        planar,
    };
    let rgba = match (colour, result) {
        (ColorType::Gray(bits @ (1 | 2 | 4)), DecodingResult::U8(v)) => {
            Samples::Eight(packed_grey(&v, bits, &layout_of)?)
        }
        (colour, DecodingResult::U8(v)) => {
            check_complete(v.len(), layout.complete_len)?;
            let mut out = widen(&v, colour, 8, &layout_of)?;
            if associated {
                out = out
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(unpremultiply)
                    .collect();
            }
            Samples::Eight(out)
        }
        (colour, DecodingResult::U16(v)) => {
            check_complete(v.len() * 2, layout.complete_len)?;
            let mut out = widen(&v, colour, 16, &layout_of)?;
            if associated {
                out = out
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(unpremultiply16)
                    .collect();
            }
            Samples::Sixteen(out)
        }
        _ => {
            return Err(ImageError::Malformed(String::from(
                "signed or floating-point samples",
            )));
        }
    };
    Ok(Pixels {
        width,
        height,
        samples: rgba,
    })
}

/// The decoder's buffer limit: eight bytes a pixel of a whole picture (a
/// 16-bit RGBA or CMYK picture at the budget; one needing more, 16-bit CMYK
/// with alpha, is refused), ten bytes a pixel of a reduced picture's row of
/// strips or tiles.
pub(crate) fn limits(plan: Plan) -> Limits {
    let mut limits = Limits::default();
    let bytes = if plan.reduces() {
        MAX_HELD_PIXELS * 10
    } else {
        MAX_PIXELS * 8
    };
    limits.decoding_buffer_size = usize::try_from(bytes).unwrap_or(usize::MAX);
    limits
}

/// The width and height of a strip or tile of the image `decoder` stands at.
fn chunk_size<R: Read + Seek>(decoder: &Decoder<R>, plan: Plan) -> (u32, u32) {
    let (width, height) = decoder.chunk_dimensions();
    match decoder.get_chunk_type() {
        ChunkType::Strip => (plan.width, height.min(plan.height)),
        ChunkType::Tile => (width, height),
    }
}

/// The pixels of four bytes that unpacking the strips or tiles of `bytes` goes through, or that
/// their JPEG streams may hold; `None` for a file that is refused before.
pub(crate) fn read_pixels(bytes: &[u8]) -> Option<u64> {
    let mut decoder = Decoder::new(Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions().ok()?;
    let plan = reduce::plan(width, height, MAX_PIXELS).ok()?;
    if decoder.find_tag_unsigned::<u16>(Tag::Compression).ok()? == Some(tiff_jpeg::JPEG) {
        let (chunk_w, chunk_h) = chunk_size(&decoder, plan);
        return Some(tiff_jpeg::most_pixels(plan, chunk_w, chunk_h));
    }
    let unpacked = unpacked(&mut decoder, plan).ok()?;
    (unpacked.whole <= MAX_UNPACKED).then_some(unpacked.whole / 4)
}

/// What a picture's strips or tiles unpack to, in bytes.
struct Unpacked {
    /// One row of a strip or tile.
    row: u64,
    /// All of them, with [`CHUNK_OVERHEAD`] for each.
    whole: u64,
}

/// Refuses a picture whose strips or tiles unpack to more than [`MAX_UNPACKED`] bytes together,
/// or to more in one row than the decoder may hold.
///
/// # Errors
///
/// [`ImageError::TooLarge`] for such a picture, [`ImageError::Malformed`] for tags the decoder
/// cannot read.
pub(crate) fn check_unpacked<R: Read + Seek>(
    decoder: &mut Decoder<R>,
    plan: Plan,
) -> Result<(), ImageError> {
    let unpacked = unpacked(decoder, plan)?;
    let most_in_a_row = limits(plan).decoding_buffer_size as u64;
    if unpacked.row > most_in_a_row || unpacked.whole > MAX_UNPACKED {
        return Err(ImageError::TooLarge {
            width: plan.width,
            height: plan.height,
        });
    }
    Ok(())
}

/// What the strips or tiles of the image `decoder` stands at unpack to. The decoder unpacks each
/// of the picture's rows over the whole width of the tiles it crosses and over every sample a
/// pixel states, and drops what lies past the picture and what is not drawn. A tile states its
/// width, and a pixel its samples, apart from the picture's size, and many tiles can name the
/// same packed bytes.
fn unpacked<R: Read + Seek>(decoder: &mut Decoder<R>, plan: Plan) -> Result<Unpacked, ImageError> {
    let mut number = |tag| decoder.find_tag_unsigned::<u16>(tag).map_err(malformed);
    let samples = number(Tag::SamplesPerPixel)?.unwrap_or(1);
    let planar = number(Tag::PlanarConfiguration)? == Some(PLANAR);
    let bits = decoder
        .find_tag_unsigned_vec::<u16>(Tag::BitsPerSample)
        .map_err(malformed)?
        .and_then(|bits| bits.first().copied())
        .unwrap_or(1);
    let (chunk_w, chunk_h) = chunk_size(decoder, plan);
    let across = u64::from(plan.width.div_ceil(chunk_w.max(1)));
    let down = u64::from(plan.height.div_ceil(chunk_h.max(1)));
    let (in_a_plane, planes) = if planar { (1, samples) } else { (samples, 1) };
    // A row's bits, a product of 32, 16 and 16 bits, fit 64; the product over the rows may not.
    let row = (u64::from(chunk_w) * u64::from(bits) * u64::from(in_a_plane)).div_ceil(8);
    let whole = row
        .checked_mul(u64::from(plan.height))
        .and_then(|bytes| bytes.checked_add(down * CHUNK_OVERHEAD))
        .and_then(|bytes| bytes.checked_mul(across))
        .and_then(|bytes| bytes.checked_mul(u64::from(planes)));
    Ok(Unpacked {
        row,
        whole: whole.unwrap_or(u64::MAX),
    })
}

/// The samples of one row of strips or tiles, each plane's rows after the
/// previous plane's.
pub(crate) enum Band {
    U8(Vec<u8>),
    U16(Vec<u16>),
}

/// A picture's strips or tiles taken a row at a time.
pub(crate) struct Bands {
    width: usize,
    height: usize,
    chunk_w: usize,
    chunk_h: usize,
    across: usize,
    down: usize,
    planes: usize,
    /// The bits one pixel holds in one plane.
    plane_bits: usize,
}

impl Bands {
    /// The strips or tiles of the image `decoder` stands at, `planes` planes
    /// of `plane_bits` bits a pixel.
    ///
    /// # Errors
    ///
    /// [`ImageError::TooLarge`] for a row of strips or tiles past
    /// [`MAX_HELD_PIXELS`].
    pub(crate) fn new<R: Read + Seek>(
        decoder: &Decoder<R>,
        plan: Plan,
        planes: usize,
        plane_bits: usize,
    ) -> Result<Self, ImageError> {
        let (width, height) = (plan.width as usize, plan.height as usize);
        let (chunk_w, chunk_h) = chunk_size(decoder, plan);
        let (chunk_w, chunk_h) = (chunk_w as usize, chunk_h as usize);
        if chunk_w == 0 || chunk_h == 0 {
            return Err(ImageError::Malformed(String::from(
                "an empty strip or tile",
            )));
        }
        let across = width.div_ceil(chunk_w);
        // In 64 bits: a strip or tile states its size freely, and on a 32-bit target the
        // product could wrap below the bound.
        let held = [across, chunk_w, chunk_h.min(height)]
            .iter()
            .try_fold(1u64, |n, &side| n.checked_mul(side as u64));
        if held.is_none_or(|n| n > MAX_HELD_PIXELS) {
            return Err(ImageError::TooLarge {
                width: plan.width,
                height: plan.height,
            });
        }
        Ok(Self {
            width,
            height,
            chunk_w,
            chunk_h,
            across,
            down: height.div_ceil(chunk_h),
            planes,
            plane_bits,
        })
    }

    /// How many rows of strips or tiles the picture holds.
    pub(crate) fn count(&self) -> usize {
        self.down
    }

    /// The image rows row `r` of strips or tiles holds.
    pub(crate) fn rows(&self, r: usize) -> usize {
        self.chunk_h.min(self.height - r * self.chunk_h)
    }

    /// The bytes of one image row in one plane.
    pub(crate) fn row_bytes(&self) -> usize {
        (self.width * self.plane_bits).div_ceil(8)
    }

    /// Row `r` of strips or tiles, read from `decoder`.
    ///
    /// # Errors
    ///
    /// [`ImageError::Malformed`] for a chunk the decoder cannot read or one
    /// holding fewer samples than its place in the picture.
    pub(crate) fn read<R: Read + Seek>(
        &self,
        decoder: &mut Decoder<R>,
        r: usize,
    ) -> Result<Band, ImageError> {
        let rows = self.rows(r);
        let plane_len = self.row_bytes() * rows;
        let mut band: Option<Band> = None;
        for p in 0..self.planes {
            for c in 0..self.across {
                let index = (p * self.down + r) * self.across + c;
                let chunk = decoder
                    .read_chunk(u32::try_from(index).map_err(|_| short())?)
                    .map_err(malformed)?;
                let cols = self.chunk_w.min(self.width - c * self.chunk_w);
                let place = Place {
                    plane_at: p * plane_len,
                    row_bytes: self.row_bytes(),
                    x_bytes: c * self.chunk_w * self.plane_bits / 8,
                    chunk_row_bytes: (cols * self.plane_bits).div_ceil(8),
                    rows,
                };
                let len = plane_len * self.planes;
                match (chunk, &mut band) {
                    (DecodingResult::U8(v), None) => {
                        let mut b = vec![0u8; len];
                        place.copy(&v, &mut b, 1)?;
                        band = Some(Band::U8(b));
                    }
                    (DecodingResult::U8(v), Some(Band::U8(b))) => place.copy(&v, b, 1)?,
                    (DecodingResult::U16(v), None) => {
                        let mut b = vec![0u16; len / 2];
                        place.copy(&v, &mut b, 2)?;
                        band = Some(Band::U16(b));
                    }
                    (DecodingResult::U16(v), Some(Band::U16(b))) => place.copy(&v, b, 2)?,
                    _ => {
                        return Err(ImageError::Malformed(String::from(
                            "signed or floating-point samples",
                        )));
                    }
                }
            }
        }
        band.ok_or_else(short)
    }
}

fn short() -> ImageError {
    ImageError::Malformed(String::from("fewer samples than pixels"))
}

/// Where one chunk's rows go in its band, in bytes.
struct Place {
    plane_at: usize,
    row_bytes: usize,
    x_bytes: usize,
    chunk_row_bytes: usize,
    rows: usize,
}

impl Place {
    /// The chunk's `rows` rows copied into `band`, samples of `size` bytes.
    fn copy<T: Copy>(&self, chunk: &[T], band: &mut [T], size: usize) -> Result<(), ImageError> {
        let from_row = self.chunk_row_bytes / size;
        if chunk.len() < from_row * self.rows {
            return Err(short());
        }
        for y in 0..self.rows {
            let to = (self.plane_at + y * self.row_bytes + self.x_bytes) / size;
            let line = band.get_mut(to..to + from_row).ok_or_else(short)?;
            line.copy_from_slice(&chunk[y * from_row..(y + 1) * from_row]);
        }
        Ok(())
    }
}

/// The samples of `colour` a pixel holds.
fn channels(colour: ColorType) -> Result<usize, ImageError> {
    match colour {
        ColorType::Gray(_) => Ok(1),
        ColorType::GrayA(_) | ColorType::Multiband { num_samples: 2, .. } => Ok(2),
        ColorType::RGB(_) => Ok(3),
        ColorType::RGBA(_) | ColorType::CMYK(_) => Ok(4),
        ColorType::CMYKA(_) => Ok(5),
        other => Err(ImageError::Malformed(format!(
            "{other:?} samples are not decoded"
        ))),
    }
}

/// A picture past the budget read a row of strips or tiles at a time into
/// `plan`'s reduction.
fn reduced<R: Read + Seek>(
    decoder: &mut Decoder<R>,
    plan: Plan,
    colour: ColorType,
    planar: bool,
    associated: bool,
) -> Result<Pixels, ImageError> {
    let bits = usize::from(colour.bit_depth());
    let spp = channels(colour)?;
    let (planes, plane_bits) = if planar { (spp, bits) } else { (1, spp * bits) };
    let bands = Bands::new(decoder, plan, planes, plane_bits)?;
    let width = plan.width as usize;
    let samples = if bits == 16 {
        let mut rows = Rows::<u16>::new(plan);
        for r in 0..bands.count() {
            let Band::U16(v) = bands.read(decoder, r)? else {
                return Err(short());
            };
            let layout = Layout {
                pixels: width * bands.rows(r),
                width,
                planar,
            };
            let mut out = widen(&v, colour, 16, &layout)?;
            if associated {
                out.as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|px| *px = unpremultiply16(px));
            }
            out.chunks_exact(width * 4).for_each(|row| rows.push(row));
        }
        Samples::Sixteen(rows.finish()?)
    } else {
        let mut rows = Rows::<u8>::new(plan);
        for r in 0..bands.count() {
            let Band::U8(v) = bands.read(decoder, r)? else {
                return Err(short());
            };
            let layout = Layout {
                pixels: width * bands.rows(r),
                width,
                planar,
            };
            let mut out = match colour {
                ColorType::Gray(bits @ (1 | 2 | 4)) => packed_grey(&v, bits, &layout)?,
                _ => widen(&v, colour, 8, &layout)?,
            };
            if associated {
                out.as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|px| *px = unpremultiply(px));
            }
            out.chunks_exact(width * 4).for_each(|row| rows.push(row));
        }
        Samples::Eight(rows.finish()?)
    };
    Ok(Pixels {
        width: plan.out_width(),
        height: plan.out_height(),
        samples,
    })
}

/// The image's shape, which a sample is found in.
struct Layout {
    pixels: usize,
    width: usize,
    planar: bool,
}

/// Refuses a buffer holding less than the whole image: the planes of a
/// planar image the decoder could not fit.
fn check_complete(read: usize, complete: usize) -> Result<(), ImageError> {
    if read < complete {
        return Err(ImageError::Malformed(String::from(
            "the image's planes do not fit the budget",
        )));
    }
    Ok(())
}

/// A sample type of 8 or 16 bits.
trait Sample: Copy {
    const MAX: Self;
    fn wide(self) -> u32;
    fn narrow(v: u32) -> Self;
}

impl Sample for u8 {
    const MAX: Self = u8::MAX;
    fn wide(self) -> u32 {
        u32::from(self)
    }
    fn narrow(v: u32) -> Self {
        u8::try_from(v).unwrap_or(u8::MAX)
    }
}

impl Sample for u16 {
    const MAX: Self = u16::MAX;
    fn wide(self) -> u32 {
        u32::from(self)
    }
    fn narrow(v: u32) -> Self {
        u16::try_from(v).unwrap_or(u16::MAX)
    }
}

/// Samples of `colour` (8 or 16 bits each, chunky or planar) widened to
/// RGBA.
fn widen<T: Sample>(
    samples: &[T],
    colour: ColorType,
    depth: u8,
    layout: &Layout,
) -> Result<Vec<T>, ImageError> {
    let channels = match colour {
        ColorType::Gray(d) if d == depth => 1,
        // A grey image with alpha reads as two bands.
        ColorType::GrayA(d)
        | ColorType::Multiband {
            bit_depth: d,
            num_samples: 2,
        } if d == depth => 2,
        ColorType::RGB(d) if d == depth => 3,
        ColorType::RGBA(d) | ColorType::CMYK(d) if d == depth => 4,
        ColorType::CMYKA(d) if d == depth => 5,
        other => {
            return Err(ImageError::Malformed(format!(
                "{other:?} samples are not decoded"
            )));
        }
    };
    let cmyk = matches!(colour, ColorType::CMYK(_) | ColorType::CMYKA(_));
    if samples.len() < layout.pixels * channels {
        return Err(ImageError::Malformed(String::from(
            "fewer samples than pixels",
        )));
    }
    let at = |px: usize, c: usize| {
        if layout.planar {
            samples[c * layout.pixels + px]
        } else {
            samples[px * channels + c]
        }
    };
    let mut out = Vec::with_capacity(layout.pixels * 4);
    for px in 0..layout.pixels {
        let s = |c| at(px, c);
        let pixel = match (channels, cmyk) {
            (1, _) => [s(0), s(0), s(0), T::MAX],
            (2, _) => [s(0), s(0), s(0), s(1)],
            (3, _) => [s(0), s(1), s(2), T::MAX],
            (4, false) => [s(0), s(1), s(2), s(3)],
            (4, true) => cmyk_to_rgba(s(0), s(1), s(2), s(3), T::MAX),
            _ => cmyk_to_rgba(s(0), s(1), s(2), s(3), s(4)),
        };
        out.extend_from_slice(&pixel);
    }
    Ok(out)
}

/// One CMYK pixel as RGB, each colour `(max - c) * (max - k) / max`
/// rounded to the nearest level.
fn cmyk_to_rgba<T: Sample>(c: T, m: T, y: T, k: T, alpha: T) -> [T; 4] {
    let max = T::MAX.wide();
    let ink = |v: T| T::narrow(((max - v.wide()) * (max - k.wide()) + max / 2) / max);
    [ink(c), ink(m), ink(y), alpha]
}

/// One sample of `bits` bits from rows of packed samples, the first in
/// the high bits of each byte and each row starting on a byte.
fn packed(row_bytes: &[u8], x: usize, bits: u8) -> u8 {
    let bit = x * usize::from(bits);
    let byte = row_bytes.get(bit / 8).copied().unwrap_or(0);
    let shift = 8 - usize::from(bits) - bit % 8;
    (byte >> shift) & ((1u8 << bits) - 1)
}

/// The packed samples of each row of a one-sample image, `bits` each.
fn packed_rows(v: &[u8], bits: u8, layout: &Layout) -> Result<Vec<u8>, ImageError> {
    let stride = (layout.width * usize::from(bits)).div_ceil(8);
    let rows = layout.pixels / layout.width.max(1);
    if v.len() < stride * rows {
        return Err(ImageError::Malformed(String::from(
            "fewer samples than pixels",
        )));
    }
    let mut out = Vec::with_capacity(layout.pixels);
    for row in v.chunks_exact(stride.max(1)).take(rows) {
        out.extend((0..layout.width).map(|x| packed(row, x, bits)));
    }
    Ok(out)
}

/// Grey at 1, 2 or 4 bits, each level stretched over 0 to 255.
fn packed_grey(v: &[u8], bits: u8, layout: &Layout) -> Result<Vec<u8>, ImageError> {
    let top = u32::from((1u8 << bits) - 1);
    Ok(packed_rows(v, bits, layout)?
        .into_iter()
        .flat_map(|level| {
            let g = u8::try_from((u32::from(level) * 255 + top / 2) / top).unwrap_or(u8::MAX);
            [g, g, g, u8::MAX]
        })
        .collect())
}

/// One premultiplied 16-bit pixel with its colour divided back out of its
/// alpha, rounded to the nearest level; a transparent pixel stays black.
fn unpremultiply16(px: &[u16; 4]) -> [u16; 4] {
    let a = px[3];
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let channel = |i: usize| {
        let c = u32::from(px[i]);
        u16::try_from((c * 65_535 + u32::from(a) / 2) / u32::from(a)).unwrap_or(u16::MAX)
    };
    [channel(0), channel(1), channel(2), a]
}
