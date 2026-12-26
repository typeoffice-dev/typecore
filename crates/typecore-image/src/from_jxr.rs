//! HD Photo (JPEG XR) pictures, the layer PowerPoint keeps of a picture it corrected
//! (`hdphotoN.wdp`): read for the corrections only, never drawn.
//!
//! The container is read here: its first directory names the picture's size, the image
//! codestream and, when the picture has one, the alpha codestream, each by offset and length.
//! Every offset and length is checked against the file before a byte is read. The two
//! codestreams are decoded apart by `openreadout-jpegxr` (BSD-2-Clause), each bounded in the bytes
//! it may allocate by the crate's pixel budget, and the planes are joined into straight RGBA.

use openreadout_jpegxr::{Image, SampleType, decode as decode_codestream};

use crate::reduce::{self, Within};
use crate::{ImageError, MAX_PIXELS, Pixels, Samples};

/// The signature an HD Photo file starts with: little-endian TIFF order, the JPEG XR mark and
/// version 1.
pub(crate) const SIGNATURE: [u8; 4] = [b'I', b'I', 0xBC, 0x01];

const IMAGE_WIDTH: u16 = 0xBC80;
const IMAGE_HEIGHT: u16 = 0xBC81;
const IMAGE_OFFSET: u16 = 0xBCC0;
const IMAGE_BYTE_COUNT: u16 = 0xBCC1;
const ALPHA_OFFSET: u16 = 0xBCC2;
const ALPHA_BYTE_COUNT: u16 = 0xBCC3;

/// The bytes a codestream's decoding may allocate: a picture at the budget of four samples of
/// up to two bytes each.
fn max_bytes() -> usize {
    usize::try_from(MAX_PIXELS * 8).unwrap_or(usize::MAX)
}

fn malformed(why: impl Into<String>) -> ImageError {
    ImageError::Malformed(why.into())
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, ImageError> {
    let b = bytes
        .get(
            at..at
                .checked_add(2)
                .ok_or_else(|| malformed("an offset past the file"))?,
        )
        .ok_or_else(|| malformed("the directory runs past the file"))?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, ImageError> {
    let b = bytes
        .get(
            at..at
                .checked_add(4)
                .ok_or_else(|| malformed("an offset past the file"))?,
        )
        .ok_or_else(|| malformed("the directory runs past the file"))?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// What the container's first directory states.
#[derive(Debug, Default)]
struct Directory {
    width: Option<u32>,
    height: Option<u32>,
    image: (Option<u32>, Option<u32>),
    alpha: (Option<u32>, Option<u32>),
}

/// The first directory of the container `bytes`.
fn directory(bytes: &[u8]) -> Result<Directory, ImageError> {
    if !bytes.starts_with(&SIGNATURE) {
        return Err(malformed("not an HD Photo file"));
    }
    let at =
        usize::try_from(u32_at(bytes, 4)?).map_err(|_| malformed("a directory past the file"))?;
    let count = usize::from(u16_at(bytes, at)?);
    let mut dir = Directory::default();
    for i in 0..count {
        let entry = at + 2 + 12 * i;
        let tag = u16_at(bytes, entry)?;
        let kind = u16_at(bytes, entry + 2)?;
        let n = u32_at(bytes, entry + 4)?;
        // A single SHORT or LONG value stands in the entry itself.
        let value = match (kind, n) {
            (3, 1) => u32::from(u16_at(bytes, entry + 8)?),
            (4, 1) => u32_at(bytes, entry + 8)?,
            _ => continue,
        };
        match tag {
            IMAGE_WIDTH => dir.width = Some(value),
            IMAGE_HEIGHT => dir.height = Some(value),
            IMAGE_OFFSET => dir.image.0 = Some(value),
            IMAGE_BYTE_COUNT => dir.image.1 = Some(value),
            ALPHA_OFFSET => dir.alpha.0 = Some(value),
            ALPHA_BYTE_COUNT => dir.alpha.1 = Some(value),
            _ => {}
        }
    }
    Ok(dir)
}

/// The bytes `(offset, length)` names in `bytes`, checked to lie within it.
fn span<'b>(bytes: &'b [u8], offset: u32, length: u32, what: &str) -> Result<&'b [u8], ImageError> {
    let start =
        usize::try_from(offset).map_err(|_| malformed(format!("the {what} past the file")))?;
    let len =
        usize::try_from(length).map_err(|_| malformed(format!("the {what} past the file")))?;
    let end = start
        .checked_add(len)
        .filter(|&end| end <= bytes.len() && len > 0)
        .ok_or_else(|| malformed(format!("the {what} runs past the file")))?;
    Ok(&bytes[start..end])
}

/// A decoded plane's samples at eight bits, `channels` to a pixel.
fn eight_bit(image: &Image, channels: u32, what: &str) -> Result<Vec<u8>, ImageError> {
    if image.channels != channels {
        return Err(malformed(format!(
            "the {what} has {} channels, not {channels}",
            image.channels
        )));
    }
    match image.sample {
        SampleType::U8 => Ok(image.data.clone()),
        SampleType::U16 => Ok(image
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|s| crate::sixteen_to_eight(u16::from_le_bytes(*s)))
            .collect()),
        other => Err(malformed(format!("the {what} holds {other:?} samples"))),
    }
}

