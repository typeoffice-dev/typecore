//! Width tables of Noto Sans JP and the extracted CJK widths.

use super::*;

// ---------------------------------------------------------------------------
// Noto Sans JP
// ---------------------------------------------------------------------------

// Sorted by char codepoint - required by binary_search_by_key in width_of().
#[allow(clippy::too_many_lines)]
static NOTO_SANS_JP_WIDTHS: &[(char, u16)] = &[
    (' ', 224),
    ('!', 323),
    ('"', 474),
    ('#', 555),
    ('$', 555),
    ('%', 921),
    ('&', 680),
    ('\'', 278),
    ('(', 338),
    (')', 338),
    ('*', 467),
    ('+', 555),
    (',', 278),
    ('-', 347),
    ('.', 278),
    ('/', 392),
    ('0', 555),
    ('1', 555),
    ('2', 555),
    ('3', 555),
    ('4', 555),
    ('5', 555),
    ('6', 555),
    ('7', 555),
    ('8', 555),
    ('9', 555),
    (':', 278),
    (';', 278),
    ('<', 555),
    ('=', 555),
    ('>', 555),
    ('?', 474),
    ('@', 946),
    ('A', 608),
    ('B', 657),
    ('C', 638),
    ('D', 688),
    ('E', 589),
    ('F', 552),
    ('G', 689),
    ('H', 728),
    ('I', 293),
    ('J', 535),
    ('K', 646),
    ('L', 543),
    ('M', 812),
    ('N', 723),
    ('O', 742),
    ('P', 633),
    ('Q', 742),
    ('R', 635),
    ('S', 596),
    ('T', 599),
    ('U', 721),
    ('V', 575),
    ('W', 878),
    ('X', 573),
    ('Y', 531),
    ('Z', 603),
    ('[', 338),
    ('\\', 392),
    (']', 338),
    ('^', 555),
    ('_', 559),
    ('`', 606),
    ('a', 563),
    ('b', 618),
    ('c', 510),
    ('d', 620),
    ('e', 554),
    ('f', 325),
    ('g', 564),
    ('h', 607),
    ('i', 275),
    ('j', 275),
    ('k', 552),
    ('l', 284),
    ('m', 926),
    ('n', 610),
    ('o', 606),
    ('p', 620),
    ('q', 620),
    ('r', 388),
    ('s', 468),
    ('t', 377),
    ('u', 607),
    ('v', 521),
    ('w', 802),
    ('x', 498),
    ('y', 521),
    ('z', 475),
    ('{', 338),
    ('|', 270),
    ('}', 338),
    ('~', 555),
    ('\u{00a0}', 224),
    ('\u{00a1}', 323),
    ('\u{00a2}', 555),
    ('\u{00a3}', 555),
    ('\u{00a4}', 555),
    ('\u{00a5}', 555),
    ('\u{00a6}', 270),
    ('\u{00a7}', 1000),
    ('\u{00a8}', 606),
    ('\u{00a9}', 832),
    ('\u{00aa}', 386),
    ('\u{00ab}', 479),
    ('\u{00ac}', 555),
    ('\u{00ad}', 347),
    ('\u{00ae}', 473),
    ('\u{00af}', 606),
    ('\u{00b0}', 370),
    ('\u{00b1}', 1000),
    ('\u{00b2}', 411),
    ('\u{00b3}', 411),
    ('\u{00b4}', 606),
    ('\u{00b5}', 628),
    ('\u{00b6}', 1000),
    ('\u{00b7}', 561),
    ('\u{00b8}', 606),
    ('\u{00b9}', 411),
    ('\u{00ba}', 407),
    ('\u{00bb}', 479),
    ('\u{00bc}', 873),
    ('\u{00bd}', 903),
    ('\u{00be}', 889),
    ('\u{00bf}', 474),
    ('\u{00c0}', 608),
    ('\u{00c1}', 608),
    ('\u{00c2}', 608),
    ('\u{00c3}', 608),
    ('\u{00c4}', 608),
    ('\u{00c5}', 608),
    ('\u{00c6}', 918),
    ('\u{00c7}', 638),
    ('\u{00c8}', 589),
    ('\u{00c9}', 589),
    ('\u{00ca}', 589),
    ('\u{00cb}', 589),
    ('\u{00cc}', 293),
    ('\u{00cd}', 293),
    ('\u{00ce}', 293),
    ('\u{00cf}', 293),
    ('\u{00d0}', 712),
    ('\u{00d1}', 723),
    ('\u{00d2}', 742),
    ('\u{00d3}', 742),
    ('\u{00d4}', 742),
    ('\u{00d5}', 742),
    ('\u{00d6}', 742),
    ('\u{00d7}', 1000),
    ('\u{00d8}', 742),
    ('\u{00d9}', 721),
    ('\u{00da}', 721),
    ('\u{00db}', 721),
    ('\u{00dc}', 721),
    ('\u{00dd}', 531),
    ('\u{00de}', 652),
    ('\u{00df}', 643),
    ('\u{00e0}', 563),
    ('\u{00e1}', 563),
    ('\u{00e2}', 563),
    ('\u{00e3}', 563),
    ('\u{00e4}', 563),
    ('\u{00e5}', 563),
    ('\u{00e6}', 877),
    ('\u{00e7}', 510),
    ('\u{00e8}', 554),
    ('\u{00e9}', 554),
    ('\u{00ea}', 554),
    ('\u{00eb}', 554),
    ('\u{00ec}', 275),
    ('\u{00ed}', 275),
    ('\u{00ee}', 275),
    ('\u{00ef}', 275),
    ('\u{00f0}', 608),
    ('\u{00f1}', 610),
    ('\u{00f2}', 606),
    ('\u{00f3}', 606),
    ('\u{00f4}', 606),
    ('\u{00f5}', 606),
    ('\u{00f6}', 606),
    ('\u{00f7}', 1000),
    ('\u{00f8}', 606),
    ('\u{00f9}', 607),
    ('\u{00fa}', 607),
    ('\u{00fb}', 607),
    ('\u{00fc}', 607),
    ('\u{00fd}', 521),
    ('\u{00fe}', 620),
    ('\u{00ff}', 521),
];

