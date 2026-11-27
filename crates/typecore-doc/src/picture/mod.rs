//! The pixel size of a picture, read from its header without decoding it: a PNG, JPEG,
//! GIF, BMP, TIFF or WebP by its header, an EMF by its header's frame and a placeable WMF
//! by its bounding box (both in physical units, taken at 96 pixels to the inch), an SVG
//! by its root element's `width` and `height` (both stated in pixels or authored units, no
//! percent) or else its `viewBox`.

mod metafile;
mod tiff;
mod webp;

use std::str::from_utf8;

use slideglance_units::authored::length_emu;

/// The size `bytes` states, in CSS pixels; `None` for a format with no size here, which
/// the layout sizes from the element's own props.
pub fn pixel_size(bytes: &[u8]) -> Option<(f64, f64)> {
    png(bytes)
        .or_else(|| gif(bytes))
        .or_else(|| bmp(bytes))
        .or_else(|| jpeg(bytes))
        .or_else(|| tiff::size(bytes))
        .or_else(|| webp::size(bytes))
        .or_else(|| metafile::emf(bytes))
        .or_else(|| metafile::wmf(bytes))
        .or_else(|| svg(bytes))
}

/// `size` when it has an area: a picture of no width or height states no proportions.
fn positive(size: (f64, f64)) -> Option<(f64, f64)> {
    (size.0 > 0.0 && size.1 > 0.0).then_some(size)
}

/// The `N` bytes at `at`, `None` when the data ends before them.
fn bytes<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
    ])))
}

fn png(b: &[u8]) -> Option<(f64, f64)> {
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") || b.get(12..16)? != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(b.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(b.get(20..24)?.try_into().ok()?);
    Some((f64::from(w), f64::from(h)))
}

fn gif(b: &[u8]) -> Option<(f64, f64)> {
    if !(b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) {
        return None;
    }
    let w = u16::from_le_bytes([*b.get(6)?, *b.get(7)?]);
    let h = u16::from_le_bytes([*b.get(8)?, *b.get(9)?]);
    Some((f64::from(w), f64::from(h)))
}

fn bmp(b: &[u8]) -> Option<(f64, f64)> {
    if !b.starts_with(b"BM") {
        return None;
    }
    let w = i32::from_le_bytes(b.get(18..22)?.try_into().ok()?);
    // A negative height is a top-down bitmap of that many rows.
    let h = i32::from_le_bytes(b.get(22..26)?.try_into().ok()?);
    Some((f64::from(w.unsigned_abs()), f64::from(h.unsigned_abs())))
}

/// The first start-of-frame marker's size, walking the segments from the start.
fn jpeg(b: &[u8]) -> Option<(f64, f64)> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    loop {
        while *b.get(at)? != 0xFF {
            at += 1;
        }
        while *b.get(at)? == 0xFF {
            at += 1;
        }
        let marker = *b.get(at)?;
        at += 1;
        // Markers that stand alone, with no length.
        if marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            continue;
        }
        let length = usize::try_from(be16(b, at)?).ok()?;
        // SOF0 to SOF15, apart from DHT (C4), JPG (C8) and DAC (CC).
        if (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker) {
            let h = be16(b, at + 3)?;
            let w = be16(b, at + 5)?;
            return Some((f64::from(w), f64::from(h)));
        }
        at += length;
    }
}

fn svg(b: &[u8]) -> Option<(f64, f64)> {
    let text = from_utf8(b).ok()?;
    let start = text.find("<svg")?;
    let root = &text[start..start + text[start..].find('>')?];
    let width = attribute(root, "width").and_then(length_px);
    let height = attribute(root, "height").and_then(length_px);
    let view_box = attribute(root, "viewBox").and_then(|v| {
        let n: Vec<f64> = v
            .split([' ', ','])
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        (n.len() == 4 && n[2] > 0.0 && n[3] > 0.0).then(|| (n[2], n[3]))
    });
    match (width, height, view_box) {
        (Some(w), Some(h), _) if w > 0.0 && h > 0.0 => Some((w, h)),
        (Some(w), None, Some((vw, vh))) => Some((w, w * vh / vw)),
        (None, Some(h), Some((vw, vh))) => Some((h * vw / vh, h)),
        (_, _, Some(size)) => Some(size),
        _ => None,
    }
}

/// An attribute's value on the root element, quoted either way.
fn attribute<'a>(root: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = root;
    loop {
        let at = rest.find(name)?;
        let before = rest[..at].chars().last();
        let after = &rest[at + name.len()..];
        let after_trim = after.trim_start();
        if before.is_some_and(char::is_whitespace) && after_trim.starts_with('=') {
            let value = after_trim[1..].trim_start();
            let quote = value.chars().next()?;
            if quote == '"' || quote == '\'' {
                let body = &value[1..];
                return Some(&body[..body.find(quote)?]);
            }
        }
        rest = after;
    }
}

/// A length in CSS pixels: a bare number or `px`, or an authored unit at 96 to the inch.
/// A percent is no length here.
fn length_px(value: &str) -> Option<f64> {
    let v = value.trim();
    if v.ends_with('%') {
        return None;
    }
    if let Ok(n) = v.trim_end_matches("px").parse::<f64>() {
        return Some(n);
    }
    length_emu(v).map(|emu| emu / 9525.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_headers_give_their_size() {
        let mut png_bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png_bytes.extend(640u32.to_be_bytes());
        png_bytes.extend(480u32.to_be_bytes());
        assert_eq!(pixel_size(&png_bytes), Some((640.0, 480.0)));

        let gif_bytes = [b"GIF89a".as_slice(), &[0x20, 0x03, 0x58, 0x02]].concat();
        assert_eq!(pixel_size(&gif_bytes), Some((800.0, 600.0)));

        let mut bmp_bytes = vec![0u8; 26];
        bmp_bytes[..2].copy_from_slice(b"BM");
        bmp_bytes[18..22].copy_from_slice(&100i32.to_le_bytes());
        bmp_bytes[22..26].copy_from_slice(&(-50i32).to_le_bytes());
        assert_eq!(pixel_size(&bmp_bytes), Some((100.0, 50.0)));

        // SOI, an APP0 segment of 16 bytes, then SOF0 with height 300 and width 400.
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpg.extend([0u8; 14]);
        jpg.extend([0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C, 0x01, 0x90]);
        assert_eq!(pixel_size(&jpg), Some((400.0, 300.0)));
    }

    #[test]
    fn an_svg_states_its_size_or_its_view_box() {
        let both = br#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="2cm">"#;
        let (w, h) = pixel_size(both).unwrap();
        assert_eq!(w, 120.0);
        assert!((h - 75.590_551).abs() < 1e-5);
        assert_eq!(
            pixel_size(br#"<svg width="200" viewBox="0 0 100 50">"#),
            Some((200.0, 100.0))
        );
        assert_eq!(
            pixel_size(br#"<svg width="50%" viewBox="0 0 30 10">"#),
            Some((30.0, 10.0))
        );
        assert_eq!(pixel_size(b"not a picture"), None);
    }
}
