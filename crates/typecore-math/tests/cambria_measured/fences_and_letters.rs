//! Fences, italic corrections and the room after a sum, against PowerPoint's drawing.

use super::*;

pub(super) fn a_fence_takes_the_variant_powerpoint_takes(bytes: &[u8]) -> Result<(), Failed> {
    // Content, and the ink height of the fence PowerPoint drew around it
    // at 20pt.
    let cases = [
        (column(&["1", "2"]), 32.99),
        (column(&["1", "2", "3"]), 59.10),
        (column(&["1", "1", "1", "1"]), 86.72),
        (column(&["t", "1", "1", "1"]), 74.34),
        (frac(&r("1"), &r("2")), 39.51),
        (frac(&sup(&r("a"), &r("2")), &r("b")), 51.00),
        (sup(&r("f"), &r("2")), 18.53),
    ];
    for (content, measured) in cases {
        close(
            fence_height(&set(bytes, &d(&content), SIZE)),
            measured,
            0.05,
            &content,
        )?;
    }
    Ok(())
}

pub(super) fn a_fence_scales_with_the_size(bytes: &[u8]) -> Result<(), Failed> {
    let s = set(bytes, &d(&column(&["1", "2"])), 40.0);
    close(fence_height(&s), 65.98, 0.05, "two rows at 40pt")?;
    let s = set(bytes, &d(&frac(&r("1"), &r("2"))), 40.0);
    close(fence_height(&s), 79.02, 0.05, "a fraction at 40pt")
}

pub(super) fn a_closing_fence_stands_off_by_the_italic_correction(
    bytes: &[u8],
) -> Result<(), Failed> {
    let s = set(bytes, &d(&r("x")), SIZE);
    let g = &s.glyphs;
    if g.len() != 3 {
        return Err(format!("three glyphs, not {g:?}").into());
    }
    // The opening fence's advance meets the x; the closing one sits
    // 0.60pt after the x's advance, as PowerPoint draws it.
    close(g[1].x - (g[0].x + g[0].advance), 0.0, 0.05, "open")?;
    close(g[2].x - (g[1].x + g[1].advance), 0.605, 0.05, "close")?;
    let s = set(bytes, &d(&r("1")), SIZE);
    let g = &s.glyphs;
    close(
        g[2].x - (g[1].x + g[1].advance),
        0.0,
        0.05,
        "an upright digit",
    )
}

pub(super) fn a_fence_is_centred_on_the_axis(bytes: &[u8]) -> Result<(), Failed> {
    for content in [r("x"), frac(&r("1"), &r("2")), column(&["1", "2"])] {
        let s = set(bytes, &d(&content), SIZE);
        let (top, bottom) = s.ink(&s.glyphs[0]);
        close(-f64::midpoint(top, bottom), s.axis(SIZE), 0.05, &content)?;
    }
    Ok(())
}

pub(super) fn an_italic_letter_takes_its_correction_before_an_operator_and_at_the_end(
    bytes: &[u8],
) -> Result<(), Failed> {
    // `x+1`: the `+` 15.68 pt after the `x` (advance 10.64, correction
    // 0.61, medium space 4.43), the whole 46.2 pt wide.
    let s = set(bytes, &(r("x") + &r("+") + &r("1")), SIZE);
    let x = s.glyph('\u{1D465}').x;
    close(s.glyph('+').x - x, 15.68, 0.1, "x to +")?;
    close(s.width, 46.2, 0.15, "x+1")?;
    // `x` alone is its advance and its correction wide.
    close(set(bytes, &r("x"), SIZE).width, 11.25, 0.05, "x")?;
    // Between two italic letters there is none: `x` then `a` puts the
    // `a` at the `x`'s advance and ends at the `a`'s advance and
    // correction.
    let s = set(bytes, &(r("x") + &r("a")), SIZE);
    close(
        s.glyph('\u{1D44E}').x - s.glyph('\u{1D465}').x,
        10.64,
        0.05,
        "x to a",
    )?;
    // Read from the ink at 8 px a point; the advances the width adds are
    // rounded to 1/8 pt (testing/powerpoint-probes/math-wrap, read from
    // glyph origins to 0.005 pt), so the reading holds to half its pixel.
    close(s.width, 22.28, 0.0625, "xa")
}

pub(super) fn a_fraction_and_a_radical_end_at_their_last_letters_correction(
    bytes: &[u8],
) -> Result<(), Failed> {
    close(
        set(bytes, &frac(&r("a"), &r("b")), SIZE).width,
        11.66,
        0.1,
        "a over b",
    )?;
    let s = set(bytes, &frac(&(r("a") + &r("+") + &r("b")), &r("2")), SIZE);
    close(s.width, 46.74, 0.1, "a+b over 2")?;
    close(
        s.glyph('+').x - s.glyph('\u{1D44E}').x,
        16.06,
        0.1,
        "a to +",
    )?;
    close(
        set(bytes, &rad(&r("x")), SIZE).width,
        24.38,
        0.1,
        "the root of x",
    )?;
    close(
        set(bytes, &rad(&r("1")), SIZE).width,
        24.21,
        0.1,
        "the root of 1",
    )
}

pub(super) fn a_sum_starts_its_box_and_stands_its_operand_a_thin_space_off(
    bytes: &[u8],
) -> Result<(), Failed> {
    // Limits above and below: the sign starts the box, the operand is
    // 29.85 pt in (the sign's 26.52 and 3.33), and the box ends at the
    // operand's advance and correction, 41.12 pt.
    let s = set(bytes, &nary("undOvr", &r("x")), SIZE);
    // The sign is drawn first, in a display size its character does not
    // map to.
    let sum = s.glyphs[0].x;
    close(sum, 0.0, 0.1, "the sign")?;
    close(s.last('\u{1D465}').x - sum, 29.85, 0.1, "sign to operand")?;
    close(s.width, 41.12, 0.15, "the sum")?;
    // Ordinary content after the operand stands a thin space and the
    // operand's correction off it: 14.57 pt from x to x.
    let s = set(bytes, &(nary("undOvr", &r("x")) + &r("x")), SIZE);
    let xs: Vec<f64> = s
        .glyphs
        .iter()
        .filter(|g| Some(g.id) == s.outlines.glyph_index('\u{1D465}').map(|id| id.0))
        .map(|g| g.x)
        .collect();
    if xs.len() != 2 {
        return Err(format!("two x, not {xs:?}").into());
    }
    close(xs[1] - xs[0], 14.57, 0.1, "x to x")?;
    close(s.width, 55.68, 0.15, "the sum and an x")
}

pub(super) fn a_sum_with_limits_beside_it_sets_the_operand_where_they_end(
    bytes: &[u8],
) -> Result<(), Failed> {
    // Limits beside the sign: the operand follows the lower limit's end,
    // 51.26 pt in, where the dictionary's thin space would have put it
    // 3.3 pt later. The tolerance holds the 0.7 pt of script space still
    // left before it.
    let s = set(bytes, &nary("subSup", &r("x")), SIZE);
    let sum = s.glyphs[0].x;
    close(sum, 0.0, 0.1, "the sign")?;
    close(s.last('\u{1D465}').x - sum, 51.26, 0.8, "sign to operand")
}
