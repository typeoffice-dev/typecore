//! Lines stepped to their baselines and set across at their alignment, with
//! their bullets (SlideGlance 1's `text/path_mode` and `text/body` tests).

use typecore_font::FontStyle;
use typecore_font::text_model::{
    AutoNumScheme, BulletType, ParagraphAlignment, ParagraphProperties, TabStop, TabStopAlignment,
    VerticalAnchor, WrapMode,
};

use super::*;
use crate::drawn::DrawnBullet;

#[test]
fn an_empty_body_or_one_of_blank_paragraphs_draws_no_line() {
    assert!(draw(&body(Vec::new())).lines.is_empty());
    let blank = body(vec![
        paragraph(ParagraphProperties::default(), Vec::new()),
        paragraph(ParagraphProperties::default(), vec![run("", 18.0)]),
    ]);
    assert!(draw(&blank).lines.is_empty());
}

#[test]
fn a_newline_run_starts_a_new_line() {
    let broken = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("foo", 18.0), run("\n", 18.0), run("bar", 18.0)],
    )]);
    let flat = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("foo", 18.0), run("bar", 18.0)],
    )]);
    assert_eq!(draw(&broken).lines.len(), 2);
    assert_eq!(draw(&flat).lines.len(), 1);
    // The break is never drawn as a character.
    assert!(
        pieces(&draw(&broken))
            .iter()
            .all(|p| !p.text.contains('\n'))
    );
}

/// PowerPoint breaks a `wrap="none"` body at `<a:br/>` and nowhere else.
#[test]
fn a_line_break_ends_a_line_that_does_not_wrap() {
    let mut broken = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("foo", 18.0), run("\n", 18.0), run("bar", 18.0)],
    )]);
    broken.body_properties.wrap = WrapMode::None;
    assert_eq!(draw(&broken).lines.len(), 2);
    let mut long = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("a line far longer than the box it sits in", 18.0)],
    )]);
    long.body_properties.wrap = WrapMode::None;
    assert_eq!(draw_in(&long, (31.5, 540.0), &dejavu()).lines.len(), 1);
    long.body_properties.wrap = WrapMode::Square;
    assert!(draw_in(&long, (31.5, 540.0), &dejavu()).lines.len() > 1);
}

/// Every baseline is drawn a whole number of points below the block's top,
/// at 11 pt where the lines fall at 23.496 pt and other fractions of one.
#[test]
fn every_baseline_lies_a_whole_point_below_the_blocks_top() {
    let mut b = body(
        (0..4)
            .map(|_| paragraph(ParagraphProperties::default(), vec![run("H", 11.0)]))
            .collect(),
    );
    b.body_properties.margin_top = Emu::new(45_720);
    let drawn = draw(&b);
    assert_eq!(drawn.lines.len(), 4);
    for line in &drawn.lines {
        let below = (line.baseline - 3.6 * PX_PER_PT) / PX_PER_PT;
        assert!((below - below.round()).abs() < 0.01, "{below} pt");
        // Every glyph stands on its line's baseline.
        for glyph in line.pieces.iter().flat_map(|p| &p.glyphs) {
            assert!((glyph.y - line.baseline).abs() < 1e-9);
        }
    }
}

/// A smaller line after a larger one steps by the part of the larger box
/// below its baseline and the part of its own above.
#[test]
fn a_smaller_line_steps_past_the_larger_lines_box() {
    let drawn = estimate(&body(vec![
        paragraph(ParagraphProperties::default(), vec![run("Big", 32.0)]),
        paragraph(ParagraphProperties::default(), vec![run("small", 20.0)]),
    ]));
    let step = drawn.lines[1].baseline - drawn.lines[0].baseline;
    assert!(
        step > 32.0 + 1.0,
        "the step reaches past the 32 pt box: {step}"
    );
}

