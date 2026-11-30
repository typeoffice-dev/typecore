//! Width tables of Liberation Serif, Liberation Mono and Caladea.

use super::*;

// ---------------------------------------------------------------------------
// Liberation Serif (Times New Roman-compatible).
//
// Same arrangement as Liberation Sans. Mapping.rs sends `Times` /
// `Times New Roman` to `Liberation Serif`.
// ---------------------------------------------------------------------------

// Sorted by char codepoint - required by binary_search_by_key in width_of().
#[allow(clippy::too_many_lines)]
static LIBERATION_SERIF_WIDTHS: &[(char, u16)] = &[
    (' ', 512),
    ('!', 682),
    ('"', 836),
    ('#', 1024),
    ('$', 1024),
    ('%', 1706),
    ('&', 1593),
    ('\'', 369),
    ('(', 682),
    (')', 682),
    ('*', 1024),
    ('+', 1155),
    (',', 512),
    ('-', 682),
    ('.', 512),
    ('/', 569),
    ('0', 1024),
    ('1', 1024),
    ('2', 1024),
    ('3', 1024),
    ('4', 1024),
    ('5', 1024),
    ('6', 1024),
    ('7', 1024),
    ('8', 1024),
    ('9', 1024),
    (':', 569),
    (';', 569),
    ('<', 1155),
    ('=', 1155),
    ('>', 1155),
    ('?', 909),
    ('@', 1886),
    ('A', 1479),
    ('B', 1366),
    ('C', 1366),
    ('D', 1479),
    ('E', 1251),
    ('F', 1139),
    ('G', 1479),
    ('H', 1479),
    ('I', 682),
    ('J', 797),
    ('K', 1479),
    ('L', 1251),
    ('M', 1821),
    ('N', 1479),
    ('O', 1479),
    ('P', 1139),
    ('Q', 1479),
    ('R', 1366),
    ('S', 1139),
    ('T', 1251),
    ('U', 1479),
    ('V', 1479),
    ('W', 1933),
    ('X', 1479),
    ('Y', 1479),
    ('Z', 1251),
    ('[', 682),
    ('\\', 569),
    (']', 682),
    ('^', 961),
    ('_', 1024),
    ('`', 682),
    ('a', 909),
    ('b', 1024),
    ('c', 909),
    ('d', 1024),
    ('e', 909),
    ('f', 682),
    ('g', 1024),
    ('h', 1024),
    ('i', 569),
    ('j', 569),
    ('k', 1024),
    ('l', 569),
    ('m', 1593),
    ('n', 1024),
    ('o', 1024),
    ('p', 1024),
    ('q', 1024),
    ('r', 682),
    ('s', 797),
    ('t', 569),
    ('u', 1024),
    ('v', 1024),
    ('w', 1479),
    ('x', 1024),
    ('y', 1024),
    ('z', 909),
    ('{', 983),
    ('|', 410),
    ('}', 983),
    ('~', 1108),
    ('\u{00a0}', 512),
    ('\u{00a1}', 682),
    ('\u{00a2}', 1024),
    ('\u{00a3}', 1024),
    ('\u{00a4}', 1024),
    ('\u{00a5}', 1024),
    ('\u{00a6}', 410),
    ('\u{00a7}', 1024),
    ('\u{00a8}', 682),
    ('\u{00a9}', 1556),
    ('\u{00aa}', 565),
    ('\u{00ab}', 1024),
    ('\u{00ac}', 1155),
    ('\u{00ad}', 682),
    ('\u{00ae}', 1556),
    ('\u{00af}', 1024),
    ('\u{00b0}', 819),
    ('\u{00b1}', 1124),
    ('\u{00b2}', 614),
    ('\u{00b3}', 614),
    ('\u{00b4}', 682),
    ('\u{00b5}', 1180),
    ('\u{00b6}', 928),
    ('\u{00b7}', 682),
    ('\u{00b8}', 682),
    ('\u{00b9}', 614),
    ('\u{00ba}', 635),
    ('\u{00bb}', 1024),
    ('\u{00bc}', 1536),
    ('\u{00bd}', 1536),
    ('\u{00be}', 1536),
    ('\u{00bf}', 909),
    ('\u{00c0}', 1479),
    ('\u{00c1}', 1479),
    ('\u{00c2}', 1479),
    ('\u{00c3}', 1479),
    ('\u{00c4}', 1479),
    ('\u{00c5}', 1479),
    ('\u{00c6}', 1821),
    ('\u{00c7}', 1366),
    ('\u{00c8}', 1251),
    ('\u{00c9}', 1251),
    ('\u{00ca}', 1251),
    ('\u{00cb}', 1251),
    ('\u{00cc}', 682),
    ('\u{00cd}', 682),
    ('\u{00ce}', 682),
    ('\u{00cf}', 682),
    ('\u{00d0}', 1479),
    ('\u{00d1}', 1479),
    ('\u{00d2}', 1479),
    ('\u{00d3}', 1479),
    ('\u{00d4}', 1479),
    ('\u{00d5}', 1479),
    ('\u{00d6}', 1479),
    ('\u{00d7}', 1155),
    ('\u{00d8}', 1479),
    ('\u{00d9}', 1479),
    ('\u{00da}', 1479),
    ('\u{00db}', 1479),
    ('\u{00dc}', 1479),
    ('\u{00dd}', 1479),
    ('\u{00de}', 1139),
    ('\u{00df}', 1024),
    ('\u{00e0}', 909),
    ('\u{00e1}', 909),
    ('\u{00e2}', 909),
    ('\u{00e3}', 909),
    ('\u{00e4}', 909),
    ('\u{00e5}', 909),
    ('\u{00e6}', 1366),
    ('\u{00e7}', 909),
    ('\u{00e8}', 909),
    ('\u{00e9}', 909),
    ('\u{00ea}', 909),
    ('\u{00eb}', 909),
    ('\u{00ec}', 569),
    ('\u{00ed}', 569),
    ('\u{00ee}', 569),
    ('\u{00ef}', 569),
    ('\u{00f0}', 1024),
    ('\u{00f1}', 1024),
    ('\u{00f2}', 1024),
    ('\u{00f3}', 1024),
    ('\u{00f4}', 1024),
    ('\u{00f5}', 1024),
    ('\u{00f6}', 1024),
    ('\u{00f7}', 1124),
    ('\u{00f8}', 1024),
    ('\u{00f9}', 1024),
    ('\u{00fa}', 1024),
    ('\u{00fb}', 1024),
    ('\u{00fc}', 1024),
    ('\u{00fd}', 1024),
    ('\u{00fe}', 1024),
    ('\u{00ff}', 1024),
];

