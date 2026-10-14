//! HSL color space conversions per W3C CSS Color Module Level 3 §4.2.4.
//!
//! All channels are in `[0, 1]`. The algorithms here follow the spec
//! operation-for-operation so that round-trip conversions are bit-identical
//! on the same IEEE-754 inputs.

use crate::rgb::Rgb;
use crate::transforms::{byte_of_linear, linear_of_unit};

/// HSL triple in the range `[0, 1]` for each channel.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Hsl {
    /// Hue, normalized to `[0, 1]`.
    pub h: f64,
    /// Saturation, in `[0, 1]`.
    pub s: f64,
    /// Lightness, in `[0, 1]`.
    pub l: f64,
}

impl Hsl {
    /// Constructs an HSL triple.
    #[inline]
    #[must_use]
    pub const fn new(h: f64, s: f64, l: f64) -> Self {
        Self { h, s, l }
    }

    /// Converts an `Rgb` to `Hsl`.
    // Single-character bindings r/g/b/h/s/l/min/max match the mathematical
    // notation in W3C CSS Color Module Level 3 §4.2.4.
    #[allow(clippy::many_single_char_names)]
    #[must_use]
    pub fn from_rgb(rgb: Rgb) -> Self {
        Self::from_unit_rgb(
            f64::from(rgb.r) / 255.0,
            f64::from(rgb.g) / 255.0,
            f64::from(rgb.b) / 255.0,
        )
    }

    /// Converts red, green and blue held as unrounded shares of full scale
    /// (`[0, 1]`) to `Hsl`.
    #[allow(clippy::many_single_char_names)]
    #[must_use]
    pub fn from_unit_rgb(r: f64, g: f64, b: f64) -> Self {
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = max.midpoint(min);

        if max == min {
            return Self { h: 0.0, s: 0.0, l };
        }

        let d = max - min;
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };

        let h = if max == r {
            ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
        } else if max == g {
            ((b - r) / d + 2.0) / 6.0
        } else {
            ((r - g) / d + 4.0) / 6.0
        };

        Self { h, s, l }
    }

    /// Converts this `Hsl` back to `Rgb`.
    #[allow(clippy::many_single_char_names)]
    #[must_use]
    pub fn to_rgb(self) -> Rgb {
        let [r, g, b] = self.to_unit_rgb();
        Rgb::new(
            round_to_u8(r * 255.0),
            round_to_u8(g * 255.0),
            round_to_u8(b * 255.0),
        )
    }

    /// Converts this `Hsl` to red, green and blue as unrounded shares of
    /// full scale. A saturation outside `[0, 1]` is used as it stands, so
    /// a channel may land outside `[0, 1]` and the caller clamps it.
    #[allow(clippy::many_single_char_names)]
    #[must_use]
    pub fn to_unit_rgb(self) -> [f64; 3] {
        let Self { h, s, l } = self;

        if s == 0.0 {
            return [l, l, l];
        }

        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;

        [
            hue_to_rgb(p, q, h + 1.0 / 3.0),
            hue_to_rgb(p, q, h),
            hue_to_rgb(p, q, h - 1.0 / 3.0),
        ]
    }
}

/// Converts an `<a:hslClr>` triple to [`Rgb`], in the schema's own units:
/// `hue` in 60000ths of a degree (`ST_PositiveFixedAngle`, so `21600000`
/// is a full turn), `sat` and `lum` in thousandths of a percent
/// (`ST_Percentage`, so `100000` is 100%). A hue past a full turn wraps;
/// a saturation or a lightness past 100% is clamped.
///
/// The channels are held in linear light in whole steps before they are
/// stored, as the HSL transforms hold them (see
/// `transforms::apply_color_transforms`): PowerPoint for Mac 16.113 draws
/// `hue 0 sat 0 lum 50%` as `7F7F7F` and `hue 0 sat 100% lum 25%` as
/// `7F0000`, where rounding 127.5 to a byte would give `80`.
#[must_use]
pub fn hsl_to_rgb(hue_60000ths: u32, sat_1000ths: u32, lum_1000ths: u32) -> Rgb {
    let h = (f64::from(hue_60000ths) / FULL_TURN_60000THS).rem_euclid(1.0);
    let s = (f64::from(sat_1000ths) / PERCENT_1000THS).clamp(0.0, 1.0);
    let l = (f64::from(lum_1000ths) / PERCENT_1000THS).clamp(0.0, 1.0);
    let [red, green, blue] = Hsl::new(h, s, l)
        .to_unit_rgb()
        .map(|c| byte_of_linear(linear_of_unit(c)));
    Rgb::new(red, green, blue)
}

