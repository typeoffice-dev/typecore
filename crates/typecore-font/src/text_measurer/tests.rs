const PX_PER_PT: f64 = 96.0 / 72.0;

#[test]
fn only_the_ratio_measurer_says_it_measures_by_ratio() {
    // What a caller reads to tell a page drawn from faces and
    // measured by ratio from one measured in the faces it draws.
    assert!(HeuristicTextMeasurer.measures_by_ratio());
    assert!(!empty_opentype().measures_by_ratio());
}
use super::*;
use crate::shaping::snap_advance_px;

/// A measurer given a chain end measures a family it does not hold
/// in that face; without one it falls to the ratio.
///
/// This is what lets a build measure what it will draw: every
/// renderer chain ends in the bundled faces, so a caller that
/// measures and then draws sets the same faces here.
#[test]
fn a_chain_end_measures_a_family_the_resolver_does_not_hold() {
    let faces = crate::test_fonts::last_resort_faces();
    let width = |measurer: &OpentypeTextMeasurer| {
        measurer.measure_text_width(
            "Reference.",
            28.0,
            FontStyle::default(),
            Some("Nothing Like This Exists"),
            None,
        )
    };
    let by_ratio = width(&empty_opentype());
    let by_face = width(&empty_opentype().with_default_fonts(faces));
    assert!(by_ratio > 0.0 && by_face > 0.0);
    assert!(
        (by_ratio - by_face).abs() > 0.01,
        "the chain end is what measured it: ratio {by_ratio}, face {by_face}"
    );
}

fn empty_opentype() -> OpentypeTextMeasurer {
    OpentypeTextMeasurer::from_fonts(
        BTreeMap::new(),
        Vec::new(),
        FontMapping::new(),
        CjkPlatform::Linux,
    )
}

/// A family no face resolves for takes its line height from the
/// fallback metrics table, as its widths already do: a measurer
/// holding no Arial face answered the generic ratio for Arial's line
/// height and Arial's own metrics for Arial's widths, so one
/// measurement of one family carried two metrics.
/// The knob at its default answers PowerPoint's single line, 1.2 of
/// the size whatever the face, and divides it at the baseline in the
/// proportion of the face's Windows ascent to its descent (DejaVu:
/// 1901 and 483, so 1.2 x 1901 / 2384). `WinMetrics` reads the face's
/// `OS/2` Windows extent, which on the bundled DejaVu (no line gap)
/// is its `hhea` extent too, so `Face` reads the same there; `Table`
/// reads the metrics table for the same family with the same face
/// registered.
#[test]
fn the_line_height_source_defaults_to_powerpoints_line_and_table_reads_the_table() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("the bundled face");
    let face = FontFace::from_bytes(bytes, 0).expect("parses");
    let mut fonts = BTreeMap::new();
    fonts.insert(String::from("Arial"), face.clone());
    let build = || {
        OpentypeTextMeasurer::from_fonts(
            fonts.clone(),
            vec![Arc::new(face.clone())],
            FontMapping::new(),
            CjkPlatform::Other,
        )
    };
    let plain = build().get_line_height_ratio(Some("Arial"), None);
    let explicit = build()
        .with_line_height_source(LineHeightSource::WinMetrics)
        .get_line_height_ratio(Some("Arial"), None);
    let from_hhea = build()
        .with_line_height_source(LineHeightSource::Face)
        .get_line_height_ratio(Some("Arial"), None);
    let table = build()
        .with_line_height_source(LineHeightSource::Table)
        .get_line_height_ratio(Some("Arial"), None);
    let upem = f64::from(face.units_per_em());
    let from_face = (f64::from(face.ascender()) + f64::from(face.descender()).abs()) / upem;
    assert!(
        (plain - crate::line_metrics::SINGLE_LINE_PITCH_EM).abs() < f64::EPSILON,
        "{plain} is PowerPoint's single line"
    );
    let ascender = build().get_ascender_ratio(Some("Arial"), None);
    assert!(
        (ascender - 1.2 * 1901.0 / 2384.0).abs() < 1e-9,
        "{ascender} divides the 1.2 line in DejaVu's win proportion"
    );
    assert!(
        (explicit - from_face).abs() < f64::EPSILON,
        "{explicit} is DejaVu's win extent, which is its hhea extent"
    );
    assert!(
        (explicit - from_hhea).abs() < f64::EPSILON,
        "Face reads the same on a face with no line gap"
    );
    let from_table = text_measure::get_line_height_ratio(Some("Arial"), None);
    assert!(
        (table - from_table).abs() < f64::EPSILON,
        "{table} is the table's"
    );
    assert!(
        (table - plain).abs() > 1e-6,
        "the two sources differ for Arial"
    );
}

