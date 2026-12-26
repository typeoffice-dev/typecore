//! Pictures past the budget decoded reduced, format by format: each against the same
//! picture decoded whole and averaged block by block here, and JPEG against libjpeg-turbo's
//! own reduced decode (`testdata/jpeg-processes/scaled.sh` writes those).
//!
//! The pictures are small and the budget is made small to match, through
//! [`decode_within`]: the reduction is the same at any size.

use std::borrow::Cow;

use image::ExtendedColorType;
use image::codecs::bmp::BmpEncoder;
use png::{BitDepth, ColorType, Encoder};
use tiff::encoder::{Compression, colortype};

use super::tests::{chunk, image, png_file};
use super::tiff_webp_tests::{Field, base, encoded, jpeg_tiff, webp, written, written_as};
use super::*;

/// A picture's samples, whatever their width.
fn wide(p: &Pixels) -> Vec<u32> {
    match &p.samples {
        Samples::Eight(v) => v.iter().map(|&s| u32::from(s)).collect(),
        Samples::Sixteen(v) => v.iter().map(|&s| u32::from(s)).collect(),
    }
}

/// The halvings that fit a picture of `width` by `height` into `budget` pixels.
fn shift_for(width: u32, height: u32, budget: u64) -> u32 {
    let mut shift = 0;
    while u64::from(width.div_ceil(1 << shift)) * u64::from(height.div_ceil(1 << shift)) > budget {
        shift += 1;
    }
    shift
}

/// Each `2^shift` block of a `width` by `height` RGBA picture averaged, each channel on its
/// own, rounded half up.
fn averaged(px: &[u32], width: usize, height: usize, shift: u32) -> Vec<u32> {
    let n = 1usize << shift;
    let (ow, oh) = (width.div_ceil(n), height.div_ceil(n));
    let mut out = Vec::with_capacity(ow * oh * 4);
    for oy in 0..oh {
        for ox in 0..ow {
            for c in 0..4 {
                let (mut sum, mut count) = (0u32, 0u32);
                for y in oy * n..((oy + 1) * n).min(height) {
                    for x in ox * n..((ox + 1) * n).min(width) {
                        sum += px[(y * width + x) * 4 + c];
                        count += 1;
                    }
                }
                out.push((sum + count / 2) / count);
            }
        }
    }
    out
}

/// `bytes` of `format` decoded whole and under `budget`: the reduced decode is the whole
/// one averaged block by block, at the size the budget allows.
fn reduces_to_the_block_means(format: ImageFormat, bytes: Vec<u8>, budget: u64) {
    let picture = image(format, bytes);
    let whole = decode(&picture).expect("decoded whole");
    let shift = shift_for(whole.width, whole.height, budget);
    assert!(shift > 0, "{format:?}: the budget must reduce the picture");
    let reduced = decode_within(&picture, budget).expect("decoded reduced");
    assert_eq!(
        (reduced.width, reduced.height),
        (
            whole.width.div_ceil(1 << shift),
            whole.height.div_ceil(1 << shift)
        ),
        "{format:?}"
    );
    assert_eq!(
        std::mem::discriminant(&reduced.samples),
        std::mem::discriminant(&whole.samples),
        "{format:?}: the samples keep their width"
    );
    let expected = averaged(
        &wide(&whole),
        whole.width as usize,
        whole.height as usize,
        shift,
    );
    assert_eq!(wide(&reduced), expected, "{format:?} at {budget} pixels");
}

/// A pattern of every channel, alpha included.
fn pattern(x: usize, y: usize) -> [u8; 4] {
    [
        ((x * 7 + y * 3) % 256) as u8,
        ((x * x + y) % 251) as u8,
        ((x ^ y) & 255) as u8,
        (128 + (x + y) % 128) as u8,
    ]
}

fn rgba(width: usize, height: usize) -> Vec<u8> {
    (0..height)
        .flat_map(|y| (0..width).flat_map(move |x| pattern(x, y)))
        .collect()
}