/// A blank wrapped line (two breaks in a row) is its own paragraph's
/// height: the third glyph lies two 9 pt lines below the second, not a 9 pt
/// and a 24 pt one.
#[test]
fn a_blank_line_takes_its_paragraphs_height_not_the_bodys_default() {
    let measurer = dejavu();
    let drawn = draw_in(
        &body(vec![
            paragraph(ParagraphProperties::default(), vec![run("H", 24.0)]),
            paragraph(ParagraphProperties::default(), vec![run("H\n\nH", 9.0)]),
        ]),
        (960.0, 540.0),
        &measurer,
    );
    assert_eq!(drawn.lines.len(), 3);
    let pitch = 9.0 * PX_PER_PT * measurer.get_line_height_ratio(Some("DejaVu Sans"), None);
    let gap = drawn.lines[2].baseline - drawn.lines[1].baseline;
    assert!(
        (gap - 2.0 * pitch).abs() < PX_PER_PT + 0.01,
        "two 9 pt lines: {gap} against {}",
        2.0 * pitch
    );
}

#[test]
fn a_centred_body_stands_lower_than_one_held_at_the_top() {
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("Hi", 18.0)],
    )]);
    let top = draw(&b).lines[0].baseline;
    b.body_properties.anchor = VerticalAnchor::Ctr;
    let centred = draw(&b).lines[0].baseline;
    b.body_properties.anchor = VerticalAnchor::B;
    let bottom = draw(&b).lines[0].baseline;
    assert!(
        top < centred && centred < bottom,
        "{top} {centred} {bottom}"
    );
}

/// Left, centred and right lines start where their alignment puts them.
#[test]
fn a_line_starts_where_its_alignment_puts_it() {
    let start = |alignment| {
        let props = ParagraphProperties {
            alignment,
            ..ParagraphProperties::default()
        };
        let drawn = estimate(&body(vec![paragraph(props, vec![run("Hello", 18.0)])]));
        let piece = pieces(&drawn)[0].clone();
        (piece.x, piece.width)
    };
    let (left, width) = start(None);
    assert!(left.abs() < 1e-9);
    let (centre, _) = start(Some(ParagraphAlignment::Ctr));
    assert!((centre - (960.0 - width) / 2.0).abs() < 1e-9, "{centre}");
    let (right, _) = start(Some(ParagraphAlignment::R));
    assert!((right - (960.0 - width)).abs() < 1e-9, "{right}");
}

/// `indent` applies to the first line whether or not a bullet is drawn: a
/// hanging indent without a bullet starts at `marL + indent`, a first-line
/// indent further in, a bulleted paragraph's text at `marL` with its bullet
/// in the indent.
#[test]
fn indent_moves_the_first_line_when_no_bullet_is_drawn() {
    let first = |indent: i64, bullet: Option<BulletType>| {
        let props = ParagraphProperties {
            margin_left: Some(Emu::new(342_900)),
            indent: Some(Emu::new(indent)),
            bullet,
            ..ParagraphProperties::default()
        };
        estimate(&body(vec![paragraph(
            props,
            vec![run("first line text", 18.0)],
        )]))
    };
    assert!(pieces(&first(-342_900, None))[0].x.abs() < 0.01);
    assert!((pieces(&first(171_450, None))[0].x - 54.0).abs() < 0.01);
    let bulleted = first(
        -342_900,
        Some(BulletType::Char {
            char: "\u{2022}".to_owned(),
        }),
    );
    assert!((pieces(&bulleted)[0].x - 36.0).abs() < 0.01);
    let Some(DrawnBullet::Text { glyphs, text, .. }) = &bulleted.lines[0].bullet else {
        panic!("a character bullet");
    };
    assert_eq!(text, "\u{2022}");
    // The estimate shapes nothing, so the bullet places no glyph.
    assert!(glyphs.is_empty());
}

