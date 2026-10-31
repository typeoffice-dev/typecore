//! TIFF and WebP decoded from files written for the test.

use std::io::Cursor;
use std::sync::Arc;

use image::ExtendedColorType;
use image::codecs::webp::WebPEncoder;
use tiff::encoder::{Compression, TiffEncoder, colortype};

use super::*;

fn image(format: ImageFormat, bytes: Vec<u8>) -> ImageData {
    ImageData {
        format,
        bytes: Arc::from(bytes),
        width: 0,
        height: 0,
    }
}

fn eight(pixels: &Pixels) -> &[u8] {
    match &pixels.samples {
        Samples::Eight(v) => v,
        Samples::Sixteen(_) => panic!("sixteen-bit samples"),
    }
}

/// A TIFF of `width` by `height` written by the `tiff` crate's encoder.
pub(super) fn encoded<C: colortype::ColorType>(
    width: u32,
    height: u32,
    data: &[C::Inner],
    compression: Compression,
) -> Vec<u8>
where
    [C::Inner]: tiff::encoder::TiffValue,
{
    let mut out = Cursor::new(Vec::new());
    let mut encoder = TiffEncoder::new(&mut out)
        .expect("an encoder")
        .with_compression(compression);
    encoder
        .write_image::<C>(width, height, data)
        .expect("the image");
    out.into_inner()
}

/// One field of a hand-written TIFF directory: SHORT (3), LONG (4),
/// RATIONAL (5) or UNDEFINED (7) values.
pub(super) enum Field {
    Short(Vec<u16>),
    Long(Vec<u32>),
    Rational(u32, u32),
    Bytes(Vec<u8>),
}

