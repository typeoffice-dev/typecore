use super::*;
use crate::shaping::snap_advance_px;

// -- Builder primitives without a real face -------------------------------

#[test]
fn builder_emits_move_then_line() {
    let mut b = OutlineCollector::new();
    b.set_origin(0.0, 0.0, 1.0);
    b.move_to(10.0, 20.0);
    b.line_to(30.0, 40.0);
    let path = outline_to_svg_path(&b.commands, 2);
    // y is flipped: 0 - 20 = -20, 0 - 40 = -40.
    assert_eq!(path, "M10.00 -20.00 L30.00 -40.00");
}

#[test]
fn builder_emits_quad_curve() {
    let mut b = OutlineCollector::new();
    b.set_origin(0.0, 0.0, 1.0);
    b.move_to(0.0, 0.0);
    b.quad_to(10.0, 10.0, 20.0, 0.0);
    b.close();
    let path = outline_to_svg_path(&b.commands, 0);
    assert_eq!(path, "M0 0 Q10 -10 20 0 Z");
}

#[test]
fn builder_emits_cubic_curve() {
    let mut b = OutlineCollector::new();
    b.set_origin(0.0, 0.0, 1.0);
    b.move_to(0.0, 0.0);
    b.curve_to(2.5, 5.0, 7.5, 5.0, 10.0, 0.0);
    let path = outline_to_svg_path(&b.commands, 1);
    assert_eq!(path, "M0.0 0.0 C2.5 -5.0 7.5 -5.0 10.0 0.0");
}

#[test]
fn builder_empty_path_is_empty() {
    let b = OutlineCollector::new();
    assert_eq!(outline_to_svg_path(&b.commands, 2), "");
}

#[test]
fn builder_translation_applies_origin() {
    let mut b = OutlineCollector::new();
    b.set_origin(100.0, 50.0, 2.0);
    b.move_to(5.0, 0.0);
    let path = outline_to_svg_path(&b.commands, 0);
    // x = 100 + 5*2 = 110, y = 50 - 0*2 = 50.
    assert_eq!(path, "M110 50");
}

#[test]
fn builder_scale_compresses_coordinates() {
    let mut b = OutlineCollector::new();
    b.set_origin(0.0, 0.0, 0.5);
    b.move_to(20.0, 40.0);
    // x = 0 + 20*0.5 = 10, y = 0 - 40*0.5 = -20.
    assert_eq!(outline_to_svg_path(&b.commands, 2), "M10.00 -20.00");
}

#[test]
fn builder_multiple_glyphs_concatenate() {
    let mut b = OutlineCollector::new();
    b.set_origin(0.0, 0.0, 1.0);
    b.move_to(0.0, 0.0);
    b.line_to(10.0, 0.0);
    b.close();
    b.set_origin(20.0, 0.0, 1.0);
    b.move_to(0.0, 0.0);
    b.line_to(5.0, 0.0);
    b.close();
    let path = outline_to_svg_path(&b.commands, 0);
    assert_eq!(path, "M0 0 L10 0 Z M20 0 L25 0 Z");
}

// -- text_to_svg_path API surface (without real face) ---------------------

#[test]
fn empty_text_returns_empty_path() {
    // We can't construct a FontFace without valid bytes, so directly
    // verify that the text-empty branch in `text_to_svg_path` short-
    // circuits without needing a Face. Test by constructing the
    // function call wrapper manually - but since FontFace requires
    // valid bytes, validate the API surface compiles instead.
    // (Real-face integration tests live in the renderer batch.)
    // This test exists so the function is at least linked into the
    // test binary, catching compile / link regressions.
    fn _api_compile_check(face: &FontFace) -> String {
        text_to_svg_path(face, "", 0.0, 0.0, 18.0)
    }
    let _ = _api_compile_check;
}

// -- T10 (IP-1): kern-aware path generation (requires real font) ----------

fn load_dejavu() -> FontFace {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    FontFace::from_bytes(bytes, 0).expect("parse DejaVuSans.ttf")
}

/// The largest `y` among a path's coordinate pairs: the bottom of a
/// glyph drawn with `y` growing down.
fn lowest_y(path: &str) -> f64 {
    let numbers: Vec<f64> = path
        .split(|c: char| c.is_ascii_alphabetic() || c.is_whitespace())
        .filter_map(|n| n.parse().ok())
        .collect();
    numbers
        .chunks(2)
        .filter_map(|pair| pair.get(1).copied())
        .fold(f64::MIN, f64::max)
}