pub(super) fn build_noto_sans_jp() -> FontMetrics {
    FontMetrics {
        units_per_em: 1000,
        ascender: 1160,
        descender: -288,
        default_width: 563,
        cjk_width: 1000,
        fallback_name: "Noto Sans JP",
        widths: NOTO_SANS_JP_WIDTHS,
    }
}

// ---------------------------------------------------------------------------
// Noto CJK faces other than Noto Sans JP (KR / SC / TC, sans + serif, and
// Japanese serif).
//
// CJK equality: all seven cells read the metrics extracted from their own
// font file (`crate::extracted_metrics`), Regular weight, so none borrows
// another script's values. `widths` holds U+0020..U+00FF; `default_width` is
// the mean ASCII advance, and `cjk_width` the advance of U+4E00.
// ---------------------------------------------------------------------------

static EXTRACTED_BASIC_WIDTHS: OnceLock<BTreeMap<&'static str, Vec<(char, u16)>>> = OnceLock::new();

fn extracted_basic_widths(fallback_name: &'static str) -> &'static [(char, u16)] {
    let table = EXTRACTED_BASIC_WIDTHS.get_or_init(|| {
        EXTRACTED_NOTO_CJK
            .iter()
            .filter_map(|&name| {
                let face = extracted_face(name, 400, false)?;
                let widths = (0x20u8..=0xFF)
                    .map(char::from)
                    .filter_map(|c| face.advance(c).map(|w| (c, w)))
                    .collect();
                Some((name, widths))
            })
            .collect()
    });
    table.get(fallback_name).map_or(&[], Vec::as_slice)
}

/// The Noto CJK cells whose metrics come from the extracted table.
const EXTRACTED_NOTO_CJK: [&str; 7] = [
    "Noto Serif JP",
    "Noto Sans KR",
    "Noto Serif KR",
    "Noto Sans SC",
    "Noto Serif SC",
    "Noto Sans TC",
    "Noto Serif TC",
];

pub(super) fn build_noto_cjk_extracted(fallback_name: &'static str) -> FontMetrics {
    let widths = extracted_basic_widths(fallback_name);
    let Some(face) = extracted_face(fallback_name, 400, false) else {
        // Unreachable while the extracted table carries every cell; a test
        // pins that, so an entry is never silently lost.
        return FontMetrics {
            units_per_em: 1000,
            ascender: 1160,
            descender: -288,
            default_width: 563,
            cjk_width: 1000,
            fallback_name,
            widths,
        };
    };
    let ascii: Vec<u32> = widths
        .iter()
        .filter(|(c, _)| c.is_ascii())
        .map(|&(_, w)| u32::from(w))
        .collect();
    let mean = ascii.iter().sum::<u32>() / u32::try_from(ascii.len().max(1)).unwrap_or(1);
    FontMetrics {
        units_per_em: face.units_per_em,
        ascender: face.ascender,
        descender: face.descender,
        default_width: u16::try_from(mean).unwrap_or(face.units_per_em / 2),
        cjk_width: face.advance('\u{4E00}').unwrap_or(face.units_per_em),
        fallback_name,
        widths,
    }
}
