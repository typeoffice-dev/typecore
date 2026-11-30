//! The resolver and colour fixtures the ECMA-376 cases use.

use super::*;

/// `<a:scrgbClr>` carries its own channels, so the scheme behind the
/// resolver never comes into it. Every slot is black and every mapping is
/// the identity so nothing in these tests can lean on the scheme.
pub(super) fn resolver() -> ColorResolver {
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

pub(super) fn opaque(rgb: Rgb) -> ResolvedColor {
    ResolvedColor::opaque(rgb)
}

pub(super) fn rgb_of(base: Rgb, transform: ColorTransform) -> Rgb {
    apply_color_transforms(opaque(base), &transform).rgb
}