#[test]
fn a_png_of_every_colour_type_and_depth_reduces_row_by_row() {
    let (w, h) = (37usize, 23usize);
    let px = rgba(w, h);
    let pick = |n: usize| -> Vec<u8> {
        px.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| p[..n].to_vec())
            .collect()
    };
    let sixteen: Vec<u8> = px
        .iter()
        .flat_map(|&s| (u16::from(s) * 257).to_be_bytes())
        .collect();
    let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, 255 - i, i / 2]).collect();
    let trns: Vec<u8> = (0..=255u8).map(|i| i.wrapping_mul(3)).collect();
    let indices = pick(1);
    let files = [
        png_file(37, 23, ColorType::Rgba, BitDepth::Eight, &px, None, None),
        png_file(
            37,
            23,
            ColorType::Rgb,
            BitDepth::Eight,
            &pick(3),
            None,
            None,
        ),
        png_file(
            37,
            23,
            ColorType::Grayscale,
            BitDepth::Eight,
            &pick(1),
            None,
            None,
        ),
        png_file(
            37,
            23,
            ColorType::GrayscaleAlpha,
            BitDepth::Eight,
            &pick(2),
            None,
            None,
        ),
        png_file(
            37,
            23,
            ColorType::Rgba,
            BitDepth::Sixteen,
            &sixteen,
            None,
            None,
        ),
        png_file(
            37,
            23,
            ColorType::Indexed,
            BitDepth::Eight,
            &indices,
            Some(&trns),
            Some(&palette),
        ),
    ];
    for file in files {
        for budget in [300, 60, 20] {
            reduces_to_the_block_means(ImageFormat::Png, file.clone(), budget);
        }
    }
}

/// Bytes stored in zlib's format without compression.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = data.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        out.push(u8::from(i + 1 == blocks.len()));
        let len = u16::try_from(block.len()).expect("a stored block");
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}

/// An Adam7-interlaced 8-bit RGBA PNG of `width` by `height` (the `png` crate writes no
/// interlaced data): each pass's rows, unfiltered, stored without compression.
fn interlaced_png(width: usize, height: usize, px: &[u8]) -> Vec<u8> {
    let passes = [
        (0, 0, 8, 8),
        (4, 0, 8, 8),
        (0, 4, 4, 8),
        (2, 0, 4, 4),
        (0, 2, 2, 4),
        (1, 0, 2, 2),
        (0, 1, 1, 2),
    ];
    let mut raw = Vec::new();
    for (x0, y0, dx, dy) in passes {
        if x0 >= width || y0 >= height {
            continue;
        }
        for y in (y0..height).step_by(dy) {
            raw.push(0);
            for x in (x0..width).step_by(dx) {
                raw.extend_from_slice(&px[(y * width + x) * 4..(y * width + x) * 4 + 4]);
            }
        }
    }
    let mut header = Vec::new();
    header.extend_from_slice(&u32::try_from(width).expect("small").to_be_bytes());
    header.extend_from_slice(&u32::try_from(height).expect("small").to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 1]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, *b"IHDR", &header);
    chunk(&mut out, *b"IDAT", &zlib_stored(&raw));
    chunk(&mut out, *b"IEND", &[]);
    out
}

#[test]
fn an_interlaced_png_reduces_into_sums_of_the_output() {
    let (w, h) = (29usize, 19usize);
    let px = rgba(w, h);
    let file = interlaced_png(w, h, &px);
    let whole = decode(&image(ImageFormat::Png, file.clone())).expect("decoded whole");
    assert_eq!(
        wide(&whole),
        px.iter().map(|&s| u32::from(s)).collect::<Vec<_>>()
    );
    for budget in [200, 40, 9] {
        reduces_to_the_block_means(ImageFormat::Png, file.clone(), budget);
    }
    // One pass short: the picture is found incomplete.
    let mut header = Vec::new();
    header.extend_from_slice(&29u32.to_be_bytes());
    header.extend_from_slice(&19u32.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 1]);
    let mut cut = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut cut, *b"IHDR", &header);
    chunk(&mut cut, *b"IDAT", &zlib_stored(&[0; 9]));
    chunk(&mut cut, *b"IEND", &[]);
    assert!(decode_within(&image(ImageFormat::Png, cut), 40).is_err());
}

