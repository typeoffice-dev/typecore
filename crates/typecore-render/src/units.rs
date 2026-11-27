//! The model's units as the renderer draws them: EMU as CSS pixels at 96
//! dpi, angles in degrees, percentages as fractions.

use slideglance_ooxml::value::{Angle, Emu, Percent};
use slideglance_units::{DEFAULT_DPI, EMU_PER_INCH, rotation_to_degrees};

/// EMU in one pixel at the renderer's resolution.
pub const EMU_PER_PX: f64 = EMU_PER_INCH as f64 / DEFAULT_DPI as f64;

/// `emu` in pixels, computed as SlideGlance 1's `Emu::to_pixels` does (inches
/// times the resolution), so the same EMU gives the same float.
pub fn px(emu: i64) -> f64 {
    (emu as f64 / EMU_PER_INCH as f64) * f64::from(DEFAULT_DPI)
}

/// A schema length in pixels; `0` where it is absent.
pub fn emu_px(emu: Option<Emu>) -> f64 {
    emu.map_or(0.0, |e| px(e.0))
}

/// A schema angle (60,000ths of a degree) in degrees; `0` where absent.
pub fn degrees(angle: Option<Angle>) -> f64 {
    angle.map_or(0.0, |a| rotation_to_degrees(a.0))
}

/// A schema percentage (1,000ths of a percent) as a fraction, `default`
/// where absent: `100000` is `1`.
pub fn fraction(value: Option<Percent>, default: f64) -> f64 {
    value.map_or(default, |p| p.0 as f64 / 100_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inch_is_ninety_six_pixels() {
        assert_eq!(px(914_400), 96.0);
        assert_eq!(EMU_PER_PX, 9525.0);
        assert_eq!(emu_px(None), 0.0);
    }

    #[test]
    fn angles_and_percentages_read_in_their_units() {
        assert_eq!(degrees(Some(Angle(5_400_000))), 90.0);
        assert_eq!(fraction(Some(Percent(50_000)), 1.0), 0.5);
        assert_eq!(fraction(None, 1.0), 1.0);
    }
}
