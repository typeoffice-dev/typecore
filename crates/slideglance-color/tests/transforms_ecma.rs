//! The `EG_ColorTransform` members not covered by ported test cases.
//!
//! Every expected value below is derived from ECMA-376 §20.1.2.3 as worded
//! in the Part 3 primer's colour-transform table, read the way PowerPoint
//! draws it where the wording leaves the colour space open (the channel
//! families and the inverse act on linear light, the grey weights the stored
//! bytes: `tests/transforms_measured.rs`), and each test says how. None of
//! them was read off this crate's output.

use slideglance_color::{
    Angle60k, ColorMap, ColorRef, ColorResolver, ColorScheme, ColorTransform, PerMille,
    ResolvedColor, Rgb, SchemeColorKey, apply_color_transforms,
};

/// `<a:scrgbClr>` carries its own channels, so the scheme behind the
/// resolver never comes into it. Every slot is black and every mapping is
/// the identity so nothing in these tests can lean on the scheme.
fn resolver() -> ColorResolver {
    let black = Rgb::new(0, 0, 0);
    ColorResolver::new(
        ColorScheme {
            dk1: black,
            lt1: black,
            dk2: black,
            lt2: black,
            accent1: black,
            accent2: black,
            accent3: black,
            accent4: black,
            accent5: black,
            accent6: black,
            hlink: black,
            fol_hlink: black,
        },
        ColorMap {
            bg1: SchemeColorKey::Lt1,
            tx1: SchemeColorKey::Dk1,
            bg2: SchemeColorKey::Lt2,
            tx2: SchemeColorKey::Dk2,
            accent1: SchemeColorKey::Accent1,
            accent2: SchemeColorKey::Accent2,
            accent3: SchemeColorKey::Accent3,
            accent4: SchemeColorKey::Accent4,
            accent5: SchemeColorKey::Accent5,
            accent6: SchemeColorKey::Accent6,
            hlink: SchemeColorKey::Hlink,
            fol_hlink: SchemeColorKey::FolHlink,
        },
    )
}

fn opaque(rgb: Rgb) -> ResolvedColor {
    ResolvedColor::opaque(rgb)
}

fn rgb_of(base: Rgb, transform: ColorTransform) -> Rgb {
    apply_color_transforms(opaque(base), &transform).rgb
}

// --- the channel families -------------------------------------------------
//
// "red: Yields the input color with the specified red component, but with
// its green and blue components unchanged."
// "redOff: Yields the input color with its red component shifted, but with
// its green and blue components unchanged."
// "redMod: Yields the input color with its red component modulated by the
// given percentage."
//
// PowerPoint reads the share in linear light, not of the stored byte
// (`tests/transforms_measured.rs`): the values below follow that reading.

/// A share of full light encoded back to a byte: `1.055 x v^(1/2.4) - 0.055`.
fn encoded(v: f64) -> u8 {
    let unit = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (unit * 255.0).round() as u8
}