/// A GIF of a `width` by `height` screen whose one frame, at `(left, top)`, is `frame_w`
/// by `frame_h` indices into a 256-colour palette, index 0 transparent; `interlaced` stores
/// its rows in the interlaced order.
pub(super) fn gif_file(
    (width, height): (u16, u16),
    (left, top, frame_w, frame_h): (u16, u16, u16, u16),
    interlaced: bool,
) -> Vec<u8> {
    let palette: Vec<u8> = (0..=255u8)
        .flat_map(|i| [i, 255 - i, i.wrapping_mul(7)])
        .collect();
    let index = |x: usize, y: usize| ((x * 3 + y * 5) % 256) as u8;
    let order: Vec<usize> = if interlaced {
        [(0, 8), (4, 8), (2, 4), (1, 2)]
            .into_iter()
            .flat_map(|(first, step)| (first..usize::from(frame_h)).step_by(step))
            .collect()
    } else {
        (0..usize::from(frame_h)).collect()
    };
    let buffer: Vec<u8> = order
        .iter()
        .flat_map(|&y| (0..usize::from(frame_w)).map(move |x| index(x, y)))
        .collect();
    let mut out = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut out, width, height, &palette).expect("a header");
        let frame = gif::Frame {
            left,
            top,
            width: frame_w,
            height: frame_h,
            interlaced,
            transparent: Some(0),
            buffer: Cow::Owned(buffer),
            ..gif::Frame::default()
        };
        encoder.write_frame(&frame).expect("a frame");
    }
    out
}

#[test]
fn a_gif_reduces_row_by_row_or_into_sums_when_interlaced() {
    for interlaced in [false, true] {
        // A frame filling the screen, and one standing inside it and past its right edge.
        for frame in [(0, 0, 33, 21), (5, 3, 40, 11)] {
            let file = gif_file((33, 21), frame, interlaced);
            for budget in [200, 50, 10] {
                reduces_to_the_block_means(ImageFormat::Gif, file.clone(), budget);
            }
        }
    }
}

#[test]
fn a_bmp_and_a_webp_reduce_from_their_decoded_frame() {
    let (w, h) = (31u32, 17u32);
    let px = rgba(w as usize, h as usize);
    let rgb: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| p[..3].to_vec())
        .collect();
    let mut bmp = Vec::new();
    BmpEncoder::new(&mut bmp)
        .encode(&rgb, w, h, ExtendedColorType::Rgb8)
        .expect("a BMP");
    let mut bmp_alpha = Vec::new();
    BmpEncoder::new(&mut bmp_alpha)
        .encode(&px, w, h, ExtendedColorType::Rgba8)
        .expect("a BMP with alpha");
    for budget in [150, 30] {
        reduces_to_the_block_means(ImageFormat::Bmp, bmp.clone(), budget);
        reduces_to_the_block_means(ImageFormat::Bmp, bmp_alpha.clone(), budget);
        reduces_to_the_block_means(ImageFormat::Webp, webp(w, h, &px), budget);
    }
}

#[test]
fn a_bmp_past_what_is_held_whole_is_refused_before_it_is_decoded() {
    let mut bmp = Vec::new();
    BmpEncoder::new(&mut bmp)
        .encode(&[0; 12], 2, 2, ExtendedColorType::Rgb8)
        .expect("a BMP");
    // The header's width and height (BITMAPINFOHEADER, bytes 18 and 22).
    bmp[18..22].copy_from_slice(&8193i32.to_le_bytes());
    bmp[22..26].copy_from_slice(&8193i32.to_le_bytes());
    assert_eq!(
        decode(&image(ImageFormat::Bmp, bmp)),
        Err(ImageError::TooLarge {
            width: 8193,
            height: 8193
        })
    );
}