pub(super) fn build_liberation_serif() -> FontMetrics {
    FontMetrics {
        units_per_em: 2048,
        ascender: 1825,
        descender: -443,
        default_width: 1056,
        cjk_width: 2048,
        fallback_name: "Liberation Serif",
        widths: LIBERATION_SERIF_WIDTHS,
    }
}

// ---------------------------------------------------------------------------
// Liberation Mono (Courier-compatible, monospace).
//
// Every glyph in a monospace face shares the same advance, so a single
// `default_width` is exact for ASCII / Latin-1 - no per-character map
// is needed. CJK glyphs in mixed-script runs measure via `cjk_width`.
// Scalar values are Liberation Mono's hhea, a metric clone of Courier New.
// ---------------------------------------------------------------------------

pub(super) fn build_liberation_mono() -> FontMetrics {
    FontMetrics {
        units_per_em: 2048,
        ascender: 1705,
        descender: -615,
        // Courier New / Liberation Mono ASCII advance = 1229 in font units
        // (= 600/1000 of the em square in PostScript-style metrics).
        default_width: 1229,
        cjk_width: 2048,
        fallback_name: "Liberation Mono",
        widths: &[],
    }
}

// ---------------------------------------------------------------------------
// Caladea (Cambria-compatible).
//
// Caladea is a Lato-family serif released as a Cambria metric clone
// for LibreOffice. We ship scalar metrics matching the upstream hhea
// table; per-character widths land alongside the offline-extraction
// pipeline upgrade. Until then, `default_width` uses Caladea's average
// Latin advance and CJK glyphs measure via `cjk_width`.
// ---------------------------------------------------------------------------

pub(super) fn build_caladea() -> FontMetrics {
    FontMetrics {
        units_per_em: 2048,
        ascender: 1900,
        descender: -481,
        // Average advance of A-Z + a-z in Caladea (~520 / 1000 em).
        default_width: 1066,
        cjk_width: 2048,
        fallback_name: "Caladea",
        widths: &[],
    }
}
