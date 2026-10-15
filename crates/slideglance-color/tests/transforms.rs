//! Cases taken from the colour rules of ECMA-376.
//!
//! The cases below assert on `Rgb` directly rather than on hex strings,
//! since `Rgb` is the underlying semantic a hex string would otherwise
//! need to preserve case for (lowercase for a transformed output, the
//! input's own case for pass-through).

use slideglance_color::{ColorTransform, PerMille, ResolvedColor, Rgb, apply_color_transforms};

fn opaque(rgb: Rgb) -> ResolvedColor {
    ResolvedColor::opaque(rgb)
}

#[test]
fn returns_unchanged_color_when_no_transforms() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform::default(),
    );
    assert_eq!(result, ResolvedColor::new(Rgb::new(0xFF, 0x00, 0x00), 1.0));
}

// --- lumMod / lumOff ---

#[test]
fn lum_mod_50pct_darkens_gray_to_404040() {
    // #808080 -> HSL(0, 0, 0.502) -> lumMod 50% -> l=0.251 -> ~#404040
    let result = apply_color_transforms(
        opaque(Rgb::new(0x80, 0x80, 0x80)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(50_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x40, 0x40, 0x40));
    assert_eq!(result.alpha, 1.0);
}

#[test]
fn lum_mod_100pct_is_identity() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x80, 0x80, 0x80)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x80, 0x80, 0x80));
}

#[test]
fn lum_off_brightens_black_to_gray() {
    // #000000 -> HSL(0, 0, 0) -> lumOff +50% -> l=0.5, which PowerPoint
    // for Mac 16.113 draws 7F7F7F (half of full scale in linear light in
    // whole hundred-thousandths stores as 127).
    let result = apply_color_transforms(
        opaque(Rgb::new(0x00, 0x00, 0x00)),
        &ColorTransform {
            lum_off: Some(PerMille::new(50_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x7F, 0x7F, 0x7F));
}

#[test]
fn lum_mod_and_lum_off_combine() {
    // #808080 -> l=0.502 -> lumMod 75% + lumOff 25% -> l = 0.502*0.75 + 0.25 = 0.6265
    let base = opaque(Rgb::new(0x80, 0x80, 0x80));
    let result = apply_color_transforms(
        base,
        &ColorTransform {
            lum_mod: Some(PerMille::new(75_000)),
            lum_off: Some(PerMille::new(25_000)),
            ..Default::default()
        },
    );
    assert_ne!(result.rgb, base.rgb);
    assert_eq!(result.alpha, 1.0);
}

#[test]
fn lum_clamps_to_one_when_overflowed() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0xFF, 0xFF)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(200_000)),
            lum_off: Some(PerMille::new(50_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0xFF, 0xFF, 0xFF));
}

#[test]
fn lum_clamps_to_zero_when_lum_mod_is_zero() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x80, 0x80, 0x80)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(0)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x00, 0x00, 0x00));
}

// --- tint (blend toward white) ---
//
// Every expected colour below is what PowerPoint for Mac 16 drew for a
// rectangle filled with the stated colour, read from the PDF it saved.

fn transformed(rgb: Rgb, transform: ColorTransform) -> Rgb {
    apply_color_transforms(opaque(rgb), &transform).rgb
}

/// Asserts `actual` is within one level per channel of what PowerPoint
/// drew: each stage here rounds to eight bits, and the PDF's colour is
/// rounded once, so a chain of two stages may land one level apart.
fn assert_near(actual: Rgb, measured: Rgb) {
    let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        near(actual.r, measured.r) && near(actual.g, measured.g) && near(actual.b, measured.b),
        "{actual:?} is not within one level of {measured:?}"
    );
}

#[test]
fn tint_keeps_its_share_of_the_colour_in_linear_light() {
    let tint = |amount| ColorTransform {
        tint: Some(PerMille::new(amount)),
        ..Default::default()
    };
    let green = Rgb::new(0x9B, 0xBB, 0x59);
    assert_near(transformed(green, tint(50_000)), Rgb::new(213, 224, 196));
    assert_near(transformed(green, tint(15_000)), Rgb::new(243, 246, 239));
    assert_eq!(
        transformed(Rgb::new(0x80, 0x80, 0x80), tint(0)),
        Rgb::new(255, 255, 255)
    );
    assert_near(transformed(green, tint(100_000)), green);
}

// --- tint (the share of the colour kept, the rest white, in linear light) ---

fn tinted(rgb: Rgb, val: i32) -> Rgb {
    apply_color_transforms(
        opaque(rgb),
        &ColorTransform {
            tint: Some(PerMille::new(val)),
            ..Default::default()
        },
    )
    .rgb
}