#[test]
fn a_tiff_reduces_a_row_of_strips_or_tiles_at_a_time() {
    let (w, h) = (41usize, 27usize);
    let px = rgba(w, h);
    let rgb: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| p[..3].to_vec())
        .collect();
    let grey: Vec<u8> = px.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
    let sixteen: Vec<u16> = px.iter().map(|&s| u16::from(s) * 257).collect();
    let mut files = vec![
        encoded::<colortype::RGB8>(41, 27, &rgb, Compression::Uncompressed),
        encoded::<colortype::RGBA8>(41, 27, &px, Compression::Lzw),
        encoded::<colortype::Gray8>(41, 27, &grey, Compression::Deflate(Default::default())),
        encoded::<colortype::RGBA16>(41, 27, &sixteen, Compression::Uncompressed),
    ];
    // Strips of 5 rows, each sample in a plane of its own.
    let mut fields = base(41, 27, vec![8, 8, 8], 2);
    fields.retain(|(tag, _)| *tag != 278);
    fields.push((278, Field::Long(vec![5])));
    fields.push((284, Field::Short(vec![2])));
    let planes: Vec<Vec<u8>> = (0..3)
        .flat_map(|c| {
            let rgb = &rgb;
            (0..h.div_ceil(5)).map(move |s| {
                (s * 5..(s * 5 + 5).min(h))
                    .flat_map(|y| (0..w).map(move |x| rgb[(y * w + x) * 3 + c]))
                    .collect()
            })
        })
        .collect();
    let strips: Vec<&[u8]> = planes.iter().map(Vec::as_slice).collect();
    files.push(written(fields, &strips));
    // A premultiplied alpha in strips of 4 rows.
    let mut fields = base(41, 27, vec![8, 8, 8, 8], 2);
    fields.retain(|(tag, _)| *tag != 278);
    fields.push((278, Field::Long(vec![4])));
    fields.push((338, Field::Short(vec![1])));
    let premultiplied: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = u16::from(p[3]);
            let m = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
            [m(p[0]), m(p[1]), m(p[2]), p[3]]
        })
        .collect();
    let rows: Vec<&[u8]> = premultiplied.chunks(w * 4 * 4).collect();
    files.push(written(fields, &rows));
    // One-bit grey, rows packed from the high bit.
    let mut fields = base(41, 27, vec![1], 1);
    fields.retain(|(tag, _)| *tag != 278);
    fields.push((278, Field::Long(vec![6])));
    let stride = w.div_ceil(8);
    let packed: Vec<u8> = (0..h)
        .flat_map(|y| {
            (0..stride).map(move |b| {
                (0..8).fold(0u8, |byte, bit| {
                    let x = b * 8 + bit;
                    let on = x < w && (x * 3 + y) % 5 < 2;
                    byte | (u8::from(on) << (7 - bit))
                })
            })
        })
        .collect();
    let rows: Vec<&[u8]> = packed.chunks(stride * 6).collect();
    files.push(written(fields, &rows));
    // Tiles of 16 by 16, the right and bottom ones padded.
    let mut fields = base(41, 27, vec![8, 8, 8], 2);
    fields.retain(|(tag, _)| *tag != 278);
    fields.push((322, Field::Long(vec![16])));
    fields.push((323, Field::Long(vec![16])));
    let tiles: Vec<Vec<u8>> = (0..h.div_ceil(16))
        .flat_map(|ty| {
            let rgb = &rgb;
            (0..w.div_ceil(16)).map(move |tx| {
                (0..16)
                    .flat_map(|y| {
                        (0..16).flat_map(move |x| {
                            let (x, y) = (tx * 16 + x, ty * 16 + y);
                            if x < w && y < h {
                                rgb[(y * w + x) * 3..(y * w + x) * 3 + 3].to_vec()
                            } else {
                                vec![9, 9, 9]
                            }
                        })
                    })
                    .collect()
            })
        })
        .collect();
    let tiles: Vec<&[u8]> = tiles.iter().map(Vec::as_slice).collect();
    files.push(written_as(fields, &tiles, (324, 325)));
    for file in files {
        for budget in [300, 70, 12] {
            reduces_to_the_block_means(ImageFormat::Tiff, file.clone(), budget);
        }
    }
}

