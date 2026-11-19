//! The corrected pictures this crate computes against the ones PowerPoint 16.114 (macOS) baked
//! from the same originals (`testing/powerpoint-probes/picture-corrections/saved`, listed in
//! `bakes.json`): no more samples off, and none further off, than recorded here, so a change that
//! widens the difference fails.

use std::fs;
use std::path::PathBuf;

use slideglance_image::corrections::{
    Corrections, Preview, Refusal, correct_file, correct_pixels, decode_layer, refusal,
};
use slideglance_image::{Pixels, Samples};

/// How far apart two RGBA pixels are, sample by sample: a colour sample, where either pixel is
/// partly transparent, by its value multiplied by its own pixel's alpha (as PowerPoint 16.114
/// writes such a pixel, `pc-alpha`, and as it is drawn), every other sample by its value.
fn sample_differences(ours: &[u8; 4], theirs: &[u8; 4]) -> [u8; 4] {
    let opaque = |a: u8| a == 0 || a == u8::MAX;
    let partial = !opaque(ours[3]) || !opaque(theirs[3]);
    let premultiplied = |v: u8, a: u8| (u16::from(v) * u16::from(a) + 127) / 255;
    std::array::from_fn(|i| {
        if partial && i < 3 {
            premultiplied(ours[i], ours[3]).abs_diff(premultiplied(theirs[i], theirs[3])) as u8
        } else {
            ours[i].abs_diff(theirs[i])
        }
    })
}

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
        sharpness: get("sharpenSoften", "amount").unwrap_or(0),
        brightness: get("brightnessContrast", "bright").unwrap_or(0),
        contrast: get("brightnessContrast", "contrast").unwrap_or(0),
        saturation: get("saturation", "sat").unwrap_or(100_000),
        temperature: get("colorTemperature", "colorTemp").unwrap_or(6500),
    }
}

