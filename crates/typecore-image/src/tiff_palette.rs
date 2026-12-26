//! A palette TIFF (`PhotometricInterpretation` 3): its index samples read
//! through the `tiff` crate as grey, then expanded through its `ColorMap`.
//!
//! The `tiff` crate refuses a palette image's colour type, so the samples
//! are read from a copy of the file whose first directory states grey
//! (`BlackIsZero`) instead: the same samples, every compression the crate
//! decodes, unscaled. The colour map holds `3 << bits` 16-bit levels, every
//! red, then every green, then every blue (TIFF 6.0, section 5), so the
//! pixels come back at 16 bits a channel with nothing rounded away. A
//! picture past the budget is read a row of strips or tiles at a time into
//! the reduction's sums.

use std::io::Cursor;

use tiff::ColorType;
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;

use crate::from_tiff::{Band, Bands, check_unpacked, limits, malformed};
use crate::reduce::{self, Rows, Within};
use crate::{ImageError, Pixels, Samples};

/// `PhotometricInterpretation` 1: grey, zero black.
const BLACK_IS_ZERO: u16 = 1;
/// `PhotometricInterpretation` 3: each sample indexes the colour map.
pub(crate) const RGB_PALETTE: u16 = 3;

pub(crate) fn decode(bytes: &[u8], budget: Within) -> Result<Pixels, ImageError> {
    let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(malformed)?;
    let map = decoder
        .find_tag_unsigned_vec::<u16>(Tag::ColorMap)
        .map_err(malformed)?
        .ok_or_else(|| {
            ImageError::Malformed(String::from("a palette TIFF without a colour map"))
        })?;
    let grey = with_photometric(bytes, BLACK_IS_ZERO)?;
    let mut decoder = Decoder::new(Cursor::new(grey.as_slice())).map_err(malformed)?;
    let (width, height) = decoder.dimensions().map_err(malformed)?;
    let plan = reduce::plan(width, height, budget)?;
    let mut decoder = decoder.with_limits(limits(plan));
    check_unpacked(&mut decoder, plan)?;
    let bits = match decoder.colortype().map_err(malformed)? {
        ColorType::Gray(bits @ (1 | 2 | 4 | 8)) => bits,
        other => {
            return Err(ImageError::Malformed(format!(
                "a palette of {other:?} samples"
            )));
        }
    };
    if map.len() != 3 << bits {
        return Err(ImageError::Malformed(format!(
            "a colour map of {} levels for {bits}-bit indices",
            map.len()
        )));
    }
    let entries = 1usize << bits;
    let colour_of = |i: u8| {
        let i = usize::from(i);
        [map[i], map[entries + i], map[2 * entries + i], u16::MAX]
    };
    if plan.reduces() {
        let bands = Bands::new(&decoder, plan, 1, usize::from(bits))?;
        let mut rows = Rows::<u16>::new(plan);
        let mut line = Vec::with_capacity(width as usize * 4);
        for r in 0..bands.count() {
            let Band::U8(v) = bands.read(&mut decoder, r)? else {
                return Err(ImageError::Malformed(String::from(
                    "palette indices wider than 8 bits",
                )));
            };
            let indices = unpacked(&v, width as usize, bands.rows(r), bits)?;
            for row in indices.chunks_exact(width as usize) {
                line.clear();
                line.extend(row.iter().flat_map(|&i| colour_of(i)));
                rows.push(&line);
            }
        }
        return Ok(Pixels {
            width: plan.out_width(),
            height: plan.out_height(),
            samples: Samples::Sixteen(rows.finish()?),
        });
    }
    let mut result = DecodingResult::U8(Vec::new());
    decoder
        .read_image_to_buffer(&mut result)
        .map_err(malformed)?;
    let DecodingResult::U8(samples) = result else {
        return Err(ImageError::Malformed(String::from(
            "palette indices wider than 8 bits",
        )));
    };
    let indices = unpacked(&samples, width as usize, height as usize, bits)?;
    let mut out = Vec::with_capacity(indices.len() * 4);
    for i in indices {
        out.extend_from_slice(&colour_of(i));
    }
    Ok(Pixels {
        width,
        height,
        samples: Samples::Sixteen(out),
    })
}

/// The `width` by `height` indices of rows of `bits`-bit samples, the
/// first in the high bits of each byte and each row starting on a byte.
fn unpacked(v: &[u8], width: usize, height: usize, bits: u8) -> Result<Vec<u8>, ImageError> {
    let stride = (width * usize::from(bits)).div_ceil(8);
    if stride == 0 || v.len() < stride * height {
        return Err(ImageError::Malformed(String::from(
            "fewer samples than pixels",
        )));
    }
    let mask = u8::MAX >> (8 - bits);
    let mut out = Vec::with_capacity(width * height);
    for row in v.chunks_exact(stride).take(height) {
        out.extend((0..width).map(|x| {
            let bit = x * usize::from(bits);
            let shift = 8 - usize::from(bits) - bit % 8;
            (row[bit / 8] >> shift) & mask
        }));
    }
    Ok(out)
}

/// A copy of the TIFF `bytes` whose first directory states
/// `PhotometricInterpretation` `value`, read from a classic or a BigTIFF
/// header in either byte order.
fn with_photometric(bytes: &[u8], value: u16) -> Result<Vec<u8>, ImageError> {
    let short = |why: &str| ImageError::Malformed(format!("a TIFF directory {why}"));
    let big_endian = match bytes.get(..2) {
        Some(b"II") => false,
        Some(b"MM") => true,
        _ => return Err(short("with no byte order")),
    };
    let read = |at: usize, len: usize| -> Result<u64, ImageError> {
        let b = bytes
            .get(at..at + len)
            .ok_or_else(|| short("past the file's end"))?;
        Ok(if big_endian {
            b.iter().fold(0, |v, &x| (v << 8) | u64::from(x))
        } else {
            b.iter().rev().fold(0, |v, &x| (v << 8) | u64::from(x))
        })
    };
    let to = |v: u64| usize::try_from(v).map_err(|_| short("past the file's end"));
    let (ifd, count_len, entry_len, count_field) = match read(2, 2)? {
        42 => (to(read(4, 4)?)?, 2, 12, 4),
        43 => (to(read(8, 8)?)?, 8, 20, 8),
        _ => return Err(short("of an unknown version")),
    };
    let count = to(read(ifd, count_len)?)?;
    for n in 0..count {
        let entry = ifd + count_len + n * entry_len;
        if read(entry, 2)? != 262 {
            continue;
        }
        let value_at = entry + 4 + count_field;
        let stated: Vec<u8> = match (read(entry + 2, 2)?, big_endian) {
            (3, false) => value.to_le_bytes().to_vec(),
            (3, true) => value.to_be_bytes().to_vec(),
            (4, false) => u32::from(value).to_le_bytes().to_vec(),
            (4, true) => u32::from(value).to_be_bytes().to_vec(),
            _ => return Err(short("whose photometric interpretation is not a number")),
        };
        let mut out = bytes.to_vec();
        out.get_mut(value_at..value_at + stated.len())
            .ok_or_else(|| short("past the file's end"))?
            .copy_from_slice(&stated);
        return Ok(out);
    }
    Err(short("with no photometric interpretation"))
}