#[test]
fn a_palette_tiff_and_a_jpeg_tiff_reduce_strip_by_strip() {
    let (w, h) = (23usize, 14usize);
    let mut fields = base(23, 14, vec![8], 3);
    fields.retain(|(tag, _)| *tag != 278);
    fields.push((278, Field::Long(vec![3])));
    let map: Vec<u16> = (0..3 * 256)
        .map(|i| u16::try_from((i * 997) % 65_536).expect("a level"))
        .collect();
    fields.push((320, Field::Short(map)));
    let indices: Vec<u8> = (0..w * h).map(|i| ((i * 13) % 256) as u8).collect();
    let rows: Vec<&[u8]> = indices.chunks(w * 3).collect();
    let palette = written(fields, &rows);
    for budget in [100, 20] {
        reduces_to_the_block_means(ImageFormat::Tiff, palette.clone(), budget);
    }
    // Two 8-row JPEG strips of a 16 by 16 picture.
    let baseline = include_bytes!("../testdata/flat-8x8.jpg");
    let jpeg = jpeg_tiff((8, 16, 8), 3, 6, None, &[baseline, baseline]);
    reduces_to_the_block_means(ImageFormat::Tiff, jpeg, 40);
}

#[test]
fn rgba8_image_data_reduces_straight_and_premultiplied() {
    let (w, h) = (19u32, 11u32);
    let px = rgba(w as usize, h as usize);
    let straight = ImageData::rgba8(w, h, Alpha::Straight, Arc::from(px.clone())).expect("pixels");
    let whole = decode(&straight).expect("decoded");
    let reduced = decode_within(&straight, 30).expect("reduced");
    let shift = shift_for(w, h, 30);
    assert_eq!(
        wide(&reduced),
        averaged(&wide(&whole), w as usize, h as usize, shift)
    );
    let premultiplied: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = u16::from(p[3]);
            let m = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
            [m(p[0]), m(p[1]), m(p[2]), p[3]]
        })
        .collect();
    let premultiplied =
        ImageData::rgba8(w, h, Alpha::Premultiplied, Arc::from(premultiplied)).expect("pixels");
    let whole = decode(&premultiplied).expect("decoded");
    let reduced = decode_within(&premultiplied, 30).expect("reduced");
    assert_eq!(
        wide(&reduced),
        averaged(&wide(&whole), w as usize, h as usize, shift)
    );
}

macro_rules! fixture {
    ($name:literal) => {
        &include_bytes!(concat!("../testdata/jpeg-processes/", $name, ".jpg"))[..]
    };
}

macro_rules! scaled {
    ($name:literal, $scale:literal) => {
        &include_bytes!(concat!(
            "../testdata/jpeg-processes/scaled/",
            $name,
            "-",
            $scale,
            ".pnm"
        ))[..]
    };
}

/// A binary PPM or PGM: its size and its samples as RGBA at 8 bits, or at 16 bits stretched
/// from its maximum as the decoder stretches a 12-bit sample.
fn pnm(bytes: &[u8]) -> (u32, u32, Vec<u32>) {
    let mut fields = Vec::new();
    let mut at = 0;
    while fields.len() < 4 {
        while bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while !bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        fields.push(String::from_utf8_lossy(&bytes[start..at]).into_owned());
    }
    at += 1;
    let colour = fields[0] == "P6";
    let width: u32 = fields[1].parse().expect("a width");
    let height: u32 = fields[2].parse().expect("a height");
    let max: u32 = fields[3].parse().expect("a maximum");
    let data = &bytes[at..];
    let values: Vec<u32> = if max < 256 {
        data.iter().map(|&v| u32::from(v)).collect()
    } else {
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|b| (u32::from(u16::from_be_bytes([b[0], b[1]])) * 65_535 + max / 2) / max)
            .collect()
    };
    let opaque = if max < 256 { 255 } else { 65_535 };
    let px = if colour {
        values
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], opaque])
            .collect()
    } else {
        values.iter().flat_map(|&g| [g, g, g, opaque]).collect()
    };
    (width, height, px)
}

/// The fixture decoded reduced under `budget` pixels.
fn jpeg_within(bytes: &[u8], budget: u64) -> Pixels {
    decode_within(&image(ImageFormat::Jpeg, bytes.to_vec()), budget).expect("decoded reduced")
}

