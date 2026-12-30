//! The visual order of a line's segments, from the Unicode
//! Bidirectional Algorithm.
//!
//! A line is laid out from segments in logical order, the order the
//! characters were typed, and drawn in visual order, the order a reader
//! sees them. For a left-to-right paragraph the two are the same; for an
//! Arabic or Hebrew paragraph they are reversed, and for a line mixing
//! the two, digits in Arabic, a Latin name in Hebrew, the runs of each
//! direction are reversed at their own level. The glyphs inside one
//! segment are already in visual order, because [`crate::shaping`]
//! shapes a right-to-left segment right to left; what this module
//! orders is the segments themselves.

use crate::text_model::ParagraphAlignment;
use crate::text_model::ParagraphProperties;
use unicode_bidi::{BidiInfo, Level};

/// The visual order of `segments`, as indices into it.
///
/// `segments` are one line's texts in logical order. `rtl` is the
/// paragraph's own direction, `<a:pPr @rtl>`; a paragraph not marked
/// takes the direction of its first strong character, which is what
/// the algorithm's rules P2 and P3 say. Each segment takes the
/// embedding level of its first character, and the sequence of levels
/// is reversed by rule L2: every maximal run of segments at or above
/// each level, from the highest down to the lowest odd one.
#[must_use]
pub fn visual_order(segments: &[&str], rtl: bool) -> Vec<usize> {
    if segments.len() < 2 && !rtl {
        return (0..segments.len()).collect();
    }
    let text: String = segments.concat();
    if text.is_empty() {
        return (0..segments.len()).collect();
    }
    let base = if rtl { Some(Level::rtl()) } else { None };
    let info = BidiInfo::new(&text, base);
    let levels = &info.levels;
    let mut offset = 0;
    let mut segment_levels: Vec<u8> = Vec::with_capacity(segments.len());
    for segment in segments {
        // The level at the segment's first byte; an empty segment takes
        // the paragraph's, which reverses it with its neighbours, and so
        // does a tab, a segment separator that rule L1 resets to the
        // paragraph's level: in a right-to-left line the text on either
        // side of a tab is drawn on the other side of it.
        let level = if segment.starts_with('\t') {
            paragraph_level(&info, rtl)
        } else {
            levels
                .get(offset)
                .map_or_else(|| paragraph_level(&info, rtl), Level::number)
        };
        segment_levels.push(level);
        offset += segment.len();
    }
    reverse_runs(&segment_levels)
}

/// The order a line of a paragraph reading `rtl` shows the characters of `text` in, left to
/// right, as indexes into its characters: rules X to L2 with the paragraph's level given
/// rather than found, since a list's number reads in its paragraph's direction.
///
/// PowerPoint 16.114 for Mac drew the Hebrew number 23, `את-`, as `ת`, `א`, `-` left to right
/// in a left-to-right paragraph and as `-`, `ת`, `א` in a right-to-left one
/// (`testing/powerpoint-probes/unprobed-rows`, `effects` slide 16).
#[must_use]
pub fn visual_chars(text: &str, rtl: bool) -> Vec<usize> {
    let base = if rtl { Level::rtl() } else { Level::ltr() };
    let info = BidiInfo::new(text, Some(base));
    let levels: Vec<u8> = text
        .char_indices()
        .map(|(at, _)| info.levels.get(at).map_or(base.number(), Level::number))
        .collect();
    reverse_runs(&levels)
}

/// The embedding level of every character of `text`, one paragraph's
/// characters in logical order, `rtl` its own direction as in
/// [`visual_order`]: an odd level reads right to left. A tab takes the
/// paragraph's level (rule L1), as [`visual_order`] places it.
#[must_use]
pub fn char_levels(text: &str, rtl: bool) -> Vec<u8> {
    if text.is_empty() {
        return Vec::new();
    }
    let base = if rtl { Some(Level::rtl()) } else { None };
    let info = BidiInfo::new(text, base);
    let paragraph = paragraph_level(&info, rtl);
    text.char_indices()
        .map(|(at, c)| match c {
            '\t' => paragraph,
            _ => info.levels.get(at).map_or(paragraph, Level::number),
        })
        .collect()
}

/// Whether a paragraph of `text` reads right to left: `rtl`, its own
/// `<a:pPr @rtl>`, or its first strong character (rules P2 and P3).
#[must_use]
pub fn base_is_rtl(text: &str, rtl: bool) -> bool {
    if rtl {
        return true;
    }
    let info = BidiInfo::new(text, None);
    paragraph_level(&info, rtl) % 2 == 1
}

/// The paragraph's base level: the one the algorithm resolved for the
/// first paragraph of `info`, or the direction asked for.
fn paragraph_level(info: &BidiInfo<'_>, rtl: bool) -> u8 {
    info.paragraphs
        .first()
        .map_or_else(|| u8::from(rtl), |p| p.level.number())
}

/// Rule L2 over one level per unit: from the highest level down to the
/// lowest odd level, reverse every maximal run of units at or above it.
fn reverse_runs(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    let Some(&highest) = levels.iter().max() else {
        return order;
    };
    let lowest_odd = levels
        .iter()
        .copied()
        .filter(|l| l % 2 == 1)
        .min()
        .unwrap_or(highest + 1);
    let mut level = highest;
    while level >= lowest_odd && level > 0 {
        let mut i = 0;
        while i < order.len() {
            if levels[order[i]] >= level {
                let start = i;
                while i < order.len() && levels[order[i]] >= level {
                    i += 1;
                }
                order[start..i].reverse();
            } else {
                i += 1;
            }
        }
        level -= 1;
    }
    order
}