#[test]
fn tint_matches_powerpoint_on_table_style_fills() {
    // PowerPoint 16.113, table-style fills of accent 5B9BD5.
    assert_eq!(
        tinted(Rgb::new(0x5B, 0x9B, 0xD5), 20_000),
        Rgb::new(0xEA, 0xEF, 0xF7)
    );
    assert_eq!(
        tinted(Rgb::new(0x5B, 0x9B, 0xD5), 40_000),
        Rgb::new(0xD2, 0xDE, 0xEF)
    );
}

#[test]
fn tint_50pct_on_red_blends_in_linear_light() {
    // Half of linear 0 plus half of white is linear 0.5, sRGB 188.
    assert_eq!(
        tinted(Rgb::new(0xFF, 0x00, 0x00), 50_000),
        Rgb::new(0xFF, 0xBC, 0xBC)
    );
}

#[test]
fn tint_100pct_is_identity() {
    assert_eq!(
        tinted(Rgb::new(0x12, 0x34, 0x56), 100_000),
        Rgb::new(0x12, 0x34, 0x56)
    );
}

#[test]
fn tint_0pct_yields_white() {
    assert_eq!(
        tinted(Rgb::new(0x00, 0x00, 0x00), 0),
        Rgb::new(0xFF, 0xFF, 0xFF)
    );
}

#[test]
fn tint_on_white_is_no_op() {
    assert_eq!(
        tinted(Rgb::new(0xFF, 0xFF, 0xFF), 50_000),
        Rgb::new(0xFF, 0xFF, 0xFF)
    );
}

// --- shade (blend toward black) ---

#[test]
fn shade_keeps_its_share_of_the_colour_in_linear_light() {
    let shade = |amount| ColorTransform {
        shade: Some(PerMille::new(amount)),
        ..Default::default()
    };
    let red = Rgb::new(0xC0, 0x50, 0x4D);
    assert_near(transformed(red, shade(20_000)), Rgb::new(91, 33, 33));
    assert_near(transformed(red, shade(60_000)), Rgb::new(153, 62, 59));
}

/// The bytes are exact: `testing/powerpoint-probes/color-readings` read them from the
/// PDF PowerPoint for Mac 16.113 saved, each shape filled `9BBB59` with the transforms
/// written in the order named.
#[test]
fn a_blend_written_first_runs_before_the_hsl_stage() {
    let green = Rgb::new(0x9B, 0xBB, 0x59);
    let both = |blend_first| ColorTransform {
        tint: Some(PerMille::new(50_000)),
        sat_mod: Some(PerMille::new(300_000)),
        blend_first,
        ..Default::default()
    };
    // `tint` then `satMod`, and `satMod` then `tint`.
    assert_eq!(transformed(green, both(true)), Rgb::new(0xDA, 0xFD, 0xA7));
    assert_eq!(transformed(green, both(false)), Rgb::new(0xE1, 0xFF, 0xBC));
    // Each alone.
    let tint = ColorTransform {
        sat_mod: None,
        ..both(false)
    };
    let sat_mod = ColorTransform {
        tint: None,
        ..both(false)
    };
    assert_eq!(transformed(green, tint), Rgb::new(0xD5, 0xE0, 0xC4));
    assert_eq!(transformed(green, sat_mod), Rgb::new(0xBD, 0xFF, 0x00));
}

#[test]
fn sat_mod_past_full_clamps_the_channels_not_the_saturation() {
    // Each colour filled a rectangle with `<a:satMod>`; the value is the
    // fill colour of the PDF PowerPoint for Mac 16 saved.
    let measured = [
        ("4472C4", 300_000, "004EFF"),
        ("C00000", 200_000, "FF0000"),
        ("70AD47", 250_000, "61FA00"),
        ("FFC000", 400_000, "FFFF00"),
        ("7030A0", 300_000, "8000FF"),
        ("2E75B6", 180_000, "0077EC"),
        ("A5A5A5", 500_000, "A5A5A5"),
        ("ED7D31", 300_000, "FF5900"),
        ("5B9BD5", 150_000, "3C9CF4"),
        ("264478", 300_000, "002ECA"),
        ("9E480E", 250_000, "FF3300"),
        ("43682B", 350_000, "33B400"),
    ];
    let rgb = |hex: &str| {
        let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex");
        Rgb::new(channel(0), channel(2), channel(4))
    };
    for (input, amount, drawn) in measured {
        let got = transformed(
            rgb(input),
            ColorTransform {
                sat_mod: Some(PerMille::new(amount)),
                ..Default::default()
            },
        );
        assert_eq!(got, rgb(drawn), "{input} satMod {amount}");
    }
}

#[test]
fn shade_0pct_yields_black() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0xFF, 0xFF)),
        &ColorTransform {
            shade: Some(PerMille::new(0)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x00, 0x00, 0x00));
}