/// The text after a tab starts at its stop, measured from the inset.
#[test]
fn the_text_after_a_tab_starts_at_its_stop() {
    let props = ParagraphProperties {
        tab_stops: vec![TabStop {
            position: Emu::new(2_743_200),
            alignment: TabStopAlignment::L,
        }],
        ..ParagraphProperties::default()
    };
    let drawn = draw(&body(vec![paragraph(props, vec![run("H\tH", 18.0)])]));
    let all = pieces(&drawn);
    assert_eq!(all.len(), 2, "{all:?}");
    assert!((all[1].x - all[0].x - 288.0).abs() < 0.05);
    assert!((all[1].glyphs[0].x - all[0].glyphs[0].x - 288.0).abs() < 0.05);
}

/// A centred or right-aligned line holding a tab is placed whole: its
/// start is the edge less its full width.
#[test]
fn a_centred_or_right_aligned_line_with_a_tab_is_placed_whole() {
    for alignment in [ParagraphAlignment::Ctr, ParagraphAlignment::R] {
        let props = ParagraphProperties {
            alignment: Some(alignment),
            tab_stops: vec![TabStop {
                position: Emu::new(2_743_200),
                alignment: TabStopAlignment::L,
            }],
            ..ParagraphProperties::default()
        };
        let drawn = estimate(&body(vec![paragraph(props, vec![run("Name\tRole", 18.0)])]));
        let all = pieces(&drawn);
        let (name, role) = (all[0], all[1]);
        assert!((role.x - name.x - 288.0).abs() < 0.01, "{alignment:?}");
        let end = role.x + role.width;
        match alignment {
            ParagraphAlignment::R => assert!((end - 960.0).abs() < 0.01),
            _ => assert!((f64::midpoint(name.x, end) - 480.0).abs() < 0.01),
        }
    }
}

fn numbered(size: f64, text: &str) -> Paragraph {
    let props = ParagraphProperties {
        bullet: Some(BulletType::AutoNum {
            scheme: AutoNumScheme::ArabicPeriod,
            start_at: 1,
        }),
        // A 19 px hanging indent, as the builder writes one.
        margin_left: Some(Emu::new(180_975)),
        indent: Some(Emu::new(-180_975)),
        ..ParagraphProperties::default()
    };
    paragraph(props, vec![run(text, size)])
}

#[test]
fn a_number_that_fits_its_hanging_indent_leaves_the_text_at_the_margin() {
    let drawn = estimate(&body(vec![numbered(8.0, "small")]));
    assert!((pieces(&drawn)[0].x - 19.0).abs() < 0.01);
}

/// PowerPoint sets the text straight after a number wider than its hanging
/// indent, whatever the default tab spacing: `1.` at 40 pt ends at 32 px.
#[test]
fn a_number_wider_than_its_hanging_indent_is_followed_by_the_text() {
    for tab in [None, Some(Emu::new(457_200))] {
        let mut para = numbered(40.0, "large");
        para.properties.default_tab_size = tab;
        let drawn = estimate(&body(vec![para]));
        assert!((pieces(&drawn)[0].x - 32.0).abs() < 0.01, "{tab:?}");
    }
}