/// Per bake as measured: the samples (R, G, B and A of every pixel) more than one level off,
/// the samples one level off, and the largest difference, a partly transparent pixel's colour
/// compared multiplied by its alpha ([`sample_differences`]). One level is the platform's own
/// arithmetic; contrast differs by more where its curve is steep (one lookup level is several
/// output levels there); a JPEG original by the decoders' pixels.
const RECORDED: &[(&str, usize, usize, u8)] = &[
    ("pc-bright-1.png", 0, 10816, 1),
    ("pc-bright-2.png", 0, 13184, 1),
    ("pc-bright-3.png", 0, 13504, 1),
    ("pc-bright-4.png", 0, 8544, 1),
    ("pc-bright-5.png", 0, 14592, 1),
    ("pc-bright-6.png", 0, 4032, 1),
    ("pc-contrast-1.png", 0, 832, 1),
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
    ("pc-kinds-2.png", 0, 11472, 1),
    ("pc-kinds-6.png", 0, 6880, 1),
    ("pc-kinds-7.png", 0, 576, 1),
    ("pc-kinds-9.png", 0, 2944, 1),
    ("pc-kinds-10.png", 0, 13646, 1),
    ("pc-pairs-1.png", 256, 1152, 2),
    ("pc-pairs-2.png", 256, 1152, 2),
    ("pc-pairs-3.png", 0, 15168, 1),
    ("pc-pairs-4.png", 0, 24272, 1),
    ("pc-pairs-6.png", 0, 3392, 1),
    // Sharpness: soften -100 % to -25 %, sharpen 25 % to 100 % on the test picture; sharpen
    // 50 % and soften -50 % on the picture four times larger; sharpen 50 % on the test picture
    // drawn twice as large. On the grey field with the impulses and the step: up to 2 levels
    // softened, 1 sharpened up to 50 %, 4 at 75 % and 100 %; in the colour bands and near the
    // picture's edges up to 3 levels softened (4 on the picture four times larger) and 6
    // sharpened at 75 % and 100 %, where a channel undershoots near 0.
    ("pc-sharpen-1.png", 4486, 12316, 3),
    ("pc-sharpen-2.png", 2654, 10997, 3),
    ("pc-sharpen-3.png", 1484, 8393, 3),
    ("pc-sharpen-4.png", 2302, 4391, 3),
    ("pc-sharpen-5.png", 0, 2109, 1),
    ("pc-sharpen-6.png", 15, 4443, 2),
    ("pc-sharpen-7.png", 211, 9491, 6),
    ("pc-sharpen-8.png", 286, 11996, 6),
    ("pc-kinds-3.png", 2, 30546, 2),
    ("pc-kinds-4.png", 22614, 137825, 4),
    ("pc-kinds-5.png", 15, 4443, 2),
    // Partly transparent pixels (`pc-alpha`, an alpha that does not follow the colour): the
    // temperatures 4700 K and 8800 K, sharpen 50 %, soften -50 %, brightness -40 % and 40 %,
    // contrast 40 % and -40 %, saturation 50 % and 300 %, 8800 K with brightness 40 %, sharpen
    // 50 % with contrast -40 %. Sharpening is off by more on 15 pixels where a colour band meets
    // the next at a sharp change of alpha; softening by up to 3 where it blurs alpha by a level.
    ("pc-alpha-1.png", 0, 4821, 1),
    ("pc-alpha-3.png", 0, 4180, 1),
    ("pc-alpha-4.png", 15, 6949, 10),
    ("pc-alpha-5.png", 3853, 22813, 3),
    ("pc-alpha-6.png", 0, 14788, 1),
    ("pc-alpha-7.png", 0, 9520, 1),
    ("pc-alpha-8.png", 139, 1353, 2),
    ("pc-alpha-9.png", 103, 1230, 3),
    ("pc-alpha-10.png", 0, 6745, 1),
    ("pc-alpha-11.png", 0, 7056, 1),
    ("pc-alpha-12.png", 0, 11657, 1),
    ("pc-alpha-13.png", 183, 2291, 10),
    // PowerPoint 16.114 computing its own deck's pictures again from the HD Photo layers it
    // kept: the same rules applied to the decoded layer, no sample past one level.
    ("pc-rebake-1.png", 0, 12591, 1),
    ("pc-rebake-2.png", 0, 0, 0),
    ("pc-rebake-3.png", 0, 41669, 1),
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
        let c = corrections(&case["effects"]);
        let ours = correct_file(&original, &c).unwrap_or_else(|e| panic!("{bake}: {e}"));
        let (w1, h1, a) = rgba(&ours);
        let (w2, h2, b) = rgba(&fs::read(saved().join(bake)).expect("the bake"));
        assert_eq!((w1, h1), (w2, h2), "{bake}: size");
        let (mut one, mut more, mut max) = (0usize, 0usize, 0u8);
        for (x, y) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
            for d in sample_differences(x, y) {
                max = max.max(d);
                match d {
                    0 => {}
                    1 => one += 1,
                    _ => more += 1,
                }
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

/// A picture with pixels neither opaque nor fully transparent takes corrections as an opaque
/// one does, as does the HD Photo layer PowerPoint kept; one that does not decode is refused
/// with why.
#[test]
fn a_partly_transparent_picture_takes_corrections() {
    for picture in [
        "alpha.png",
        "alpha-mixed.png",
        "test.png",
        "big.png",
        "pc-rebake-1.wdp",
    ] {
        let bytes = fs::read(saved().join(picture)).expect("the picture");
        assert_eq!(refusal(&bytes), None, "{picture}");
    }
    assert!(matches!(
        refusal(b"not a picture"),
        Some(Refusal::Unreadable(_))
    ));
}

/// A partly transparent pixel is written as its colour multiplied by its alpha, rounded to a
/// whole level and divided again: a grey of level 196 at alpha 59 brightened 20 % is written as
/// one of the levels a whole multiple by 59 gives, the multiple nearest the opaque grey's.
#[test]
fn a_partly_transparent_pixel_is_written_through_its_multiple_by_alpha() {
    let pixels = |rgba: [u8; 4]| Pixels {
        width: 1,
        height: 1,
        samples: Samples::Eight(rgba.to_vec()),
    };
    let c = Corrections {
        brightness: 20_000,
        ..Corrections::NEUTRAL
    };
    let opaque = correct_pixels(&pixels([196, 196, 196, 255]), &c).expect("corrected");
    let partial = correct_pixels(&pixels([196, 196, 196, 59]), &c).expect("corrected");
    assert_eq!(partial[3], 59);
    let level_of_multiple = |p: f64| (p * 255.0 / 59.0).round() as u8;
    let multiple = (0..=59)
        .map(f64::from)
        .find(|&p| level_of_multiple(p) == partial[0])
        .unwrap_or_else(|| {
            panic!(
                "{} is no whole multiple of alpha 59 divided again",
                partial[0]
            )
        });
    assert!(
        (multiple - f64::from(opaque[0]) * 59.0 / 255.0).abs() <= 1.0,
        "{partial:?} against {opaque:?}"
    );
}

/// A broken HD Photo layer, cut short or with offsets and lengths past the file, ends in an
/// error naming why, never a panic; a codestream with bytes changed decodes or fails, never
/// panics.
#[test]
fn a_broken_hd_photo_layer_ends_in_an_error() {
    let good = fs::read(saved().join("pc-rebake-1.wdp")).expect("the layer");
    let c = Corrections {
        brightness: 20_000,
        ..Corrections::NEUTRAL
    };
    assert!(correct_file(&good, &c).is_ok());
    let set_u32 = |bytes: &mut Vec<u8>, at: usize, v: u32| {
        bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
    };
    // The first directory: its offset, its entries from two bytes past it.
    let dir = u32::from_le_bytes([good[4], good[5], good[6], good[7]]) as usize;
    let entries = usize::from(u16::from_le_bytes([good[dir], good[dir + 1]]));
    let entry = |tag: u16| {
        (0..entries)
            .map(|i| dir + 2 + 12 * i)
            .find(|&e| u16::from_le_bytes([good[e], good[e + 1]]) == tag)
            .expect("the tag")
    };
    let mut broken: Vec<(String, Vec<u8>)> = Vec::new();
    for len in [
        0,
        3,
        4,
        7,
        8,
        dir,
        dir + 1,
        dir + 13,
        good.len() / 2,
        good.len() - 1,
    ] {
        broken.push((format!("cut at {len}"), good[..len].to_vec()));
    }
    let mut far = good.clone();
    set_u32(&mut far, 4, u32::MAX);
    broken.push(("directory past the file".into(), far));
    let mut offset = good.clone();
    set_u32(&mut offset, entry(0xBCC0) + 8, u32::MAX - 2);
    broken.push(("image offset past the file".into(), offset));
    let mut count = good.clone();
    set_u32(&mut count, entry(0xBCC1) + 8, u32::MAX);
    broken.push(("image length past the file".into(), count));
    let mut empty = good.clone();
    set_u32(&mut empty, entry(0xBCC1) + 8, 0);
    broken.push(("empty image codestream".into(), empty));
    let mut wide = good.clone();
    set_u32(&mut wide, entry(0xBC80) + 8, 257);
    broken.push(("size not the codestream's".into(), wide));
    let mut huge = good.clone();
    set_u32(&mut huge, entry(0xBC80) + 8, 65_536);
    set_u32(&mut huge, entry(0xBC81) + 8, 65_536);
    broken.push(("past the pixel budget".into(), huge));
    for (what, bytes) in &broken {
        assert!(correct_file(bytes, &c).is_err(), "{what}");
        assert!(
            matches!(refusal(bytes), Some(Refusal::Unreadable(_))),
            "{what}"
        );
    }
    // Bytes changed inside the image codestream: decoded or refused, never a panic.
    let start = u32::from_le_bytes(
        good[entry(0xBCC0) + 8..entry(0xBCC0) + 12]
            .try_into()
            .unwrap(),
    ) as usize;
    for at in (start..good.len()).step_by(97) {
        let mut changed = good.clone();
        changed[at] ^= 0xA5;
        let _ = correct_file(&changed, &c);
    }
}

/// A preview reduces the picture to the size it is drawn at and corrects that: at the
/// original's size it is the corrected picture itself, and the picture four times larger
/// previewed at the test picture's size, softened, is the full correction reduced.
#[test]
fn a_preview_is_the_correction_at_the_size_drawn() {
    let test = fs::read(saved().join("test.png")).expect("test.png");
    let c = Corrections {
        sharpness: 50_000,
        brightness: 20_000,
        ..Corrections::NEUTRAL
    };
    let full = Preview::new(&test, 256, 192).expect("a preview");
    assert_eq!(full.size(), (256, 192));
    let (_, _, ours) = rgba(&correct_file(&test, &c).expect("corrected"));
    let previewed = full.correct(&c).expect("previewed");
    assert_eq!(previewed.to_rgba8(), ours);
    let big = fs::read(saved().join("big.png")).expect("big.png");
    let small = Preview::new(&big, 256, 192).expect("a preview");
    assert_eq!(small.size(), (256, 192));
    assert_eq!(
        Preview::new(&big, 300, 192).expect("a preview").size(),
        (512, 384)
    );
    let soften = Corrections {
        sharpness: -50_000,
        ..Corrections::NEUTRAL
    };
    let reduced = decode_layer(&correct_file(&big, &soften).expect("corrected"), 256 * 192)
        .expect("reduced")
        .to_rgba8();
    let previewed = small.correct(&soften).expect("previewed").to_rgba8();
    let max = previewed
        .iter()
        .zip(&reduced)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0);
    assert!(max <= PREVIEW_LEVELS, "{max}");
    // Sharpening's radius is pixels of the picture the corrections were set on: previewed at a
    // quarter of the size, it is a quarter as wide.
    let sharpen = Corrections {
        sharpness: 50_000,
        ..Corrections::NEUTRAL
    };
    let reduced = decode_layer(&correct_file(&big, &sharpen).expect("corrected"), 256 * 192)
        .expect("reduced")
        .to_rgba8();
    let previewed = small.correct(&sharpen).expect("previewed").to_rgba8();
    let max = previewed
        .iter()
        .zip(&reduced)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0);
    assert!(max <= SHARPEN_PREVIEW_LEVELS, "{max}");
}

