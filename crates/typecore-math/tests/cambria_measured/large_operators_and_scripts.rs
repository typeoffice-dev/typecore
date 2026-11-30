//! Display integrals, sums and radicals, the sizes glyphs are drawn at, inline n-ary
//! limits and script shifts, against PowerPoint's drawing.

use super::*;

pub(super) fn integral(loc: &str) -> String {
    format!(
        "<m:nary><m:naryPr><m:chr m:val=\"\u{222B}\"/><m:limLoc m:val=\"{loc}\"/></m:naryPr>\
         <m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>",
        r("0"),
        r("1"),
        r("x")
    )
}

pub(super) fn a_display_integral_takes_the_variant_after_the_minimum(
    bytes: &[u8],
) -> Result<(), Failed> {
    // PowerPoint drew the integral's ink 43.02 pt tall at 20 pt and 86.04
    // at 40, where the minimum's variant is 27.03 pt tall at 20.
    for (size, measured) in [(20.0, 43.02), (40.0, 86.04)] {
        let s = set(bytes, &integral("undOvr"), size);
        let (top, bottom) = s.ink(&s.glyphs[0]);
        close(bottom - top, measured, 0.05, "the integral's ink")?;
    }
    Ok(())
}

pub(super) fn a_display_integral_places_its_limits_by_its_italic_correction(
    bytes: &[u8],
) -> Result<(), Failed> {
    // Above and below: the upper limit 7.50 pt right of the sign, 32.16 pt
    // up; the lower 0.13 pt right, 27.84 pt down; the operand 19.47 in.
    let s = set(bytes, &integral("undOvr"), SIZE);
    let op = s.glyphs[0].x;
    // Drawn in order: the sign, the upper limit, the lower limit (the
    // limits in their script-style digits, which no character maps to).
    let (upper, lower) = (&s.glyphs[1], &s.glyphs[2]);
    close(upper.x - op, 7.50, 0.15, "upper limit x")?;
    close(-upper.y, 32.16, 0.25, "upper limit rise")?;
    close(lower.x - op, 0.13, 0.15, "lower limit x")?;
    close(lower.y, 27.84, 0.25, "lower limit drop")?;
    close(s.last('\u{1D465}').x - op, 19.47, 0.15, "operand")?;
    // Beside: the lower limit its italic correction left of the advance,
    // 8.76 pt in; the upper at the advance, 16.13; the operand 24.63.
    let s = set(bytes, &integral("subSup"), SIZE);
    let op = s.glyphs[0].x;
    let (upper, lower) = (&s.glyphs[1], &s.glyphs[2]);
    close(lower.x - op, 8.76, 0.15, "lower limit beside")?;
    close(upper.x - op, 16.13, 0.15, "upper limit beside")?;
    close(-upper.y, 22.80, 0.25, "upper limit rise beside")?;
    close(lower.y, 18.72, 0.25, "lower limit drop beside")?;
    close(s.last('\u{1D465}').x - op, 24.63, 0.15, "operand beside")
}

pub(super) fn a_display_sum_sets_its_limits_beside_it_at_its_advance(
    bytes: &[u8],
) -> Result<(), Failed> {
    // Both limits start at the sign's advance, 26.51 pt, with no kern.
    let s = set(bytes, &nary("subSup", &r("x")), SIZE);
    let op = s.glyphs[0].x;
    // The sign, then the upper limit `n`, then the lower `i=1`.
    close(s.glyphs[1].x - op, 26.51, 0.1, "upper limit")?;
    close(s.glyphs[2].x - op, 26.51, 0.1, "lower limit")
}