/// The alignment a paragraph's lines stand at: its own, or the right edge
/// for a right-to-left paragraph that states none, which is where
/// PowerPoint starts such a paragraph's lines. The lines of a justified or
/// distributed right-to-left paragraph ([`ParagraphAlignment::spreads`])
/// start at the right edge too: `PowerPoint` 16 drew `AB<tab>CD` in an
/// `algn="just"` `rtl="1"` paragraph where it drew the `algn="r"` one.
#[must_use]
pub fn effective_alignment(props: &ParagraphProperties) -> Option<ParagraphAlignment> {
    if props.rtl && props.alignment.is_none_or(ParagraphAlignment::spreads) {
        return Some(ParagraphAlignment::R);
    }
    props.alignment
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Hebrew number, `את-`, laid out in a left-to-right and a right-to-left
    /// paragraph (`testing/powerpoint-probes/unprobed-rows`, `effects` slide 16).
    #[test]
    fn a_number_reads_in_the_direction_it_is_given() {
        let number = "\u{05D0}\u{05EA}-";
        assert_eq!(visual_chars(number, false), vec![1, 0, 2]);
        assert_eq!(visual_chars(number, true), vec![2, 1, 0]);
    }

    #[test]
    fn a_left_to_right_line_keeps_its_order() {
        assert_eq!(visual_order(&["Readable ", "text"], false), vec![0, 1]);
    }

    /// An Arabic paragraph's segments are read right to left, so the
    /// first logical segment is drawn last.
    #[test]
    fn a_right_to_left_line_reverses_its_segments() {
        let arabic = "\u{0639}\u{0631}\u{0628}\u{064A}";
        assert_eq!(visual_order(&[arabic, " ", arabic], true), vec![2, 1, 0]);
        // Marked by its first strong character when the paragraph says nothing.
        assert_eq!(visual_order(&[arabic, " ", arabic], false), vec![2, 1, 0]);
    }

    /// Digits inside Arabic stay left to right: they take a higher even
    /// level and are reversed back into reading order by rule L2.
    #[test]
    fn a_number_inside_a_right_to_left_line_reads_left_to_right() {
        let arabic = "\u{0639}\u{0631}\u{0628}";
        let order = visual_order(&[arabic, " ", "12", " ", arabic], true);
        assert_eq!(order, vec![4, 3, 2, 1, 0]);
        // A Latin word beside a number in the same run: the two stay in
        // their own order inside the reversed line.
        let order = visual_order(&[arabic, " ", "ab", " ", "12", " ", arabic], true);
        assert_eq!(order, vec![6, 5, 2, 3, 4, 1, 0]);
    }

    /// A tab takes the paragraph's level (rule L1), so the Latin words
    /// on either side of it in a right-to-left line are drawn in reverse
    /// order, as `PowerPoint` draws `AB<tab>CD<tab>EF` with `EF` leftmost.
    #[test]
    fn a_tab_in_a_right_to_left_line_takes_the_paragraphs_level() {
        let order = visual_order(&["AB", "\t", "CD", "\t", "EF"], true);
        assert_eq!(order, vec![4, 3, 2, 1, 0]);
        let order = visual_order(&["AB", "\t", "CD"], false);
        assert_eq!(order, vec![0, 1, 2]);
    }

    /// Each character's level: Hebrew odd inside a left-to-right line,
    /// digits even inside a right-to-left one, a tab at the paragraph's.
    #[test]
    fn every_character_takes_its_own_level() {
        let hebrew = "\u{05D0}\u{05D1}";
        assert_eq!(
            char_levels(&format!("ab {hebrew} c"), false),
            [0, 0, 0, 1, 1, 0, 0]
        );
        assert_eq!(char_levels(&format!("{hebrew} 12"), true), [1, 1, 1, 2, 2]);
        assert_eq!(char_levels("AB\tCD", true), [2, 2, 1, 2, 2]);
        assert!(char_levels("", true).is_empty());
    }

    #[test]
    fn a_right_to_left_paragraph_stating_no_alignment_is_right_aligned() {
        let mut props = ParagraphProperties::default();
        assert_eq!(effective_alignment(&props), None);
        props.rtl = true;
        assert_eq!(effective_alignment(&props), Some(ParagraphAlignment::R));
        props.alignment = Some(ParagraphAlignment::Ctr);
        assert_eq!(effective_alignment(&props), Some(ParagraphAlignment::Ctr));
        for spread in [
            ParagraphAlignment::Just,
            ParagraphAlignment::JustLow,
            ParagraphAlignment::Dist,
            ParagraphAlignment::ThaiDist,
        ] {
            let mut props = ParagraphProperties {
                alignment: Some(spread),
                rtl: true,
                ..ParagraphProperties::default()
            };
            assert_eq!(effective_alignment(&props), Some(ParagraphAlignment::R));
            props.rtl = false;
            assert_eq!(effective_alignment(&props), Some(spread));
        }
    }
}
