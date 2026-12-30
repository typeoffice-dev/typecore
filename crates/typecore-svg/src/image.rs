//! The display list's images as `data:` URLs.
//!
//! An encoded image is embedded as its own file when every SVG viewer
//! decodes its format (PNG, JPEG, GIF, SVG). Decoded pixels
//! ([`ImageFormat::Rgba8`]) are encoded as PNG here, unpremultiplied first
//! when they are premultiplied, since PNG stores straight alpha. A BMP, a
//! TIFF and a WebP, which not every SVG viewer decodes (a browser shows no
//! BMP or TIFF inside an SVG, and an SVG renderer outside a browser may
//! read no WebP), are decoded by `typecore-image` and re-encoded as PNG,
//! so the SVG shows them wherever it is opened. One that does not decode, or
//! that the document's pictures leave nothing for ([`PictureWork`]), is drawn
//! white, as PowerPoint draws a picture it cannot show.

use png::{BitDepth, ColorType, Encoder};
use typecore_draw::{Alpha, ImageData, ImageFormat};
use typecore_image::{PictureWork, decode_within, unpremultiply};

use crate::error::SvgError;
use crate::fmt::base64;

/// The `data:` URL holding `image`, decoded within `work` where it is written as another format.
pub(crate) fn data_url(image: &ImageData, work: &mut PictureWork) -> Result<String, SvgError> {
    let (media, encoded);
    let decoded = match image.format {
        ImageFormat::Bmp | ImageFormat::Tiff | ImageFormat::Webp => work
            .open(image)
            .and_then(|most| decode_within(image, most).ok()),
        _ => None,
    };
    let bytes: &[u8] = match image.format {
        ImageFormat::Png => {
            media = "image/png";
            &image.bytes
        }
        ImageFormat::Jpeg => {
            media = "image/jpeg";
            &image.bytes
        }
        ImageFormat::Gif => {
            media = "image/gif";
            &image.bytes
        }
        ImageFormat::Svg(_) => {
            media = "image/svg+xml";
            &image.bytes
        }
        ImageFormat::Rgba8(alpha) => {
            media = "image/png";
            encoded = encode_png(image.width, image.height, alpha, &image.bytes)?;
            &encoded
        }
        ImageFormat::Unread | ImageFormat::Bmp | ImageFormat::Tiff | ImageFormat::Webp => {
            media = "image/png";
            encoded = match decoded {
                Some(pixels) => encode_png(
                    pixels.width,
                    pixels.height,
                    Alpha::Straight,
                    &pixels.to_rgba8(),
                )?,
                None => encode_png(1, 1, Alpha::Straight, &[255, 255, 255, 255])?,
            };
            &encoded
        }
    };
    Ok(format!("data:{media};base64,{}", base64(bytes)))
}

/// The `data:` URL holding decoded `pixels` of straight alpha.
pub(crate) fn pixels_url(width: u32, height: u32, pixels: &[u8]) -> Result<String, SvgError> {
    let png = encode_png(width, height, Alpha::Straight, pixels)?;
    Ok(format!("data:image/png;base64,{}", base64(&png)))
}

