//! The extended processes decoded: each against a decode the same coefficients or samples
//! must give, and lossless frames against the picture they were written from
//! (`testdata/jpeg-processes/make.sh` writes the fixtures).

use super::decode;
use crate::{Pixels, Samples};

/// The fixtures' source picture at (x, y): red 4x, green 4y, blue 255 on the 16 px squares
/// where x / 16 + y / 16 is odd and 64 elsewhere.
fn source(x: usize, y: usize) -> [u8; 3] {
    let blue = if (x / 16 + y / 16) % 2 == 1 { 255 } else { 64 };
    // Within 0 to 252 for a 64 px picture.
    [(4 * x) as u8, (4 * y) as u8, blue]
}

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("../../testdata/jpeg-processes/", $name, ".jpg"))
    };
}

fn decoded(bytes: &[u8]) -> Pixels {
    let pixels = decode(bytes, crate::MAX_PIXELS.into()).expect("decoded");
    assert_eq!((pixels.width, pixels.height), (64, 64));
    pixels
}

fn eight(p: &Pixels) -> Vec<u8> {
    match &p.samples {
        Samples::Eight(v) => v.clone(),
        Samples::Sixteen(_) => panic!("8-bit samples expected"),
    }
}

fn sixteen(p: &Pixels) -> Vec<u16> {
    match &p.samples {
        Samples::Sixteen(v) => v.clone(),
        Samples::Eight(_) => panic!("16-bit samples expected"),
    }
}

/// The largest channel difference between two RGBA pictures.
fn max_delta(a: &[u8], b: &[u8]) -> u8 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

#[test]
fn arithmetic_coding_decodes_to_the_huffman_coded_pixels() {
    // cjpeg quantizes the same coefficients whatever their coding and order.
    let baseline = eight(&decoded(fixture!("baseline")));
    for (name, bytes) in [
        ("progressive", &fixture!("progressive")[..]),
        ("arithmetic", &fixture!("arithmetic")[..]),
        (
            "progressive-arithmetic",
            &fixture!("progressive-arithmetic")[..],
        ),
        ("arithmetic-restart", &fixture!("arithmetic-restart")[..]),
        ("baseline-restart", &fixture!("baseline-restart")[..]),
    ] {
        assert!(eight(&decoded(bytes)) == baseline, "{name}");
    }
}

#[test]
fn the_baseline_decode_agrees_with_zune_jpeg() {
    // This decoder gives djpeg's pixels for every DCT fixture; `zune-jpeg` upsamples the
    // chroma its own way, 4 levels apart at most here.
    let ours = eight(&decoded(fixture!("baseline")));
    let zune = crate::from_jpeg::decode(fixture!("baseline"), crate::MAX_PIXELS.into())
        .expect("zune decodes it");
    let delta = max_delta(&ours, &zune.to_rgba8());
    assert!(delta <= 4, "{delta}");
}

#[test]
fn a_grey_arithmetic_frame_is_grey() {
    let grey = eight(&decoded(fixture!("grey-arithmetic")));
    assert!(
        grey.as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255)
    );
}

#[test]
fn twelve_bit_frames_agree_with_each_other_and_with_eight_bits() {
    let sequential = sixteen(&decoded(fixture!("precision12")));
    assert!(sixteen(&decoded(fixture!("precision12-arithmetic"))) == sequential);
    assert!(sixteen(&decoded(fixture!("precision12-progressive"))) == sequential);
    let as_eight: Vec<u8> = sequential
        .iter()
        .map(|&s| crate::sixteen_to_eight(s))
        .collect();
    let baseline = eight(&decoded(fixture!("baseline")));
    let delta = max_delta(&as_eight, &baseline);
    assert!(delta <= 24, "{delta}");
}