/// `WinMetrics` reads `OS/2` `usWinAscent + usWinDescent`; on a face
/// with no line gap that is the `hhea` sum and the two sources agree,
/// and on Carlito, whose `hhea` sum is 2048 and win sum 2500 of a
/// 2048 em, they differ. The bundled DejaVu carries the first case;
/// the second is read from LibreOffice's bundled Carlito and Arial
/// where this machine has them, and says so where it does not.
#[test]
fn win_metrics_read_the_os2_extent_and_equal_the_face_where_there_is_no_line_gap() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("the bundled face");
    let face = FontFace::from_bytes(bytes, 0).expect("parses");
    let (win_ascent, win_descent) = face.windows_metrics().expect("DejaVu has OS/2");
    assert_eq!((win_ascent, win_descent), (1901, 483));
    let from_face = face_line_height_ratio(&face, LineHeightSource::Face).expect("an em");
    let from_win = face_line_height_ratio(&face, LineHeightSource::WinMetrics).expect("an em");
    assert!(
        (from_face - from_win).abs() < f64::EPSILON,
        "DejaVu has no line gap"
    );

    // Local faces: a reading of this machine, not of the code. Where
    // a path is absent the check is not made and the line below says
    // so; read that before calling a failure here a regression.
    let local = [
        (
            "/Applications/LibreOffice.app/Contents/Resources/fonts/truetype/Carlito-Regular.ttf",
            1.0,
            2500.0 / 2048.0,
        ),
        (
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            2288.0 / 2048.0,
            2288.0 / 2048.0,
        ),
    ];
    for (path, face_ratio, win_ratio) in local {
        let Ok(bytes) = std::fs::read(path) else {
            eprintln!("not checked: {path} is not on this machine");
            continue;
        };
        let face = FontFace::from_bytes(bytes, 0).expect("parses");
        let read_face = face_line_height_ratio(&face, LineHeightSource::Face).expect("an em");
        let read_win = face_line_height_ratio(&face, LineHeightSource::WinMetrics).expect("an em");
        assert!(
            (read_win - win_ratio).abs() < 1e-9,
            "{path}: WinMetrics read {read_win}, expected the win extent {win_ratio}"
        );
        assert!(
            (read_face - face_ratio).abs() < 1e-9,
            "{path}: Face read {read_face}, expected {face_ratio} (a fact about this file)"
        );
        assert!(
            (read_win - win_ratio).abs() < 1e-9,
            "{path}: WinMetrics read {read_win}, expected {win_ratio} (a fact about this file)"
        );
    }
}

#[test]
fn opentype_measurer_with_no_face_takes_the_tables_line_height() {
    let measurer = empty_opentype();
    assert_eq!(
        measurer.get_line_height_ratio(Some("Arial"), None),
        text_measure::get_line_height_ratio(Some("Arial"), None)
    );
    assert_ne!(
        measurer.get_line_height_ratio(Some("Arial"), None),
        DEFAULT_LINE_HEIGHT_RATIO
    );
    // A family the table does not know keeps the generic ratio.
    assert_eq!(
        measurer.get_line_height_ratio(Some("No Such Face"), None),
        DEFAULT_LINE_HEIGHT_RATIO
    );
}

// -- HeuristicTextMeasurer parity with text_measure module ---------------

#[test]
fn heuristic_measurer_matches_module_ascii() {
    let measurer = HeuristicTextMeasurer;
    let trait_width = measurer.measure_text_width("Hello", 18.0, FontStyle::default(), None, None);
    let module_width = text_measure::measure_text_width("Hello", 18.0, false, None, None);
    assert_eq!(trait_width, module_width);
}