/// The pixels of the HD Photo file `bytes`, reduced to at most `budget` pixels.
///
/// # Errors
///
/// [`ImageError::Malformed`] for a container or codestream that does not read, an offset or
/// length past the file, samples other than 8 or 16 bits, or a codestream past the bytes it may
/// allocate; [`ImageError::TooLarge`] for a picture past the pixel budget; [`ImageError::Empty`]
/// for no pixels.
pub(crate) fn decode(bytes: &[u8], budget: Within) -> Result<Pixels, ImageError> {
    let dir = directory(bytes)?;
    let (Some(width), Some(height)) = (dir.width, dir.height) else {
        return Err(malformed("the directory states no size"));
    };
    crate::check_size(width, height)?;
    let plan = reduce::plan(width, height, budget)?;
    let (Some(offset), Some(length)) = dir.image else {
        return Err(malformed("the directory names no image codestream"));
    };
    let image = decode_codestream(
        span(bytes, offset, length, "image codestream")?,
        max_bytes(),
    )
    .map_err(|e| malformed(e.to_string()))?;
    if (image.width, image.height) != (width, height) {
        return Err(malformed(
            "the image codestream's size is not the directory's",
        ));
    }
    let colour = match image.channels {
        3 | 4 => eight_bit(&image, image.channels, "image codestream")?,
        n => return Err(malformed(format!("the image codestream has {n} channels"))),
    };
    let alpha = match dir.alpha {
        (Some(offset), Some(length)) => {
            let plane = decode_codestream(
                span(bytes, offset, length, "alpha codestream")?,
                max_bytes(),
            )
            .map_err(|e| malformed(e.to_string()))?;
            if (plane.width, plane.height) != (width, height) {
                return Err(malformed(
                    "the alpha codestream's size is not the directory's",
                ));
            }
            Some(eight_bit(&plane, 1, "alpha codestream")?)
        }
        (None, None) => None,
        _ => return Err(malformed("the alpha codestream is named by half")),
    };
    let stride = image.channels as usize;
    let mut rgba = Vec::with_capacity(colour.len() / stride * 4);
    for (i, px) in colour.chunks_exact(stride).enumerate() {
        let (r, b) = if image.bgr {
            (px[2], px[0])
        } else {
            (px[0], px[2])
        };
        let a = match (&alpha, stride) {
            (Some(plane), _) => plane[i],
            (None, 4) => px[3],
            (None, _) => u8::MAX,
        };
        rgba.extend_from_slice(&[r, px[1], b, a]);
    }
    let samples = if plan.reduces() {
        let mut rows = reduce::Rows::new(plan);
        for row in rgba.chunks_exact(width as usize * 4) {
            rows.push(row);
        }
        rows.finish()?
    } else {
        rgba
    };
    Ok(Pixels {
        width: plan.out_width(),
        height: plan.out_height(),
        samples: Samples::Eight(samples),
    })
}
