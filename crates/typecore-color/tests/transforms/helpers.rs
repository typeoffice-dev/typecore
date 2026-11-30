//! Fixtures shared by the transform cases.

use super::*;

pub(super) fn opaque(rgb: Rgb) -> ResolvedColor {
    ResolvedColor::opaque(rgb)
}

pub(super) fn transformed(rgb: Rgb, transform: ColorTransform) -> Rgb {
    apply_color_transforms(opaque(rgb), &transform).rgb
}

/// Asserts `actual` is within one level per channel of what PowerPoint
/// drew: each stage here rounds to eight bits, and the PDF's colour is
/// rounded once, so a chain of two stages may land one level apart.
pub(super) fn assert_near(actual: Rgb, measured: Rgb) {
    let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        near(actual.r, measured.r) && near(actual.g, measured.g) && near(actual.b, measured.b),
        "{actual:?} is not within one level of {measured:?}"
    );
}

pub(super) fn tinted(rgb: Rgb, val: i32) -> Rgb {
    apply_color_transforms(
        opaque(rgb),
        &ColorTransform {
            tint: Some(PerMille::new(val)),
            ..Default::default()
        },
    )
    .rgb
}