#[test]
fn shade_100pct_is_identity() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            shade: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0xFF, 0x00, 0x00));
}

#[test]
fn shade_on_black_is_no_op() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x00, 0x00, 0x00)),
        &ColorTransform {
            shade: Some(PerMille::new(50_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x00, 0x00, 0x00));
}

// --- alpha ---

#[test]
fn alpha_50pct() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            alpha: Some(PerMille::new(50_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0xFF, 0x00, 0x00));
    assert_eq!(result.alpha, 0.5);
}

#[test]
fn alpha_0pct_is_fully_transparent() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            alpha: Some(PerMille::new(0)),
            ..Default::default()
        },
    );
    assert_eq!(result.alpha, 0.0);
}

#[test]
fn alpha_100pct() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            alpha: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.alpha, 1.0);
}

// --- compound transforms ---

#[test]
fn applies_multiple_transforms_in_sequence() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x44, 0x72, 0xC4)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(75_000)),
            tint: Some(PerMille::new(20_000)),
            alpha: Some(PerMille::new(80_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.alpha, 0.8);
    // The original test only asserts truthy hex; we just assert the color
    // changed away from the input.
    assert_ne!(result.rgb, Rgb::new(0x44, 0x72, 0xC4));
}

// --- HSL roundtrip preservation through lumMod 100% ---

#[test]
fn preserves_pure_red_through_lum_mod_100pct() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0xFF, 0x00, 0x00));
}

#[test]
fn preserves_pure_green_through_lum_mod_100pct() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x00, 0xFF, 0x00)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x00, 0xFF, 0x00));
}

#[test]
fn preserves_pure_blue_through_lum_mod_100pct() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x00, 0x00, 0xFF)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x00, 0x00, 0xFF));
}

#[test]
fn preserves_white_through_lum_mod_100pct() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0xFF, 0xFF)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0xFF, 0xFF, 0xFF));
}

#[test]
fn preserves_black_through_lum_mod_100pct() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x00, 0x00, 0x00)),
        &ColorTransform {
            lum_mod: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x00, 0x00, 0x00));
}

// --- satMod / satOff ---

#[test]
fn sat_mod_full_desaturates_to_grayscale() {
    // satMod=0 -> S = 0 -> chroma collapses to luminance gray.
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            sat_mod: Some(PerMille::new(0)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb.r, result.rgb.g);
    assert_eq!(result.rgb.g, result.rgb.b);
}

#[test]
fn sat_mod_100pct_is_identity() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x44, 0x72, 0xC4)),
        &ColorTransform {
            sat_mod: Some(PerMille::new(100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x44, 0x72, 0xC4));
}

#[test]
fn sat_off_negative_desaturates() {
    // satOff = -1.0 -> drives saturation toward zero (clamped).
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            sat_off: Some(PerMille::new(-100_000)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb.r, result.rgb.g);
    assert_eq!(result.rgb.g, result.rgb.b);
}

#[test]
fn sat_off_zero_is_identity() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0x44, 0x72, 0xC4)),
        &ColorTransform {
            sat_off: Some(PerMille::new(0)),
            ..Default::default()
        },
    );
    assert_eq!(result.rgb, Rgb::new(0x44, 0x72, 0xC4));
}

#[test]
fn sat_mod_combined_with_lum_mod_shares_hsl_round_trip() {
    // satMod + lumMod must compose in a single HSL pass (matches the
    // single-conversion contract documented on apply_color_transforms).
    let combined = apply_color_transforms(
        opaque(Rgb::new(0x44, 0x72, 0xC4)),
        &ColorTransform {
            sat_mod: Some(PerMille::new(80_000)),
            lum_mod: Some(PerMille::new(75_000)),
            ..Default::default()
        },
    );
    // Smoke check: result is darker (lumMod < 1) and less saturated
    // than the input but still distinguishably colored.
    assert!(combined.rgb.r != 0 || combined.rgb.g != 0 || combined.rgb.b != 0);
    let max = combined.rgb.r.max(combined.rgb.g).max(combined.rgb.b);
    let min = combined.rgb.r.min(combined.rgb.g).min(combined.rgb.b);
    assert!(max > min, "sat_mod=0.8 should retain some chroma");
}

#[test]
fn sat_mod_clamps_above_one() {
    // satMod=2.0 saturates beyond 100% - clamp to 1.0 (no overflow).
    let result = apply_color_transforms(
        opaque(Rgb::new(0x80, 0x80, 0x80)),
        &ColorTransform {
            sat_mod: Some(PerMille::new(200_000)),
            ..Default::default()
        },
    );
    // Pure gray (S=0) stays gray under any satMod multiplier.
    assert_eq!(result.rgb.r, result.rgb.g);
    assert_eq!(result.rgb.g, result.rgb.b);
}
