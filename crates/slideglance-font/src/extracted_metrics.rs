// Mixed-case proper nouns (Malgun Gothic / Yu Gothic / DengXian) make
// doc-link linting noisy without code-clarity benefit.
#![allow(clippy::doc_markdown)]

//! Metrics extracted from the font files a deck may name, for laying text out
//! as the named face would when that face is not installed.
//!
//! The table covers the Office faces of all four CJK scripts (Korean,
//! Japanese, Simplified and Traditional Chinese) with the same depth, the
//! Latin Office faces, the symbol and math faces decks name (Wingdings,
//! Symbol, Cambria Math), and the metric-compatible and Noto faces the
//! renderer substitutes. Each face carries its vertical metrics and the advance of
//! every character it maps in the covered blocks, and the characters it draws
//! in a vertical form when they stand upright.
//!
//! The Office faces are read from the copies Office for Mac installs. Their
//! advances equal the Windows copies'; some vertical metrics do not (the
//! `hhea` values of Calibri, the Windows ascent and descent of DengXian, the
//! `hhea` line gap of Batang, Gulim, Dotum, Gungsuh, MingLiU, SimHei and
//! KaiTi), so a line height taken from these rows is the Mac one.
//!
//! `data/extract-metrics.py` writes the table as `data/extracted-metrics.tsv`
//! from the font files listed in `data/extract-metrics.toml`; `build.rs`
//! turns it into the `FACES` below and the packed advances.

include!(concat!(env!("OUT_DIR"), "/extracted_metrics.rs"));

/// Advances of every face, as little-endian u16s. See [`Face::widths_at`].
static WIDTHS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/extracted_widths.bin"));

/// Number of per-character advances each face stores for U+0020..U+00FF.
const BASIC_LEN: usize = 0xE0;

/// One face: a family at one weight, upright or italic.
///
/// Every length is in font units of [`Face::units_per_em`].
#[derive(Debug)]
pub struct Face {
    /// Typographic family name in English (name ID 16, else 1).
    pub family: &'static str,
    /// Other names the face answers to: its legacy family and full names and
    /// the localized ones (「맑은 고딕」, 「ＭＳ ゴシック」).
    pub aliases: &'static [&'static str],
    /// OS/2 weight class.
    pub weight: u16,
    /// Whether the face is italic or oblique.
    pub italic: bool,
    /// Em square.
    pub units_per_em: u16,
    /// `hhea` ascender.
    pub ascender: i16,
    /// `hhea` descender (negative).
    pub descender: i16,
    /// `hhea` line gap.
    pub line_gap: i16,
    /// OS/2 typographic ascender.
    pub typo_ascender: i16,
    /// OS/2 typographic descender (negative).
    pub typo_descender: i16,
    /// OS/2 typographic line gap.
    pub typo_line_gap: i16,
    /// OS/2 Windows ascent.
    pub win_ascent: u16,
    /// OS/2 Windows descent (positive).
    pub win_descent: u16,
    /// OS/2 `USE_TYPO_METRICS`: the typographic values set the line.
    pub use_typo_metrics: bool,
    /// Height of a capital letter.
    pub cap_height: i16,
    /// Height of a lowercase `x`.
    pub x_height: i16,
    /// The characters PowerPoint draws in a vertical form when they stand
    /// upright, each with the character whose vertical form it is drawn as,
    /// ordered by the first: PowerPoint's reading of the face's `vert`
    /// lookups ([`crate::shaping::VerticalForms`]), so a face drawing in its
    /// stead draws the same forms.
    pub vertical_forms: &'static [(char, char)],
    /// Offset, in u16s, of this face's advances in the packed blob: 224 for
    /// U+0020..U+00FF (0 where unmapped), then `block_count` (first, last,
    /// advance) triples, then `exception_count` (character, advance) pairs.
    widths_at: usize,
    block_count: usize,
    exception_count: usize,
}

impl Face {
    /// Advance of `c` in font units, or `None` when the face does not map it
    /// or it lies outside the covered blocks.
    ///
    /// A character in a covered block takes its exception when it has one and
    /// the block's usual advance otherwise. The table records only characters
    /// the face maps, so a character inside a block's range the face does not
    /// map answers the usual advance; text in that character is drawn in
    /// another face, whose advance is the one that counts.
    #[must_use]
    pub fn advance(&self, c: char) -> Option<u16> {
        let cp = u32::from(c);
        if (0x20..0x100).contains(&cp) {
            let index = usize::try_from(cp - 0x20).ok()?;
            return match Self::word(self.widths_at + index) {
                0 => None,
                advance => Some(advance),
            };
        }
        let cp = u16::try_from(cp).ok()?;
        let blocks_at = self.widths_at + BASIC_LEN;
        let usual = (0..self.block_count).find_map(|i| {
            let at = blocks_at + i * 3;
            let (first, last) = (Self::word(at), Self::word(at + 1));
            (first..=last).contains(&cp).then(|| Self::word(at + 2))
        })?;
        let exceptions_at = blocks_at + self.block_count * 3;
        let (mut low, mut high) = (0, self.exception_count);
        while low < high {
            let mid = usize::midpoint(low, high);
            let key = Self::word(exceptions_at + mid * 2);
            match key.cmp(&cp) {
                std::cmp::Ordering::Less => low = mid + 1,
                std::cmp::Ordering::Greater => high = mid,
                std::cmp::Ordering::Equal => return Some(Self::word(exceptions_at + mid * 2 + 1)),
            }
        }
        Some(usual)
    }