#[test]
fn numbers_count_up_paragraph_by_paragraph() {
    let drawn = estimate(&body(vec![
        numbered(18.0, "first"),
        numbered(18.0, "second"),
    ]));
    let numbers: Vec<String> = drawn
        .lines
        .iter()
        .filter_map(|l| match &l.bullet {
            Some(DrawnBullet::Text { text, .. }) => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(numbers, ["1.", "2."]);
}

/// A right-to-left paragraph hangs its bullet on the right: the number's
/// glyphs end at the right inset and the text ends `marL` in from it.
#[test]
fn a_right_to_left_paragraphs_bullet_is_drawn_right_of_its_text() {
    let mut para = numbered(8.0, "\u{05E9}\u{05DC}\u{05D5}\u{05DD}");
    para.properties.rtl = true;
    let drawn = draw(&body(vec![para]));
    let line = &drawn.lines[0];
    let Some(DrawnBullet::Text { glyphs, .. }) = &line.bullet else {
        panic!("a number");
    };
    let bullet_left = glyphs.iter().map(|g| g.x).fold(f64::MAX, f64::min);
    let bullet_right = glyphs
        .iter()
        .map(|g| g.x + g.advance)
        .fold(f64::MIN, f64::max);
    let text = &line.pieces[0];
    assert!((bullet_right - 960.0).abs() < 0.01, "{bullet_right}");
    assert!(
        (text.x + text.width - 941.0).abs() < 0.01,
        "{}",
        text.x + text.width
    );
    assert!(bullet_left > text.x + text.width, "{bullet_left}");
}

/// A Hebrew number reads in its paragraph's direction: PowerPoint 16.114 for
/// Mac drew 23, `את-`, as `ת`, `א`, `-` left to right in a left-to-right
/// paragraph and as `-`, `ת`, `א` in a right-to-left one
/// (`testing/powerpoint-probes/unprobed-rows`, `effects` slide 16).
#[test]
fn a_hebrew_number_reads_in_its_paragraphs_direction() {
    let order = |rtl: bool| {
        let mut para = numbered(18.0, "n23");
        para.properties.bullet = Some(BulletType::AutoNum {
            scheme: AutoNumScheme::Hebrew2Minus,
            start_at: 23,
        });
        para.properties.rtl = rtl;
        let drawn = draw(&body(vec![para]));
        let Some(DrawnBullet::Text { glyphs, .. }) = &drawn.lines[0].bullet else {
            panic!("a number");
        };
        let mut placed: Vec<(f64, usize)> = glyphs.iter().map(|g| (g.x, g.cluster)).collect();
        placed.sort_by(|a, b| a.0.total_cmp(&b.0));
        placed
            .into_iter()
            .map(|(_, cluster)| cluster)
            .collect::<Vec<usize>>()
    };
    // Clusters 0, 1 and 2 are `א`, `ת` and `-`.
    assert_eq!(order(false), vec![1, 0, 2]);
    assert_eq!(order(true), vec![2, 1, 0]);
}

/// A bullet is drawn in its run's face at its run's size unless it states
/// its own: a `buSzPct` of 50 % halves it.
#[test]
fn a_bullet_takes_its_runs_face_and_size_and_its_own_scale() {
    let bulleted = |pct: Option<f64>| {
        let props = ParagraphProperties {
            bullet: Some(BulletType::Char {
                char: "\u{2022}".to_owned(),
            }),
            bullet_size_pct: pct,
            ..ParagraphProperties::default()
        };
        let drawn = draw(&body(vec![paragraph(props, vec![run("x", 11.0)])]));
        match drawn.lines[0].bullet.clone() {
            Some(DrawnBullet::Text {
                glyphs, size_pt, ..
            }) => (glyphs, size_pt),
            other => panic!("a character bullet, got {other:?}"),
        }
    };
    let (glyphs, size) = bulleted(None);
    assert_eq!(glyphs.len(), 1);
    assert_eq!(glyphs[0].face.family_name().as_deref(), Some("DejaVu Sans"));
    assert!((size - 11.0).abs() < 1e-9);
    let (half, half_size) = bulleted(Some(50_000.0));
    assert!((half_size - 5.5).abs() < 1e-9);
    assert!((half[0].advance * 2.0 - glyphs[0].advance).abs() < 0.01);
}

/// A number takes its run's face, weight and slant whatever its `buFont`
/// names; a character takes its own face and neither the weight nor the
/// slant. The room each is given is its own glyphs'.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/bullet-look`).
#[test]
fn a_number_is_drawn_as_its_run_is_and_a_character_upright_and_plain() {
    let mut resolver = typecore_font::BufferFontResolver::new();
    for (family, file) in [
        ("Liberation Sans", "LiberationSans-Regular.ttf"),
        ("Liberation Sans Italic", "LiberationSans-Italic.ttf"),
        ("Liberation Serif", "LiberationSerif-Regular.ttf"),
    ] {
        resolver.insert(family, app_font(file));
    }
    for (family, file) in [
        ("Liberation Sans", "LiberationSans-Bold.ttf"),
        ("Liberation Serif", "LiberationSerif-Bold.ttf"),
    ] {
        resolver.insert_bold_variant(family, app_font(file));
    }
    let scripts = typecore_font::ScriptFontContext::empty();
    let mapping = typecore_font::FontMapping::new();
    let measurer = typecore_font::PairedTextMeasurer::new(
        &resolver,
        &scripts,
        &mapping,
        typecore_font::CjkPlatform::Other,
    );
    let bullet_of = |bullet: BulletType, bold: bool, italic: bool| {
        let props = ParagraphProperties {
            bullet: Some(bullet),
            bullet_font: Some("Liberation Serif".to_owned()),
            ..ParagraphProperties::default()
        };
        let mut r = run("x", 18.0);
        r.properties.font_family = Some("Liberation Sans".to_owned());
        r.properties.bold = Some(bold);
        r.properties.italic = Some(italic);
        let drawn = draw_in(
            &body(vec![paragraph(props, vec![r])]),
            (540.0, 960.0),
            &measurer,
        );
        let line = &drawn.lines[0];
        let Some(DrawnBullet::Text { glyphs, style, .. }) = &line.bullet else {
            panic!("a bullet of text");
        };
        // With no indent the words follow the bullet.
        let end = glyphs.last().map_or(0.0, |g| g.x + g.advance);
        assert!((line.pieces[0].glyphs[0].x - end).abs() < 1e-6);
        let words = line.pieces[0].glyphs[0].face.clone();
        (glyphs[0].face.clone(), *style, words)
    };
    let number = || BulletType::AutoNum {
        scheme: AutoNumScheme::ArabicPeriod,
        start_at: 1,
    };
    let character = || BulletType::Char {
        char: "\u{2022}".to_owned(),
    };
    for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
        let (face, style, words) = bullet_of(number(), bold, italic);
        assert!(face.same_face(&words), "{bold} {italic}");
        assert_eq!(style, FontStyle { bold, italic });
        let (face, style, _) = bullet_of(character(), bold, italic);
        assert_eq!(face.family_name().as_deref(), Some("Liberation Serif"));
        assert!(face.effective_weight() < 700 && !face.draws_italic());
        assert_eq!(style, FontStyle::default());
    }
}

/// The box a line's gradients are laid over runs across its words: leading
/// spaces in, the spaces it ends in out, its bullet in.
#[test]
fn a_lines_words_leave_out_their_trailing_spaces_and_take_in_the_bullet() {
    let measurer = dejavu();
    let words = |text: &str, bullet: bool| {
        let props = ParagraphProperties {
            bullet: bullet.then(|| BulletType::Char {
                char: "\u{2022}".to_owned(),
            }),
            margin_left: Some(Emu::new(342_900)),
            indent: Some(Emu::new(-342_900)),
            ..ParagraphProperties::default()
        };
        let drawn = draw_in(
            &body(vec![paragraph(props, vec![run(text, 18.0)])]),
            (960.0, 540.0),
            &measurer,
        );
        (drawn.lines[0].words, drawn.lines[0].pieces[0].clone())
    };
    let ((left, right), piece) = words("MM  ", false);
    assert!((left - piece.x).abs() < 1e-9);
    let (_, plain) = words("MM", false);
    assert!((right - (plain.x + plain.width)).abs() < 1e-6, "{right}");
    let ((lead_left, lead_right), _) = words("  MM", false);
    assert!(lead_right - lead_left > right - left + 1.0);
    let ((bullet_left, _), text) = words("MM", true);
    assert!(
        bullet_left.abs() < 1e-9 && text.x > 30.0,
        "{bullet_left} {}",
        text.x
    );
}

/// A Wingdings bullet where no face answers for Wingdings draws the character its letter stands
/// for in the run's faces, never the letter: `u` is drawn as 「◆」 (U+25C6), and its room is
/// measured in the same face. (Liberation Sans holds a `u`, so the chain falling back to it is no
/// answer for Wingdings.)
#[test]
fn a_symbol_face_no_face_answers_for_draws_what_its_letter_stands_for() {
    let mut resolver = typecore_font::BufferFontResolver::new();
    resolver.insert("Liberation Sans", app_font("LiberationSans-Regular.ttf"));
    resolver.insert("Noto Sans CJK KR", app_font("NotoSansCJKkr-Regular.otf"));
    let scripts = typecore_font::ScriptFontContext::empty();
    let mapping = typecore_font::FontMapping::new();
    let measurer = typecore_font::PairedTextMeasurer::new(
        &resolver,
        &scripts,
        &mapping,
        typecore_font::CjkPlatform::Other,
    );
    let props = ParagraphProperties {
        bullet: Some(BulletType::Char {
            char: "u".to_owned(),
        }),
        bullet_font: Some("Wingdings".to_owned()),
        ..ParagraphProperties::default()
    };
    let mut r = run("x", 18.0);
    r.properties.font_family = Some("Liberation Sans".to_owned());
    r.properties.font_family_ea = Some("Noto Sans CJK KR".to_owned());
    let (text, face) =
        crate::paragraph_room::bullet_as_drawn("u", &props, Some(&r.properties), 18.0, &measurer);
    assert_eq!((text.as_ref(), face), ("\u{25C6}", None));
    let drawn = draw_in(
        &body(vec![paragraph(props.clone(), vec![r.clone()])]),
        (540.0, 960.0),
        &measurer,
    );
    let Some(DrawnBullet::Text { glyphs, .. }) = &drawn.lines[0].bullet else {
        panic!("a character bullet");
    };
    assert_eq!(glyphs.len(), 1);
    assert_eq!(
        glyphs[0].face.family_name().as_deref(),
        Some("Noto Sans CJK KR")
    );
    let diamond = measurer.measure_text_width_with_chain(
        "\u{25C6}",
        18.0,
        typecore_font::FontStyle::default(),
        Some("Liberation Sans"),
        Some("Noto Sans CJK KR"),
        None,
    );
    let room = crate::paragraph_room::bullet_width_px(
        "u",
        &props,
        Some(&r.properties),
        18.0,
        &measurer,
        None,
    );
    assert!((room - diamond).abs() < 1e-9, "{room} {diamond}");
}

/// A run in Wingdings where no face answers for it draws what its letters stand for, in the
/// run's East Asian face, one character for each: `u` and `v` as 「◆」 and 「❖」, and a private
/// use character in the symbol slot the same way. A run in a face that answers is untouched.
#[test]
fn a_run_in_a_symbol_face_no_face_answers_for_draws_what_its_letters_stand_for() {
    let mut resolver = typecore_font::BufferFontResolver::new();
    resolver.insert("Liberation Sans", app_font("LiberationSans-Regular.ttf"));
    resolver.insert("Noto Sans CJK KR", app_font("NotoSansCJKkr-Regular.otf"));
    let scripts = typecore_font::ScriptFontContext::empty();
    let mapping = typecore_font::FontMapping::new();
    let measurer = typecore_font::PairedTextMeasurer::new(
        &resolver,
        &scripts,
        &mapping,
        typecore_font::CjkPlatform::Other,
    );
    let drawn_faces = |text: &str, props: &RunProperties| {
        let glyphs = measurer.measure_run_glyphs(
            text,
            18.0,
            typecore_font::FontStyle::default(),
            props,
            None,
        );
        assert_eq!(glyphs.advances.len(), text.chars().count());
        glyphs
            .glyphs
            .iter()
            .map(|g| g.as_ref().and_then(|g| g.face.family_name()))
            .collect::<Vec<_>>()
    };
    let korean = Some("Noto Sans CJK KR".to_owned());
    let letters = RunProperties {
        font_family: Some("Wingdings".to_owned()),
        font_family_ea: Some("Noto Sans CJK KR".to_owned()),
        ..RunProperties::default()
    };
    assert_eq!(
        drawn_faces("uv", &letters),
        vec![korean.clone(), korean.clone()]
    );
    let diamond = measurer.measure_run_width(
        "\u{25C6}\u{2756}",
        18.0,
        typecore_font::FontStyle::default(),
        &RunProperties {
            font_family_ea: Some("Noto Sans CJK KR".to_owned()),
            ..RunProperties::default()
        },
        None,
    );
    let drawn = measurer.measure_run_width(
        "uv",
        18.0,
        typecore_font::FontStyle::default(),
        &letters,
        None,
    );
    assert!((drawn - diamond).abs() < 1e-9, "{drawn} {diamond}");
    let private = RunProperties {
        font_family: Some("Liberation Sans".to_owned()),
        font_family_ea: Some("Noto Sans CJK KR".to_owned()),
        font_family_sym: Some("Wingdings".to_owned()),
        ..RunProperties::default()
    };
    assert_eq!(drawn_faces("\u{F075}", &private), vec![korean]);
    let plain = RunProperties {
        font_family: Some("Liberation Sans".to_owned()),
        ..RunProperties::default()
    };
    assert_eq!(
        drawn_faces("u", &plain),
        vec![Some("Liberation Sans".to_owned())]
    );
}

/// A bullet's `buFont` names its face in both slots: `§`, which a run draws in its East
/// Asian face (`typecore_font::EAST_ASIAN_SYMBOLS`), is the bullet face's own glyph.
/// PowerPoint 16.114 for Mac drew a `§` bullet in Wingdings and in Arial and a `■` bullet
/// in Arial where `buFont` named them, and both in the run's East Asian face, Noto Sans CJK
/// JP, where it named none, under `en-US` and `ja-JP` alike
/// (`testing/powerpoint-probes/vertical-text`, `bullets`).
#[test]
fn a_bullet_font_draws_its_character_in_either_slot() {
    let mut resolver = typecore_font::BufferFontResolver::new();
    resolver.insert("Liberation Sans", app_font("LiberationSans-Regular.ttf"));
    resolver.insert("Noto Sans CJK KR", app_font("NotoSansCJKkr-Regular.otf"));
    let scripts = typecore_font::ScriptFontContext::empty();
    let mapping = typecore_font::FontMapping::new();
    let measurer = typecore_font::PairedTextMeasurer::new(
        &resolver,
        &scripts,
        &mapping,
        typecore_font::CjkPlatform::Other,
    );
    for (bullet_font, drawn_in) in [
        (Some("Liberation Sans"), "Liberation Sans"),
        (None, "Noto Sans CJK KR"),
    ] {
        let props = ParagraphProperties {
            bullet: Some(BulletType::Char {
                char: "§".to_owned(),
            }),
            bullet_font: bullet_font.map(str::to_owned),
            ..ParagraphProperties::default()
        };
        let mut r = run("x", 18.0);
        r.properties.font_family = Some("Liberation Sans".to_owned());
        r.properties.font_family_ea = Some("Noto Sans CJK KR".to_owned());
        let drawn = draw_in(
            &body(vec![paragraph(props, vec![r])]),
            (540.0, 960.0),
            &measurer,
        );
        let Some(DrawnBullet::Text { glyphs, .. }) = &drawn.lines[0].bullet else {
            panic!("a character bullet");
        };
        let face = glyphs[0].face.family_name();
        assert_eq!(face.as_deref(), Some(drawn_in), "{bullet_font:?}");
    }
}