pub(super) fn a_display_radical_sign_keeps_the_gap_below_its_radicand(
    bytes: &[u8],
) -> Result<(), Failed> {
    // Where the sign's top stood above the baseline in PowerPoint, 20 pt.
    let cases = [
        (r("1"), 18.04),
        (r("b"), 18.68),
        (r("f"), 18.70),
        (r("x+1"), 18.12),
        (sup(&r("x"), &r("2")), 21.34),
        (r("x"), 15.60),
    ];
    for (content, measured) in cases {
        let s = set(bytes, &rad(&content), SIZE);
        let (top, _) = s.ink(&s.glyphs[0]);
        close(-top, measured, 0.16, &content)?;
    }
    Ok(())
}

/// Lines of Calibri `H` and an inline `b` to the `x` squared, as PowerPoint
/// 16.113 for Mac drew them in its own PDF: the sizes of b, x and 2, in pt.
/// Each level is drawn at the whole point nearest the base times its
/// factor (73 % and 60 %), a half rounding up, and each rounds its own
/// product: at 22.5 pt the script is 16 (16.425) where the base is 23.
pub(super) fn a_glyph_is_drawn_at_the_whole_point_its_level_rounds_to(
    bytes: &[u8],
) -> Result<(), Failed> {
    let drawn: [(f64, [f64; 3]); 15] = [
        (10.0, [10.0, 7.0, 6.0]),
        (12.0, [12.0, 9.0, 7.0]),
        (14.0, [14.0, 10.0, 8.0]),
        (18.0, [18.0, 13.0, 11.0]),
        (20.0, [20.0, 15.0, 12.0]),
        (24.0, [24.0, 18.0, 14.0]),
        (28.0, [28.0, 20.0, 17.0]),
        (32.0, [32.0, 23.0, 19.0]),
        (40.0, [40.0, 29.0, 24.0]),
        (54.0, [54.0, 39.0, 32.0]),
        (50.0, [50.0, 37.0, 30.0]),
        (12.5, [13.0, 9.0, 8.0]),
        (17.5, [18.0, 13.0, 11.0]),
        (22.5, [23.0, 16.0, 14.0]),
        (27.5, [28.0, 20.0, 17.0]),
    ];
    let mut misses = Vec::new();
    for (size, sizes) in drawn {
        let s = set_inline(bytes, &sup(&r("b"), &sup(&r("x"), &r("2"))), size);
        let ours: Vec<f64> = s.glyphs.iter().map(|g| g.size).collect();
        if ours.len() != 3 || ours.iter().zip(sizes).any(|(a, b)| (a - b).abs() > 1e-3) {
            misses.push(format!("at {size} pt: {ours:?}, drawn {sizes:?}"));
        }
    }
    if misses.is_empty() {
        Ok(())
    } else {
        Err(misses.join("\n").into())
    }
}

/// Lines of Calibri `H` and an inline sum, product or union from `i` to
/// `n` of `x`, at 10 to 54 pt, as PowerPoint 16.113 for Mac drew them in
/// its own PDF: the sign's baseline above the line's, and the upper and
/// lower limits' above and below it, in pt, read to the export's 0.24 pt.
/// The sign is centred on the axis, 0.041 em up for the sum and the
/// product and 0.036 em down for the union, and the limits stand 0.408 em
/// above and 0.247 below whatever the sign, where an ordinary script's
/// shifts are 0.366 and 0.204: with the layout engine's script rules the
/// sum's lower limit hung 2.77 pt below at 10 pt and 14.96 at 54.
pub(super) fn a_text_nary_sign_and_limits_sit_where_powerpoint_draws_them(
    bytes: &[u8],
) -> Result<(), Failed> {
    const SUM: [f64; 10] = [0.48, 0.48, 0.72, 0.72, 0.96, 0.96, 1.2, 1.44, 1.68, 2.16];
    const UNION: [f64; 10] = [
        -0.48, -0.48, -0.48, -0.72, -0.72, -0.96, -0.96, -0.96, -1.44, -1.92,
    ];
    const UPPER: [f64; 10] = [4.08, 4.8, 5.76, 7.2, 8.16, 9.84, 11.52, 13.2, 16.32, 22.08];
    const LOWER: [f64; 10] = [2.4, 3.12, 3.36, 4.56, 4.8, 6.0, 6.96, 7.92, 9.84, 13.44];
    let mut misses = Vec::new();
    for (chr, signs) in [('\u{2211}', SUM), ('\u{220F}', SUM), ('\u{22C3}', UNION)] {
        let body = format!(
            "<m:nary><m:naryPr><m:chr m:val=\"{chr}\"/></m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>",
            r("i"),
            r("n"),
            r("x")
        );
        for (i, size) in PROBE_SIZES.iter().enumerate() {
            let s = set_inline(bytes, &body, *size);
            let sign = -s.glyph(chr).y;
            let scripts: Vec<&Glyph> = s.glyphs.iter().filter(|g| g.size < *size - 0.5).collect();
            let upper = scripts.iter().map(|g| -g.y).fold(f64::MIN, f64::max);
            let lower = scripts.iter().map(|g| g.y).fold(f64::MIN, f64::max);
            for (what, ours, theirs) in [
                ("sign", sign, signs[i]),
                ("upper", upper, UPPER[i]),
                ("lower", lower, LOWER[i]),
            ] {
                if (ours - theirs).abs() > 0.25 {
                    misses.push(format!(
                        "{chr} at {size} pt: {what} {ours:.2}, drawn {theirs}"
                    ));
                }
            }
        }
    }
    if misses.is_empty() {
        Ok(())
    } else {
        Err(misses.join("\n").into())
    }
}