#[test]
fn font_style_default_is_neither_bold_nor_italic() {
    let s = FontStyle::default();
    assert!(!s.bold);
    assert!(!s.italic);
}

#[test]
fn font_style_struct_carries_bold_and_italic() {
    let bold_only = FontStyle {
        bold: true,
        italic: false,
    };
    assert!(bold_only.bold);
    assert!(!bold_only.italic);
    let italic_only = FontStyle {
        bold: false,
        italic: true,
    };
    assert!(!italic_only.bold);
    assert!(italic_only.italic);
}

#[test]
fn heuristic_measurer_uses_font_style_bold() {
    let m = HeuristicTextMeasurer;
    let plain = m.measure_text_width("Hello", 12.0, FontStyle::default(), None, None);
    let bold = m.measure_text_width(
        "Hello",
        12.0,
        FontStyle {
            bold: true,
            italic: false,
        },
        None,
        None,
    );
    assert!(bold > plain, "bold={bold} should exceed plain={plain}");
}

#[test]
fn apply_style_variations_returns_none_for_none_input() {
    let result = apply_style_variations(
        None,
        FontStyle {
            bold: true,
            italic: true,
        },
    );
    assert!(result.is_none());
}

#[test]
fn heuristic_measurer_line_height_default() {
    let measurer = HeuristicTextMeasurer;
    let lh = measurer.get_line_height_ratio(None, None);
    assert_eq!(lh, DEFAULT_LINE_HEIGHT_RATIO);
}

#[test]
fn heuristic_measurer_ascender_default() {
    let measurer = HeuristicTextMeasurer;
    let asc = measurer.get_ascender_ratio(None, None);
    assert_eq!(asc, DEFAULT_ASCENDER_RATIO);
}

#[test]
fn heuristic_measurer_uses_calibri_metrics() {
    let measurer = HeuristicTextMeasurer;
    let lh = measurer.get_line_height_ratio(Some("Calibri"), None);
    let expected = (1950.0 + 550.0) / 2048.0;
    assert!((lh - expected).abs() < 1e-9);
}

// -- OpentypeTextMeasurer with no fonts → falls back to heuristic --------

#[test]
fn empty_opentype_falls_back_to_heuristic_width() {
    let measurer = empty_opentype();
    let opentype_width =
        measurer.measure_text_width("Hello", 18.0, FontStyle::default(), None, None);
    let heuristic_width =
        HeuristicTextMeasurer.measure_text_width("Hello", 18.0, FontStyle::default(), None, None);
    assert_eq!(opentype_width, heuristic_width);
}

#[test]
fn empty_opentype_returns_default_line_height() {
    let measurer = empty_opentype();
    assert_eq!(
        measurer.get_line_height_ratio(None, None),
        DEFAULT_LINE_HEIGHT_RATIO
    );
}

#[test]
fn empty_opentype_returns_default_ascender() {
    let measurer = empty_opentype();
    assert_eq!(
        measurer.get_ascender_ratio(None, None),
        DEFAULT_ASCENDER_RATIO
    );
}

// -- resolver delegation: empty input / empty resolver returns None ------

#[test]
fn resolve_font_none_for_empty_input() {
    let measurer = empty_opentype();
    assert!(measurer.resolve_font(None).is_none());
    assert!(measurer.resolve_font(Some("")).is_none());
}

#[test]
fn resolve_font_none_when_resolver_has_no_face() {
    // Buffer has no fonts → MappedResolver tries Calibri, mapping
    // gives Carlito, Buffer still misses → None.
    let measurer = empty_opentype();
    assert!(measurer.resolve_font(Some("Calibri")).is_none());
}

// -- with_resolver lets callers inject custom chains --------------------

#[test]
fn with_resolver_accepts_custom_chain() {
    // Use a no-op resolver (BufferFontResolver with no fonts) to
    // verify the constructor compiles and the type-check works.
    let resolver = BufferFontResolver::new();
    let measurer = OpentypeTextMeasurer::with_resolver(resolver, Vec::new());
    assert!(measurer.resolve_font(Some("Anything")).is_none());
}

