//! An EMF picture's strokes against `PowerPoint`'s: the probe metafiles of
//! `testing/powerpoint-probes/emf-pen` played by `slideglance-emf` and read
//! into a display list at each picture scale the probe placed them at, their
//! lines' widths and places compared with what `PowerPoint` 16.113 for Mac
//! wrote to its PDF (`readings.json`).
//!
//! The probe draws seven lines a metafile, each with a pen of its own width,
//! under each mapping mode and pen kind. The widths `PowerPoint` wrote are in
//! the metafile's logical units, so each is turned into px by the distance
//! between two of its lines, which is known in logical units too. The
//! metric mapping modes (`lometric`, `himetric`, `twips`) are left out:
//! `emf-core` does not map them, and their lines fall outside the picture.

use std::path::PathBuf;

use serde_json::Value;
use slideglance_draw::{Affine, Item, PathEl};
use slideglance_image::{SvgFonts, read_svg};

const DEVICE: (i32, i32) = (500, 300);
const MILLIMETRES: (i32, i32) = (132, 79);
const FRAME: (i32, i32) = (13229, 7938);
const LINE_Y: [f64; 7] = [30.0, 70.0, 110.0, 150.0, 190.0, 230.0, 270.0];
const TARGET_PX: [f64; 4] = [2.0, 6.0, 12.0, 24.0];
/// Where the probe placed each picture on its slide, in pt.
const PICTURE_AT_PT: f64 = 36.0;

/// A probe mode: its `SetMapMode`, window and viewport extents, device size
/// and device pixels per logical unit, as `make_decks.py` writes them.
struct Mode {
    map_mode: u32,
    extents: Option<((i32, i32), (i32, i32))>,
    device: (i32, i32),
    px_per_unit: f64,
}

fn mode(name: &str) -> Option<Mode> {
    let plain = |px_per_unit, device| Mode {
        map_mode: 1,
        extents: None,
        device,
        px_per_unit,
    };
    let scaled = |map_mode, window, px_per_unit| Mode {
        map_mode,
        extents: Some((window, DEVICE)),
        device: DEVICE,
        px_per_unit,
    };
    Some(match name {
        "text" => plain(1.0, DEVICE),
        "text-300dpi" => plain(1.0, (1563, 938)),
        "anisotropic-half" => scaled(8, (1000, 600), 0.5),
        "anisotropic-double" => scaled(8, (250, 150), 2.0),
        "isotropic-double" => scaled(7, (250, 150), 2.0),
        _ => return None,
    })
}

fn record(out: &mut Vec<u8>, kind: u32, words: &[i32]) {
    let size = u32::try_from(8 + 4 * words.len()).expect("a small record");
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    for w in words {
        out.extend_from_slice(&w.to_le_bytes());
    }
}

/// The probe metafile of `mode` and pen `kind`, and its pens' widths.
fn metafile(mode: &Mode, kind: &str) -> (Vec<u8>, Vec<i32>) {
    let dev_scale = f64::from(mode.device.0) / f64::from(DEVICE.0);
    #[allow(clippy::cast_possible_truncation)]
    let logical = |px: f64| (px * dev_scale / mode.px_per_unit).round() as i32;
    let mut widths = vec![0, 1, 3];
    widths.extend(TARGET_PX.map(logical));
    let mut body = Vec::new();
    record(&mut body, 17, &[mode.map_mode as i32]);
    if let Some((window, viewport)) = mode.extents {
        record(&mut body, 9, &[window.0, window.1]);
        record(&mut body, 11, &[viewport.0, viewport.1]);
    }
    let colour = 0x007A_3D1A;
    for (i, (&width, &y)) in widths.iter().zip(LINE_Y.iter()).enumerate() {
        let handle = i32::try_from(i + 1).expect("seven pens");
        match kind {
            "pen" => record(&mut body, 38, &[handle, 0, width, 0, colour]),
            _ => {
                let style = if kind == "geometric" { 0x0001_0000 } else { 0 };
                let pen = [handle, 0, 0, 0, 0, style, width, 0, colour, 0, 0];
                record(&mut body, 95, &pen);
            }
        }
        record(&mut body, 37, &[handle]);
        record(&mut body, 27, &[logical(50.0), logical(y)]);
        record(&mut body, 54, &[logical(450.0), logical(y)]);
        // BLACK_PEN, so the pen can be deleted.
        record(&mut body, 37, &[0x8000_0007_u32 as i32]);
        record(&mut body, 40, &[handle]);
    }
    record(&mut body, 14, &[0, 16, 20]);
    let records = i32::try_from(body.len()).expect("a small metafile");
    let mut out = Vec::new();
    let header = [
        0,
        0,
        mode.device.0 - 1,
        mode.device.1 - 1,
        0,
        0,
        FRAME.0,
        FRAME.1,
        0x464D_4520,
        0x10000,
        88 + records,
        0,
        0,
        0,
        0,
        0,
        mode.device.0,
        mode.device.1,
        MILLIMETRES.0,
        MILLIMETRES.1,
    ];
    record(&mut out, 1, &header);
    // nRecords and nHandles, which share words with the fields above.
    out[52..56].copy_from_slice(&u32::try_from(body.len() / 4).expect("small").to_le_bytes());
    out[56..58].copy_from_slice(&8u16.to_le_bytes());
    out[58..60].copy_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&body);
    (out, widths)
}

