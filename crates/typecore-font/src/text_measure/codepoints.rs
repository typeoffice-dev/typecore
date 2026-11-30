//! Code point class predicates.

/// Returns `true` if `code_point` falls in any CJK / Hangul block this
/// crate treats as full-width / wide.
///
/// Mirrors
/// exactly (same set of ranges, same ordering).
#[must_use]
pub fn is_cjk_codepoint(code_point: u32) -> bool {
    // CJK symbols / Hiragana / Katakana / unified ideographs.
    (0x3000..=0x9FFF).contains(&code_point)
        // CJK Compatibility Ideographs.
        || (0xF900..=0xFAFF).contains(&code_point)
        // Full-width Latin / symbols.
        || (0xFF01..=0xFF60).contains(&code_point)
        // CJK Unified Ideographs Extension B.
        || (0x20000..=0x2A6DF).contains(&code_point)
        // Hangul Syllables.
        || (0xAC00..=0xD7A3).contains(&code_point)
        // Hangul Jamo.
        || (0x1100..=0x11FF).contains(&code_point)
        // Hangul Jamo Extended-A.
        || (0xA960..=0xA97F).contains(&code_point)
        // Hangul Jamo Extended-B.
        || (0xD7B0..=0xD7FF).contains(&code_point)
}

/// Returns `true` for Hangul syllables and jamo.
///
/// Hangul is measured as CJK - one em-square per syllable - but it is not
/// broken like CJK. Chinese and Japanese carry no word delimiter, so a
/// line may break between any two characters; Korean writes spaces
/// between 어절, and Korean typesetting breaks at those spaces. Breaking
/// mid-어절 is what CSS calls `word-break: normal` and what every Korean
/// word processor turns off - a document that does it does not look like
/// a Korean document.
///
/// [`crate::text_wrap`] uses this to keep a 어절 whole; an 어절 that
/// cannot fit its column still falls back to per-character splitting.
#[must_use]
pub fn is_hangul_codepoint(code_point: u32) -> bool {
    // Hangul Syllables.
    (0xAC00..=0xD7A3).contains(&code_point)
        // Hangul Jamo.
        || (0x1100..=0x11FF).contains(&code_point)
        // Hangul Compatibility Jamo.
        || (0x3130..=0x318F).contains(&code_point)
        // Hangul Jamo Extended-A / Extended-B.
        || (0xA960..=0xA97F).contains(&code_point)
        || (0xD7B0..=0xD7FF).contains(&code_point)
}

/// Returns `true` if `code_point` is in the halfwidth CJK ranges.
///
/// Covers Halfwidth Katakana (U+FF61–FF9F) and Halfwidth Hangul
/// (U+FFA0–FFDC). These glyphs occupy ~0.5 em in width, not a full
/// CJK em-square; use [`HALFWIDTH_RATIO`] instead of the full-width
/// ratio.
#[must_use]
pub fn is_halfwidth_cjk_codepoint(code_point: u32) -> bool {
    // Halfwidth Katakana
    (0xFF61..=0xFF9F).contains(&code_point)
        // Halfwidth Hangul (Compatibility Jamo)
        || (0xFFA0..=0xFFDC).contains(&code_point)
}

/// Returns `true` if `code_point` is in a Private Use Area (PUA) range.
///
/// Covers U+E000–F8FF (BMP PUA). Note: U+F000–F0FF is a subset used
/// by the Symbol / Wingdings font family - routed to the sym font.
/// U+F100–F8FF and U+E000–EFFF → EA font stack.
#[must_use]
pub fn is_pua_codepoint(code_point: u32) -> bool {
    (0xE000..=0xF8FF).contains(&code_point)
}

/// Returns `true` if `code_point` is in the Symbol / Wingdings PUA range
/// (U+F000–F0FF), which must be rendered with the run's sym font rather
/// than the EA or Latin font.
#[must_use]
pub fn is_sym_pua_codepoint(code_point: u32) -> bool {
    (0xF000..=0xF0FF).contains(&code_point)
}

/// Returns `true` if `code_point` requires complex shaping (Arabic,
/// Hebrew, Thai, Indic scripts, etc.).
///
/// The renderer uses this to decide whether a complex-script (CS) font
/// override is needed.
#[must_use]
pub fn is_complex_script_codepoint(code_point: u32) -> bool {
    matches!(
        code_point,
        // Arabic
        0x0600..=0x06FF
        | 0x0750..=0x077F
        | 0xFB50..=0xFDFF
        | 0xFE70..=0xFEFF
        // Hebrew
        | 0x0590..=0x05FF
        // Thai
        | 0x0E00..=0x0E7F
        // Devanagari (Hindi etc.)
        | 0x0900..=0x097F
        // Bengali
        | 0x0980..=0x09FF
        // Gujarati
        | 0x0A80..=0x0AFF
        // Tamil
        | 0x0B80..=0x0BFF
        // Telugu
        | 0x0C00..=0x0C7F
        // Kannada
        | 0x0C80..=0x0CFF
        // Malayalam
        | 0x0D00..=0x0D7F
    )
}