/// A byte decoded to its share of full light.
fn decoded(b: u8) -> f64 {
    let v = f64::from(b) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[test]
fn red_sets_the_channel_to_the_given_share_of_full_light() {
    // 80% of full light encodes to 0.9063 x 255 = 231. Green and blue are
    // untouched, so #336699 becomes #E76699.
    let out = rgb_of(
        Rgb::new(0x33, 0x66, 0x99),
        ColorTransform {
            red: Some(PerMille::new(80_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(encoded(0.8), 0x66, 0x99));
    assert_eq!(out.r, 231);
}

#[test]
fn red_off_shifts_the_channel_by_the_given_share_of_full_light() {
    // 0x33 is 0.0331 of full light; shifted by 20% it is 0.2331, which
    // encodes to 133 = 0x85.
    let out = rgb_of(
        Rgb::new(0x33, 0x66, 0x99),
        ColorTransform {
            red_off: Some(PerMille::new(20_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0x85, 0x66, 0x99));
}

#[test]
fn red_mod_scales_the_channels_light_by_the_given_percentage() {
    // "a 200% red modulate makes the red component twice as intense": 0x33
    // is 0.0331 of full light, doubled 0.0662, which encodes to 73 = 0x49.
    let out = rgb_of(
        Rgb::new(0x33, 0x66, 0x99),
        ColorTransform {
            red_mod: Some(PerMille::new(200_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0x49, 0x66, 0x99));
    assert_eq!(out.r, encoded(decoded(0x33) * 2.0));
}

#[test]
fn green_family_moves_only_the_green_channel() {
    let base = Rgb::new(0x33, 0x66, 0x99);
    // 0x66 is 0.1329 of full light; halving it gives 0.0664, 0x49.
    assert_eq!(
        rgb_of(
            base,
            ColorTransform {
                green_mod: Some(PerMille::new(50_000)),
                ..ColorTransform::default()
            }
        ),
        Rgb::new(0x33, encoded(decoded(0x66) / 2.0), 0x99)
    );
    // Setting it to 100% gives 255.
    assert_eq!(
        rgb_of(
            base,
            ColorTransform {
                green: Some(PerMille::new(100_000)),
                ..ColorTransform::default()
            }
        ),
        Rgb::new(0x33, 0xFF, 0x99)
    );
    // Shifted by -20% it falls below black and clamps there.
    assert_eq!(
        rgb_of(
            base,
            ColorTransform {
                green_off: Some(PerMille::new(-20_000)),
                ..ColorTransform::default()
            }
        ),
        Rgb::new(0x33, 0x00, 0x99)
    );
}

#[test]
fn blue_family_moves_only_the_blue_channel() {
    let base = Rgb::new(0x33, 0x66, 0x99);
    // 20% of full light encodes to 124 = 0x7C.
    assert_eq!(
        rgb_of(
            base,
            ColorTransform {
                blue: Some(PerMille::new(20_000)),
                ..ColorTransform::default()
            }
        ),
        Rgb::new(0x33, 0x66, 0x7C)
    );
    // 0x99 is 0.3185 of full light; doubled it is 0.6370, 0xD2.
    assert_eq!(
        rgb_of(
            base,
            ColorTransform {
                blue_mod: Some(PerMille::new(200_000)),
                ..ColorTransform::default()
            }
        ),
        Rgb::new(0x33, 0x66, encoded(decoded(0x99) * 2.0))
    );
    // 0.3185 shifted by 20% is 0.5185, which encodes to 0xBE.
    assert_eq!(
        rgb_of(
            base,
            ColorTransform {
                blue_off: Some(PerMille::new(20_000)),
                ..ColorTransform::default()
            }
        ),
        Rgb::new(0x33, 0x66, encoded(decoded(0x99) + 0.2))
    );
}

// --- the hue family -------------------------------------------------------
//
// "hue: Yields the input color with the specified hue, but with its
// saturation and luminance unchanged."

#[test]
fn hue_sets_the_angle_and_leaves_saturation_and_luminance() {
    // Pure red is HSL(0 degrees, 100%, 50%). The angle unit is 60000ths of
    // a degree, so 7200000 is 120 degrees, and HSL(120, 100%, 50%) is pure
    // green.
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            hue: Some(Angle60k::new(7_200_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0x00, 0xFF, 0x00));
}

#[test]
fn hue_off_shifts_the_angle() {
    // Pure red sits at 0 degrees; shifted by 120 degrees it is pure green.
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            hue_off: Some(Angle60k::new(7_200_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0x00, 0xFF, 0x00));
}

#[test]
fn hue_mod_scales_the_angle() {
    // Pure green sits at 120 degrees; half of that is 60 degrees, which at
    // 100% saturation and 50% luminance is pure yellow.
    let out = rgb_of(
        Rgb::new(0x00, 0xFF, 0x00),
        ColorTransform {
            hue_mod: Some(PerMille::new(50_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0xFF, 0xFF, 0x00));
}

#[test]
fn hue_wraps_past_a_full_turn() {
    // 480 degrees is 120 degrees past a full turn, so pure red becomes pure
    // green just as a plain 120 degree shift does.
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            hue_off: Some(Angle60k::new(28_800_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0x00, 0xFF, 0x00));
}

// --- sat and lum, the set forms -------------------------------------------

#[test]
fn sat_sets_saturation_and_leaves_hue_and_luminance() {
    // Pure red is HSL(0, 100%, 50%). Dropping saturation to zero leaves
    // luminance at 50%. PowerPoint holds that in linear light in whole
    // hundred-thousandths, which stores as 127: it draws `hslClr` at 50%
    // luminance and no saturation 7F7F7F.
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            sat: Some(PerMille::new(0)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(127, 127, 127));
}

#[test]
fn lum_sets_luminance_and_leaves_hue_and_saturation() {
    // Pure red is HSL(0, 100%, 50%). At 25% luminance the channel range runs
    // from 0 to 2 x 0.25 = 0.5, so red lands on half of full scale, which
    // PowerPoint stores as 127 (it draws FF0000 with lum 25% as 7F0000),
    // and green and blue stay at 0.
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            lum: Some(PerMille::new(25_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(127, 0x00, 0x00));
}

#[test]
fn a_set_value_is_taken_before_its_modulation() {
    // Saturation set to 100% and then halved is 50%, which is what the
    // staging documented on `apply_color_transforms` promises. Pure red at
    // HSL(0, 50%, 50%) has a channel range of 0.25 to 0.75, so red is
    // 0.75 x 255 = 191.25 and green and blue are 0.25 x 255 = 63.75.
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            sat: Some(PerMille::new(100_000)),
            sat_mod: Some(PerMille::new(50_000)),
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(191, 64, 64));
}

// --- comp, inv, gray ------------------------------------------------------

#[test]
fn comp_yields_a_colour_that_averages_to_grey_with_its_input() {
    // ECMA-376 defines the complement as the colour that, blended with the
    // original, produces a grey. #336699 is (51, 102, 153); its brightest
    // and darkest channels sum to 153 + 51 = 204, so the complement is
    // (204-51, 204-102, 204-153) = (153, 102, 51) = #996633. The midpoint of
    // the two is (102, 102, 102), which is grey, as the definition requires.
    let base = Rgb::new(0x33, 0x66, 0x99);
    let out = rgb_of(
        base,
        ColorTransform {
            comp: true,
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0x99, 0x66, 0x33));

    let mid = |a: u8, b: u8| u16::midpoint(u16::from(a), u16::from(b));
    assert_eq!(mid(base.r, out.r), mid(base.g, out.g));
    assert_eq!(mid(base.g, out.g), mid(base.b, out.b));
}

#[test]
fn inv_subtracts_each_channels_light_from_full_light() {
    // The primer's own example: "the inverse of red (1,0,0) is cyan (0,1,1)".
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            inv: true,
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(0x00, 0xFF, 0xFF));
    // Between the ends the light is inverted, not the byte: 0x33 is 0.0331
    // of full light, its inverse 0.9669, which encodes to 0xFB.
    let mid = rgb_of(
        Rgb::new(0x33, 0x33, 0x33),
        ColorTransform {
            inv: true,
            ..ColorTransform::default()
        },
    );
    assert_eq!(mid, Rgb::new(0xFB, 0xFB, 0xFB));
}

#[test]
fn gray_weights_the_stored_bytes_by_the_rec_709_coefficients() {
    // Pure red: 0.2126 x 255 = 54.2, which rounds to 54 (PowerPoint drew
    // `363636`).
    let out = rgb_of(
        Rgb::new(0xFF, 0x00, 0x00),
        ColorTransform {
            gray: true,
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(54, 54, 54));
}

#[test]
fn gray_leaves_a_grey_where_it_stands() {
    // A grey already has its own luminance, so the transform is a no-op on
    // black and on white.
    for v in [0x00, 0xFF] {
        let out = rgb_of(
            Rgb::new(v, v, v),
            ColorTransform {
                gray: true,
                ..ColorTransform::default()
            },
        );
        assert_eq!(out, Rgb::new(v, v, v), "grey of #{v:02X}{v:02X}{v:02X}");
    }
}

// --- gamma ----------------------------------------------------------------

#[test]
fn gamma_applies_the_srgb_transfer_function() {
    // "Yields the sRGB gamma shift of its input color." The sRGB transfer
    // function of IEC 61966-2-1 is 1.055 x v^(1/2.4) - 0.055 above 0.0031308.
    // 0x80 is 128/255 = 0.50196, and 1.055 x 0.50196^(1/2.4) - 0.055 =
    // 0.73669; 0.73669 x 255 = 187.9, which rounds to 188.
    let out = rgb_of(
        Rgb::new(0x80, 0x80, 0x80),
        ColorTransform {
            gamma: true,
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(188, 188, 188));
}

#[test]
fn inv_gamma_applies_the_inverse_srgb_transfer_function() {
    // "Yields the inverse sRGB gamma shift of its input color." The inverse
    // is ((v + 0.055) / 1.055)^2.4 above 0.04045. For 0.50196 that is
    // 0.21587, and 0.21587 x 255 = 55.0, which rounds to 55.
    let out = rgb_of(
        Rgb::new(0x80, 0x80, 0x80),
        ColorTransform {
            inv_gamma: true,
            ..ColorTransform::default()
        },
    );
    assert_eq!(out, Rgb::new(55, 55, 55));
}

#[test]
fn gamma_and_inv_gamma_are_each_other_s_inverse() {
    // Applying one and then the other returns the input, up to the rounding
    // of an 8-bit channel.
    for v in [0x00u8, 0x20, 0x80, 0xC0, 0xFF] {
        let out = rgb_of(
            Rgb::new(v, v, v),
            ColorTransform {
                gamma: true,
                inv_gamma: true,
                ..ColorTransform::default()
            },
        );
        assert!(
            out.r.abs_diff(v) <= 1,
            "round trip of #{v:02X} landed on #{:02X}",
            out.r
        );
    }
}

// --- the alpha family -----------------------------------------------------

#[test]
fn alpha_off_shifts_opacity() {
    // The primer's own example: "a 10% alpha offset increases a 50% opacity
    // to 60%".
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            alpha: Some(PerMille::new(50_000)),
            alpha_off: Some(PerMille::new(10_000)),
            ..ColorTransform::default()
        },
    );
    assert!((result.alpha - 0.6).abs() < 1e-9, "alpha {}", result.alpha);
}

#[test]
fn alpha_mod_scales_opacity() {
    // The primer's own example: "a 200% alpha modulate makes an input color
    // twice as opaque", so 50% becomes 100%.
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            alpha: Some(PerMille::new(50_000)),
            alpha_mod: Some(PerMille::new(200_000)),
            ..ColorTransform::default()
        },
    );
    assert!((result.alpha - 1.0).abs() < 1e-9, "alpha {}", result.alpha);
}

#[test]
fn opacity_never_leaves_its_range() {
    let result = apply_color_transforms(
        opaque(Rgb::new(0xFF, 0x00, 0x00)),
        &ColorTransform {
            alpha: Some(PerMille::new(80_000)),
            alpha_off: Some(PerMille::new(50_000)),
            ..ColorTransform::default()
        },
    );
    assert!((result.alpha - 1.0).abs() < 1e-9, "alpha {}", result.alpha);
}

// --- scrgbClr -------------------------------------------------------------

#[test]
fn scrgb_reads_each_percentage_onto_the_channel_s_full_scale() {
    // The standard's own example is `<a:scrgbClr r="50000" g="50000"
    // b="50000"/>`, which it calls 50% on each channel. Half of full scale
    // is 0.5 x 255 = 127.5, which rounds to 128.
    let out = resolver().resolve(&ColorRef::ScRgb {
        r: 50_000,
        g: 50_000,
        b: 50_000,
        transform: ColorTransform::default(),
    });
    assert_eq!(out.rgb, Rgb::new(128, 128, 128));
    assert!((out.alpha - 1.0).abs() < 1e-9);
}

#[test]
fn scrgb_carries_its_own_transforms() {
    // 100% red with a 50% shade keeps half of the red in linear light,
    // which encodes back to 188.
    let out = resolver().resolve(&ColorRef::ScRgb {
        r: 100_000,
        g: 0,
        b: 0,
        transform: ColorTransform {
            shade: Some(PerMille::new(50_000)),
            ..ColorTransform::default()
        },
    });
    assert_eq!(out.rgb, Rgb::new(188, 0, 0));
}

// --- the staging itself ---------------------------------------------------

#[test]
fn a_transform_that_is_absent_changes_nothing() {
    // Every field of the default is absent, so a colour carrying none of the
    // 28 transforms comes back untouched.
    let base = Rgb::new(0x12, 0x34, 0x56);
    assert_eq!(rgb_of(base, ColorTransform::default()), base);
}
