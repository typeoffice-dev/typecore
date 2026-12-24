//! Each format decoded from a file written for the test, and the budget.

use std::sync::Arc;
use std::time::Instant;

use png::{BitDepth, ColorType, Encoder};
use typecore_draw::SvgOrigin;

use super::*;

pub(super) fn image(format: ImageFormat, bytes: Vec<u8>) -> ImageData {
    ImageData {
        format,
        bytes: Arc::from(bytes),
        width: 0,
        height: 0,
    }
}

/// A PNG of `width` by `height` in `colour` at `depth`, holding `data`.
pub(super) fn png_file(
    width: u32,
    height: u32,
    colour: ColorType,
    depth: BitDepth,
    data: &[u8],
    trns: Option<&[u8]>,
    palette: Option<&[u8]>,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, width, height);
    encoder.set_color(colour);
    encoder.set_depth(depth);
    if let Some(p) = palette {
        encoder.set_palette(p.to_vec());
    }
    if let Some(t) = trns {
        encoder.set_trns(t.to_vec());
    }
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(data).expect("the pixels");
    writer.finish().expect("the end");
    out
}

fn eight(pixels: &Pixels) -> &[u8] {
    match &pixels.samples {
        Samples::Eight(v) => v,
        Samples::Sixteen(_) => panic!("sixteen-bit samples"),
    }
}

#[test]
fn a_pixel_is_read_at_eight_bits_a_channel() {
    let eight = Pixels {
        width: 2,
        height: 2,
        samples: Samples::Eight((0..16).collect()),
    };
    assert_eq!(eight.pixel(1, 0), Some([4, 5, 6, 7]));
    assert_eq!(eight.pixel(0, 1), Some([8, 9, 10, 11]));
    // Past the right edge is outside, not the next row.
    assert_eq!((eight.pixel(2, 0), eight.pixel(0, 2)), (None, None));
    let sixteen = Pixels {
        width: 1,
        height: 1,
        samples: Samples::Sixteen(vec![0, 0x8080, 0xFFFF, 0xFFFF]),
    };
    assert_eq!(sixteen.pixel(0, 0), Some([0, 0x80, 255, 255]));
}

#[test]
fn a_png_of_every_colour_type_widens_to_rgba() {
    let rgb = png_file(
        2,
        1,
        ColorType::Rgb,
        BitDepth::Eight,
        &[255, 0, 0, 0, 0, 255],
        None,
        None,
    );
    let p = decode(&image(ImageFormat::Png, rgb)).expect("an RGB PNG");
    assert_eq!((p.width, p.height), (2, 1));
    assert_eq!(eight(&p), [255, 0, 0, 255, 0, 0, 255, 255]);

    let grey_alpha = png_file(
        1,
        1,
        ColorType::GrayscaleAlpha,
        BitDepth::Eight,
        &[90, 128],
        None,
        None,
    );
    let p = decode(&image(ImageFormat::Png, grey_alpha)).expect("a grey PNG");
    assert_eq!(eight(&p), [90, 90, 90, 128]);

    // A palette with a transparent second entry, at 4 bits a pixel.
    let palette = png_file(
        2,
        1,
        ColorType::Indexed,
        BitDepth::Four,
        &[0x01],
        Some(&[255, 0]),
        Some(&[10, 20, 30, 40, 50, 60]),
    );
    let p = decode(&image(ImageFormat::Png, palette)).expect("a palette PNG");
    assert_eq!(eight(&p), [10, 20, 30, 255, 40, 50, 60, 0]);
}

#[test]
fn a_sixteen_bit_png_keeps_its_sixteen_bits() {
    let grey = png_file(
        2,
        1,
        ColorType::Grayscale,
        BitDepth::Sixteen,
        &[0x12, 0x34, 0xFF, 0xFF],
        None,
        None,
    );
    let p = decode(&image(ImageFormat::Png, grey)).expect("a 16-bit PNG");
    assert_eq!(
        p.samples,
        Samples::Sixteen(vec![
            0x1234, 0x1234, 0x1234, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF
        ])
    );
    // 0x1234 is 4660 of 65535: 18.13 levels of 255, rounded to 18.
    assert_eq!(p.to_rgba8()[..4], [18, 18, 18, 255]);
}

