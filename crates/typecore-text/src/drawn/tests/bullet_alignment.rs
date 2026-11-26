//! Where a bullet stands in a right-aligned or centred paragraph: directly before the first
//! line's text, as far before it as the bullet stands from the text at the margin, whatever
//! `marL` is (PowerPoint 16.114, `testing/powerpoint-probes/bullet-align`: a right-aligned
//! 24 pt "Right" ending at 440.035 pt had its bullet at 365.875 pt with `marL` 36 pt and
//! `indent` -18 pt, `marL` 0 and `indent` +/-18 pt, and `marL` 72 pt; at 347.875 pt with `indent`
//! -36 pt; the text of a centred paragraph is centred in the column behind the bullet's push).

use slideglance_font::text_model::{BulletType, ParagraphAlignment, ParagraphProperties};

use super::*;
use crate::drawn::{DrawnBody, DrawnBullet};

const PX_PER_PT: f64 = 96.0 / 72.0;

/// A one-line paragraph "Right" in a 960 px frame with no insets: aligned `alignment`, `marL`
/// and `indent` in pt, a round bullet.
fn drawn(alignment: ParagraphAlignment, margin_pt: f64, indent_pt: f64, rtl: bool) -> DrawnBody {
    let props = ParagraphProperties {
        alignment: Some(alignment),
        margin_left: Some(Emu::new((margin_pt * 12_700.0) as i64)),
        indent: Some(Emu::new((indent_pt * 12_700.0) as i64)),
        bullet: Some(BulletType::Char {
            char: "\u{2022}".to_owned(),
        }),
        rtl,
        ..ParagraphProperties::default()
    };
    draw(&body(vec![paragraph(props, vec![run("Right", 24.0)])]))
}

/// The bullet's left and right edge and the text's left and right edge, in px.
fn spans(drawn: &DrawnBody) -> ((f64, f64), (f64, f64)) {
    let line = &drawn.lines[0];
    let Some(DrawnBullet::Text { glyphs, .. }) = &line.bullet else {
        panic!("a character bullet");
    };
    let bullet = (
        glyphs.iter().map(|g| g.x).fold(f64::MAX, f64::min),
        glyphs
            .iter()
            .map(|g| g.x + g.advance)
            .fold(f64::MIN, f64::max),
    );
    let text = (
        line.pieces.iter().map(|p| p.x).fold(f64::MAX, f64::min),
        line.pieces
            .iter()
            .map(|p| p.x + p.width)
            .fold(f64::MIN, f64::max),
    );
    (bullet, text)
}

/// A right-aligned line ends at the margin and its bullet stands as far before the text as the
/// hanging indent leaves, whatever `marL` is.
#[test]
fn a_right_aligned_bullet_stands_a_hanging_indent_before_its_text() {
    for (margin, indent, gap_pt) in [
        (36.0, -18.0, 18.0),
        (0.0, -18.0, 18.0),
        (0.0, 18.0, 18.0),
        (72.0, -18.0, 18.0),
        (36.0, -36.0, 36.0),
        (36.0, -54.0, 54.0),
    ] {
        let (bullet, text) = spans(&drawn(ParagraphAlignment::R, margin, indent, false));
        let case = format!("marL {margin} indent {indent}");
        assert!(
            (text.1 - 960.0).abs() < 0.01,
            "{case}: text ends at {}",
            text.1
        );
        assert!(
            (text.0 - bullet.0 - gap_pt * PX_PER_PT).abs() < 0.01,
            "{case}: bullet {bullet:?}, text {text:?}"
        );
    }
}

/// A bullet wider than the hanging indent pushes the text: the text follows the bullet directly.
#[test]
fn a_right_aligned_bullet_wider_than_its_indent_stands_directly_before_the_text() {
    let (bullet, text) = spans(&drawn(ParagraphAlignment::R, 0.0, 0.0, false));
    assert!((text.1 - 960.0).abs() < 0.01);
    assert!((bullet.1 - text.0).abs() < 0.01, "{bullet:?} {text:?}");
}

/// A centred line is centred behind the bullet's push: the text in the column from the first
/// line's start to the margin, the bullet before it.
#[test]
fn a_centred_bullet_stands_before_the_text_centred_behind_its_push() {
    // (marL, indent, where the text's column starts, px)
    for (margin, indent, column_start) in [
        (36.0, -18.0, 48.0),
        (0.0, 18.0, 24.0),
        (0.0, -18.0, 24.0),
        (36.0, -54.0, 72.0),
    ] {
        let (bullet, text) = spans(&drawn(ParagraphAlignment::Ctr, margin, indent, false));
        let case = format!("marL {margin} indent {indent}");
        let centre = (text.0 + text.1) / 2.0;
        assert!(
            (centre - (column_start + 960.0) / 2.0).abs() < 0.01,
            "{case}: text {text:?} in a column from {column_start}"
        );
        assert!(
            (text.0 - bullet.0 - indent.abs() * PX_PER_PT).abs() < 0.01,
            "{case}: bullet {bullet:?}, text {text:?}"
        );
    }
    // The bullet and the text it pushes are centred as one: the text starts at the bullet's end.
    let (bullet, text) = spans(&drawn(ParagraphAlignment::Ctr, 0.0, 0.0, false));
    assert!((bullet.1 - text.0).abs() < 0.01, "{bullet:?} {text:?}");
    let width = bullet.1 - bullet.0;
    assert!(
        ((text.0 + text.1) / 2.0 - (width + 960.0) / 2.0).abs() < 0.01,
        "{bullet:?} {text:?}"
    );
}

/// A start-aligned paragraph keeps its bullet at the margin.
#[test]
fn a_left_aligned_bullet_stays_at_the_margin() {
    let (bullet, text) = spans(&drawn(ParagraphAlignment::L, 36.0, -18.0, false));
    assert!(
        (bullet.0 - 24.0).abs() < 0.01 && (text.0 - 48.0).abs() < 0.01,
        "{bullet:?} {text:?}"
    );
}

/// A right-to-left paragraph aligned to its end (the left) mirrors the rule: the bullet stands
/// the same distance past the text's right end.
#[test]
fn an_end_aligned_right_to_left_bullet_stands_past_the_texts_right_end() {
    let (bullet, text) = spans(&drawn(ParagraphAlignment::L, 36.0, -18.0, true));
    assert!(
        (bullet.0 - text.1 - (18.0 * PX_PER_PT - (bullet.1 - bullet.0))).abs() < 0.01,
        "{bullet:?} {text:?}"
    );
    assert!(text.0.abs() < 0.01, "{text:?}");
}