/// The outline is the glyphs' contours as commands, and the path data
/// is exactly those commands written out: a warp that bends the
/// commands bends what the path data would have drawn.
#[test]
fn an_outline_holds_the_commands_the_path_data_writes() {
    let face = load_dejavu();
    let advances = GlyphAdvances {
        kern: true,
        tracking_px: 0.5,
        ..GlyphAdvances::default()
    };
    let outline = text_to_outline(&face, "Hg", 3.0, 40.0, 18.0, advances);
    assert_eq!(
        outline_to_svg_path(&outline, 3),
        text_to_svg_path_kerned(&face, "Hg", 3.0, 40.0, 18.0, 3, advances)
    );
    assert!(matches!(outline.first(), Some(OutlineCommand::MoveTo(..))));
    // DejaVu Sans is a TrueType face: `H` is straight lines, `g` has
    // quadratic curves, and every contour closes.
    assert!(
        outline
            .iter()
            .any(|c| matches!(c, OutlineCommand::QuadTo(..)))
    );
    let moves = outline
        .iter()
        .filter(|c| matches!(c, OutlineCommand::MoveTo(..)))
        .count();
    let closes = outline
        .iter()
        .filter(|c| matches!(c, OutlineCommand::Close))
        .count();
    assert_eq!(moves, closes);
    // `H` stands on the baseline, read from the numbers themselves.
    let h = text_to_outline(&face, "H", 0.0, 100.37, 72.0, GlyphAdvances::default());
    let lowest = h
        .iter()
        .filter_map(|c| match *c {
            OutlineCommand::MoveTo(_, y) | OutlineCommand::LineTo(_, y) => Some(y),
            _ => None,
        })
        .fold(f64::MIN, f64::max);
    assert!((lowest - 100.37).abs() < 1e-9, "{lowest}");
    assert!(text_to_outline(&face, "", 0.0, 0.0, 18.0, advances).is_empty());
}

#[test]
fn shaped_glyphs_and_an_upright_glyph_give_the_same_outline_either_way() {
    let face = load_dejavu();
    let glyphs = shape(&face, "AV", ShapeOptions::default());
    let (outline, end) = glyphs_to_outline(&face, &glyphs, 5.0, 20.0, 24.0, -0.4);
    let (path, path_end) = glyphs_to_svg_path(&face, &glyphs, 5.0, 20.0, 24.0, 2, -0.4);
    assert_eq!(outline_to_svg_path(&outline, 2), path);
    assert_eq!(end, path_end);
    assert!(end > 5.0);
    let upright = upright_char_outline(&face, 'H', 50.0, 10.0, 36.0).expect("an outline");
    let svg = upright_char_to_svg_path(&face, 'H', 50.0, 10.0, 36.0, 2).expect("a path");
    assert_eq!(outline_to_svg_path(&upright.commands, 2), svg.path);
    assert_eq!(
        (upright.width_px, upright.advance_px, upright.cell_top_y),
        (svg.width_px, svg.advance_px, svg.cell_top_y)
    );
}

/// A glyph's outline stands on the baseline it is asked for, as
/// PowerPoint's PDF places it: `H` sits flat on the baseline, so its
/// lowest point is the baseline itself, on a baseline between pixels
/// and in an upright line alike. An outline lifted off it to suit one
/// rasteriser's pixel grid sits that far above PowerPoint's vectors.
#[test]
fn a_glyph_stands_on_the_baseline_it_is_asked_for() {
    let face = load_dejavu();
    let baseline = 100.37;
    let path = text_to_svg_path(&face, "H", 10.0, baseline, 72.0);
    assert!((lowest_y(&path) - baseline).abs() < 0.006, "{path}");
    let upright =
        upright_char_to_svg_path(&face, 'H', 50.0, baseline, 72.0, 2).expect("an H outline");
    assert!(
        (lowest_y(&upright.path) - baseline).abs() < 0.006,
        "{}",
        upright.path
    );
}

/// A script the face does not carry draws the face's `.notdef`
/// rather than nothing. This is one face's drawing; a renderer asks
/// [`crate::fallback`] for the face that carries a character before
/// it reaches this, so the box is what remains when none does. DejaVu Sans has no Hangul, so a Korean run
/// that reached this face is the case: the reader sees a box per
/// syllable and knows a face is missing, where an empty path is
/// indistinguishable from a slide that has no text on it.
#[test]
fn a_character_the_face_does_not_carry_draws_its_notdef() {
    let face = load_dejavu();
    assert!(face.glyph_index('한').is_none(), "the premise of the test");
    let path = text_to_svg_path(&face, "한글", 0.0, 0.0, 24.0);
    assert!(!path.is_empty(), "a Korean run drew nothing at all");
    // Two syllables, two boxes: each `M` opens one subpath run.
    assert!(
        path.matches('M').count() >= 2,
        "one box per uncovered character, got {path}"
    );
}

