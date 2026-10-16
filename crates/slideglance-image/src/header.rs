//! A TIFF's or a WebP's size and stated resolution, read from its header
//! without decoding a pixel: what `slideglance-render` places a picture by
//! before any backend decodes it.

use std::io::Cursor;

use image::{ImageFormat as Codec, ImageReader};
use slideglance_draw::ImageFormat;
use tiff::decoder::Decoder;
use tiff::decoder::ifd::Value;
use tiff::tags::Tag;

/// What a picture file's header states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    /// The resolution the file states, in dots per inch along x and y;
    /// `None` where it states none.
    pub dpi: Option<(f64, f64)>,
}

/// `ResolutionUnit` 3: the resolution counts dots per centimetre.
const PER_CENTIMETRE: u16 = 3;

/// The header of the TIFF `bytes` hold: its first image's size and its
/// `XResolution` and `YResolution` in dots per inch, as PowerPoint 16.113.4
/// for Mac lays the picture by them; `None` for bytes that are no TIFF or a
/// header the `tiff` crate cannot read.
///
/// A resolution per inch is kept as stated (94.49 and 96.6 tile at 94.49
/// and 96.6 dpi), and so is one in no unit (`ResolutionUnit` 1) or with the
/// unit left out; one per centimetre is converted at 2.54 to the whole
/// number of dots per inch nearest (37 and 37.8 tile at 94 and 96 dpi). A
/// file stating `XResolution` alone tiles at it down as well as across, and
/// one stating neither states no resolution
/// (`testing/powerpoint-probes/picture-tile`, the `res-tiff-` cases). A
/// file stating `YResolution` alone was not measured and states none.
#[must_use]
pub fn tiff_header(bytes: &[u8]) -> Option<Header> {
    if !(bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")) {
        return None;
    }
    let mut decoder = Decoder::new(Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions().ok()?;
    let mut resolution = |tag| match decoder.find_tag(tag).ok().flatten() {
        Some(Value::Rational(n, d)) if n > 0 && d > 0 => Some(f64::from(n) / f64::from(d)),
        _ => None,
    };
    let (x, y) = (resolution(Tag::XResolution), resolution(Tag::YResolution));
    let unit = decoder
        .find_tag_unsigned::<u16>(Tag::ResolutionUnit)
        .ok()
        .flatten();
    let dpi = x.map(|x| (x, y.unwrap_or(x))).map(|(x, y)| {
        if unit == Some(PER_CENTIMETRE) {
            ((x * 2.54).round(), (y * 2.54).round())
        } else {
            (x, y)
        }
    });
    Some(Header {
        format: ImageFormat::Tiff,
        width,
        height,
        dpi,
    })
}

/// The header of the WebP `bytes` hold: its canvas size; `None` for bytes
/// that are no WebP or one whose first chunk states no size. A WebP states
/// no resolution.
#[must_use]
pub fn webp_header(bytes: &[u8]) -> Option<Header> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WEBP" {
        return None;
    }
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), Codec::WebP)
        .into_dimensions()
        .ok()?;
    Some(Header {
        format: ImageFormat::Webp,
        width,
        height,
        dpi: None,
    })
}
