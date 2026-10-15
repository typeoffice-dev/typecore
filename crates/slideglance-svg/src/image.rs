//! The display list's images as `data:` URLs.
//!
//! An encoded image is embedded as its own file when SVG viewers decode its
//! format (PNG, JPEG, GIF, WebP, SVG). Decoded pixels ([`ImageFormat::Rgba8`])
//! are encoded as PNG here, unpremultiplied first when they are
//! premultiplied, since PNG stores straight alpha. BMP and TIFF are refused:
//! no SVG viewer is relied on to decode them, and re-encoding them needs a
//! decoder this crate does not carry.

use png::{BitDepth, ColorType, Encoder};
use slideglance_draw::{Alpha, ImageData, ImageFormat};

use crate::error::SvgError;
use crate::fmt::base64;

/// The `data:` URL holding `image`.
pub(crate) fn data_url(image: &ImageData) -> Result<String, SvgError> {
    let (media, encoded);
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
        ImageFormat::Webp => {
            media = "image/webp";
            &image.bytes
        }
        ImageFormat::Svg => {
            media = "image/svg+xml";
            &image.bytes
        }
        ImageFormat::Rgba8(alpha) => {
            media = "image/png";
            encoded = encode_png(image.width, image.height, alpha, &image.bytes)?;
            &encoded
        }
        // NOT_IMPLEMENTED: re-encoding BMP and TIFF pictures as PNG for SVG
        format @ (ImageFormat::Bmp | ImageFormat::Tiff) => {
            return Err(SvgError::UnsupportedImage(format));
        }
    };
    Ok(format!("data:{media};base64,{}", base64(bytes)))
}

/// Decoded pixels as a PNG file, with straight alpha.
fn encode_png(width: u32, height: u32, alpha: Alpha, pixels: &[u8]) -> Result<Vec<u8>, SvgError> {
    let straight: Vec<u8>;
    let data = match alpha {
        Alpha::Straight => pixels,
        Alpha::Premultiplied => {
            straight = pixels.chunks_exact(4).flat_map(unpremultiply).collect();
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

/// One premultiplied pixel with its colour divided back out of its alpha,
/// rounded to the nearest level; a transparent pixel stays black.
fn unpremultiply(px: &[u8]) -> [u8; 4] {
    let a = px.get(3).copied().unwrap_or(0);
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let channel = |i: usize| {
        let c = u32::from(px.get(i).copied().unwrap_or(0));
        // `validate` keeps a premultiplied channel at or under its alpha,
        // so the quotient is at most 255.
        u8::try_from((c * 255 + u32::from(a) / 2) / u32::from(a)).unwrap_or(u8::MAX)
    };
    [channel(0), channel(1), channel(2), a]
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Arc;

    use png::Decoder;

    use super::*;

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
            data_url(&image(ImageFormat::Svg, b"<svg/>")),
            Ok("data:image/svg+xml;base64,PHN2Zy8+".to_owned())
        );
    }

    #[test]
    fn bmp_and_tiff_are_refused() {
        assert_eq!(
            data_url(&image(ImageFormat::Bmp, b"BM")),
            Err(SvgError::UnsupportedImage(ImageFormat::Bmp))
        );
        assert_eq!(
            data_url(&image(ImageFormat::Tiff, b"II")),
            Err(SvgError::UnsupportedImage(ImageFormat::Tiff))
        );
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