impl Field {
    fn bytes(&self) -> Vec<u8> {
        match self {
            Field::Short(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Field::Long(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Field::Rational(n, d) => [n.to_le_bytes(), d.to_le_bytes()].concat(),
            Field::Bytes(v) => v.clone(),
        }
    }

    fn kind_and_count(&self) -> (u16, u32) {
        match self {
            Field::Short(v) => (3, v.len() as u32),
            Field::Long(v) => (4, v.len() as u32),
            Field::Rational(..) => (5, 1),
            Field::Bytes(v) => (7, v.len() as u32),
        }
    }
}

/// A little-endian baseline TIFF holding `fields` and one strip per entry
/// of `strips`, the strip offsets and byte counts filled in.
pub(super) fn written(fields: Vec<(u16, Field)>, strips: &[&[u8]]) -> Vec<u8> {
    written_as(fields, strips, (273, 279))
}

/// A little-endian baseline TIFF holding `fields` and one chunk per entry of
/// `strips`, their offsets and byte counts filled in under the tags `tags`
/// names: (273, 279) for strips, (324, 325) for tiles.
pub(super) fn written_as(
    fields: Vec<(u16, Field)>,
    strips: &[&[u8]],
    (offsets_tag, counts_tag): (u16, u16),
) -> Vec<u8> {
    let mut fields = fields;
    let counts: Vec<u32> = strips.iter().map(|s| s.len() as u32).collect();
    fields.push((counts_tag, Field::Long(counts)));
    // A placeholder sized like the real offsets, filled in below.
    fields.push((offsets_tag, Field::Long(vec![0; strips.len()])));
    fields.sort_by_key(|(tag, _)| *tag);
    let ifd_len = 2 + 12 * fields.len() + 4;
    let mut overflow_at = 8 + ifd_len;
    let mut places = Vec::new();
    for (_, field) in &fields {
        let len = field.bytes().len();
        if len > 4 {
            places.push(Some(overflow_at));
            overflow_at += len;
        } else {
            places.push(None);
        }
    }
    let mut strip_at = overflow_at;
    let mut offsets = Vec::new();
    for strip in strips {
        offsets.push(strip_at as u32);
        strip_at += strip.len();
    }
    for (tag, field) in &mut fields {
        if *tag == offsets_tag {
            *field = Field::Long(offsets.clone());
        }
    }
    let mut out = b"II".to_vec();
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(fields.len() as u16).to_le_bytes());
    let mut overflow = Vec::new();
    for ((tag, field), place) in fields.iter().zip(&places) {
        let (kind, count) = field.kind_and_count();
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        let bytes = field.bytes();
        match place {
            Some(at) => {
                out.extend_from_slice(&(*at as u32).to_le_bytes());
                overflow.extend_from_slice(&bytes);
            }
            None => {
                let mut value = bytes;
                value.resize(4, 0);
                out.extend_from_slice(&value);
            }
        }
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&overflow);
    for strip in strips {
        out.extend_from_slice(strip);
    }
    out
}

/// The fields every hand-written image states.
pub(super) fn base(width: u32, height: u32, bits: Vec<u16>, photometric: u16) -> Vec<(u16, Field)> {
    let samples = bits.len() as u16;
    vec![
        (256, Field::Long(vec![width])),
        (257, Field::Long(vec![height])),
        (258, Field::Short(bits)),
        (259, Field::Short(vec![1])),
        (262, Field::Short(vec![photometric])),
        (277, Field::Short(vec![samples])),
        (278, Field::Long(vec![height])),
    ]
}

fn tiff(bytes: Vec<u8>) -> Result<Pixels, ImageError> {
    decode(&image(ImageFormat::Tiff, bytes))
}

#[test]
fn a_tiff_of_grey_rgb_and_rgba_widens_to_rgba() {
    let rgb = encoded::<colortype::RGB8>(2, 1, &[255, 0, 0, 0, 0, 255], Compression::Uncompressed);
    let p = tiff(rgb).expect("an RGB TIFF");
    assert_eq!((p.width, p.height), (2, 1));
    assert_eq!(eight(&p), [255, 0, 0, 255, 0, 0, 255, 255]);

    let lzw = encoded::<colortype::RGBA8>(1, 2, &[1, 2, 3, 4, 5, 6, 7, 8], Compression::Lzw);
    assert_eq!(
        eight(&tiff(lzw).expect("an LZW TIFF")),
        [1, 2, 3, 4, 5, 6, 7, 8]
    );

    let deflated =
        encoded::<colortype::Gray8>(2, 1, &[0, 200], Compression::Deflate(Default::default()));
    assert_eq!(
        eight(&tiff(deflated).expect("a Deflate TIFF")),
        [0, 0, 0, 255, 200, 200, 200, 255]
    );

    let wide = encoded::<colortype::RGBA16>(
        1,
        1,
        &[0xFFFF, 0x8000, 0, 0x4000],
        Compression::Uncompressed,
    );
    assert_eq!(
        tiff(wide).expect("a 16-bit TIFF").samples,
        Samples::Sixteen(vec![0xFFFF, 0x8000, 0, 0x4000])
    );
}

#[test]
fn a_cmyk_tiff_is_inked_onto_white() {
    // Cyan alone, and half black over nothing.
    let cmyk = encoded::<colortype::CMYK8>(
        2,
        1,
        &[255, 0, 0, 0, 0, 0, 0, 128],
        Compression::Uncompressed,
    );
    assert_eq!(
        eight(&tiff(cmyk).expect("a CMYK TIFF")),
        [0, 255, 255, 255, 127, 127, 127, 255]
    );
}

#[test]
fn packed_grey_is_stretched() {
    // Grey at two bits: levels 0, 1, 2, 3 over 0 to 255; each row starts
    // on a byte.
    let fields = base(2, 2, vec![2], 1);
    let p = tiff(written(fields, &[&[0b0001_0000, 0b1011_0000]])).expect("a 2-bit TIFF");
    assert_eq!(
        eight(&p),
        [
            0, 0, 0, 255, 85, 85, 85, 255, 170, 170, 170, 255, 255, 255, 255, 255
        ]
    );
}

/// A colour map of `bits`-bit indices whose entry `i` is `colours[i]`, the
/// rest black: every red, then every green, then every blue.
fn colour_map(bits: u32, colours: &[[u16; 3]]) -> Field {
    let entries = 1usize << bits;
    let mut map = vec![0u16; 3 * entries];
    for (i, c) in colours.iter().enumerate() {
        for (channel, level) in c.iter().enumerate() {
            map[channel * entries + i] = *level;
        }
    }
    Field::Short(map)
}

#[test]
fn a_palette_is_expanded_through_its_colour_map_at_sixteen_bits() {
    let colours = [
        [0xFFFF, 0, 0],
        [0, 0x8000, 0x1234],
        [0x0101, 0x0202, 0x0303],
    ];
    let mut fields = base(3, 1, vec![8], 3);
    fields.push((320, colour_map(8, &colours)));
    let p = tiff(written(fields, &[&[2, 0, 1]])).expect("an 8-bit palette");
    assert_eq!(
        p.samples,
        Samples::Sixteen(vec![
            0x0101, 0x0202, 0x0303, 0xFFFF, 0xFFFF, 0, 0, 0xFFFF, 0, 0x8000, 0x1234, 0xFFFF
        ])
    );
    // Four-bit indices 1, 0, 2, packed two to a byte.
    let mut fields = base(3, 1, vec![4], 3);
    fields.push((320, colour_map(4, &colours)));
    let p = tiff(written(fields, &[&[0x10, 0x20]])).expect("a 4-bit palette");
    assert_eq!(
        p.samples,
        Samples::Sixteen(vec![
            0, 0x8000, 0x1234, 0xFFFF, 0xFFFF, 0, 0, 0xFFFF, 0x0101, 0x0202, 0x0303, 0xFFFF
        ])
    );
}

#[test]
fn a_palette_without_its_whole_colour_map_is_refused() {
    let fields = base(1, 1, vec![8], 3);
    assert!(matches!(
        tiff(written(fields, &[&[0]])),
        Err(ImageError::Malformed(_))
    ));
    let mut fields = base(1, 1, vec![8], 3);
    fields.push((320, Field::Short(vec![0; 3 * 16])));
    assert!(matches!(
        tiff(written(fields, &[&[0]])),
        Err(ImageError::Malformed(_))
    ));
}

/// A JPEG-compressed TIFF of `width` by `height` whose strips of
/// `rows_per_strip` rows are `strips`, with `tables` as its `JPEGTables`.
pub(super) fn jpeg_tiff(
    (width, height, rows_per_strip): (u32, u32, u32),
    channels: u16,
    photometric: u16,
    tables: Option<Vec<u8>>,
    strips: &[&[u8]],
) -> Vec<u8> {
    let mut fields = base(width, height, vec![8; usize::from(channels)], photometric);
    fields.retain(|(tag, _)| *tag != 259 && *tag != 278);
    fields.push((259, Field::Short(vec![7])));
    fields.push((278, Field::Long(vec![rows_per_strip])));
    if let Some(t) = tables {
        fields.push((347, Field::Bytes(t)));
    }
    written(fields, strips)
}

/// `jpeg` split into its tables (`DQT` and `DHT` between `SOI` and `EOI`)
/// and the abbreviated stream that leaves them out.
fn abbreviated(jpeg: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut tables = vec![0xFF, 0xD8];
    let mut stream = vec![0xFF, 0xD8];
    let mut at = 2;
    loop {
        let marker = jpeg[at + 1];
        if marker == 0xDA {
            stream.extend_from_slice(&jpeg[at..]);
            break;
        }
        let len = usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
        let segment = &jpeg[at..at + 2 + len];
        if marker == 0xDB || marker == 0xC4 {
            tables.extend_from_slice(segment);
        } else {
            stream.extend_from_slice(segment);
        }
        at += 2 + len;
    }
    tables.extend_from_slice(&[0xFF, 0xD9]);
    (tables, stream)
}

#[test]
fn a_jpeg_compressed_tiff_is_decoded_strip_by_strip() {
    let flat = include_bytes!("../testdata/flat-8x8.jpg");
    let near = |c: &[u8; 4]| {
        c[0].abs_diff(200) <= 2 && c[1].abs_diff(100) <= 2 && c[2].abs_diff(50) <= 2 && c[3] == 255
    };
    // Two 8-row strips of the flat colour, YCbCr.
    let p = tiff(jpeg_tiff((8, 16, 8), 3, 6, None, &[flat, flat])).expect("a JPEG TIFF");
    assert_eq!((p.width, p.height), (8, 16));
    assert!(eight(&p).as_chunks::<4>().0.iter().all(near));
    // The same strips with their tables moved into JPEGTables.
    let (tables, stream) = abbreviated(flat);
    let p = tiff(jpeg_tiff((8, 8, 8), 3, 6, Some(tables), &[&stream])).expect("abbreviated strips");
    assert!(eight(&p).as_chunks::<4>().0.iter().all(near));
    // Grey.
    let grey = include_bytes!("../testdata/grey-4x4.jpg");
    let p = tiff(jpeg_tiff((4, 4, 4), 1, 1, None, &[grey])).expect("a grey JPEG TIFF");
    assert!(
        eight(&p)
            .as_chunks::<4>()
            .0
            .iter()
            .all(|c| c[0] == c[1] && c[1] == c[2] && c[0].abs_diff(90) <= 1 && c[3] == 255)
    );
    // Samples stated as RGB are the stream's components as coded, with no
    // colour conversion: the flat colour's Y, Cb and Cr.
    let p = tiff(jpeg_tiff((8, 8, 8), 3, 2, None, &[flat])).expect("an RGB JPEG TIFF");
    assert!(
        eight(&p).as_chunks::<4>().0.iter().all(|c| {
            c[0].abs_diff(124) <= 2
                && c[1].abs_diff(86) <= 2
                && c[2].abs_diff(182) <= 2
                && c[3] == 255
        }),
        "{:?}",
        &eight(&p)[..4]
    );
    // An image taller than its strips is refused, not read past.
    assert!(matches!(
        tiff(jpeg_tiff((8, 16, 8), 3, 6, None, &[flat])),
        Err(ImageError::Malformed(_))
    ));
}

#[test]
fn planar_samples_are_interleaved_and_an_associated_alpha_divided_out() {
    // Grey with alpha, two bands.
    let p = tiff(written(base(1, 1, vec![8, 8], 1), &[&[90, 128]])).expect("grey and alpha");
    assert_eq!(eight(&p), [90, 90, 90, 128]);

    // Two pixels, each sample in a plane of its own.
    let mut fields = base(2, 1, vec![8, 8, 8], 2);
    fields.push((284, Field::Short(vec![2])));
    let p = tiff(written(fields, &[&[10, 20], &[30, 40], &[50, 60]])).expect("a planar TIFF");
    assert_eq!(eight(&p), [10, 30, 50, 255, 20, 40, 60, 255]);

    // A premultiplied half-transparent pixel straightened.
    let mut fields = base(1, 1, vec![8, 8, 8, 8], 2);
    fields.push((338, Field::Short(vec![1])));
    let p = tiff(written(fields, &[&[64, 0, 128, 128]])).expect("an associated alpha");
    assert_eq!(eight(&p), [128, 0, 255, 128]);
}

#[test]
fn a_tiff_is_measured_before_it_is_decoded() {
    // A header stating a side past 65535 pixels.
    let fields = base(65_536, 1, vec![8], 1);
    assert_eq!(
        tiff(written(fields, &[&[0]])),
        Err(ImageError::TooLarge {
            width: 65_536,
            height: 1
        })
    );
    // A header stating 4097 by 4097 with no pixels behind it, read a strip at
    // a time: the strip is found short.
    let fields = base(4097, 4097, vec![8], 1);
    assert!(matches!(
        tiff(written(fields, &[&[0]])),
        Err(ImageError::Malformed(_))
    ));
    // One strip of more than the decoder holds whole.
    let fields = base(8193, 8193, vec![8], 1);
    assert_eq!(
        tiff(written(fields, &[&[0]])),
        Err(ImageError::TooLarge {
            width: 8193,
            height: 8193
        })
    );
    assert!(matches!(
        tiff(b"II*\0".to_vec()),
        Err(ImageError::Malformed(_))
    ));
}

/// A lossless WebP of `width` by `height` RGBA pixels.
pub(super) fn webp(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .encode(rgba, width, height, ExtendedColorType::Rgba8)
        .expect("a WebP");
    out
}

#[test]
fn a_webp_decodes_to_its_pixels_and_its_size_is_read_first() {
    let pixels = [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 9, 9, 9, 255];
    let p = decode(&image(ImageFormat::Webp, webp(2, 2, &pixels))).expect("a WebP");
    assert_eq!((p.width, p.height), (2, 2));
    // Lossless keeps every visible pixel; a fully transparent one may lose
    // its colour.
    let got = eight(&p);
    assert_eq!(&got[..8], &pixels[..8]);
    assert_eq!(got[11], 0);
    assert_eq!(&got[12..], &pixels[12..]);

    // A VP8L header stating 8193 by 8193, more than the decoder is let hold
    // whole: width and height minus one in 14 bits each after the signature
    // byte.
    let (w, h) = (8192u32, 8192u32);
    let bits = w | (h << 14);
    let mut vp8l = vec![0x2F];
    vp8l.extend_from_slice(&bits.to_le_bytes());
    let mut file = b"RIFF".to_vec();
    file.extend_from_slice(&((4 + 8 + vp8l.len()) as u32).to_le_bytes());
    file.extend_from_slice(b"WEBPVP8L");
    file.extend_from_slice(&(vp8l.len() as u32).to_le_bytes());
    file.extend_from_slice(&vp8l);
    assert_eq!(
        decode(&image(ImageFormat::Webp, file)),
        Err(ImageError::TooLarge {
            width: 8193,
            height: 8193
        })
    );
}

/// The resolution PowerPoint 16.113.4 for Mac tiled the probe picture at
/// from each TIFF (`testing/powerpoint-probes/picture-tile`, the
/// `res-tiff-` cases): `XResolution`, `YResolution` and `ResolutionUnit`
/// as stated, `None` for a tag left out, against the dots per inch across
/// and down.
#[test]
fn a_tiff_lays_at_the_resolution_powerpoint_tiles_it_at() {
    type Rational = Option<(u32, u32)>;
    type Case = (Rational, Rational, Option<u16>, Option<(f64, f64)>);
    let cases: [Case; 18] = [
        (Some((96, 1)), Some((96, 1)), Some(2), Some((96.0, 96.0))),
        (Some((72, 1)), Some((72, 1)), Some(2), Some((72.0, 72.0))),
        (
            Some((150, 1)),
            Some((150, 1)),
            Some(2),
            Some((150.0, 150.0)),
        ),
        (
            Some((300, 1)),
            Some((300, 1)),
            Some(2),
            Some((300.0, 300.0)),
        ),
        (
            Some((9449, 100)),
            Some((9449, 100)),
            Some(2),
            Some((94.49, 94.49)),
        ),
        (
            Some((966, 10)),
            Some((966, 10)),
            Some(2),
            Some((96.6, 96.6)),
        ),
        (Some((37, 1)), Some((37, 1)), Some(3), Some((94.0, 94.0))),
        (
            Some((378, 10)),
            Some((378, 10)),
            Some(3),
            Some((96.0, 96.0)),
        ),
        (
            Some((300, 1)),
            Some((300, 1)),
            Some(1),
            Some((300.0, 300.0)),
        ),
        (Some((150, 1)), Some((150, 1)), None, Some((150.0, 150.0))),
        (None, None, None, None),
        (None, None, Some(2), None),
        (Some((150, 1)), None, Some(2), Some((150.0, 150.0))),
        (Some((96, 1)), Some((192, 1)), Some(2), Some((96.0, 192.0))),
        (None, Some((150, 1)), Some(2), Some((150.0, 150.0))),
        (None, Some((192, 1)), Some(2), Some((192.0, 192.0))),
        (None, Some((150, 1)), None, Some((150.0, 150.0))),
        (None, Some((378, 10)), Some(3), Some((96.0, 96.0))),
    ];
    for (x, y, unit, want) in cases {
        let mut fields = base(1, 1, vec![8], 1);
        for (tag, value) in [(282, x), (283, y)] {
            if let Some((n, d)) = value {
                fields.push((tag, Field::Rational(n, d)));
            }
        }
        if let Some(unit) = unit {
            fields.push((296, Field::Short(vec![unit])));
        }
        let dpi = tiff_header(&written(fields, &[&[0]])).and_then(|h| h.dpi);
        assert_eq!(dpi, want, "{x:?} {y:?} unit {unit:?}");
    }
}

#[test]
fn a_tiff_header_states_its_size_and_resolution_and_a_webp_header_its_size() {
    let mut fields = base(3, 2, vec![8], 1);
    // 300 per inch across and 150 down, as rationals at offsets the
    // writer fills in.
    fields.push((282, Field::Rational(300, 1)));
    fields.push((283, Field::Rational(300, 2)));
    let header = tiff_header(&written(fields, &[&[0; 6]])).expect("a TIFF header");
    assert_eq!(
        header,
        Header {
            format: ImageFormat::Tiff,
            width: 3,
            height: 2,
            dpi: Some((300.0, 150.0))
        }
    );
    let unstated = encoded::<colortype::Gray8>(1, 1, &[0], Compression::Uncompressed);
    assert_eq!(
        tiff_header(&unstated).map(|h| (h.width, h.height)),
        Some((1, 1))
    );

    let header = webp_header(&webp(2, 1, &[0; 8])).expect("a WebP header");
    assert_eq!(
        (header.format, header.width, header.height, header.dpi),
        (ImageFormat::Webp, 2, 1, None)
    );
    assert_eq!(tiff_header(b"\x89PNG"), None);
    assert_eq!(webp_header(b"II*\0"), None);
}