    fn word(index: usize) -> u16 {
        let at = index * 2;
        u16::from_le_bytes([WIDTHS[at], WIDTHS[at + 1]])
    }
}

/// Every extracted face.
#[must_use]
pub fn extracted_faces() -> &'static [Face] {
    FACES
}

/// The extracted face that best stands for `name` at `weight` and `italic`,
/// or `None` when no face answers to the name.
///
/// `name` matches a family or an alias, ignoring ASCII case. A name that is
/// one face's own alias (「Calibri Light」, 「Yu Gothic Bold」) keeps to the
/// faces carrying it; among the candidates the italic match comes first and
/// then the nearest weight.
#[must_use]
pub fn extracted_face(name: &str, weight: u16, italic: bool) -> Option<&'static Face> {
    let by_alias: Vec<&Face> = FACES
        .iter()
        .filter(|f| f.aliases.iter().any(|a| a.eq_ignore_ascii_case(name)))
        .collect();
    let candidates: Vec<&Face> = if by_alias.is_empty() {
        FACES
            .iter()
            .filter(|f| f.family.eq_ignore_ascii_case(name))
            .collect()
    } else {
        by_alias
    };
    candidates
        .into_iter()
        .min_by_key(|f| (f.italic != italic, f.weight.abs_diff(weight)))
}

/// Characters the width comparison sets: Latin letters, digits and space,
/// then Hangul, kana, ideographs and CJK punctuation. CJK equality: the
/// sample carries the characters of all four scripts, and each comparison
/// counts only those both faces map.
const WIDTH_SAMPLE: &str = " 0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ\
                            가나다한글あいかアイカ漢字文中國語。、「」";