#[test]
fn a_reduced_jpeg_is_libjpegs_reduced_decode() {
    // 64 by 64 pictures under 1024, 256 and 64 pixels: djpeg -scale 1/2, 1/4 and 1/8.
    let cases: [(&[u8], [&[u8]; 3]); 10] = [
        (
            fixture!("baseline"),
            [
                scaled!("baseline", "2"),
                scaled!("baseline", "4"),
                scaled!("baseline", "8"),
            ],
        ),
        (
            fixture!("progressive"),
            [
                scaled!("progressive", "2"),
                scaled!("progressive", "4"),
                scaled!("progressive", "8"),
            ],
        ),
        (
            fixture!("arithmetic"),
            [
                scaled!("arithmetic", "2"),
                scaled!("arithmetic", "4"),
                scaled!("arithmetic", "8"),
            ],
        ),
        (
            fixture!("progressive-arithmetic"),
            [
                scaled!("progressive-arithmetic", "2"),
                scaled!("progressive-arithmetic", "4"),
                scaled!("progressive-arithmetic", "8"),
            ],
        ),
        (
            fixture!("baseline-restart"),
            [
                scaled!("baseline-restart", "2"),
                scaled!("baseline-restart", "4"),
                scaled!("baseline-restart", "8"),
            ],
        ),
        (
            fixture!("sample2x1"),
            [
                scaled!("sample2x1", "2"),
                scaled!("sample2x1", "4"),
                scaled!("sample2x1", "8"),
            ],
        ),
        (
            fixture!("sample1x1"),
            [
                scaled!("sample1x1", "2"),
                scaled!("sample1x1", "4"),
                scaled!("sample1x1", "8"),
            ],
        ),
        (
            fixture!("grey-arithmetic"),
            [
                scaled!("grey-arithmetic", "2"),
                scaled!("grey-arithmetic", "4"),
                scaled!("grey-arithmetic", "8"),
            ],
        ),
        (
            fixture!("precision12"),
            [
                scaled!("precision12", "2"),
                scaled!("precision12", "4"),
                scaled!("precision12", "8"),
            ],
        ),
        (
            fixture!("precision12-progressive"),
            [
                scaled!("precision12-progressive", "2"),
                scaled!("precision12-progressive", "4"),
                scaled!("precision12-progressive", "8"),
            ],
        ),
    ];
    for (n, (file, expected)) in cases.iter().enumerate() {
        for (budget, djpeg) in [1024, 256, 64].into_iter().zip(expected) {
            let (w, h, px) = pnm(djpeg);
            let reduced = jpeg_within(file, budget);
            assert_eq!((reduced.width, reduced.height), (w, h), "case {n}");
            assert_eq!(wide(&reduced), px, "case {n} at {budget} pixels");
        }
    }
}

/// The largest channel difference between two pictures, and the mean one.
fn deltas(a: &[u32], b: &[u32]) -> (u32, f64) {
    assert_eq!(a.len(), b.len());
    let d: Vec<u32> = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).collect();
    let max = d.iter().copied().max().unwrap_or(0);
    (max, f64::from(d.iter().sum::<u32>()) / d.len() as f64)
}

#[test]
fn a_jpeg_past_an_eighth_sums_its_eighth_size_samples_further() {
    // Under 16 pixels the 64 by 64 baseline picture is decoded at an eighth, 8 by 8, its
    // luma summed 2 by 2 and its halved chroma, 4 by 4 already, kept: within two levels of
    // the eighth-size decode averaged after its colour conversion.
    let reduced = jpeg_within(fixture!("baseline"), 16);
    assert_eq!((reduced.width, reduced.height), (4, 4));
    let (w, h, eighth) = pnm(scaled!("baseline", "8"));
    let (max, _) = deltas(
        &wide(&reduced),
        &averaged(&eighth, w as usize, h as usize, 1),
    );
    assert!(max <= 2, "{max}");
    let grey = jpeg_within(fixture!("grey-arithmetic"), 16);
    let (w, h, eighth) = pnm(scaled!("grey-arithmetic", "8"));
    assert_eq!(wide(&grey), averaged(&eighth, w as usize, h as usize, 1));
}