#[test]
fn a_lossless_frame_is_its_source_exactly() {
    for (name, bytes, pt) in [
        ("lossless", &fixture!("lossless")[..], 0),
        (
            "lossless-predictor4",
            &fixture!("lossless-predictor4")[..],
            0,
        ),
        ("lossless-restart", &fixture!("lossless-restart")[..], 0),
        (
            "lossless-transform2",
            &fixture!("lossless-transform2")[..],
            2,
        ),
    ] {
        let pixels = eight(&decoded(bytes));
        for y in 0..64 {
            for x in 0..64 {
                let want = source(x, y).map(|c| (c >> pt) << pt);
                let got = &pixels[(y * 64 + x) * 4..(y * 64 + x) * 4 + 3];
                assert_eq!(got, want, "{name} at {x}, {y}");
            }
        }
    }
}

#[test]
fn a_deep_lossless_frame_is_its_source_at_its_precision() {
    for (name, bytes) in [
        ("lossless12", &fixture!("lossless12")[..]),
        ("lossless16", &fixture!("lossless16")[..]),
    ] {
        let pixels = sixteen(&decoded(bytes));
        for y in 0..64 {
            for x in 0..64 {
                let want = source(x, y);
                for c in 0..3 {
                    let got = crate::sixteen_to_eight(pixels[(y * 64 + x) * 4 + c]);
                    assert!(
                        got.abs_diff(want[c]) <= 1,
                        "{name} at {x}, {y}: {got} {want:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_frame_this_decoder_does_not_read_is_refused() {
    // A hierarchical frame header (SOF5).
    let file = [
        0xFF, 0xD8, 0xFF, 0xC5, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00,
        0xFF, 0xD9,
    ];
    assert!(decode(&file, crate::MAX_PIXELS.into()).is_err());
}

/// The offsets of each marker segment of `bytes` up to its first scan's entropy-coded data:
/// `(marker, offset of its FF)`, and where that data starts.
fn first_scan(bytes: &[u8]) -> (Vec<(u8, usize)>, usize) {
    let mut at = 2;
    let mut seen = Vec::new();
    loop {
        let marker = bytes[at + 1];
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        seen.push((marker, at));
        if marker == 0xDA {
            return (seen, at + 2 + length);
        }
        at += 2 + length;
    }
}

/// `bytes` with its first scan's entropy-coded data cut after `keep` bytes, then EOI.
fn cut(bytes: &[u8], keep: usize) -> Vec<u8> {
    let (_, data) = first_scan(bytes);
    let mut out = bytes[..data + keep].to_vec();
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

/// `bytes` with its frame header stating `width` by `height`.
fn claiming(bytes: &[u8], width: u16, height: u16) -> Vec<u8> {
    let (seen, _) = first_scan(bytes);
    let (_, sof) = *seen
        .iter()
        .find(|(m, _)| matches!(m, 0xC0..=0xC2))
        .expect("a frame header");
    let mut out = bytes.to_vec();
    out[sof + 5..sof + 7].copy_from_slice(&height.to_be_bytes());
    out[sof + 7..sof + 9].copy_from_slice(&width.to_be_bytes());
    out
}

fn rgba(p: &Pixels, x: usize, y: usize) -> [u8; 4] {
    let v = eight(p);
    let i = (y * p.width as usize + x) * 4;
    [v[i], v[i + 1], v[i + 2], v[i + 3]]
}

/// Huffman coded data that ends early leaves every block after it as a block of zero
/// coefficients, mid-grey, whole or reduced, and keeps the blocks before it; PowerPoint 16.114
/// drew a baseline picture cut at a half and at a tenth so (`testing/powerpoint-probes/
/// jpeg-ends`, slides 2 to 4), as libjpeg-turbo 3.2.0's djpeg decodes it.
#[test]
fn huffman_data_ending_early_leaves_the_blocks_after_it_grey() {
    let whole = fixture!("baseline");
    let short = cut(whole, 200);
    let full = decoded(whole);
    let pixels = decoded(&short);
    // Where djpeg's decode of the same file is mid-grey (`g`), every fourth pixel across and
    // eighth down: the 200 bytes end in the MCU row from 32 down, 20 pixels across.
    let grey = [
        "................",
        "................",
        "................",
        "................",
        "................",
        ".....ggggggggggg",
        ".....ggggggggggg",
        "gggggggggggggggg",
    ];
    for (row, cells) in grey.iter().enumerate() {
        for (column, cell) in cells.bytes().enumerate() {
            let at = rgba(&pixels, column * 4, row * 8);
            assert_eq!(
                at == [128, 128, 128, 255],
                cell == b'g',
                "{} {}",
                column * 4,
                row * 8
            );
        }
    }
    assert_eq!(
        rgba(&pixels, 1, 1),
        rgba(&full, 1, 1),
        "the first MCU is kept"
    );
    // Reduced to a half (one inverse DCT halving) and to a sixteenth (summed past an eighth).
    for budget in [32 * 32, 4 * 4] {
        let reduced = decode(&short, budget.into()).expect("decoded");
        let (w, h) = (reduced.width as usize, reduced.height as usize);
        assert_eq!(
            rgba(&reduced, w - 1, h - 1),
            [128, 128, 128, 255],
            "{budget}"
        );
    }
}

/// A frame stating more than [`super::MAX_FRAME_PIXELS`] is refused before its scans are read;
/// one within it whose data ends early decodes only as far as its data.
#[test]
fn a_small_file_claiming_a_huge_frame_costs_bounded_work() {
    let short = cut(fixture!("baseline"), 200);
    assert!(matches!(
        decode(&claiming(&short, 65_535, 65_535), crate::MAX_PIXELS.into()),
        Err(crate::ImageError::TooLarge { .. })
    ));
    let start = std::time::Instant::now();
    let pixels =
        decode(&claiming(&short, 11_000, 11_000), crate::MAX_PIXELS.into()).expect("decoded");
    assert_eq!(
        rgba(&pixels, pixels.width as usize - 1, 0),
        [128, 128, 128, 255]
    );
    // Decoding every one of its 1.4 million MCUs from zeros took minutes in a debug build.
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
}

/// A frame of more than 100 scans is refused, as `zune-jpeg` refuses a progressive one.
#[test]
fn more_than_a_hundred_scans_are_refused() {
    let whole = fixture!("progressive");
    let (seen, _) = first_scan(whole);
    let (_, sos) = *seen.iter().find(|(m, _)| *m == 0xDA).expect("a scan");
    // Every scan of the file again and again, then EOI.
    let scans = &whole[sos..whole.len() - 2];
    let mut many = whole[..sos].to_vec();
    for _ in 0..12 {
        many.extend_from_slice(scans);
    }
    many.extend_from_slice(&[0xFF, 0xD9]);
    let err = decode(&many, crate::MAX_PIXELS.into()).expect_err("refused");
    assert!(err.to_string().contains("scans"), "{err}");
}

/// A sequential scan naming a component a scan already coded is not decoded again.
#[test]
fn a_component_coded_again_is_not_decoded_again() {
    let whole = fixture!("baseline");
    let (seen, _) = first_scan(whole);
    let (_, sos) = *seen.iter().find(|(m, _)| *m == 0xDA).expect("a scan");
    let scan = &whole[sos..whole.len() - 2];
    let mut twice = whole[..whole.len() - 2].to_vec();
    // The scan again, its data replaced by bytes that decode to other coefficients.
    let (_, data) = first_scan(whole);
    twice.extend_from_slice(&scan[..data - sos]);
    twice.extend(std::iter::repeat_n(0x5A, 400));
    twice.extend_from_slice(&[0xFF, 0xD9]);
    assert_eq!(eight(&decoded(&twice)), eight(&decoded(whole)));
}

/// An 8-bit Huffman coded picture within the budget whose file ends inside its data is not
/// left to `zune-jpeg`, which fills from the next row of MCUs on: it decodes as this decoder
/// leaves it, grey from the block the data ended in, as PowerPoint 16.114 drew it
/// (`testing/powerpoint-probes/jpeg-ends`, slide 2).
#[test]
fn a_file_ending_inside_its_data_decodes_grey_from_the_end() {
    let mut short = cut(fixture!("baseline"), 200);
    short.truncate(short.len() - 2);
    let pixels = crate::from_jpeg::decode(&short, crate::MAX_PIXELS.into()).expect("decoded");
    assert_eq!(pixels.to_rgba8(), eight(&decoded(&short)));
    assert_eq!(rgba(&pixels, 40, 40), [128, 128, 128, 255]);
}
