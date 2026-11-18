//! The corrected pictures this crate computes against the ones PowerPoint 16.114 (macOS) baked
//! from the same originals (`testing/powerpoint-probes/picture-corrections/saved`, listed in
//! `bakes.json`): no more samples off, and none further off, than recorded here, so a change that
//! widens the difference fails.

use std::fs;
use std::path::PathBuf;

use slideglance_image::corrections::{Corrections, correct_file};

fn saved() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/picture-corrections/saved")
}

fn rgba(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("a PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut buf).expect("a frame");
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        other => panic!("unexpected colour type {other:?}"),
    };
    (info.width, info.height, rgba)
}

fn corrections(effects: &serde_json::Value) -> Corrections {
    let get = |element: &str, attr: &str| {
        effects
            .get(element)
            .and_then(|e| e.get(attr))
            .and_then(serde_json::Value::as_i64)
            .map(|v| i32::try_from(v).expect("a value in range"))
    };
    Corrections {
        brightness: get("brightnessContrast", "bright").unwrap_or(0),
        contrast: get("brightnessContrast", "contrast").unwrap_or(0),
        saturation: get("saturation", "sat").unwrap_or(100_000),
        temperature: get("colorTemperature", "colorTemp").unwrap_or(6500),
    }
}

/// Per bake as measured: the samples (R, G, B and A of every pixel) more than one level off,
/// the samples one level off, and the largest difference. One level is the platform's own
/// arithmetic; contrast differs by more where its curve is steep (one lookup level is several
/// output levels there); a JPEG original by the decoders' pixels; a partly transparent pixel by
/// up to the recorded maximum.
const RECORDED: &[(&str, usize, usize, u8)] = &[
    ("pc-bright-1.png", 0, 10816, 1),
    ("pc-bright-2.png", 0, 13184, 1),
    ("pc-bright-3.png", 0, 13504, 1),
    ("pc-bright-4.png", 0, 8544, 1),
    ("pc-bright-5.png", 0, 14592, 1),
    ("pc-bright-6.png", 0, 4032, 1),
    ("pc-contrast-1.png", 160, 41571, 2),
    ("pc-contrast-2.png", 448, 1792, 2),
    ("pc-contrast-3.png", 0, 2752, 1),
    ("pc-contrast-4.png", 192, 2624, 2),
    ("pc-contrast-5.png", 448, 2112, 2),
    ("pc-contrast-6.png", 288, 0, 5),
    ("pc-sat-1.png", 0, 3168, 1),
    ("pc-sat-2.png", 0, 3104, 1),
    ("pc-sat-3.png", 0, 3312, 1),
    ("pc-sat-4.png", 0, 512, 1),
    ("pc-sat-5.png", 0, 2080, 1),
    ("pc-sat-6.png", 0, 1152, 1),
    ("pc-sat-7.png", 0, 3200, 1),
    ("pc-temp-2.png", 0, 8064, 1),
    ("pc-temp-3.png", 0, 2336, 1),
    ("pc-temp-4.png", 0, 22430, 1),
    ("pc-temp-5.png", 0, 18094, 1),
    ("pc-temp-6.png", 0, 6224, 1),
    ("pc-kinds-1.png", 5912, 25309, 3),
    ("pc-kinds-2.png", 15072, 41504, 95),
    ("pc-kinds-6.png", 17664, 35680, 127),
    ("pc-kinds-7.png", 1440, 66803, 159),
    ("pc-kinds-9.png", 0, 2944, 1),
    ("pc-kinds-10.png", 0, 13646, 1),
    ("pc-pairs-1.png", 256, 1152, 2),
    ("pc-pairs-2.png", 256, 1152, 2),
    ("pc-pairs-3.png", 0, 15168, 1),
    ("pc-pairs-4.png", 0, 24272, 1),
    ("pc-pairs-6.png", 0, 3392, 1),
];

#[test]
fn bakes_stay_within_their_recorded_bounds() {
    let list: serde_json::Value =
        serde_json::from_slice(&fs::read(saved().join("bakes.json")).expect("bakes.json"))
            .expect("json");
    let mut report = Vec::new();
    for case in list.as_array().expect("a list") {
        let bake = case["bake"].as_str().expect("bake");
        let original = fs::read(saved().join(case["original"].as_str().expect("original")))
            .expect("the original");
        let ours = correct_file(&original, &corrections(&case["effects"])).expect("corrected");
        let (w1, h1, a) = rgba(&ours);
        let (w2, h2, b) = rgba(&fs::read(saved().join(bake)).expect("the bake"));
        assert_eq!((w1, h1), (w2, h2), "{bake}: size");
        let (mut one, mut more, mut max) = (0usize, 0usize, 0u8);
        for (x, y) in a.iter().zip(&b) {
            let d = x.abs_diff(*y);
            max = max.max(d);
            match d {
                0 => {}
                1 => one += 1,
                _ => more += 1,
            }
        }
        report.push((bake.to_string(), more, one, max));
    }
    let mut failures = Vec::new();
    for (bake, more, one, max) in &report {
        let Some(&(_, more_max, one_max, max_max)) = RECORDED.iter().find(|r| r.0 == bake) else {
            failures.push(format!(
                "{bake}: not recorded ({more} more, {one} one, max {max})"
            ));
            continue;
        };
        if *more > more_max || *one > one_max || *max > max_max {
            failures.push(format!(
                "{bake}: {more} samples past one level (recorded {more_max}), {one} one level off (recorded {one_max}), max {max} (recorded {max_max})"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
