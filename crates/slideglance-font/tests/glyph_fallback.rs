//! Per-glyph fallback: a character the face chosen for its run lacks is
//! measured in the first loaded face that carries it.
//!
//! The faces are `testing/fixtures/fonts/SlideglanceTest-Fallback{A,B,C}`
//! (`make-fallback-trio.py`): A carries `xyze`, a space and a combining
//! acute; B carries `#` alone; C carries `#`, `한`, `か`, `漢`, `xyz` and a
//! space. Three faces rather than two, so the order they are asked in is
//! visible: `#` is in B and C, and a list asking B first measures it in
//! B. No face carries Thai `ก`, which is the `.notdef` floor.

use std::collections::BTreeMap;
use std::sync::Arc;

use slideglance_font::decoration::DecorationMetrics;
use slideglance_font::text_model::RunProperties;
use slideglance_font::{
    BufferFontResolver, CjkPlatform, FallbackFaces, FontFace, FontMapping, FontReport,
    FontResolver, FontStyle, GlyphLinkStyle, LastResortResolver, LinkedFaces, OpentypeTextMeasurer,
    PairedTextMeasurer, Script, ScriptFontContext, ShapeOptions, TextMeasurer, faced_segment,
    shaped_advance_px, snap_advance_px, split_by_script,
};
use unicode_segmentation::UnicodeSegmentation;

const SIZE_PT: f64 = 24.0;

fn read(file: &str) -> Arc<Vec<u8>> {
    Arc::new(
        std::fs::read(format!(
            "{}/../../testing/fixtures/fonts/{file}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap_or_else(|error| panic!("{file}: {error}")),
    )
}

fn face(bytes: &Arc<Vec<u8>>) -> Arc<FontFace> {
    Arc::new(FontFace::from_shared(Arc::clone(bytes), 0).expect("the fixture parses"))
}

struct Trio {
    a: Arc<FontFace>,
    b: Arc<FontFace>,
    c: Arc<FontFace>,
}

fn trio() -> Trio {
    Trio {
        a: face(&read("SlideglanceTest-FallbackA.ttf")),
        b: face(&read("SlideglanceTest-FallbackB.ttf")),
        c: face(&read("SlideglanceTest-FallbackC.otf")),
    }
}

/// The three faces registered in the order A, B, C under their own
/// family names, and a chain ending in `chain_end`.
fn resolver(trio: &Trio, chain_end: Vec<Arc<FontFace>>) -> LastResortResolver<BufferFontResolver> {
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback A", Arc::clone(&trio.a));
    buffer.insert_arc("Fallback B", Arc::clone(&trio.b));
    buffer.insert_arc("Fallback C", Arc::clone(&trio.c));
    LastResortResolver::new(buffer, chain_end, Arc::new(FontReport::new()))
}

fn run_in(family: &str) -> RunProperties {
    RunProperties {
        font_family: Some(family.to_owned()),
        ..RunProperties::default()
    }
}

/// `text` in `face`, shaped, in px at [`SIZE_PT`].
fn advance(face: &FontFace, text: &str) -> f64 {
    shaped_advance_px(face, text, ShapeOptions::default(), SIZE_PT)
}

fn premises(trio: &Trio) {
    for ch in ['#', '한'] {
        assert!(trio.a.glyph_index(ch).is_none(), "A carries {ch}");
    }
    assert!(trio.b.glyph_index('#').is_some(), "B lacks #");
    assert!(trio.b.glyph_index('한').is_none(), "B carries 한");
    for ch in ['#', '한', 'か', '漢'] {
        assert!(trio.c.glyph_index(ch).is_some(), "C lacks {ch}");
    }
    assert!(
        (advance(&trio.b, "#") - advance(&trio.c, "#")).abs() > 0.5,
        "B and C draw # alike, so which of them answered cannot be seen"
    );
}

/// What the run `x#y한z` in face A measures to when every character is
/// measured in the face that carries it: `#` in B, the first declared
/// face carrying it, and `한` in C.
fn expected(trio: &Trio) -> f64 {
    advance(&trio.a, "x")
        + advance(&trio.b, "#")
        + advance(&trio.a, "y")
        + advance(&trio.c, "한")
        + advance(&trio.a, "z")
}

/// The measurer paired to the renderer measures each character in the
/// face that carries it, B before C for `#` because B was declared
/// first.
#[test]
fn the_paired_measurer_measures_a_character_in_the_face_that_carries_it() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let measured = measurer.measure_run_width(
        "x#y한z",
        SIZE_PT,
        FontStyle::default(),
        &run_in("Fallback A"),
        None,
    );
    let want = expected(&trio);
    assert!(
        (measured - want).abs() < 1e-6,
        "measured {measured}, the faces that carry the characters give {want}"
    );
}

/// The measurer a build lays out with makes the same choice character by
/// character.
#[test]
fn the_build_measurer_measures_a_character_in_the_face_that_carries_it() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let measurer = OpentypeTextMeasurer::with_resolver(resolver, Vec::new());
    let measured = measurer.measure_text_width(
        "x#y한z",
        SIZE_PT,
        FontStyle::default(),
        Some("Fallback A"),
        None,
    );
    let want = expected(&trio);
    assert!(
        (measured - want).abs() < 1e-6,
        "measured {measured}, the faces that carry the characters give {want}"
    );
}