/// Decoded pixels as a PNG file, with straight alpha.
fn encode_png(width: u32, height: u32, alpha: Alpha, pixels: &[u8]) -> Result<Vec<u8>, SvgError> {
    let straight: Vec<u8>;
    let data = match alpha {
        Alpha::Straight => pixels,
        Alpha::Premultiplied => {
            straight = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(unpremultiply)
                .collect();
            &straight
        }
    };
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, width, height);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| SvgError::Png(e.to_string()))?;
    writer
        .write_image_data(data)
        .map_err(|e| SvgError::Png(e.to_string()))?;
    writer.finish().map_err(|e| SvgError::Png(e.to_string()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Arc;

    use image::ExtendedColorType;
    use image::codecs::webp::WebPEncoder;
    use png::Decoder;
    use tiff::encoder::{TiffEncoder, colortype};
    use typecore_draw::SvgOrigin;

    use super::*;

    /// The first picture of a document.
    fn data_url(image: &ImageData) -> Result<String, SvgError> {
        super::data_url(image, &mut PictureWork::default())
    }

    fn image(format: ImageFormat, bytes: &[u8]) -> ImageData {
        ImageData {
            format,
            bytes: Arc::from(bytes),
            width: 1,
            height: 1,
        }
    }

    #[test]
    fn an_encoded_image_is_embedded_as_its_own_file() {
        assert_eq!(
            data_url(&image(ImageFormat::Jpeg, b"abc")),
            Ok("data:image/jpeg;base64,YWJj".to_owned())
        );
        assert_eq!(
            data_url(&image(ImageFormat::Svg(SvgOrigin::Blip), b"<svg/>")),
            Ok("data:image/svg+xml;base64,PHN2Zy8+".to_owned())
        );
    }

    /// A 1 by 1 BMP of one red pixel at 24 bits.
    fn red_bmp() -> Vec<u8> {
        let mut out = b"BM".to_vec();
        out.extend_from_slice(&58u32.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&1i32.to_le_bytes());
        out.extend_from_slice(&1i32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&[0; 24]);
        out.extend_from_slice(&[0, 0, 255, 0]);
        out
    }

    /// A 1 by 1 TIFF of one green pixel.
    fn green_tiff() -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        TiffEncoder::new(&mut out)
            .expect("an encoder")
            .write_image::<colortype::RGB8>(1, 1, &[0, 255, 0])
            .expect("a TIFF");
        out.into_inner()
    }

    /// A 1 by 1 lossless WebP of one blue pixel.
    fn blue_webp() -> Vec<u8> {
        let mut out = Vec::new();
        WebPEncoder::new_lossless(&mut out)
            .encode(&[0, 0, 255, 255], 1, 1, ExtendedColorType::Rgba8)
            .expect("a WebP");
        out
    }

    /// A picture whose bytes no reader recognises is drawn white.
    #[test]
    fn a_picture_no_reader_recognises_is_white() {
        let url = data_url(&image(ImageFormat::Unread, &[7u8; 64])).expect("a PNG");
        assert_eq!(decoded_pixel(&url), vec![255, 255, 255, 255]);
    }

    #[test]
    fn a_bmp_a_tiff_and_a_webp_are_re_encoded_as_png() {
        let url = data_url(&image(ImageFormat::Bmp, &red_bmp())).expect("a PNG");
        assert_eq!(decoded_pixel(&url), vec![255, 0, 0, 255]);
        let url = data_url(&image(ImageFormat::Tiff, &green_tiff())).expect("a PNG");
        assert_eq!(decoded_pixel(&url), vec![0, 255, 0, 255]);
        let url = data_url(&image(ImageFormat::Webp, &blue_webp())).expect("a PNG");
        assert_eq!(decoded_pixel(&url), vec![0, 0, 255, 255]);
        for format in [ImageFormat::Bmp, ImageFormat::Tiff, ImageFormat::Webp] {
            let url = data_url(&image(format, b"BM")).expect("a PNG");
            assert_eq!(decoded_pixel(&url), vec![255, 255, 255, 255]);
        }
    }

    /// Decodes the single pixel of a PNG this module wrote.
    fn decoded_pixel(url: &str) -> Vec<u8> {
        let b64 = url.strip_prefix("data:image/png;base64,").unwrap_or("");
        let bytes = decode_base64(b64);
        let decoder = Decoder::new(Cursor::new(bytes));
        let mut reader = decoder.read_info().expect("a PNG header");
        let mut buf = vec![0; reader.output_buffer_size().expect("a buffer size")];
        let info = reader.next_frame(&mut buf).expect("a frame");
        buf.truncate(info.buffer_size());
        buf
    }

    fn decode_base64(s: &str) -> Vec<u8> {
        let value = |c: u8| {
            BASE64_ALPHABET
                .iter()
                .position(|&a| a == c)
                .map(|v| v as u32)
        };
        let mut out = Vec::new();
        for chunk in s.as_bytes().chunks(4) {
            let n = chunk
                .iter()
                .fold(0u32, |n, &c| (n << 6) | value(c).unwrap_or(0));
            let pad = chunk.iter().filter(|&&c| c == b'=').count();
            let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
            out.extend_from_slice(&bytes[..3 - pad]);
        }
        out
    }

    const BASE64_ALPHABET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    #[test]
    fn premultiplied_pixels_are_written_with_straight_alpha() {
        let pixels = ImageData::rgba8(
            1,
            1,
            Alpha::Premultiplied,
            Arc::from(&[64u8, 0, 32, 128][..]),
        )
        .expect("valid pixels");
        let url = data_url(&pixels).expect("a PNG");
        assert_eq!(decoded_pixel(&url), vec![128, 0, 64, 128]);
    }

    #[test]
    fn straight_pixels_are_written_unchanged() {
        let pixels = ImageData::rgba8(1, 1, Alpha::Straight, Arc::from(&[64u8, 0, 32, 128][..]))
            .expect("valid pixels");
        let url = data_url(&pixels).expect("a PNG");
        assert_eq!(decoded_pixel(&url), vec![64, 0, 32, 128]);
    }

    #[test]
    fn a_transparent_premultiplied_pixel_stays_black() {
        assert_eq!(unpremultiply(&[0, 0, 0, 0]), [0, 0, 0, 0]);
        assert_eq!(unpremultiply(&[255, 255, 255, 255]), [255, 255, 255, 255]);
    }
}
