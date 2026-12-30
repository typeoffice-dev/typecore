//! A `WordArt` body bent onto its warp (SlideGlance 1's `text/warp_path.rs`
//! and `text/warp_geometry.rs` tests), in the fixture faces
//! `TypecoreTest-Fallback{A,B}` (`make-fallback-trio.py`): A carries
//! `xyze` and a space, B carries `#` alone.

use std::sync::Arc;

use typecore_draw::Rect;
use typecore_draw::kurbo::Shape as _;
use typecore_font::text_model::{
    BodyProperties, Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties, TextBody,
    TextRun, TextWarp,
};
use typecore_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, FontReport, HeuristicTextMeasurer,
    LastResortResolver, OutlineCommand, PairedTextMeasurer, ScriptFontContext, SetFont,
    TextMeasurer, font_set_measurer,
};
use typecore_model::geometry::warp_names;
use typecore_units::{Emu, Pt};

use super::bend::{MAX_WARP_POINTS, bend};
use super::geometry::WarpGeometry;
use super::{DrawnWarp, share, warp};

/// The shape every body is drawn into: 2743200 by 914400 EMU.
const SHAPE: (f64, f64) = (288.0, 96.0);

fn fixture(file: &str) -> Arc<Vec<u8>> {
    Arc::new(
        std::fs::read(format!(
            "{}/../../testing/fixtures/fonts/{file}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap_or_else(|e| panic!("{file}: {e}")),
    )
}

/// A measurer reading fixture face A as `Fallback A` and nothing else.
fn face_a() -> impl TextMeasurer {
    font_set_measurer(&[SetFont {
        bytes: fixture("TypecoreTest-FallbackA.ttf"),
        family: Some("Fallback A".to_owned()),
    }])
    .expect("the fixture measures")
}

/// `paragraphs` in face A at 36 pt under `preset`, each aligned `alignment`.
fn body(preset: Option<&str>, paragraphs: &[&str], alignment: ParagraphAlignment) -> TextBody {
    TextBody {
        paragraphs: paragraphs
            .iter()
            .map(|text| Paragraph {
                runs: vec![TextRun {
                    text: (*text).to_owned(),
                    properties: RunProperties {
                        font_size: Some(Pt::new(36.0)),
                        font_family: Some("Fallback A".to_owned()),
                        ..RunProperties::default()
                    },
                    field_type: None,
                }],
                properties: ParagraphProperties {
                    alignment: Some(alignment),
                    ..ParagraphProperties::default()
                },
                end_para_run_properties: None,
            })
            .collect(),
        body_properties: BodyProperties {
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            prst_tx_warp: preset.map(TextWarp::preset),
            ..BodyProperties::default()
        },
    }
}

/// `paragraphs` under `preset` in face A, drawn into the 288 by 96 px shape.
fn draw(preset: &str, paragraphs: &[&str], alignment: ParagraphAlignment) -> DrawnWarp {
    warp(&body(Some(preset), paragraphs, alignment), SHAPE, &face_a())
        .expect("the outlines bend")
        .expect("the warp draws")
}

/// The box every warped point of `preset` lands in.
fn drawn_box(preset: &str, paragraphs: &[&str], alignment: ParagraphAlignment) -> Rect {
    draw(preset, paragraphs, alignment)
        .ink
        .expect("something drawn")
}

fn geometry(preset: &str, adjust: &[(&str, f64)]) -> Option<WarpGeometry> {
    let text_warp = TextWarp {
        preset: preset.to_owned(),
        adjust_values: adjust.iter().map(|&(n, v)| (n.to_owned(), v)).collect(),
        from_word_art: false,
    };
    // 3619500 by 2857500 EMU.
    WarpGeometry::evaluate(&text_warp, 380.0, 300.0)
}

/// `wordart-warp` slides 11 and 13 to 15: an adjust value that leaves a path
/// with no length draws the text unwarped, so there is no geometry to warp
/// into.
#[test]
fn a_path_with_no_length_leaves_no_geometry() {
    assert!(geometry("textCircle", &[("adj", 21_599_999.0)]).is_none());
    assert!(geometry("textArchUpPour", &[("adj1", 0.0), ("adj2", 0.0)]).is_none());
    assert!(geometry("textCirclePour", &[("adj1", 0.0), ("adj2", 0.0)]).is_none());
    assert!(geometry("textCircle", &[("adj", 10_800_000.0)]).is_some());
    assert!(geometry("textArchUpPour", &[]).is_some());
}

#[test]
fn every_standard_preset_evaluates_to_finite_paths() {
    for preset in warp_names().filter(|name| *name != "textNoShape") {
        let g = geometry(preset, &[]).unwrap_or_else(|| panic!("{preset}"));
        assert!(!g.paths.is_empty(), "{preset}");
        for path in &g.paths {
            assert!(path.length().is_finite() && path.length() > 0.0, "{preset}");
        }
    }
}

#[test]
fn plain_paths_are_the_top_and_bottom_edges() {
    let g = geometry("textPlain", &[]).expect("textPlain");
    let (top, bottom) = (&g.paths[0], &g.paths[1]);
    let (a, b) = (top.at_fraction(0.0), top.at_fraction(1.0));
    assert!(a.0.abs() < 0.01 && a.1.abs() < 0.01, "{a:?}");
    assert!((b.0 - 380.0).abs() < 0.01 && b.1.abs() < 0.01, "{b:?}");
    let c = bottom.at_fraction(1.0);
    assert!(
        (c.0 - 380.0).abs() < 0.01 && (c.1 - 300.0).abs() < 0.01,
        "{c:?}"
    );
}

#[test]
fn arch_up_runs_over_the_top_of_the_inscribed_ellipse() {
    let g = geometry("textArchUp", &[]).expect("textArchUp");
    assert!(g.is_along_path());
    let path = &g.paths[0];
    let (start, mid, end) = (
        path.at_fraction(0.0),
        path.at_fraction(0.5),
        path.at_fraction(1.0),
    );
    assert!(
        start.0.abs() < 0.5 && (start.1 - 150.0).abs() < 0.5,
        "{start:?}"
    );
    assert!((mid.0 - 190.0).abs() < 0.5 && mid.1.abs() < 0.5, "{mid:?}");
    assert!(
        (end.0 - 380.0).abs() < 0.5 && (end.1 - 150.0).abs() < 0.5,
        "{end:?}"
    );
}

#[test]
fn an_adjust_value_moves_the_paths() {
    let low = geometry("textCanUp", &[("adj", 66_667.0)]).expect("textCanUp");
    let high = geometry("textCanUp", &[("adj", 100_000.0)]).expect("textCanUp");
    // The top path starts at the top of the can's rim, `adj` of the height
    // above its bottom.
    let (a, b) = (
        low.paths[0].at_fraction(0.0),
        high.paths[0].at_fraction(0.0),
    );
    assert!((a.1 - b.1).abs() > 10.0, "{a:?} {b:?}");
}

#[test]
fn a_non_finite_adjust_value_takes_the_default() {
    let nan = geometry("textCanUp", &[("adj", f64::NAN)]).expect("textCanUp");
    let default = geometry("textCanUp", &[]).expect("textCanUp");
    assert_eq!(nan.paths, default.paths);
}

#[test]
fn an_unknown_preset_or_an_empty_shape_has_no_geometry() {
    let unknown = TextWarp::preset("textNotAPreset");
    assert!(WarpGeometry::evaluate(&unknown, 100.0, 100.0).is_none());
    let plain = TextWarp::preset("textPlain");
    assert!(WarpGeometry::evaluate(&plain, 0.0, 100.0).is_none());
}

/// The outlines of `x#z` warped in face A, with face B, which carries `#`,
/// registered after it or not at all.
fn warped_with_and_without_the_carrying_face() -> (DrawnWarp, DrawnWarp) {
    let read =
        |file: &str| Arc::new(FontFace::from_shared(fixture(file), 0).expect("the fixture parses"));
    let (a, b) = (
        read("TypecoreTest-FallbackA.ttf"),
        read("TypecoreTest-FallbackB.ttf"),
    );
    let body = body(Some("textArchUp"), &["x#z"], ParagraphAlignment::L);
    let drawn = |with_b: bool| {
        let mut buffer = BufferFontResolver::new();
        buffer.insert_arc("Fallback A", Arc::clone(&a));
        if with_b {
            buffer.insert_arc("Fallback B", Arc::clone(&b));
        }
        let resolver = LastResortResolver::new(buffer, Vec::new(), Arc::new(FontReport::new()));
        let scripts = ScriptFontContext::empty();
        let mapping = FontMapping::new();
        let measurer = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
        warp(&body, SHAPE, &measurer)
            .expect("the outlines bend")
            .expect("the warp draws")
    };
    (drawn(true), drawn(false))
}

/// A warped character the run's face lacks is drawn from the face that
/// carries it: the `#` of `x#z` in face A comes out of face B once B is
/// loaded, and the characters A carries are untouched.
#[test]
fn a_warped_character_the_face_lacks_is_drawn_from_the_face_that_carries_it() {
    let (with_b, without_b) = warped_with_and_without_the_carrying_face();
    let texts = |w: &DrawnWarp| w.glyphs.iter().map(|g| g.text.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&with_b), ["x", "#", "z"]);
    assert_eq!(with_b.glyphs[0].outline, without_b.glyphs[0].outline);
    let hash = without_b.glyphs.iter().find(|g| g.text == "#");
    assert!(
        hash.is_none_or(|g| g.outline != with_b.glyphs[1].outline),
        "# is drawn as A's .notdef although B carries it"
    );
}

/// A colour glyph whose outline encloses nothing is bent as a box filled like the run, 2.2 em
/// wide and reaching 1.225 em above and 0.875 em below the baseline: under `textPlain` it sets
/// the line's height, so the box runs from the shape's top to its bottom
/// (`testing/powerpoint-probes/text-gaps`, `warp-glyphs`).
#[test]
fn a_colour_glyph_without_an_outline_is_bent_as_its_box() {
    let measurer = font_set_measurer(&[SetFont {
        bytes: fixture("TypecoreTest-ColourGlyph.ttf"),
        family: Some("Fallback A".to_owned()),
    }])
    .expect("the fixture measures");
    let drawn = warp(
        &body(Some("textPlain"), &["x\u{1F600}z"], ParagraphAlignment::L),
        SHAPE,
        &measurer,
    )
    .expect("the outlines bend")
    .expect("the warp draws");
    let texts: Vec<&str> = drawn.glyphs.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(texts, ["x", "\u{1F600}", "z"]);
    let b = drawn.glyphs[1].outline.control_bounds();
    assert!(
        b.y.abs() < 0.5 && (b.y + b.height - SHAPE.1).abs() < 0.5,
        "{b:?}"
    );
    let x = drawn.glyphs[0].outline.control_bounds();
    // The box stands 0.875 em below the baseline, where the letter sits.
    assert!(x.y + x.height < SHAPE.1 * 0.7, "{x:?}");
    assert!(b.width > x.width * 2.0, "{b:?} {x:?}");
}

/// A body stating no warp is no warped body.
#[test]
fn no_preset_returns_none() {
    let plain = body(None, &["Hello"], ParagraphAlignment::L);
    assert!(
        warp(&plain, SHAPE, &face_a())
            .expect("nothing bends")
            .is_none()
    );
}

/// A preset the standard does not define draws the text unwarped.
#[test]
fn unknown_preset_returns_none() {
    let unknown = body(
        Some("definitelyNotAWarpPreset"),
        &["Hello"],
        ParagraphAlignment::L,
    );
    assert!(
        warp(&unknown, SHAPE, &face_a())
            .expect("nothing bends")
            .is_none()
    );
}

#[test]
fn empty_text_returns_empty_string() {
    let empty = body(Some("textArchUp"), &[""], ParagraphAlignment::L);
    let drawn = warp(&empty, SHAPE, &face_a())
        .expect("nothing bends")
        .expect("the preset is known");
    assert!(drawn.glyphs.is_empty() && drawn.ink.is_none());
}

/// A measurer that shapes nothing gives the warp no glyph to bend.
#[test]
fn no_font_resolved_returns_none() {
    let text = body(Some("textArchUp"), &["Hello"], ParagraphAlignment::L);
    let drawn = warp(&text, SHAPE, &HeuristicTextMeasurer)
        .expect("nothing bends")
        .expect("the preset is known");
    assert!(drawn.glyphs.is_empty());
}

#[test]
fn lines_are_shared_among_groups_earlier_groups_first() {
    assert_eq!(share(1, 2), vec![1, 0]);
    assert_eq!(share(4, 2), vec![2, 2]);
    assert_eq!(share(3, 2), vec![2, 1]);
    assert_eq!(share(1, 3), vec![1, 0, 0]);
    assert_eq!(share(3, 3), vec![1, 1, 1]);
    assert!(share(3, 0).is_empty());
}

/// `textPlain` stretches the text's ink over the whole shape whatever its
/// alignment, as PowerPoint draws the `wordart-warp` deck's slide 1.
#[test]
fn plain_stretches_the_ink_over_the_shape_whatever_the_alignment() {
    let centred = draw("textPlain", &["xzx"], ParagraphAlignment::Ctr);
    let left = draw("textPlain", &["xzx"], ParagraphAlignment::L);
    assert_eq!(centred, left);
    let b = centred.ink.expect("something drawn");
    assert!(b.x.abs() < 0.5 && b.y.abs() < 0.5, "{b:?}");
    assert!(
        (b.width - 288.0).abs() < 0.5 && (b.height - 96.0).abs() < 0.5,
        "{b:?}"
    );
}

/// `dist` spreads a line over the box before the envelope stretches it, so its letters are
/// narrower than under the other alignments, whose line is spread by none of its paragraph's
/// last: PowerPoint 16.114 drew `one two three four` so 0.764 times as wide
/// (`testing/powerpoint-probes/justified-text`, `textPlain`). Along a path no alignment spreads.
#[test]
fn a_distributed_line_is_spread_before_it_is_bent() {
    let letter = |preset: &str, alignment| {
        let drawn = draw(preset, &["xzx"], alignment);
        drawn.glyphs[0].outline.to_kurbo().bounding_box().width()
    };
    let left = letter("textPlain", ParagraphAlignment::L);
    let spread = letter("textPlain", ParagraphAlignment::Dist);
    assert!(spread < 0.9 * left, "{spread} beside {left}");
    for alignment in [
        ParagraphAlignment::Just,
        ParagraphAlignment::JustLow,
        ParagraphAlignment::ThaiDist,
    ] {
        assert_eq!(letter("textPlain", alignment), left, "{alignment:?}");
    }
    assert_eq!(
        draw("textArchUp", &["xzx"], ParagraphAlignment::Dist),
        draw("textArchUp", &["xzx"], ParagraphAlignment::L)
    );
}

/// One line under `textDeflateInflate` fills the first band only, the one
/// above the middle path pair (`wordart-warp` slide 31), and two lines fill
/// both.
#[test]
fn one_line_fills_the_first_band_alone() {
    let one = drawn_box("textDeflateInflate", &["xzx"], ParagraphAlignment::Ctr);
    assert!(one.y + one.height < 60.0, "{one:?}");
    let two = drawn_box(
        "textDeflateInflate",
        &["xzx", "zxz"],
        ParagraphAlignment::Ctr,
    );
    assert!(two.y + two.height > 90.0, "{two:?}");
}

/// Along `textArchUp` the text keeps its size: a short line covers a short
/// stretch of the arc over the shape's top, centred by its alignment and
/// started at the arc's left end when left-aligned (`wordart-warp` slide 9).
#[test]
fn along_a_path_the_text_keeps_its_size_and_follows_its_alignment() {
    let centred = drawn_box("textArchUp", &["xzx"], ParagraphAlignment::Ctr);
    assert!(centred.width < 150.0, "{centred:?}");
    assert!(
        (centred.x + centred.width / 2.0 - 144.0).abs() < 10.0,
        "{centred:?}"
    );
    assert!(centred.y < 20.0, "{centred:?}");
    let left = drawn_box("textArchUp", &["xzx"], ParagraphAlignment::L);
    assert!(left.x < 10.0 && left.x + left.width < 100.0, "{left:?}");
}

/// A body filling its warp (`fromWordArt`) runs its line along the whole
/// path, grown from its size to span it, and the warps between paths draw it
/// alike (`testing/powerpoint-probes/text-gaps`, `wordart-fill`).
#[test]
fn a_body_filling_its_warp_spans_the_path() {
    let filled = |preset: &str| {
        let mut b = body(Some(preset), &["xzx"], ParagraphAlignment::L);
        if let Some(w) = b.body_properties.prst_tx_warp.as_mut() {
            w.from_word_art = true;
        }
        warp(&b, SHAPE, &face_a())
            .expect("the outlines bend")
            .expect("the warp draws")
            .ink
            .expect("something drawn")
    };
    let kept = drawn_box("textArchUp", &["xzx"], ParagraphAlignment::L);
    let grown = filled("textArchUp");
    assert!(kept.width < 100.0, "{kept:?}");
    assert!(
        grown.width > 250.0 && grown.height > kept.height * 2.0,
        "{grown:?}"
    );
    assert_eq!(
        filled("textPlain"),
        drawn_box("textPlain", &["xzx"], ParagraphAlignment::L)
    );
}

/// A group of lines stands on the path by the line nearest the middle of
/// the shape: three lines under `textArchUp` end where one line does, at the
/// bottom, and under `textArchDown` they begin where one does, at the top
/// (`wordart-warp` slides 9 and 10).
#[test]
fn a_group_of_lines_stands_on_the_path_by_its_innermost_line() {
    let one = |preset: &str| drawn_box(preset, &["xzx"], ParagraphAlignment::Ctr);
    let three = |preset: &str| drawn_box(preset, &["xzx", "xzx", "xzx"], ParagraphAlignment::Ctr);
    let (up_one, up_three) = (one("textArchUp"), three("textArchUp"));
    assert!(
        ((up_one.y + up_one.height) - (up_three.y + up_three.height)).abs() < 3.0,
        "{up_one:?} {up_three:?}"
    );
    assert!(up_three.y < up_one.y - 20.0, "{up_one:?} {up_three:?}");
    let (down_one, down_three) = (one("textArchDown"), three("textArchDown"));
    assert!(
        (down_one.y - down_three.y).abs() < 3.0,
        "{down_one:?} {down_three:?}"
    );
    assert!(
        down_three.y + down_three.height > down_one.y + down_one.height + 20.0,
        "{down_one:?} {down_three:?}"
    );
}

/// Lines on separate paths are drawn at the size that makes the longest of
/// them fit its path, all of them alike (`wordart-warp` slide 12,
/// `textButton`), while a group of lines on one path keeps its size and runs
/// past the shape (slide 10, `textArchDown`).
#[test]
fn lines_on_separate_paths_shrink_together_to_fit_the_longest() {
    let long = "xzx".repeat(40);
    let lines = ["xzx", long.as_str(), "xzx"];
    let button = drawn_box("textButton", &lines, ParagraphAlignment::Ctr);
    assert!(button.width <= 288.5, "{button:?}");
    let short_only = drawn_box(
        "textButton",
        &["xzx", "xzx", "xzx"],
        ParagraphAlignment::Ctr,
    );
    assert!(
        button.height < short_only.height,
        "{button:?} {short_only:?}"
    );
    let arch = drawn_box("textArchDown", &lines, ParagraphAlignment::Ctr);
    assert!(arch.width > 288.5, "{arch:?}");
}

/// Every preset the standard defines draws the text.
#[test]
fn every_standard_preset_draws() {
    for preset in warp_names().filter(|name| *name != "textNoShape") {
        let drawn = draw(preset, &["xzx", "zxz"], ParagraphAlignment::Ctr);
        assert_eq!(drawn.glyphs.len(), 6, "{preset}");
        let b = drawn.ink.unwrap_or_else(|| panic!("{preset}"));
        assert!(b.width.is_finite() && b.height.is_finite(), "{preset}");
    }
}

/// Long stretches are cut into pieces until the body has `MAX_WARP_POINTS`
/// points, and mapped whole after that: 10,000 lines each long enough for
/// 64 pieces stop near the budget instead of reaching 640,000 points.
#[test]
fn warped_points_stop_growing_past_the_budget() {
    let mut outline = vec![OutlineCommand::MoveTo(0.0, 0.0)];
    for i in 0..10_000 {
        let x = if i % 2 == 0 { 1_000.0 } else { 0.0 };
        outline.push(OutlineCommand::LineTo(x, f64::from(i)));
    }
    let mut points = Vec::new();
    let path = bend(&outline, &|x, y| (x, y), &mut points)
        .expect("the outline bends")
        .expect("something drawn");
    assert!(points.len() >= MAX_WARP_POINTS, "{}", points.len());
    assert!(
        points.len() < MAX_WARP_POINTS + 10_000 + 64,
        "{}",
        points.len()
    );
    assert_eq!(path.elements().len(), points.len());
}

/// The adjust values a deck states are whole numbers; a fraction is rounded
/// as SlideGlance 1 rounded it.
#[test]
fn a_fractional_adjust_value_is_rounded() {
    let whole = geometry("textCanUp", &[("adj", 80_000.0)]).expect("textCanUp");
    let fraction = geometry("textCanUp", &[("adj", 80_000.4)]).expect("textCanUp");
    assert_eq!(whole.paths, fraction.paths);
}