/// The faces the chain ends in are asked after the declared ones: with
/// only A and B declared and C at the chain's end, `#` still comes from
/// B and `한` from C.
#[test]
fn the_chain_end_answers_what_no_declared_face_carries() {
    let trio = trio();
    premises(&trio);
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback A", Arc::clone(&trio.a));
    buffer.insert_arc("Fallback B", Arc::clone(&trio.b));
    let resolver = LastResortResolver::new(
        buffer,
        vec![Arc::clone(&trio.c)],
        Arc::new(FontReport::new()),
    );
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let measured = measurer.measure_run_width(
        "x#y한z",
        SIZE_PT,
        FontStyle::default(),
        &run_in("Fallback A"),
        None,
    );
    let want = expected(&trio);
    assert!(
        (measured - want).abs() < 1e-6,
        "measured {measured}, want {want}"
    );
}

/// A character no face carries stays with the chosen face and measures
/// that face's `.notdef` advance, and the segment names it.
#[test]
fn a_character_no_face_carries_keeps_the_notdef_floor() {
    let trio = trio();
    let list = || {
        FallbackFaces::from_faces(
            Vec::new(),
            LinkedFaces::default(),
            vec![
                Arc::clone(&trio.a),
                Arc::clone(&trio.b),
                Arc::clone(&trio.c),
            ],
            Vec::new(),
            FontStyle::default(),
        )
    };
    let faced = faced_segment(&trio.a, "x\u{0E01}z", ShapeOptions::default(), list);
    assert!(
        faced.is_single_face(),
        "the floor stays with the chosen face"
    );
    assert_eq!(faced.uncovered().collect::<Vec<_>>(), vec!["\u{0E01}"]);
    let notdef = snap_advance_px(
        trio.a.missing_glyph_advance() * SIZE_PT * (96.0 / 72.0) / f64::from(trio.a.units_per_em()),
    );
    let want = advance(&trio.a, "x") + notdef + advance(&trio.a, "z");
    assert!((faced.advance_px(SIZE_PT) - want).abs() < 1e-6);
}

/// A segment its face carries whole is one piece holding the glyphs the
/// face shapes for it, and the list is never built.
#[test]
fn a_segment_its_face_carries_is_never_split() {
    let trio = trio();
    let faced = faced_segment(&trio.a, "xyz", ShapeOptions::default(), || {
        panic!("the fallback list was built for a segment its face carries")
    });
    assert!(faced.is_single_face());
    let piece = faced.pieces().next().expect("one piece");
    assert!(piece.face.same_face(&trio.a));
    assert_eq!(
        piece.glyphs,
        slideglance_font::shape(&trio.a, "xyz", ShapeOptions::default()).as_slice()
    );
}