/// A run mixing Latin and Hangul is measured character by character
/// in the face each character is drawn with: the Latin family for
/// the Latin letters and the East Asian family for the syllables,
/// however the characters alternate. The two faces answer one
/// another's characters with other widths (`DejaVu` Sans has no Hangul
/// at all), so a character measured in the other face moves the sum.
#[test]
fn a_mixed_run_measures_each_character_in_its_own_face() {
    let read =
        |name: &str| FontFace::from_bytes(crate::test_fonts::read(name).unwrap(), 0).unwrap();
    let latin = read("DejaVuSans.ttf");
    let hangul = read("NotoSansCJKkr-Regular.otf");
    let mut buffer = BufferFontResolver::new();
    buffer.insert("Latin Face", latin.clone());
    buffer.insert("Hangul Face", hangul.clone());
    let measurer = OpentypeTextMeasurer::with_resolver(buffer, Vec::new());
    let text = "A가b나c다D";
    let measured = measurer.measure_text_width(
        text,
        20.0,
        FontStyle::default(),
        Some("Latin Face"),
        Some("Hangul Face"),
    );
    let expected: f64 = text
        .chars()
        .map(|c| {
            let face = if text_measure::is_cjk_codepoint(c as u32) {
                &hangul
            } else {
                &latin
            };
            snap_advance_px(
                f64::from(face.char_hor_advance(c).unwrap()) * 20.0 * PX_PER_PT
                    / f64::from(face.units_per_em()),
            )
        })
        .sum();
    assert!(
        (measured - expected).abs() < 0.01,
        "measured {measured}, each character in its own face sums to {expected}"
    );
}

/// A paired measurer's width is the sum of the drawn face's own
/// advances, and nothing else: the face the resolver answers with,
/// wrapped as the renderer wraps it, measured character by
/// character.
#[test]
fn a_paired_measurer_sums_the_drawn_faces_advances() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .unwrap();
    let face = FontFace::from_bytes(bytes, 0).unwrap();
    let mut buffer = BufferFontResolver::new();
    buffer.insert("Calibri Light", face.clone());
    let chain = crate::font_resolver::standard_resolver_chain(
        buffer,
        FontMapping::new(),
        CjkPlatform::Other,
    );
    let report = Arc::new(crate::font_report::FontReport::new());
    let end = crate::font_resolver::LastResortResolver::new(chain, Vec::new(), report);
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&end, &script_fonts, &mapping, CjkPlatform::Other);
    let props = RunProperties {
        font_family: Some("Calibri Light".to_string()),
        ..RunProperties::default()
    };
    let text = "Dark Background";
    let measured = measurer.measure_run_width(text, 40.0, FontStyle::default(), &props, None);
    let upem = f64::from(face.units_per_em());
    let expected: f64 = text
        .chars()
        .map(|c| {
            snap_advance_px(f64::from(face.char_hor_advance(c).unwrap()) * 40.0 * PX_PER_PT / upem)
        })
        .sum();
    assert!(
        (measured - expected).abs() < 0.01,
        "measured {measured}, the face's own advances sum to {expected}"
    );
}

