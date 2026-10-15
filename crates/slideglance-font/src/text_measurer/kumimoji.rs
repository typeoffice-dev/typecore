//! Kumimoji (horizontal-in-vertical) pieces and their row sizes.

use super::*;

/// A piece of a `kumimoji` run in an upright body: a run of ASCII digits,
/// which stand upright two to a row, or other text, which turns with the
/// line as in any vertical body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KumimojiPiece<'a> {
    /// ASCII digits, paired from the first.
    Digits(&'a str),
    /// Anything else, turned with the line.
    Turned(&'a str),
}

/// `text` cut into its digit runs and the text between them.
///
/// PowerPoint draws a `kumimoji="1"` run in an `eaVert` body with its
/// digits upright and set across the column two to a row, paired from
/// the start of each digit run (`1`, `12`, `12|3`, `12|34|5`), and its
/// Latin letters turned as ordinary Latin; the same in Japanese, Korean
/// and both Chinese faces (T2's `kerning` probe, slides 5 and 6).
#[must_use]
pub fn kumimoji_pieces(text: &str) -> Vec<KumimojiPiece<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut digits = None;
    for (at, ch) in text.char_indices() {
        let is_digit = ch.is_ascii_digit();
        if digits != Some(is_digit) {
            if at > start {
                out.push(piece(&text[start..at], digits == Some(true)));
            }
            start = at;
            digits = Some(is_digit);
        }
    }
    if start < text.len() {
        out.push(piece(&text[start..], digits == Some(true)));
    }
    out
}

pub(super) fn piece(text: &str, digits: bool) -> KumimojiPiece<'_> {
    if digits {
        KumimojiPiece::Digits(text)
    } else {
        KumimojiPiece::Turned(text)
    }
}

/// How many rows a run of `digits` takes, two digits to a row.
#[must_use]
pub fn kumimoji_rows(digits: &str) -> f64 {
    digits.chars().count().div_ceil(2) as f64
}

/// How far one row of upright digits steps down the column, in px: the
/// face's row ([`TextMeasurer::kumimoji_row`]) at the run's size.
#[must_use]
pub fn kumimoji_row_px(
    measurer: &dyn TextMeasurer,
    font_size_pt: f64,
    props: &RunProperties,
) -> f64 {
    font_size_pt
        * (96.0 / 72.0)
        * measurer.kumimoji_row(
            props
                .font_family_ea
                .as_deref()
                .or(props.font_family.as_deref()),
            props.font_family_ea.as_deref(),
        )
}