/// A resolver that finds the theme's faces by name without declaring
/// them, as a machine holds the faces a theme names: `resolve` answers
/// them, `declared_faces` and `chain_end_faces` are the inner
/// resolver's.
struct ThemeOnMachine {
    inner: LastResortResolver<BufferFontResolver>,
    theme: BTreeMap<String, Arc<FontFace>>,
}

impl FontResolver for ThemeOnMachine {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.theme
            .get(name)
            .cloned()
            .or_else(|| self.inner.resolve(name))
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.chain_end_faces()
    }

    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        self.inner.linked_faces(style, script)
    }
}

/// Where C stands besides the theme's faces in [`theme_setup`].
#[derive(Clone, Copy)]
enum AlsoC {
    Nowhere,
    Declared,
    ChainEnd,
}

/// The four theme faces, each a copy of C's bytes of its own so that
/// which one answered can be told apart, found on the machine under the
/// names a theme gives them, and the theme naming them for the four
/// scripts. A is declared; C itself is declared, at the chain's end, or
/// nowhere, as `also` says.
fn theme_setup(
    trio: &Trio,
    also: AlsoC,
) -> (
    ThemeOnMachine,
    ScriptFontContext,
    BTreeMap<&'static str, Arc<FontFace>>,
) {
    let c_bytes = read("SlideglanceTest-FallbackC.otf");
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback A", Arc::clone(&trio.a));
    if matches!(also, AlsoC::Declared) {
        buffer.insert_arc("Fallback C", Arc::clone(&trio.c));
    }
    let chain_end = match also {
        AlsoC::ChainEnd => vec![Arc::clone(&trio.c)],
        AlsoC::Nowhere | AlsoC::Declared => Vec::new(),
    };
    let mut faces = BTreeMap::new();
    let mut theme = BTreeMap::new();
    let mut major = BTreeMap::new();
    for code in ["Hang", "Hans", "Hant", "Jpan"] {
        let copy = face(&Arc::new(c_bytes.as_ref().clone()));
        let family = format!("Theme {code}");
        theme.insert(family.clone(), Arc::clone(&copy));
        major.insert(code.to_owned(), family);
        faces.insert(code, copy);
    }
    let resolver = ThemeOnMachine {
        inner: LastResortResolver::new(buffer, chain_end, Arc::new(FontReport::new())),
        theme,
    };
    (
        resolver,
        ScriptFontContext::new(major, BTreeMap::new()),
        faces,
    )
}

/// The face each cluster of `text`, in a run declaring `lang`, is drawn
/// in when face A was chosen for it: the theme code whose face it is,
/// `C` for C itself.
fn theme_answers(text: &str, lang: &str, also: AlsoC) -> Vec<(String, &'static str)> {
    let trio = trio();
    let (resolver, script_fonts, faces) = theme_setup(&trio, also);
    let props = RunProperties {
        font_family: Some("Fallback A".to_owned()),
        lang: Some(lang.to_owned()),
        ..RunProperties::default()
    };
    let theme = script_fonts.fallback_for_run(text, Some(lang), None);
    let mut out = Vec::new();
    for part in split_by_script(text) {
        let faced = slideglance_font::faced_run_segment(
            &resolver,
            &trio.a,
            &props,
            part.script,
            &part.text,
            &script_fonts,
            theme,
            ShapeOptions::default(),
        );
        for piece in faced.pieces() {
            let code = if piece.face.same_face(&trio.c) {
                "C"
            } else {
                faces
                    .iter()
                    .find(|(_, face)| face.same_face(piece.face))
                    .map_or("A", |(code, _)| *code)
            };
            out.push((piece.text.to_owned(), code));
        }
    }
    out
}

/// Every East Asian cluster the tests ask about, with the language of
/// its run: kana, Hangul, and Han under each of the four languages.
const EAST_ASIAN: [(&str, &str); 6] = [
    ("か", "en-US"),
    ("한", "en-US"),
    ("漢", "ja-JP"),
    ("漢", "ko-KR"),
    ("漢", "zh-CN"),
    ("漢", "zh-TW"),
];