#[test]
fn a_reduced_jpeg_stays_near_the_whole_decode_averaged() {
    // The reduced inverse DCT is not a block mean, and it keeps halved chroma at its own
    // resolution where the whole decode spreads it across an edge by its triangle filter:
    // against `zune-jpeg`'s whole decode averaged, the means stay within 3 levels and the
    // worst channel, on the blue squares' edges, within 40, 24 and 12 levels (measured 40,
    // 22 and 12; means 2.7, 2.6 and 2.5).
    for file in [fixture!("baseline"), fixture!("progressive")] {
        let whole = decode(&image(ImageFormat::Jpeg, file.to_vec())).expect("decoded whole");
        for (budget, shift, worst, mean) in
            [(1024, 1, 40, 3.0), (256, 2, 24, 3.0), (64, 3, 12, 3.0)]
        {
            let reduced = jpeg_within(file, budget);
            let (max, average) = deltas(&wide(&reduced), &averaged(&wide(&whole), 64, 64, shift));
            assert!(max <= worst && average <= mean, "{shift}: {max} {average}");
        }
    }
}

#[test]
fn a_lossless_jpeg_is_decoded_whole_and_reduced() {
    for file in [fixture!("lossless"), fixture!("lossless16")] {
        reduces_to_the_block_means(ImageFormat::Jpeg, file.to_vec(), 300);
    }
}

/// `jpeg` with its frame header stating `width` by `height`.
fn claiming(jpeg: &[u8], width: u16, height: u16) -> Vec<u8> {
    let mut out = jpeg.to_vec();
    let mut at = 2;
    while !matches!(out[at + 1], 0xC0..=0xC3 | 0xC9 | 0xCA) {
        at += 2 + usize::from(u16::from_be_bytes([out[at + 2], out[at + 3]]));
    }
    out[at + 5..at + 7].copy_from_slice(&height.to_be_bytes());
    out[at + 7..at + 9].copy_from_slice(&width.to_be_bytes());
    out
}

#[test]
fn a_progressive_or_lossless_jpeg_past_what_is_held_whole_is_refused() {
    for file in [fixture!("progressive"), fixture!("lossless")] {
        assert_eq!(
            decode(&image(ImageFormat::Jpeg, claiming(file, 8193, 8193))),
            Err(ImageError::TooLarge {
                width: 8193,
                height: 8193
            })
        );
    }
}

/// A grey PNG of `width` by `height`, its value `(x + 2y) % 256`, compressed fast.
fn grey_png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, width, height);
        encoder.set_color(ColorType::Grayscale);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(png::Compression::Fastest);
        let mut writer = encoder.write_header().expect("a header");
        let mut stream = writer.stream_writer().expect("a stream");
        let mut row = vec![0u8; width as usize];
        for y in 0..height as usize {
            for (x, v) in row.iter_mut().enumerate() {
                *v = ((x + 2 * y) % 256) as u8;
            }
            std::io::Write::write_all(&mut stream, &row).expect("a row");
        }
        stream.finish().expect("the end");
    }
    out
}

#[test]
fn a_4096_by_3072_picture_is_kept_whole_and_one_row_more_halves() {
    let whole = decode(&image(ImageFormat::Png, grey_png(4096, 3072))).expect("decoded");
    assert_eq!((whole.width, whole.height), (4096, 3072));
    let halved = decode(&image(ImageFormat::Png, grey_png(4096, 3073))).expect("decoded");
    assert_eq!((halved.width, halved.height), (2048, 1537));
    let px = |p: &Pixels, x: usize, y: usize| match &p.samples {
        Samples::Eight(v) => v[(y * p.width as usize + x) * 4],
        Samples::Sixteen(_) => panic!("eight-bit samples"),
    };
    // (2x, 2y) to (2x + 1, 2y + 1): values v, v + 1, v + 2, v + 3, whose mean rounds up.
    assert_eq!(px(&halved, 0, 0), 2);
    assert_eq!(px(&halved, 10, 3), 20 + 12 + 2);
    // The last row averages the input's last row alone: 2 * 3072 = 6144, 0 mod 256.
    assert_eq!(px(&halved, 0, 1536), 1);
}

#[test]
fn reduced_size_is_powerpoints_size() {
    assert_eq!(reduced_size(9000, 6000), Some((2250, 1500)));
    assert_eq!(reduced_size(4096, 3072), Some((4096, 3072)));
    assert_eq!(reduced_size(0, 3), None);
    assert_eq!(reduced_size(70_000, 3), None);
}