#[test]
fn a_jpeg_decodes_to_opaque_rgba_the_same_every_time() {
    let flat = include_bytes!("../testdata/flat-8x8.jpg").to_vec();
    let p = decode(&image(ImageFormat::Jpeg, flat.clone())).expect("a JPEG");
    assert_eq!((p.width, p.height), (8, 8));
    let px = eight(&p);
    assert_eq!(px.len(), 8 * 8 * 4);
    for c in px.as_chunks::<4>().0 {
        assert!(c[0].abs_diff(200) <= 2 && c[1].abs_diff(100) <= 2 && c[2].abs_diff(50) <= 2);
        assert_eq!(c[3], 255);
    }
    let again = decode(&image(ImageFormat::Jpeg, flat)).expect("a JPEG");
    assert_eq!(p, again);

    let grey = include_bytes!("../testdata/grey-4x4.jpg").to_vec();
    let p = decode(&image(ImageFormat::Jpeg, grey)).expect("a grey JPEG");
    assert!(
        eight(&p)
            .as_chunks::<4>()
            .0
            .iter()
            .all(|c| c[0] == c[1] && c[1] == c[2] && c[0].abs_diff(90) <= 1 && c[3] == 255)
    );
}

/// A GIF whose 1 by 1 frame sits at (1, 0) of a 2 by 1 screen.
fn offset_gif() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let palette = [255, 0, 0, 0, 0, 255];
        let mut encoder = gif::Encoder::new(&mut out, 2, 1, &palette).expect("a header");
        let mut frame = gif::Frame {
            left: 1,
            top: 0,
            width: 1,
            height: 1,
            ..gif::Frame::default()
        };
        frame.buffer = std::borrow::Cow::Owned(vec![1]);
        encoder.write_frame(&frame).expect("a frame");
    }
    out
}

#[test]
fn a_gifs_first_frame_is_laid_where_it_stands_on_a_clear_screen() {
    let p = decode(&image(ImageFormat::Gif, offset_gif())).expect("a GIF");
    assert_eq!((p.width, p.height), (2, 1));
    assert_eq!(eight(&p), [0, 0, 0, 0, 0, 0, 255, 255]);
}

/// A 2 by 2 BMP of 24 bits a pixel, bottom row first, each row padded to
/// four bytes.
fn bmp_file() -> Vec<u8> {
    let rows: [[u8; 8]; 2] = [
        // Bottom row: blue, white (BGR order), two bytes of padding.
        [255, 0, 0, 255, 255, 255, 0, 0],
        // Top row: red, green.
        [0, 0, 255, 0, 255, 0, 0, 0],
    ];
    let mut out = b"BM".to_vec();
    out.extend_from_slice(&(54u32 + 16).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&2i32.to_le_bytes());
    out.extend_from_slice(&2i32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    for row in rows {
        out.extend_from_slice(&row);
    }
    out
}

#[test]
fn a_bmp_is_read_bottom_up_into_rgba() {
    let p = decode(&image(ImageFormat::Bmp, bmp_file())).expect("a BMP");
    assert_eq!((p.width, p.height), (2, 2));
    assert_eq!(
        eight(&p),
        [
            255, 0, 0, 255, 0, 255, 0, 255, // red, green
            0, 0, 255, 255, 255, 255, 255, 255, // blue, white
        ]
    );
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// One PNG chunk of `kind` holding `body`, appended to `out`.
pub(super) fn chunk(out: &mut Vec<u8>, kind: [u8; 4], body: &[u8]) {
    out.extend_from_slice(&u32::try_from(body.len()).expect("small").to_be_bytes());
    let mut covered = kind.to_vec();
    covered.extend_from_slice(body);
    out.extend_from_slice(&covered);
    out.extend_from_slice(&crc32(&covered).to_be_bytes());
}

/// A PNG whose header states `width` by `height` and holds one empty data
/// chunk: a few dozen bytes that claim a huge picture.
pub(super) fn png_claiming(width: u32, height: u32) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, *b"IHDR", &header);
    chunk(&mut out, *b"IDAT", &[]);
    chunk(&mut out, *b"IEND", &[]);
    out
}

#[test]
fn a_side_past_the_largest_is_refused_and_a_huge_claim_with_no_pixels_is_malformed() {
    let claim = png_claiming(65_536, 2);
    assert!(claim.len() < 100);
    assert_eq!(
        decode(&image(ImageFormat::Png, claim)),
        Err(ImageError::TooLarge {
            width: 65_536,
            height: 2
        })
    );
    // Decoded reduced, row by row: the missing rows are found missing.
    assert!(matches!(
        decode(&image(ImageFormat::Png, png_claiming(65_535, 8_192))),
        Err(ImageError::Malformed(_))
    ));
    assert!(matches!(
        decode(&image(ImageFormat::Png, png_claiming(0, 4))),
        Err(ImageError::Empty | ImageError::Malformed(_))
    ));
}