/// A face the deck declared answers ahead of every theme entry, for
/// every East Asian script alike. PowerPoint drew kanji, kana and
/// Hangul the run's face lacked in a face of the machine (Malgun
/// Gothic) under a theme whose four entries all carried them, whatever
/// the run's language.
#[test]
fn a_declared_face_answers_before_every_theme_entry() {
    for (text, lang) in EAST_ASIAN {
        assert_eq!(
            theme_answers(text, lang, AlsoC::Declared),
            vec![(text.to_owned(), "C")],
            "{text} in a {lang} run"
        );
    }
}

/// The faces the chain ends in answer ahead of every theme entry too:
/// they stand in for the machine's faces.
#[test]
fn the_chain_end_answers_before_every_theme_entry() {
    for (text, lang) in EAST_ASIAN {
        assert_eq!(
            theme_answers(text, lang, AlsoC::ChainEnd),
            vec![(text.to_owned(), "C")],
            "{text} in a {lang} run"
        );
    }
}

/// Where no declared face and no face of the chain's end carries a
/// cluster, the theme entry of its own script draws it rather than the
/// `.notdef` box, for every East Asian script alike: kana `Jpan`,
/// Hangul `Hang`, and Han the entry the run's language names, `Jpan`
/// for Japanese, `Hang` for Korean, `Hans` for Simplified and `Hant`
/// for Traditional Chinese.
#[test]
fn each_east_asian_script_falls_to_its_own_theme_entry_before_notdef() {
    let want = ["Jpan", "Hang", "Jpan", "Hang", "Hans", "Hant"];
    for ((text, lang), code) in EAST_ASIAN.into_iter().zip(want) {
        assert_eq!(
            theme_answers(text, lang, AlsoC::Nowhere),
            vec![(text.to_owned(), code)],
            "{text} in a {lang} run"
        );
    }
}

/// A run mixing kana and Hangul, whose theme entry is the Korean one,
/// still draws its kana from the Japanese entry: the cluster's own
/// script comes before the run's.
#[test]
fn a_clusters_own_script_comes_before_the_runs_entry() {
    assert_eq!(
        theme_answers("か한", "ko-KR", AlsoC::Nowhere),
        vec![("か".to_owned(), "Jpan"), ("한".to_owned(), "Hang")]
    );
}