/// The width of a run, its characters' advances and the glyphs it is drawn
/// with are laid on the grid the measurer states, whether the family's
/// drawing face gives the widths or its extracted row: Carlito, as wide as
/// Calibri, ends the last letter of `Product A, Q1, 12` at 10 pt where
/// PowerPoint 16.114 for Mac did in a chart (66.44 pt), and on the eighths of
/// a shape at 66.5.
#[test]
fn a_run_is_as_wide_as_its_letters_on_the_grid_the_measurer_states() {
    let bytes = crate::test_fonts::read("Carlito-Regular.ttf").expect("the app font set");
    let mut buffer = BufferFontResolver::new();
    buffer.insert("Calibri", FontFace::from_bytes(bytes, 0).unwrap());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let named = BTreeMap::from([("Calibri".to_string(), "Malgun Gothic".to_string())]);
    let paired = || PairedTextMeasurer::new(&buffer, &script_fonts, &mapping, CjkPlatform::Other);
    let props = RunProperties {
        font_family: Some("Calibri".to_string()),
        ..RunProperties::default()
    };
    let (text, style) = ("Product A, Q1, 12", FontStyle::default());
    let whole_steps = |px: f64, grid: AdvanceGrid| {
        let steps = px / grid.step_px();
        (steps - steps.round()).abs() < 1e-6
    };
    for (grid, last) in [
        (AdvanceGrid::TwoHundredths, 66.44),
        (AdvanceGrid::Eighths, 66.5),
    ] {
        let of_face = paired().with_advance_grid(grid);
        let of_row = paired().with_named_metrics(&named).with_advance_grid(grid);
        for measurer in [&of_face, &of_row] {
            let width = measurer.measure_run_width(text, 10.0, style, &props, None);
            let advances = measurer.measure_run_advances(text, 10.0, style, &props, None);
            let run = measurer.measure_run_glyphs(text, 10.0, style, &props, None);
            assert_eq!(run.advances, advances);
            assert!(
                (advances.iter().sum::<f64>() - width).abs() < 1e-9,
                "{grid:?}: {width}"
            );
            assert!(
                advances.iter().all(|&px| whole_steps(px, grid)),
                "{advances:?}"
            );
        }
        let drawn = of_face.measure_run_glyphs(text, 10.0, style, &props, None);
        for (advance, glyphs) in drawn.advances.iter().zip(&drawn.glyphs) {
            let glyph = glyphs.as_ref().expect("a drawn letter").glyphs[0];
            assert!(
                (glyph.advance - advance).abs() < 1e-9,
                "{grid:?}: {glyph:?}"
            );
        }
        let before: f64 = drawn.advances[..text.len() - 1].iter().sum();
        assert!(
            (before / PX_PER_PT - last).abs() < 1e-6,
            "{grid:?}: {before} px"
        );
    }
    let by_default = paired().measure_run_advances(text, 10.0, style, &props, None);
    assert!(
        by_default
            .iter()
            .all(|&px| whole_steps(px, AdvanceGrid::Eighths))
    );
}

/// A family measured by its extracted row takes the row's advances where
/// another face draws it, and the drawing face's advances otherwise.
#[test]
fn named_metrics_measure_a_substituted_family_by_its_row() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .unwrap();
    let face = FontFace::from_bytes(bytes, 0).unwrap();
    let mut buffer = BufferFontResolver::new();
    buffer.insert("DejaVu Sans", face);
    let chain = crate::font_resolver::standard_resolver_chain(
        buffer,
        FontMapping::new(),
        CjkPlatform::Other,
    );
    let report = Arc::new(crate::font_report::FontReport::new());
    let end = crate::font_resolver::LastResortResolver::new(chain, Vec::new(), report);
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let named = BTreeMap::from([("Malgun Gothic".to_string(), "Malgun Gothic".to_string())]);
    let drawn = PairedTextMeasurer::new(&end, &script_fonts, &mapping, CjkPlatform::Other);
    let by_row = PairedTextMeasurer::new(&end, &script_fonts, &mapping, CjkPlatform::Other)
        .with_named_metrics(&named);
    let props = RunProperties {
        font_family: Some("Malgun Gothic".to_string()),
        ..RunProperties::default()
    };
    let text = "Dark Background";
    let row = crate::extracted_metrics::extracted_face("Malgun Gothic", 400, false).unwrap();
    let scale = 40.0 * PX_PER_PT / f64::from(row.units_per_em);
    let expected: f64 = text
        .chars()
        .map(|c| snap_advance_px(f64::from(row.advance(c).unwrap()) * scale))
        .sum();
    let style = FontStyle::default();
    let measured = by_row.measure_run_width(text, 40.0, style, &props, None);
    assert!(
        (measured - expected).abs() < 0.01,
        "measured {measured}, Malgun Gothic's row sums to {expected}"
    );
    let advances = by_row.measure_run_advances(text, 40.0, style, &props, None);
    assert!((advances.iter().sum::<f64>() - expected).abs() < 0.01);
    let glyphs = by_row.measure_run_glyphs(text, 40.0, style, &props, None);
    assert_eq!(glyphs.advances, advances);
    let plain = drawn.measure_run_width(text, 40.0, style, &props, None);
    assert!(
        (plain - measured).abs() > 1.0,
        "DejaVu Sans draws it {plain} wide, the row {measured}"
    );
    // A family the set does not name keeps the drawing face's widths.
    let other = RunProperties {
        font_family: Some("Calibri".to_string()),
        ..RunProperties::default()
    };
    assert_eq!(
        by_row.measure_run_width(text, 40.0, style, &other, None),
        drawn.measure_run_width(text, 40.0, style, &other, None)
    );
}

