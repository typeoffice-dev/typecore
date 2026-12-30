//! Width, line height and ascender of heuristic and tabulated measurement.

use super::*;
use crate::fallback::is_default_ignorable;

/// Returns the natural line-height ratio (in fontSize units) for the
/// run's primary or East-Asian font.
///
/// Resolution order: prefer `font_family`, fall back to
/// `font_family_ea`. Returns `1.2` when neither has metrics.
#[must_use]
pub fn get_line_height_ratio(font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
    match resolve_metrics(font_family, font_family_ea) {
        Some(m) => {
            (f64::from(m.ascender) + f64::from(m.descender).abs()) / f64::from(m.units_per_em)
        }
        None => DEFAULT_LINE_HEIGHT_RATIO,
    }
}

/// Returns the ascender ratio (in fontSize units) for the run's primary
/// or East-Asian font: the share of PowerPoint's single line
/// ([`crate::line_metrics::SINGLE_LINE_PITCH_EM`]) above the baseline, the
/// line divided in the proportion of the table's ascender to its
/// descender, as the measurer that holds the face divides it
/// ([`crate::LineHeightSource::PowerPoint`]). The table holds each face's
/// `usWinAscent` and `usWinDescent`, so a render with no faces sets a
/// first baseline where a render with them does: Calibri at 0.936 of the
/// size, Arial at 0.9724, the Noto CJK approximation of every CJK script
/// at 0.9613.
///
/// The underlines fixture measured in PowerPoint 16.113 for Mac: Calibri
/// at 28 pt drawn 26.04 pt below its block's top and Noto Sans CJK KR at
/// 36 pt 34.92 to 35.04, where the table's ascender over its em put them
/// at 27 and 42.
#[must_use]
pub fn get_ascender_ratio(font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
    match resolve_metrics(font_family, font_family_ea) {
        Some(m) => {
            let ascent = f64::from(m.ascender);
            let extent = ascent + f64::from(m.descender).abs();
            if extent > 0.0 {
                crate::line_metrics::SINGLE_LINE_PITCH_EM * ascent / extent
            } else {
                ascent / f64::from(m.units_per_em)
            }
        }
        None => DEFAULT_ASCENDER_RATIO,
    }
}

/// Estimates the rendered pixel width of `text` at `font_size_pt`.
///
/// When the run's `font_family` (or `font_family_ea` for CJK
/// codepoints) maps onto an entry in [`crate::fallback_metrics`], the
/// width is computed metric-accurately. Otherwise the per-character
/// heuristic kicks in. `bold` widens Latin glyphs by the bold factor;
/// CJK glyphs pass through. A character that draws nothing (a joiner, a
/// soft hyphen) has no width, whatever a table holds for it.
#[must_use]
pub fn measure_text_width(
    text: &str,
    font_size_pt: f64,
    bold: bool,
    font_family: Option<&str>,
    font_family_ea: Option<&str>,
) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let base_size_px = font_size_pt * PX_PER_PT;
    let latin_metrics = font_family.and_then(get_font_metrics);
    let ea_metrics = font_family_ea.and_then(get_font_metrics);

    // Static metric catalogue (PANOSE+OS/2) provides an `avg_advance_ratio`
    // for ~80 well-known typefaces. When the run's font isn't in the
    // glyph-accurate `fallback_metrics` table, we still know the font's
    // average glyph width vs em-square - use it as a more accurate
    // "normal" Latin ratio than the generic 0.6 heuristic, which
    // overestimates condensed sans-serifs (e.g. Pretendard 0.50,
    // Inter 0.50) by ~17 % and triggers spurious wraps.
    let latin_avg_ratio = font_family
        .and_then(|f| metric_for_family(f).map(|v| f64::from(v.avg_advance_ratio)))
        .filter(|r| *r > 0.0);
    let ea_avg_ratio = font_family_ea
        .and_then(|f| metric_for_family(f).map(|v| f64::from(v.avg_advance_ratio)))
        .filter(|r| *r > 0.0);

    let mut total = 0.0_f64;
    for ch in text.chars().filter(|ch| !is_default_ignorable(*ch)) {
        let cp = ch as u32;
        let is_ea = is_cjk_codepoint(cp);
        let metrics = if is_ea && ea_metrics.is_some() {
            ea_metrics
        } else {
            latin_metrics
        };
        // CJK fallback metrics (Noto Sans KR / SC / TC etc.)
        // ship `widths: HashMap::new()` and a `default_width`
        // sized for full-width glyphs (~0.56 of em). Applying
        // that to a Latin codepoint over-measures by ~30 % and
        // triggers spurious wraps on Latin-heavy lines. When
        // we hit that case, prefer the static metric
        // catalogue's `avg_advance_ratio` for the run's
        // declared font (e.g. Pretendard 0.50) which is the
        // accurate value for the actual rendered face - the
        // CJK metric still wins for CJK codepoints.
        let mut width = if let Some(m) = metrics {
            if !is_ea && m.widths_len() == 0 {
                // No per-glyph widths available on this metric
                // (CJK fallback metrics ship empty `widths` tables
                // because their ASCII coverage is uniformly the
                // CJK em-square width - wrong for narrow Latin
                // glyphs like space / comma / digit / lowercase
                // l). Defer to the heuristic, which uses the
                // catalogue's `avg_advance_ratio` when available
                // and the narrow / normal classification fallback
                // otherwise. Either path is closer to the actual
                // rendered width than the metric's default_width
                // (typically ~0.56 em for CJK fonts).
                measure_char_heuristic_with_avg(cp, base_size_px, latin_avg_ratio)
            } else {
                measure_char_metrics(ch, cp, base_size_px, m)
            }
        } else {
            let avg_ratio = if is_ea { ea_avg_ratio } else { latin_avg_ratio };
            measure_char_heuristic_with_avg(cp, base_size_px, avg_ratio)
        };
        if bold && !is_ea {
            width *= BOLD_FACTOR;
        }
        total += width;
    }
    total
}