/// The characters of a placed line stand where they are drawn: each
/// advances by its width in the face that carries it, so a caret after
/// `#` sits at A's `x` plus B's `#`, and the next character starts there.
#[test]
fn a_placed_lines_characters_advance_in_the_faces_that_carry_them() {
    use slideglance_font::text_model::{Paragraph, ParagraphProperties, TextRun};
    use slideglance_font::{BlockAnchor, BlockBox, Kinsoku, line_glyphs, place_paragraphs};
    use slideglance_units::Pt;

    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let paragraph = Paragraph {
        runs: vec![TextRun {
            text: "x#y한z".to_owned(),
            properties: RunProperties {
                font_size: Some(Pt::new(SIZE_PT)),
                ..run_in("Fallback A")
            },
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    };
    let paragraphs = [paragraph];
    let placed = place_paragraphs(
        &paragraphs,
        BlockBox {
            width: 2000.0,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
        },
        SIZE_PT,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        &measurer,
    );
    assert_eq!(placed.len(), 1, "one line");
    let glyphs = line_glyphs(&paragraphs[0], &placed[0].line, SIZE_PT, 1.0, &measurer);
    let widths = [
        advance(&trio.a, "x"),
        advance(&trio.b, "#"),
        advance(&trio.a, "y"),
        advance(&trio.c, "한"),
        advance(&trio.a, "z"),
    ];
    assert_eq!(glyphs.len(), widths.len());
    let mut x = 0.0;
    for (glyph, width) in glyphs.iter().zip(widths) {
        assert!(
            (glyph.x - x).abs() < 1e-6 && (glyph.advance - width).abs() < 1e-6,
            "character {} at {} advancing {}, want {x} advancing {width}",
            glyph.offset,
            glyph.x,
            glyph.advance
        );
        x += width;
    }
}

/// A small generator, seeded, so a failing string can be read back.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

/// Every piece of every mixed run: the pieces are contiguous, cover the
/// text and fall on grapheme boundaries; neighbours differ in face; each
/// piece's face carries its characters unless none does; the pieces'
/// advances sum to what the paired measurer measures the run at; and
/// the answer is the same when asked twice.
#[test]
fn every_mixed_run_splits_into_pieces_that_sum_to_its_width() {
    let trio = trio();
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let props = run_in("Fallback A");
    let alphabet = [
        "x", "y", "z", " ", "e", "\u{0301}", "#", "한", "か", "漢", "\u{0E01}", "\u{200D}",
    ];
    let mut random = Lcg(0x5EED);
    let mut checked = 0;
    for _ in 0..400 {
        let length = 1 + (random.next() % 12) as usize;
        let text: String = (0..length)
            .map(|_| alphabet[(random.next() % alphabet.len() as u64) as usize])
            .collect();
        let theme = script_fonts.fallback_for_run(&text, None, None);
        let mut summed = 0.0;
        for part in split_by_script(&text) {
            let Some(primary) = resolver.resolve("Fallback A") else {
                panic!("A resolves");
            };
            let faced = |text: &str| {
                slideglance_font::faced_run_segment(
                    &resolver,
                    &primary,
                    &props,
                    part.script,
                    text,
                    &script_fonts,
                    theme,
                    ShapeOptions::default(),
                )
            };
            let first = faced(&part.text);
            let again = faced(&part.text);
            let boundaries: Vec<usize> = part
                .text
                .grapheme_indices(true)
                .map(|(at, _)| at)
                .chain(std::iter::once(part.text.len()))
                .collect();
            let pieces: Vec<_> = first.pieces_in_text_order().collect();
            let mut at = 0;
            for (index, piece) in pieces.iter().enumerate() {
                assert_eq!(piece.offset, at, "{text:?}: a gap or an overlap");
                assert!(
                    boundaries.contains(&piece.offset),
                    "{text:?}: a piece starts inside a cluster"
                );
                at += piece.text.len();
                if let Some(next) = pieces.get(index + 1) {
                    assert!(
                        !piece.face.same_face(next.face),
                        "{text:?}: two neighbouring pieces share a face"
                    );
                }
                let uncovered: Vec<&str> = first.uncovered().collect();
                for cluster in piece.text.graphemes(true) {
                    let drawn = cluster
                        .chars()
                        .filter(|ch| !matches!(ch, '\u{200D}'))
                        .all(|ch| piece.face.glyph_index(ch).is_some());
                    assert!(
                        drawn || uncovered.contains(&cluster),
                        "{text:?}: {cluster:?} is in a face that lacks it and is not named uncovered"
                    );
                }
            }
            assert_eq!(at, part.text.len(), "{text:?}: the pieces stop short");
            let views_again: Vec<_> = again.pieces_in_text_order().collect();
            assert_eq!(
                pieces.len(),
                views_again.len(),
                "{text:?}: asked twice, answered twice"
            );
            for (one, two) in pieces.iter().zip(&views_again) {
                assert!(one.face.same_face(two.face) && one.glyphs == two.glyphs);
            }
            summed += pieces
                .iter()
                .map(|piece| piece.advance_px(SIZE_PT))
                .sum::<f64>();
            checked += 1;
        }
        let measured =
            measurer.measure_run_width(&text, SIZE_PT, FontStyle::default(), &props, None);
        assert!(
            (measured - summed).abs() < 1e-9,
            "{text:?}: the pieces sum to {summed}, the measurer says {measured}"
        );
    }
    assert!(checked > 400, "the generator produced {checked} segments");
}

/// A run drawn in more than one face sets its line with its own face's
/// ratio moved toward the other face's, a quarter of the way up or two
/// thirds of the way down: a Hangul, kana or Han letter face A lacks is
/// drawn in C, so the run's ratio is A's moved toward C's, for the four
/// CJK scripts alike (CJK equality: `漢` stands for both Chinese scripts,
/// as one character serves `Hans` and `Hant`); a run A carries whole keeps
/// A's own, and so does an equation's run and a line break. The line's
/// ratio and the block's first one read it.
#[test]
fn a_run_drawn_in_two_faces_moves_its_ratio_toward_the_fallback_face() {
    use slideglance_font::text_block::{default_ascender_ratio_of, segment_ascender_ratio};
    use slideglance_font::text_model::{Paragraph, ParagraphProperties, TextRun};
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let props = run_in("Fallback A");
    let own = measurer.get_ascender_ratio(Some("Fallback A"), None);
    // Each face's ascent and descent over its single-line extent.
    let parts = |m: DecorationMetrics| {
        let extent = m.highlight_above + m.highlight_below;
        let below = m.highlight_below * extent / 1.2;
        (extent - below, below)
    };
    let ratio_of = |(up, down): (f64, f64)| 1.2 * up / (up + down);
    let a = ratio_of(parts(DecorationMetrics::of_face(&trio.a)));
    let c = ratio_of(parts(DecorationMetrics::of_face(&trio.c)));
    let slope = if c > a { 0.25 } else { 2.0 / 3.0 };
    let both = a + (c - a) * slope;
    assert!(
        (both - own).abs() > 1e-3,
        "the premise: A and C together set another ratio than A alone ({both} and {own})"
    );
    for letter in ['한', 'か', '漢'] {
        let text = format!("x{letter}y");
        let ratio = measurer.drawn_ascender_ratio(&text, &props);
        assert!((ratio - both).abs() < 1e-12, "{text}: {ratio}, not {both}");
        let line = [(text.clone(), props.clone())];
        assert!(
            (segment_ascender_ratio(&line, 1.0, &measurer) - both).abs() < 1e-12,
            "{text}"
        );
        let para = Paragraph {
            runs: vec![TextRun {
                text: text.clone(),
                properties: props.clone(),
                field_type: None,
            }],
            properties: ParagraphProperties::default(),
            end_para_run_properties: None,
        };
        assert!(
            (default_ascender_ratio_of(&[para], &measurer) - both).abs() < 1e-12,
            "{text}"
        );
    }
    assert!((measurer.drawn_ascender_ratio("xyz", &props) - own).abs() < 1e-12);
    assert!((measurer.drawn_ascender_ratio("\n", &props) - own).abs() < 1e-12);
    let equation = RunProperties {
        math: Some("<m:oMath/>".to_owned()),
        ..run_in("Fallback A")
    };
    assert!((measurer.drawn_ascender_ratio("x한y", &equation) - own).abs() < 1e-12);
}

/// A highlight reaches as far as every face a run is drawn in: a Hangul,
/// kana or Han letter face A lacks is drawn in C, so the run's drawn
/// figures are A's and C's, in that order, for the four CJK scripts alike
/// (CJK equality: `漢` stands for both Chinese scripts, as one character
/// serves `Hans` and `Hant`), and a run A carries whole is A's alone.
#[test]
fn a_run_reaches_as_far_as_every_face_it_is_drawn_in() {
    let trio = trio();
    premises(&trio);
    let resolver = resolver(&trio, Vec::new());
    let script_fonts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &script_fonts, &mapping, CjkPlatform::Other);
    let a = DecorationMetrics::of_face(&trio.a);
    let c = DecorationMetrics::of_face(&trio.c);
    assert_ne!(
        (a.highlight_above, a.highlight_below),
        (c.highlight_above, c.highlight_below),
        "the premise: A and C reach differently"
    );
    for letter in ['한', 'か', '漢'] {
        let text = format!("x{letter}y");
        let drawn = measurer.drawn_decoration_metrics(&text, &run_in("Fallback A"));
        assert_eq!(drawn, vec![a, c], "{text}");
    }
    assert_eq!(
        measurer.drawn_decoration_metrics("xyz", &run_in("Fallback A")),
        vec![a]
    );
}

/// Face A or the serif copy of it chosen for a run, on a machine holding
/// three copies of C: one declared first under a name no list knows, one
/// named `Malgun Gothic` and one named `Batang`, the heads of the macOS
/// sans and serif lists. The face each cluster of `text` is drawn in:
/// `declared`, `sans`, `serif`, or `own` for the run's face.
fn linked_answers(
    platform: CjkPlatform,
    serif: bool,
    text: &str,
    lang: &str,
) -> Vec<(String, &'static str)> {
    let trio = trio();
    let c_bytes = read("SlideglanceTest-FallbackC.otf");
    let copy = || face(&Arc::new(c_bytes.as_ref().clone()));
    let (declared, sans, serif_face) = (copy(), copy(), copy());
    let primary = if serif {
        face(&read("SlideglanceTest-FallbackSerif.ttf"))
    } else {
        Arc::clone(&trio.a)
    };
    let mut buffer = BufferFontResolver::new();
    buffer.insert_arc("Fallback Primary", Arc::clone(&primary));
    buffer.insert_arc("Fallback Declared", Arc::clone(&declared));
    buffer.insert_arc("Malgun Gothic", Arc::clone(&sans));
    buffer.insert_arc("Batang", Arc::clone(&serif_face));
    let resolver = slideglance_font::standard_resolver_chain(buffer, FontMapping::new(), platform);
    let props = RunProperties {
        font_family: Some("Fallback Primary".to_owned()),
        lang: Some(lang.to_owned()),
        ..RunProperties::default()
    };
    let script_fonts = ScriptFontContext::empty();
    let mut out = Vec::new();
    for part in split_by_script(text) {
        let faced = slideglance_font::faced_run_segment(
            &resolver,
            &primary,
            &props,
            part.script,
            &part.text,
            &script_fonts,
            None,
            ShapeOptions::default(),
        );
        for piece in faced.pieces() {
            let which = [
                (&declared, "declared"),
                (&sans, "sans"),
                (&serif_face, "serif"),
            ]
            .into_iter()
            .find(|(held, _)| held.same_face(piece.face))
            .map_or("own", |(_, name)| name);
            out.push((piece.text.to_owned(), which));
        }
    }
    out
}

/// On macOS an East Asian character the run's face lacks is drawn in the
/// platform's linked face ahead of a face the machine declared first:
/// the sans list for a sans run, the serif list for a serif one. Kana,
/// Hangul, and Han under Japanese, Korean, Simplified and Traditional
/// Chinese each go the same way (CJK equality).
#[test]
fn an_east_asian_character_takes_the_platform_linked_face() {
    for (text, lang) in EAST_ASIAN {
        for (serif, expected) in [(false, "sans"), (true, "serif")] {
            assert_eq!(
                linked_answers(CjkPlatform::MacOs, serif, text, lang),
                vec![(text.to_owned(), expected)],
                "{text} in a {lang} run, serif {serif}"
            );
        }
    }
}

/// The list is asked for East Asian characters only: `#`, which the
/// linked faces carry as well, stays with the face declared first. And a
/// platform with no measured list leaves every character to the declared
/// faces.
#[test]
fn the_linked_faces_reach_only_east_asian_characters_on_a_platform_with_a_list() {
    assert_eq!(
        linked_answers(CjkPlatform::MacOs, false, "#", "en-US"),
        vec![("#".to_owned(), "declared")]
    );
    for platform in [CjkPlatform::Windows, CjkPlatform::Linux] {
        for (text, lang) in EAST_ASIAN {
            assert_eq!(
                linked_answers(platform, false, text, lang),
                vec![(text.to_owned(), "declared")],
                "{text} in a {lang} run on {platform:?}"
            );
        }
    }
}