/// How much wider (positive) or narrower (negative) text set in `drawn`
/// comes out than the same text set in `named`, in whole percent, both at
/// Regular weight and upright.
///
/// The widths are summed in em over `WIDTH_SAMPLE`, counting only the
/// characters both faces map. `None` when either family is not in the
/// table or the two share no character.
#[must_use]
pub fn width_change_percent(named: &str, drawn: &str) -> Option<i16> {
    let named = extracted_face(named, 400, false)?;
    let drawn = extracted_face(drawn, 400, false)?;
    let (mut named_em, mut drawn_em) = (0.0_f64, 0.0_f64);
    for c in WIDTH_SAMPLE.chars() {
        if let (Some(a), Some(b)) = (named.advance(c), drawn.advance(c)) {
            named_em += f64::from(a) / f64::from(named.units_per_em);
            drawn_em += f64::from(b) / f64::from(drawn.units_per_em);
        }
    }
    if named_em <= 0.0 {
        return None;
    }
    let percent = ((drawn_em / named_em - 1.0) * 100.0).round();
    // The ratio of two positive sums of advances stays far inside i16.
    #[allow(clippy::cast_possible_truncation)]
    Some(percent as i16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_blob_is_exactly_the_faces_advances() {
        let last = FACES.last().expect("the table has faces");
        let words = last.widths_at + BASIC_LEN + last.block_count * 3 + last.exception_count * 2;
        assert_eq!(WIDTHS.len(), words * 2);
    }

    #[test]
    fn exceptions_are_sorted_for_the_binary_search() {
        for face in FACES {
            let at = face.widths_at + BASIC_LEN + face.block_count * 3;
            let keys: Vec<u16> = (0..face.exception_count)
                .map(|i| Face::word(at + i * 2))
                .collect();
            assert!(
                keys.windows(2).all(|w| w[0] < w[1]),
                "{} {}",
                face.family,
                face.weight
            );
        }
    }

    #[test]
    fn calibri_latin_advances_match_the_font() {
        let face = extracted_face("Calibri", 400, false).expect("Calibri is extracted");
        assert_eq!(face.units_per_em, 2048);
        // Calibri Regular: A = 1185, space = 463 in its hmtx.
        assert_eq!(face.advance('A'), Some(1185));
        assert_eq!(face.advance(' '), Some(463));
    }

    #[test]
    fn a_style_family_name_resolves_to_its_weight() {
        let light = extracted_face("Calibri Light", 400, false).expect("alias resolves");
        assert_eq!((light.family, light.weight), ("Calibri", 300));
        let bold = extracted_face("Calibri", 700, false).expect("bold is extracted");
        assert_eq!(bold.weight, 700);
    }

    /// CJK equality: an Office face of each of the four scripts resolves by
    /// its English and its localized name, and sets a CJK ideograph or a
    /// Hangul syllable on the full em.
    #[test]
    fn every_cjk_script_has_its_office_face() {
        let cases = [
            ("Malgun Gothic", "맑은 고딕", '한'),
            ("MS Gothic", "ＭＳ ゴシック", '漢'),
            ("Microsoft YaHei", "微软雅黑", '汉'),
            ("Microsoft JhengHei", "微軟正黑體", '漢'),
        ];
        for (english, localized, c) in cases {
            let face = extracted_face(english, 400, false).expect(english);
            let local = extracted_face(localized, 400, false).expect(localized);
            assert_eq!(face.family, local.family, "{localized}");
            assert_eq!(face.advance(c), Some(face.units_per_em), "{english} {c}");
        }
    }

    /// CJK equality: the Noto fallback of each script and letterform is
    /// extracted, so none of the eight cells relies on another's values.
    #[test]
    fn every_noto_cjk_cell_is_extracted() {
        for family in [
            "Noto Sans JP",
            "Noto Sans KR",
            "Noto Sans SC",
            "Noto Sans TC",
            "Noto Serif JP",
            "Noto Serif KR",
            "Noto Serif SC",
            "Noto Serif TC",
        ] {
            let face = extracted_face(family, 400, false).expect(family);
            assert_eq!(face.weight, 400, "{family}");
            assert!(face.advance('A').is_some(), "{family}");
        }
    }

    /// The metric-compatible faces the renderer substitutes are extracted
    /// at every weight and slant, and set the Latin letters, digits and
    /// space on the advances of the face they stand for: Arimo on Arial's,
    /// Tinos on Times New Roman's, and Cousine on Courier New's 1229 units
    /// for every printable ASCII character.
    #[test]
    fn the_metric_clones_set_their_office_faces_advances_at_every_style() {
        const SAMPLE: &str = " 0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
        for (weight, italic) in [(400, false), (400, true), (700, false), (700, true)] {
            for (clone, office) in [("Arimo", "Arial"), ("Tinos", "Times New Roman")] {
                let ours = extracted_face(clone, weight, italic).expect(clone);
                let theirs = extracted_face(office, weight, italic).expect(office);
                assert_eq!((ours.weight, ours.italic), (weight, italic), "{clone}");
                for c in SAMPLE.chars() {
                    assert_eq!(ours.advance(c), theirs.advance(c), "{clone} {weight} {c}");
                }
            }
            let cousine = extracted_face("Cousine", weight, italic).expect("Cousine");
            assert_eq!((cousine.weight, cousine.italic), (weight, italic));
            for c in (0x20_u8..0x7F).map(char::from) {
                assert_eq!(cousine.advance(c), Some(1229), "Cousine {weight} {c}");
            }
        }
    }

    /// The symbol and math faces the corpus decks name are extracted from
    /// Office's copies: Wingdings sets its bullets `l` and `n` (a disc and
    /// a square) on 1529 units and `§` on 937, Symbol its middle dot on
    /// 942, and Cambria Math `=` on 1530, as their `hmtx` states.
    #[test]
    fn the_symbol_and_math_faces_decks_name_are_extracted() {
        let cases = [
            ("Wingdings", 'l', 1529),
            ("Wingdings", 'n', 1529),
            ("Wingdings", '§', 937),
            ("Symbol", '·', 942),
            ("Cambria Math", '=', 1530),
        ];
        for (family, c, advance) in cases {
            let face = extracted_face(family, 400, false).expect(family);
            assert_eq!(face.family, family);
            assert_eq!(face.advance(c), Some(advance), "{family} {c}");
        }
    }

    #[test]
    fn a_character_outside_the_covered_blocks_has_no_advance() {
        let face = extracted_face("Arial", 400, false).expect("Arial is extracted");
        assert_eq!(face.advance('\u{0400}'), None);
        assert_eq!(face.advance('\u{1F600}'), None);
    }

    #[test]
    fn a_face_compared_with_itself_changes_nothing() {
        assert_eq!(
            width_change_percent("Malgun Gothic", "Malgun Gothic"),
            Some(0)
        );
    }

    /// Carlito is Calibri's metric clone, so drawing Calibri's text in it
    /// changes no width; Arial sets the same text visibly wider.
    #[test]
    fn a_metric_clone_changes_nothing_and_another_face_does() {
        assert_eq!(width_change_percent("Calibri", "Carlito"), Some(0));
        let arial = width_change_percent("Calibri", "Arial").expect("both extracted");
        assert!(arial >= 5, "Arial against Calibri: {arial}%");
    }

    /// CJK equality: the Office face of each script against its Noto
    /// fallback answers a figure, none left unknown.
    #[test]
    fn every_cjk_office_face_compares_with_its_noto_fallback() {
        for (named, drawn) in [
            ("Malgun Gothic", "Noto Sans KR"),
            ("MS Gothic", "Noto Sans JP"),
            ("Microsoft YaHei", "Noto Sans SC"),
            ("Microsoft JhengHei", "Noto Sans TC"),
        ] {
            assert!(
                width_change_percent(named, drawn).is_some(),
                "{named} -> {drawn}"
            );
        }
    }

    #[test]
    fn a_family_outside_the_table_has_no_figure() {
        assert_eq!(width_change_percent("Pretendard", "Noto Sans KR"), None);
    }
}