fn resolve_metrics(
    font_family: Option<&str>,
    font_family_ea: Option<&str>,
) -> Option<&'static FontMetrics> {
    font_family
        .and_then(get_font_metrics)
        .or_else(|| font_family_ea.and_then(get_font_metrics))
}

// Same as a plain `base_size_px * ratio_for(code_point)` heuristic but
// substitutes the catalogue's `avg_advance_ratio` for `NORMAL_RATIO`
// when one is available. Narrow (space/comma/etc.) and wide (CJK)
// classes keep their existing ratios - the average advance is taken
// across a-z + 0-9 + space, so applying it to those classes would
// distort their measurement.
fn measure_char_heuristic_with_avg(code_point: u32, base_size_px: f64, avg: Option<f64>) -> f64 {
    let ratio = match avg {
        Some(a) if !is_cjk_codepoint(code_point) && !is_narrow_latin(code_point) => a,
        _ => ratio_for(code_point),
    };
    base_size_px * ratio
}

fn measure_char_metrics(ch: char, code_point: u32, base_size_px: f64, m: &FontMetrics) -> f64 {
    if let Some(width) = m.width_of(ch) {
        return f64::from(width) / f64::from(m.units_per_em) * base_size_px;
    }
    if is_cjk_codepoint(code_point) {
        return f64::from(m.cjk_width) / f64::from(m.units_per_em) * base_size_px;
    }
    f64::from(m.default_width) / f64::from(m.units_per_em) * base_size_px
}

fn ratio_for(code_point: u32) -> f64 {
    // Halfwidth CJK is ~0.5 em; check before the full-width CJK check.
    if is_halfwidth_cjk_codepoint(code_point) {
        return HALFWIDTH_RATIO;
    }
    if is_cjk_codepoint(code_point) {
        return WIDE_RATIO;
    }
    if is_narrow_latin(code_point) {
        return NARROW_RATIO;
    }
    NORMAL_RATIO
}

fn is_narrow_latin(cp: u32) -> bool {
    matches!(
        cp,
        0x20 // space
        | 0x21 // !
        | 0x2C // ,
        | 0x2D // - (hyphen-minus): proportional sans-serif renders this
                // narrower than NORMAL_RATIO; PowerPoint measures it
                // similarly to a comma, and treating it as `normal`
                // (0.6 em) over-measures phone-number / date strings
                // by ~5 % and triggers spurious wraps in narrow cells.
        | 0x2E // .
        | 0x3A // :
        | 0x3B // ;
        | 0x69 // i
        | 0x6A // j
        | 0x6C // l
        | 0x31 // 1
        | 0x7C // |
        | 0x27 // '
        | 0x28 // (
        | 0x29 // )
        | 0x5B // [
        | 0x5D // ]
        | 0x7B // {
        | 0x7D // }
    )
}
