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
    let pixels = decode(bytes, crate::MAX_PIXELS).expect("decoded");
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
    let zune =
        crate::from_jpeg::decode(fixture!("baseline"), crate::MAX_PIXELS).expect("zune decodes it");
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
    assert!(decode(&file, crate::MAX_PIXELS).is_err());
}