/// Each stroked line of `items` under `at`: its y and its stroke's width,
/// both in the list's px.
fn lines(items: &[Item], at: Affine, out: &mut Vec<(f64, f64)>) {
    for item in items {
        match item {
            Item::Group(g) => lines(&g.items, at.then(g.transform), out),
            Item::Path(p) => {
                let Some(stroke) = &p.stroke else { continue };
                let Some(PathEl::MoveTo(start)) = p.path.elements().first() else {
                    continue;
                };
                let [a, b, c, d, _, _] = at.matrix();
                let scale = (a * d - b * c).abs().sqrt();
                out.push((at.apply(*start).y, stroke.width() * scale));
            }
            _ => {}
        }
    }
}

fn readings() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/emf-pen/readings.json");
    let text = std::fs::read_to_string(&path).expect("the probe's readings");
    serde_json::from_str(&text).expect("JSON")
}

fn number(v: &Value) -> f64 {
    v.as_f64().expect("a number")
}

#[test]
fn an_emf_picture_strokes_its_pens_where_and_as_wide_as_powerpoint() {
    let readings = readings();
    let decks = readings.as_object().expect("decks");
    let mut compared = 0;
    for deck in decks.values() {
        let scale = number(&deck["scale"]);
        for slide in deck["slides"].as_array().expect("slides") {
            let name = slide["mode"].as_str().expect("a mode");
            let Some(mode) = mode(name) else { continue };
            let kind = slide["kind"].as_str().expect("a kind");
            let (emf, widths) = metafile(&mode, kind);
            let expected: Vec<i64> = slide["widths"]
                .as_array()
                .expect("widths")
                .iter()
                .map(|w| w.as_i64().expect("an integer"))
                .collect();
            assert_eq!(
                widths.iter().map(|&w| i64::from(w)).collect::<Vec<_>>(),
                expected,
                "{name} {kind}: the test's metafile is the probe's"
            );
            let svg = slideglance_emf::to_svg(&emf).expect("the metafile plays");
            let (w, h) = (f64::from(DEVICE.0) * scale, f64::from(DEVICE.1) * scale);
            let picture = read_svg(&svg, w, h, &SvgFonts::new(&[])).expect("a picture");
            let mut ours = Vec::new();
            lines(&picture.list.items, Affine::IDENTITY, &mut ours);
            ours.sort_by(|a, b| a.0.total_cmp(&b.0));
            let pdf = slide["pdf"].as_array().expect("PowerPoint's lines");
            assert_eq!(ours.len(), pdf.len(), "{name} {kind} x{scale}: {ours:?}");
            let px = |pt: f64| pt * 96.0 / 72.0;
            let y: Vec<f64> = pdf
                .iter()
                .map(|l| px(number(&l["y_pt"]) - PICTURE_AT_PT))
                .collect();
            // px per logical unit, from two lines 240 device pixels apart.
            let dev_scale = f64::from(mode.device.0) / f64::from(DEVICE.0);
            let units = ((LINE_Y[6] - LINE_Y[0]) * dev_scale / mode.px_per_unit).round();
            let per_unit = (y[6] - y[0]) / units;
            for (k, ((our_y, our_width), line)) in ours.iter().zip(pdf).enumerate() {
                let width = number(&line["width_pt"]) * per_unit;
                assert!(
                    (our_y - y[k]).abs() < 0.05,
                    "{name} {kind} x{scale} line {k}: y {our_y} where PowerPoint draws {}",
                    y[k]
                );
                assert!(
                    (our_width - width).abs() <= 0.01 * width,
                    "{name} {kind} x{scale} line {k} (pen width {}): {our_width} px where \
                     PowerPoint draws {width} px",
                    widths[k]
                );
                compared += 1;
            }
        }
    }
    // Three scales, five modes, three pen kinds, seven lines.
    assert_eq!(compared, 3 * 5 * 3 * 7);
}
