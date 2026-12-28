//! A bullet's place and number (SlideGlance 1's `text/bullet.rs` tests):
//! where the text behind a bullet starts, where PowerPoint puts a bullet
//! for each margin and indent, the square a picture bullet draws in, and
//! how auto-numbers count across paragraphs and levels.

use std::sync::Arc;

use typecore_font::text_model::{AutoNumScheme, BulletType, ParagraphProperties};
use typecore_units::Emu;

use crate::paragraph_room::{
    AutoNumCounters, ParagraphColumn, first_line_text_x, picture_bullet_size_px,
};

fn numbered(scheme: AutoNumScheme, start_at: u32, level: u8) -> ParagraphProperties {
    ParagraphProperties {
        bullet: Some(BulletType::AutoNum { scheme, start_at }),
        level,
        ..ParagraphProperties::default()
    }
}

fn plain(level: u8) -> ParagraphProperties {
    ParagraphProperties {
        level,
        ..ParagraphProperties::default()
    }
}

/// The bullet each of `paras` (properties, whether it holds text) draws,
/// counted in order.
fn count(paras: &[(ParagraphProperties, bool)]) -> Vec<Option<String>> {
    let mut counters = AutoNumCounters::new();
    paras
        .iter()
        .map(|(props, has_text)| counters.next_bullet(props, *has_text))
        .collect()
}

fn some(labels: &[&str]) -> Vec<Option<String>> {
    labels
        .iter()
        .map(|l| (!l.is_empty()).then(|| (*l).to_owned()))
        .collect()
}

#[test]
fn text_stays_at_the_margin_when_the_bullet_fits_its_indent() {
    assert_eq!(first_line_text_x(30.0, 28.0), 30.0);
}

/// PowerPoint sets `(10)Text` with the text at the number's end, whatever
/// the default tab spacing and the tab list say.
#[test]
fn text_follows_a_bullet_that_overruns_its_indent() {
    assert!((first_line_text_x(30.0, 40.0) - 40.0).abs() < 1e-9);
    assert!((first_line_text_x(30.0, 150.0) - 150.0).abs() < 1e-9);
}

/// Where PowerPoint puts a bullet and the text behind it for each `marL`
/// and `indent`, measured in a text box with no insets, and the same
/// mirrored for a right-to-left paragraph.
#[test]
fn bullet_and_text_stand_where_powerpoint_puts_them() {
    for ((margin, indent), (bullet, text)) in [
        ((0, 324_000), (0.0, 34.0)),
        ((228_600, 324_000), (24.0, 58.0)),
        ((228_600, -324_000), (0.0, 34.0)),
        ((324_000, -324_000), (0.0, 34.0)),
        ((0, -324_000), (0.0, 34.0)),
    ] {
        let mut props = ParagraphProperties {
            margin_left: Some(Emu::new(margin)),
            indent: Some(Emu::new(indent)),
            ..ParagraphProperties::default()
        };
        let column = ParagraphColumn::new(&props, 800.0, 0.0, 0.0);
        let case = format!("marL {margin} indent {indent}");
        assert!(
            (column.bullet_anchor - bullet).abs() < 0.1,
            "{case}: {column:?}"
        );
        let text_x = column.left + column.bullet_text_offset;
        assert!((text_x - text).abs() < 0.1, "{case}: text at {text_x}");
        props.rtl = true;
        let mirrored = ParagraphColumn::new(&props, 800.0, 0.0, 0.0);
        assert!(
            (mirrored.bullet_anchor - (800.0 - bullet)).abs() < 0.1,
            "{case} rtl"
        );
        let text_x = mirrored.right - mirrored.bullet_text_offset;
        assert!(
            (text_x - (800.0 - text)).abs() < 0.1,
            "{case} rtl: {text_x}"
        );
    }
}

/// The square PowerPoint draws a picture bullet in: 12.5 pt beside 18 pt
/// text, 25 pt beside 36 pt, and 37.5 pt at `buSzPct` 150% of 36 pt.
#[test]
fn a_picture_bullet_is_the_bullet_size_over_one_point_four_four() {
    for (text_pt, pct, side_pt) in [
        (18.0, None, 12.5),
        (36.0, None, 25.0),
        (36.0, Some(150_000.0), 37.5),
    ] {
        let props = ParagraphProperties {
            bullet: Some(BulletType::Picture {
                bytes: Arc::from(*b"\x89PNG"),
                mime: "image/png".into(),
            }),
            bullet_size_pct: pct,
            ..ParagraphProperties::default()
        };
        let side = picture_bullet_size_px(&props, text_pt).expect("a picture bullet");
        assert!(
            (side - side_pt * 96.0 / 72.0).abs() < 1e-9,
            "{text_pt} pt {pct:?}: {side}"
        );
    }
}

#[test]
fn counts_consecutive_paragraphs_from_start_at() {
    let p = numbered(AutoNumScheme::ArabicPeriod, 4, 0);
    assert_eq!(
        count(&[(p.clone(), true), (p.clone(), true), (p, true)]),
        some(&["4.", "5.", "6."])
    );
}

#[test]
fn a_paragraph_without_a_number_restarts_the_sequence() {
    let p = numbered(AutoNumScheme::ArabicParenR, 1, 0);
    assert_eq!(
        count(&[
            (p.clone(), true),
            (p.clone(), true),
            (plain(0), true),
            (p, true)
        ]),
        some(&["1)", "2)", "", "1)"])
    );
}

#[test]
fn an_empty_paragraph_neither_counts_nor_interrupts() {
    let p = numbered(AutoNumScheme::RomanUcPeriod, 1, 0);
    assert_eq!(
        count(&[(p.clone(), true), (p.clone(), false), (p, true)]),
        some(&["I.", "", "II."])
    );
}

#[test]
fn numbers_each_level_apart_and_restarts_a_sub_list_under_the_next_item() {
    let outer = numbered(AutoNumScheme::ArabicPeriod, 1, 0);
    let inner = numbered(AutoNumScheme::AlphaLcParenR, 1, 1);
    assert_eq!(
        count(&[
            (outer.clone(), true),
            (inner.clone(), true),
            (inner.clone(), true),
            (outer, true),
            (inner, true),
        ]),
        some(&["1.", "a)", "b)", "2.", "a)"])
    );
}

#[test]
fn another_scheme_or_start_at_the_same_level_starts_over() {
    assert_eq!(
        count(&[
            (numbered(AutoNumScheme::CircleNumDbPlain, 1, 0), true),
            (numbered(AutoNumScheme::CircleNumDbPlain, 1, 0), true),
            (numbered(AutoNumScheme::ArabicPeriod, 1, 0), true),
            (numbered(AutoNumScheme::ArabicPeriod, 7, 0), true),
        ]),
        some(&["①", "②", "1.", "7."])
    );
}

#[test]
fn a_character_bullet_draws_its_character_and_ends_the_sequence() {
    let n = numbered(AutoNumScheme::ArabicPeriod, 1, 0);
    let dot = ParagraphProperties {
        bullet: Some(BulletType::Char { char: "•".into() }),
        ..ParagraphProperties::default()
    };
    assert_eq!(
        count(&[(n.clone(), true), (dot, true), (n, true)]),
        some(&["1.", "•", "1."])
    );
}