/// The sizes the script probes were drawn at.
pub(super) const PROBE_SIZES: [f64; 10] =
    [10.0, 12.0, 14.0, 18.0, 20.0, 24.0, 28.0, 32.0, 40.0, 54.0];

/// Lines of Calibri `H` and an inline `b` squared at 10 to 54 pt, as
/// PowerPoint 16.113 for Mac drew them in its own PDF: the 2's baseline
/// above b's, in pt. It is SuperscriptShiftUp (0.366 em) at every size,
/// where a baseline drop below b's top (b's ascent less
/// SuperscriptBaselineDropMax) puts it at 0.474 em (4.74 pt at 10 pt).
pub(super) fn a_superscript_rises_by_the_shift_up_alone(bytes: &[u8]) -> Result<(), Failed> {
    const DRAWN: [f64; 10] = [
        3.60, 4.32, 5.28, 6.48, 7.44, 8.64, 10.32, 11.76, 14.64, 19.68,
    ];
    for (size, drawn) in PROBE_SIZES.iter().zip(DRAWN) {
        let s = set_inline(bytes, &sup(&r("b"), &r("2")), *size);
        // The script is drawn in its script-style variant: the second glyph.
        let rise = s.glyphs[0].y - s.glyphs[1].y;
        close(rise, drawn, 0.2, &format!("b squared at {size} pt"))?;
    }
    Ok(())
}

/// The same lines with an inline fraction of x squared over y sub 1: the
/// 1's baseline below y's, in pt. It is SubscriptShiftDown (0.204 em of
/// y's size) at every size, where a baseline drop below y's descender
/// puts it at 0.36 (2.55 pt at 10 pt).
pub(super) fn a_subscript_drops_by_the_shift_down_alone(bytes: &[u8]) -> Result<(), Failed> {
    const DRAWN: [f64; 10] = [1.44, 1.92, 2.16, 2.88, 2.88, 3.60, 4.08, 4.80, 5.76, 8.16];
    let body = format!(
        "<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>",
        sup(&r("x"), &r("2")),
        format_args!(
            "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
            r("y"),
            r("1")
        )
    );
    for (size, drawn) in PROBE_SIZES.iter().zip(DRAWN) {
        let s = set_inline(bytes, &body, *size);
        // x, its 2, y, its 1: the scripts are drawn in their script-style
        // variants.
        let drop = s.glyphs[3].y - s.glyphs[2].y;
        close(drop, drawn, 0.25, &format!("y sub 1 at {size} pt"))?;
    }
    Ok(())
}