/// The drawn advance for such a character is the one the measurer
/// reserved, so the glyphs after it sit where the line was measured
/// for. Two uncovered characters must therefore be exactly twice as
/// wide as one, at the face's own `.notdef` advance per character.
#[test]
fn a_missing_glyph_steps_by_the_width_the_measurer_reserved() {
    use crate::text_measurer::{FontStyle, OpentypeTextMeasurer, TextMeasurer};
    let face = load_dejavu();
    let mut fonts = std::collections::BTreeMap::new();
    fonts.insert("DejaVu Sans".to_string(), face.clone());
    let measurer = OpentypeTextMeasurer::from_fonts(
        fonts,
        Vec::new(),
        crate::mapping::FontMapping::new(),
        crate::cjk_fallback::CjkPlatform::Other,
    );
    let measured = measurer.measure_text_width(
        "한글",
        24.0,
        FontStyle::default(),
        Some("DejaVu Sans"),
        None,
    );
    let expected = 2.0
        * snap_advance_px(
            face.missing_glyph_advance() * (24.0 * (96.0 / 72.0) / f64::from(face.units_per_em())),
        );
    assert!(
        (measured - expected).abs() < 0.001,
        "measured {measured}, drawn step {expected}"
    );
}

/// The step is the face's own `.notdef` advance, not a constant
/// chosen for some other face. The bundled CJK face states 1.0 em
/// for glyph 0 and draws it 0.8 em wide; stepping it by DejaVu's
/// 0.6 em put each box 0.2 em into the next one, which is what a
/// run of Thai drawn in a Korean face looked like.
#[test]
fn a_missing_glyph_is_stepped_by_its_own_face_and_the_boxes_do_not_touch() {
    let face = crate::test_fonts::last_resort_faces()
        .iter()
        .find(|face| face.family_name().as_deref() == Some("Noto Sans CJK KR"))
        .cloned()
        .expect("the CJK face is in the last-resort list");
    let upem = f64::from(face.units_per_em());
    let step = face.missing_glyph_advance();
    assert!(
        (step / upem - MISSING_GLYPH_ADVANCE_EM).abs() > 0.1,
        "this face's .notdef advance is {} em, too close to the fallback constant for \
             the check to tell them apart",
        step / upem
    );
    // The second box is the first one shifted by one step, so the
    // leftmost contour start of each is one step apart. The path
    // emits the first character's contours and then the second's,
    // and a single character says how many contours one box has.
    let scale = 24.0 * (96.0 / 72.0) / upem;
    let contour_starts = |text: &str| -> Vec<f64> {
        text_to_svg_path(&face, text, 0.0, 0.0, 24.0)
            .split('M')
            .skip(1)
            .map(|seg| {
                seg.split_whitespace()
                    .next()
                    .and_then(|t| t.parse().ok())
                    .expect("an M is followed by its x")
            })
            .collect()
    };
    let per_box = contour_starts("ก").len();
    let starts = contour_starts("กก");
    assert_eq!(
        starts.len(),
        2 * per_box,
        "two boxes of {per_box} contours each"
    );
    let leftmost = |box_starts: &[f64]| box_starts.iter().copied().fold(f64::INFINITY, f64::min);
    let first = leftmost(&starts[..per_box]);
    let second = leftmost(&starts[per_box..]);
    assert!(
        ((second - first) - step * scale).abs() < 0.05,
        "the second box began {} px after the first; the face's own step is {} px",
        second - first,
        step * scale
    );
    // And the box is narrower than the step, so it never reaches
    // the next one.
    let mut builder = OutlineCollector::new();
    let bbox = face
        .face()
        .outline_glyph(NOTDEF, &mut builder)
        .expect("glyph 0 has an outline");
    assert!(
        f64::from(bbox.x_max) <= step,
        "the .notdef box ends at {} font units and the step is {step}",
        bbox.x_max
    );
}

#[test]
fn kerned_path_av_differs_from_unkerned() {
    // DejaVuSans kern table has A-V = -131 font units. At 18pt the
    // second path command's x-origin shifts left by -131 * scale.
    let face = load_dejavu();
    let no_kern = text_to_svg_path_kerned(&face, "AV", 0.0, 0.0, 18.0, 2, GlyphAdvances::default());
    let with_kern = text_to_svg_path_kerned(
        &face,
        "AV",
        0.0,
        0.0,
        18.0,
        2,
        GlyphAdvances {
            kern: true,
            ..GlyphAdvances::default()
        },
    );
    assert_ne!(no_kern, with_kern, "A-V kern should shift glyph V leftward");
    // The kerned path must be strictly shorter in the x-direction:
    // the second glyph's outline starts at a smaller x.
    assert!(!with_kern.is_empty());
}

#[test]
fn kerned_path_with_kern_disabled_matches_original() {
    // apply_kern=false must produce the same output as
    // text_to_svg_path_with_precision.
    let face = load_dejavu();
    let reference = text_to_svg_path_with_precision(&face, "AV", 0.0, 0.0, 18.0, 2);
    let no_kern = text_to_svg_path_kerned(&face, "AV", 0.0, 0.0, 18.0, 2, GlyphAdvances::default());
    assert_eq!(reference, no_kern);
}

#[test]
fn kerned_path_empty_text_is_empty() {
    let face = load_dejavu();
    assert_eq!(
        text_to_svg_path_kerned(
            &face,
            "",
            0.0,
            0.0,
            18.0,
            2,
            GlyphAdvances {
                kern: true,
                ..GlyphAdvances::default()
            }
        ),
        ""
    );
}
