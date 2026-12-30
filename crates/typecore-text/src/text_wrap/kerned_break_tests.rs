use std::collections::BTreeMap;
use std::sync::Arc;

use super::tests::make_paragraph_with_props;
use super::*;
use typecore_font::{CjkPlatform, FontFace, FontMapping, OpentypeTextMeasurer};
use typecore_units::{HundredthPt, Pt};

fn dejavu() -> OpentypeTextMeasurer {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("the bundled Latin face");
    let face = FontFace::from_bytes(bytes, 0).expect("parses");
    let mut fonts = BTreeMap::new();
    fonts.insert(String::from("DejaVu Sans"), face.clone());
    OpentypeTextMeasurer::from_fonts(
        fonts,
        vec![Arc::new(face)],
        FontMapping::new(),
        CjkPlatform::Other,
    )
}

/// A word broken by character under `latinLnBrk` is as long in the
/// wrap as it is drawn kerned: a column between its kerned and its
/// unkerned length holds it on one line.
#[test]
fn a_kerned_word_split_by_character_keeps_its_kerned_length() {
    let measurer = dejavu();
    let props = RunProperties {
        font_size: Some(Pt(24.0)),
        font_family: Some("DejaVu Sans".into()),
        kern: Some(HundredthPt::new(1200)),
        ..RunProperties::default()
    };
    let style = FontStyle::default();
    let word = "AVAVAVAVAV";
    let kerned = measurer.measure_run_width(word, 24.0, style, &props, None);
    let unkerned: f64 = word
        .chars()
        .map(|c| measurer.measure_run_width(&c.to_string(), 24.0, style, &props, None))
        .sum();
    assert!(
        kerned + 4.0 < unkerned,
        "no kerning to measure: {kerned} {unkerned}"
    );
    let mut paragraph = make_paragraph_with_props(&[word], &props);
    paragraph.properties.latin_line_break = Some(true);
    let width = f64::midpoint(kerned, unkerned);
    let lines = wrap_paragraph(&paragraph, width, 24.0, 1.0, &measurer);
    assert_eq!(
        lines.len(),
        1,
        "split at {width} px though {kerned} px fits"
    );
}

/// A word longer than its line is cut by its kerned width: a column that holds
/// six kerned letters and not six unkerned ones holds six.
#[test]
fn a_word_longer_than_its_line_is_cut_by_its_kerned_width() {
    let measurer = dejavu();
    let props = RunProperties {
        font_size: Some(Pt(24.0)),
        font_family: Some("DejaVu Sans".into()),
        kern: Some(HundredthPt::new(1200)),
        ..RunProperties::default()
    };
    let width_of =
        |text: &str| measurer.measure_run_width(text, 24.0, FontStyle::default(), &props, None);
    let six = "AVAVAV";
    let unkerned: f64 = six.chars().map(|c| width_of(&c.to_string())).sum();
    let width = width_of(six) + 0.5;
    assert!(width < unkerned, "no kerning: {width} against {unkerned}");
    let paragraph = make_paragraph_with_props(&[&"AV".repeat(8)], &props);
    let lines = wrap_paragraph(&paragraph, width, 24.0, 1.0, &measurer);
    let letters: Vec<usize> = lines
        .iter()
        .map(|line| line.segments.iter().map(|s| s.text.len()).sum())
        .collect();
    assert_eq!(letters, [6, 6, 4]);
}