/// The most a sharpened preview of the picture four times larger differs from the full
/// correction reduced, in levels.
const SHARPEN_PREVIEW_LEVELS: u8 = 21;

/// The most a softened preview of the picture four times larger differs from the full
/// correction reduced, in levels: the box average and the blur do not commute exactly.
const PREVIEW_LEVELS: u8 = 7;

/// A drag's step is corrected at the largest halving whose pixels keep to the step's time by
/// the stated cost: the drawn size for brightness alone on a small picture, a halving once the
/// corrections cost more per pixel; at the drawn size a step is the preview itself.
#[test]
fn a_drag_step_keeps_to_a_frame_and_rests_at_the_drawn_size() {
    let big = fs::read(saved().join("big.png")).expect("big.png");
    let preview = Preview::new(&big, 1024, 768).expect("a preview");
    let light = Corrections {
        brightness: 20_000,
        ..Corrections::NEUTRAL
    };
    let heavy = Corrections {
        sharpness: 50_000,
        saturation: 150_000,
        ..light
    };
    assert_eq!(preview.step_size(&light), (1024, 768));
    assert_eq!(
        preview.step(&light).expect("a step").to_rgba8(),
        preview.correct(&light).expect("at rest").to_rgba8()
    );
    let (w, h) = preview.step_size(&heavy);
    assert!(w < 1024 && h < 768, "{w} by {h}");
    let (table, mixed, sharp) = slideglance_image::corrections::STEP_COST;
    assert!(table < mixed && sharp > 0.0);
    assert!(
        f64::from(w) * f64::from(h) * (mixed + sharp) <= slideglance_image::corrections::STEP_NANOS
    );
    let step = preview.step(&heavy).expect("a step");
    assert_eq!((step.width, step.height), (w, h));
}