/// A vertical body's columns: the pitch is [`VERTICAL_COLUMN_PITCH`]
/// whatever the face's line height, and the first baseline is where a
/// horizontal line puts it, the face's own single-line ascender ratio.
/// On Noto Sans CJK KR that is 0.961 of the size (Windows ascent 1.16
/// of a 1.448 extent, of a 1.2 line); an em box set against the
/// column's edge would put it at 0.936.
#[test]
fn a_column_measurer_pitches_by_the_column_and_sets_the_line_s_baseline() {
    let bytes = crate::test_fonts::read("NotoSansCJKkr-Regular.otf").expect("the bundled CJK face");
    let face = FontFace::from_bytes(bytes, 0).expect("parses");
    let mut fonts = BTreeMap::new();
    fonts.insert(String::from("Malgun Gothic"), face.clone());
    let inner = OpentypeTextMeasurer::from_fonts(
        fonts,
        vec![Arc::new(face)],
        FontMapping::new(),
        CjkPlatform::Other,
    );
    let columns = ColumnMeasurer::new(&inner);
    assert!(
        (columns.get_line_height_ratio(Some("Malgun Gothic"), None) - VERTICAL_COLUMN_PITCH).abs()
            < 1e-9
    );
    let baseline = columns.get_ascender_ratio(Some("Malgun Gothic"), None);
    let line = inner.get_ascender_ratio(Some("Malgun Gothic"), None);
    assert!(
        (baseline - line).abs() < 1e-9,
        "the horizontal line's baseline: {baseline} against {line}"
    );
    assert!(
        (baseline - 1.2 * 1.16 / 1.448).abs() < 1e-3,
        "the single line split by the Windows ascent: {baseline}"
    );
    // Widths are the inner measurer's.
    let width = |m: &dyn TextMeasurer| {
        m.measure_text_width(
            "\u{D55C}",
            18.0,
            FontStyle::default(),
            Some("Malgun Gothic"),
            None,
        )
    };
    assert!((width(&columns) - width(&inner)).abs() < 1e-9);
}

/// A face whose `OS/2` code pages name a Japanese, Chinese or Korean one reads as East Asian,
/// which a chart title's line stands by; a Latin face does not.
#[test]
fn face_extents_say_whether_the_face_is_east_asian() {
    let extents = |file: &str| {
        let face =
            FontFace::from_bytes(crate::test_fonts::read(file).expect("the app font set"), 0)
                .unwrap();
        face_extents(&face).expect("extents")
    };
    assert!(extents("NotoSansCJKkr-Regular.otf").east_asian);
    assert!(!extents("LiberationSans-Regular.ttf").east_asian);
}

/// A measurer holding faces answers the face's own vertical metrics, which the chart layout
/// reads where PowerPoint's single-line pitch does not apply: Liberation Sans carries
/// Arial's metrics, its `hhea` line gap (67 units) setting its `hhea` line apart from its
/// Windows extent, and a wrapper answers what the measurer it wraps does. A measurer
/// holding no faces answers nothing.
#[test]
fn a_measurer_holding_faces_answers_the_faces_vertical_metrics() {
    let face = FontFace::from_bytes(
        crate::test_fonts::read("LiberationSans-Regular.ttf").expect("the app font set"),
        0,
    )
    .unwrap();
    let mut buffer = BufferFontResolver::new();
    buffer.insert("Arial", face);
    let chain = crate::font_resolver::standard_resolver_chain(
        buffer,
        FontMapping::new(),
        CjkPlatform::Other,
    );
    let report = Arc::new(crate::font_report::FontReport::new());
    let end = crate::font_resolver::LastResortResolver::new(chain, Vec::new(), report);
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&end, &script_fonts, &mapping, CjkPlatform::Other);
    let want = FaceExtents {
        ascent: 1854.0 / 2048.0,
        descent: 434.0 / 2048.0,
        hhea_line: 2355.0 / 2048.0,
        east_asian: false,
    };
    assert_eq!(measurer.face_extents(Some("Arial"), None), Some(want));
    let memo = crate::memoising::MemoisingMeasurer::new(Box::new(measurer));
    assert_eq!(memo.face_extents(Some("Arial"), None), Some(want));
    assert_eq!(empty_opentype().face_extents(Some("Arial"), None), None);
    assert_eq!(
        HeuristicTextMeasurer.face_extents(Some("Arial"), None),
        None
    );
}