#[test]
fn decoded_pixels_pass_through_and_premultiplied_ones_are_straightened() {
    let straight =
        ImageData::rgba8(1, 1, Alpha::Straight, Arc::from(vec![10, 20, 30, 128])).expect("pixels");
    assert_eq!(
        decode(&straight).map(|p| p.samples),
        Ok(Samples::Eight(vec![10, 20, 30, 128]))
    );
    let premultiplied =
        ImageData::rgba8(1, 1, Alpha::Premultiplied, Arc::from(vec![64, 0, 128, 128]))
            .expect("pixels");
    assert_eq!(
        decode(&premultiplied).map(|p| p.samples),
        Ok(Samples::Eight(vec![128, 0, 255, 128]))
    );
}

#[test]
fn svg_is_not_decoded_into_pixels_and_a_broken_file_says_so() {
    assert_eq!(
        decode(&image(ImageFormat::Svg(SvgOrigin::Blip), b"x".to_vec())),
        Err(ImageError::Unsupported(ImageFormat::Svg(SvgOrigin::Blip)))
    );
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::Bmp,
        ImageFormat::Tiff,
        ImageFormat::Webp,
    ] {
        assert!(matches!(
            decode(&image(format, b"not a picture".to_vec())),
            Err(ImageError::Malformed(_))
        ));
    }
}

#[test]
fn pixels_become_a_display_list_image() {
    let p = Pixels {
        width: 1,
        height: 1,
        samples: Samples::Sixteen(vec![0xFFFF, 0x8000, 0, 0xFFFF]),
    };
    let data = p.into_image_data().expect("an image");
    assert_eq!(data.format, ImageFormat::Rgba8(Alpha::Straight));
    assert_eq!(&*data.bytes, [255, 128, 0, 255]);
}

/// A PNG cut short keeps the rows read before the cut and is opaque black past it, whole or
/// reduced; one that ends before its first row stays malformed (PowerPoint 16.114 draws a PNG
/// part cut in half so, measured).
#[test]
fn a_png_cut_short_keeps_its_rows_and_is_black_past_the_cut() {
    let (w, h) = (64u32, 64u32);
    // Rows of noise compress poorly, so half the file holds some whole rows.
    let data: Vec<u8> = (0..w * h * 3)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let whole = png_file(w, h, ColorType::Rgb, BitDepth::Eight, &data, None, None);
    let cut = whole[..whole.len() / 2].to_vec();
    let full = decode(&image(ImageFormat::Png, whole)).expect("the whole PNG");
    let part = decode(&image(ImageFormat::Png, cut.clone())).expect("the PNG cut short");
    let (Samples::Eight(full), Samples::Eight(part)) = (full.samples, part.samples) else {
        panic!("eight-bit samples");
    };
    assert_eq!(part.len(), full.len(), "the picture keeps its size");
    let row = w as usize * 4;
    assert_eq!(part[..row], full[..row], "the first row is read");
    assert_eq!(
        part[part.len() - row..],
        [0, 0, 0, 255].repeat(w as usize)[..],
        "the last row is opaque black"
    );
    // Reduced, the picture past the cut is black too.
    let reduced = decode_within(&image(ImageFormat::Png, cut), 16 * 16).expect("reduced");
    let Samples::Eight(reduced) = reduced.samples else {
        panic!("eight-bit samples");
    };
    let last = &reduced[reduced.len() - 4..];
    assert_eq!(
        last,
        [0, 0, 0, 255],
        "the reduced corner past the cut is black"
    );
    let head = png_file(w, h, ColorType::Rgb, BitDepth::Eight, &data, None, None)[..40].to_vec();
    assert!(
        decode(&image(ImageFormat::Png, head)).is_err(),
        "no row read"
    );
}

/// A PNG of a few hundred bytes whose header declares the largest picture read and whose data
/// holds one row: decoding it reads that row, makes the rest black, and takes time
/// that follows the reduced picture, not the declared height.
#[test]
fn a_tiny_png_declaring_a_huge_picture_decodes_in_bounded_time() {
    let side = 65_535u32;
    let row = vec![0u8; side as usize * 3];
    let mut file = png_file(side, 1, ColorType::Rgb, BitDepth::Eight, &row, None, None);
    assert!(file.len() < 4096, "{} bytes", file.len());
    // IHDR's height at bytes 20..24, its CRC over type and data at 29..33.
    file[20..24].copy_from_slice(&8_192u32.to_be_bytes());
    let crc = crc32(&file[12..29]);
    file[29..33].copy_from_slice(&crc.to_be_bytes());
    let start = Instant::now();
    let pixels = decode(&image(ImageFormat::Png, file)).expect("the rows read and black past them");
    let took = start.elapsed();
    assert!(u64::from(pixels.width) * u64::from(pixels.height) <= MAX_PIXELS);
    assert!(took.as_secs() < 5, "took {took:?}");
}