/// A picture drawn smaller than the preview is stepped at the smallest halving still covering
/// its drawn size, within the step's time; one drawn larger than every halving that fits is
/// stepped at the largest that fits, as `step` is.
#[test]
fn a_drag_step_of_a_picture_drawn_small_costs_its_drawn_size() {
    let big = fs::read(saved().join("big.png")).expect("big.png");
    let preview = Preview::new(&big, 1024, 768).expect("a preview");
    let light = Corrections {
        brightness: 20_000,
        ..Corrections::NEUTRAL
    };
    assert_eq!(preview.step_size_for(&light, (300, 200)), (512, 384));
    let step = preview.step_for(&light, (300, 200)).expect("a step");
    assert_eq!((step.width, step.height), (512, 384));
    assert_eq!(
        preview.step_size_for(&light, (4000, 3000)),
        preview.step_size(&light)
    );
    let heavy = Corrections {
        sharpness: 50_000,
        saturation: 150_000,
        ..light
    };
    let (w, h) = preview.step_size_for(&heavy, (300, 200));
    assert!(w <= 512 && h <= 384, "{w} by {h}");
    assert_eq!((w, h), preview.step_size(&heavy).min((512, 384)));
}

/// A partly transparent picture is previewed as it is corrected: at its own size the preview is
/// the corrected picture, and halved it is the picture halved and then corrected, its alpha kept.
#[test]
fn a_partly_transparent_picture_is_previewed_as_it_is_corrected() {
    let mixed = fs::read(saved().join("alpha-mixed.png")).expect("alpha-mixed.png");
    let c = Corrections {
        brightness: 20_000,
        temperature: 8800,
        ..Corrections::NEUTRAL
    };
    let full = Preview::new(&mixed, 256, 192).expect("a preview");
    let (_, _, ours) = rgba(&correct_file(&mixed, &c).expect("corrected"));
    assert_eq!(full.correct(&c).expect("previewed").to_rgba8(), ours);
    let half = Preview::new(&mixed, 128, 96).expect("a preview");
    assert_eq!(half.size(), (128, 96));
    let halved = decode_layer(&mixed, 128 * 96).expect("halved");
    let previewed = half.correct(&c).expect("previewed").to_rgba8();
    assert_eq!(previewed, correct_pixels(&halved, &c).expect("corrected"));
    assert!(
        previewed
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] != 0 && p[3] != 255)
    );
}