/// A resolver counting the names it is asked for.
struct CountingResolver {
    inner: BufferFontResolver,
    asked: std::cell::Cell<usize>,
}

impl FontResolver for CountingResolver {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.asked.set(self.asked.get() + 1);
        self.inner.resolve(name)
    }
}

/// A paired measurer asks the chain once per style its text uses: the
/// words of a paragraph after the first reach no resolver, and each
/// measures as a measurer asking afresh measures it.
#[test]
fn a_paired_measurer_asks_the_chain_once_per_style() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .unwrap();
    let mut buffer = BufferFontResolver::new();
    buffer.insert("Calibri Light", FontFace::from_bytes(bytes, 0).unwrap());
    let resolver = CountingResolver {
        inner: buffer,
        asked: std::cell::Cell::new(0),
    };
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let props = RunProperties {
        font_family: Some("Calibri Light".to_string()),
        ..RunProperties::default()
    };
    let style = FontStyle::default();
    let words = ["Dark ", "Background ", "words ", "after ", "words"];
    let first = measurer.measure_run_width(words[0], 18.0, style, &props, None);
    let asked = resolver.asked.get();
    assert!(asked > 0, "the first word asks the chain");
    let rest: Vec<f64> = words[1..]
        .iter()
        .map(|w| measurer.measure_run_width(w, 18.0, style, &props, None))
        .collect();
    assert_eq!(resolver.asked.get(), asked, "no later word asks the chain");
    for (word, width) in words.iter().zip(std::iter::once(first).chain(rest)) {
        let fresh = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
        let want = fresh.measure_run_width(word, 18.0, style, &props, None);
        assert_eq!(width.to_bits(), want.to_bits(), "{word}");
    }
    // Another style is another question.
    let bold = RunProperties {
        bold: Some(true),
        ..props.clone()
    };
    let before = resolver.asked.get();
    measurer.measure_run_width("Dark", 18.0, style, &bold, None);
    assert!(resolver.asked.get() > before, "a bold run asks the chain");
}

/// A paired measurer walks the fallback list once for each cluster its run's face lacks: a
/// later run of the same style holding only clusters it has looked for reaches no resolver,
/// and measures as a measurer asking afresh measures it.
#[test]
fn a_paired_measurer_looks_for_a_cluster_its_face_lacks_once() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .unwrap();
    let mut buffer = BufferFontResolver::new();
    buffer.insert("Calibri Light", FontFace::from_bytes(bytes, 0).unwrap());
    let resolver = CountingResolver {
        inner: buffer,
        asked: std::cell::Cell::new(0),
    };
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let props = RunProperties {
        font_family: Some("Calibri Light".to_string()),
        ..RunProperties::default()
    };
    let style = FontStyle::default();
    let first = measurer.measure_run_width("한글 words", 18.0, style, &props, None);
    let asked = resolver.asked.get();
    assert!(asked > 0, "the first run looks for the faces of its Hangul");
    let again = measurer.measure_run_width("글한 한글 more", 18.0, style, &props, None);
    assert_eq!(
        resolver.asked.get(),
        asked,
        "the clusters looked for are not looked for again"
    );
    for (text, width) in [("한글 words", first), ("글한 한글 more", again)] {
        let fresh = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
        let want = fresh.measure_run_width(text, 18.0, style, &props, None);
        assert_eq!(width.to_bits(), want.to_bits(), "{text}");
    }
}