/// 360 degrees in 60000ths of a degree.
const FULL_TURN_60000THS: f64 = 21_600_000.0;

/// 100% in thousandths of a percent.
const PERCENT_1000THS: f64 = 100_000.0;

fn hue_to_rgb(p: f64, q: f64, t: f64) -> f64 {
    let mut tt = t;
    if tt < 0.0 {
        tt += 1.0;
    }
    if tt > 1.0 {
        tt -= 1.0;
    }
    if tt < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * tt;
    }
    if tt < 1.0 / 2.0 {
        return q;
    }
    if tt < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - tt) * 6.0;
    }
    p
}

fn round_to_u8(v: f64) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_pure_red() {
        let rgb = Rgb::new(0xFF, 0x00, 0x00);
        assert_eq!(Hsl::from_rgb(rgb).to_rgb(), rgb);
    }

    #[test]
    fn roundtrips_pure_green() {
        let rgb = Rgb::new(0x00, 0xFF, 0x00);
        assert_eq!(Hsl::from_rgb(rgb).to_rgb(), rgb);
    }

    #[test]
    fn roundtrips_pure_blue() {
        let rgb = Rgb::new(0x00, 0x00, 0xFF);
        assert_eq!(Hsl::from_rgb(rgb).to_rgb(), rgb);
    }

    #[test]
    fn roundtrips_white_and_black() {
        for c in [Rgb::new(0xFF, 0xFF, 0xFF), Rgb::new(0x00, 0x00, 0x00)] {
            assert_eq!(Hsl::from_rgb(c).to_rgb(), c);
        }
    }

    #[test]
    fn hsl_clr_units_reach_the_primaries() {
        assert_eq!(hsl_to_rgb(0, 100_000, 50_000), Rgb::new(0xFF, 0x00, 0x00));
        assert_eq!(
            hsl_to_rgb(7_200_000, 100_000, 50_000),
            Rgb::new(0x00, 0xFF, 0x00)
        );
        assert_eq!(
            hsl_to_rgb(14_400_000, 100_000, 50_000),
            Rgb::new(0x00, 0x00, 0xFF)
        );
    }

    #[test]
    fn hsl_clr_with_no_saturation_is_grey_from_its_lightness() {
        // PowerPoint draws a half grey 7F7F7F: see `hsl_to_rgb`.
        assert_eq!(hsl_to_rgb(0, 0, 50_000), Rgb::new(0x7F, 0x7F, 0x7F));
        assert_eq!(hsl_to_rgb(0, 0, 0), Rgb::new(0, 0, 0));
        assert_eq!(hsl_to_rgb(0, 0, 100_000), Rgb::new(0xFF, 0xFF, 0xFF));
    }

    #[test]
    fn hsl_clr_hue_wraps_and_percentages_clamp() {
        assert_eq!(
            hsl_to_rgb(21_600_000, 100_000, 50_000),
            hsl_to_rgb(0, 100_000, 50_000)
        );
        assert_eq!(
            hsl_to_rgb(0, 250_000, 50_000),
            hsl_to_rgb(0, 100_000, 50_000)
        );
        assert_eq!(hsl_to_rgb(0, 100_000, 999_999), Rgb::new(0xFF, 0xFF, 0xFF));
    }

    #[test]
    fn gray_has_zero_saturation() {
        let hsl = Hsl::from_rgb(Rgb::new(0x80, 0x80, 0x80));
        assert_eq!(hsl.s, 0.0);
        assert_eq!(hsl.h, 0.0);
    }
}
