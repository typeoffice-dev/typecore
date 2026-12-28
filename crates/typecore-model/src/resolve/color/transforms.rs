//! Reading the transform children of a colour element, and the attribute readers they share.

use super::*;

/// The most transforms of one colour that are applied. A colour of the theme or of a table
/// style is resolved for everything drawn in it, its transforms with it.
pub(super) const MOST_TRANSFORMS: usize = 64;

/// The transform children of the six colour elements are the same choice
/// (`EG_ColorTransform`), generated as one enum per element.
macro_rules! transforms_of {
    ($name:ident, $ty:ty) => {
        pub(super) fn $name(children: &[$ty]) -> Result<ColorTransform, ColorError> {
            type T = $ty;
            let mut t = ColorTransform::default();
            // `PowerPoint` applies the children in the order written, and the stages do not
            // commute, so the order is kept beside the values (`ColorTransform::order`).
            for child in children.iter().take(MOST_TRANSFORMS) {
                match child {
                    T::Tint(v) => {
                        t.tint = Some(per_mille(v.val, "a:tint")?);
                        t.order.push(TransformKind::Tint);
                    }
                    T::Shade(v) => {
                        t.shade = Some(per_mille(v.val, "a:shade")?);
                        t.order.push(TransformKind::Shade);
                    }
                    T::Hue(v) => {
                        t.hue = Some(angle(v.val, "a:hue")?);
                        t.order.push(TransformKind::Hue);
                    }
                    T::HueOff(v) => {
                        t.hue_off = Some(angle(v.val, "a:hueOff")?);
                        t.order.push(TransformKind::HueOff);
                    }
                    T::HueMod(v) => {
                        t.hue_mod = Some(per_mille(v.val, "a:hueMod")?);
                        t.order.push(TransformKind::HueMod);
                    }
                    T::Sat(v) => {
                        t.sat = Some(per_mille(v.val, "a:sat")?);
                        t.order.push(TransformKind::Sat);
                    }
                    T::SatOff(v) => {
                        t.sat_off = Some(per_mille(v.val, "a:satOff")?);
                        t.order.push(TransformKind::SatOff);
                    }
                    T::SatMod(v) => {
                        t.sat_mod = Some(per_mille(v.val, "a:satMod")?);
                        t.order.push(TransformKind::SatMod);
                    }
                    T::Lum(v) => {
                        t.lum = Some(per_mille(v.val, "a:lum")?);
                        t.order.push(TransformKind::Lum);
                    }
                    T::LumOff(v) => {
                        t.lum_off = Some(per_mille(v.val, "a:lumOff")?);
                        t.order.push(TransformKind::LumOff);
                    }
                    T::LumMod(v) => {
                        t.lum_mod = Some(per_mille(v.val, "a:lumMod")?);
                        t.order.push(TransformKind::LumMod);
                    }
                    T::Red(v) => {
                        t.red = Some(per_mille(v.val, "a:red")?);
                        t.order.push(TransformKind::Red);
                    }
                    T::RedOff(v) => {
                        t.red_off = Some(per_mille(v.val, "a:redOff")?);
                        t.order.push(TransformKind::RedOff);
                    }
                    T::RedMod(v) => {
                        t.red_mod = Some(per_mille(v.val, "a:redMod")?);
                        t.order.push(TransformKind::RedMod);
                    }
                    T::Green(v) => {
                        t.green = Some(per_mille(v.val, "a:green")?);
                        t.order.push(TransformKind::Green);
                    }
                    T::GreenOff(v) => {
                        t.green_off = Some(per_mille(v.val, "a:greenOff")?);
                        t.order.push(TransformKind::GreenOff);
                    }
                    T::GreenMod(v) => {
                        t.green_mod = Some(per_mille(v.val, "a:greenMod")?);
                        t.order.push(TransformKind::GreenMod);
                    }
                    T::Blue(v) => {
                        t.blue = Some(per_mille(v.val, "a:blue")?);
                        t.order.push(TransformKind::Blue);
                    }
                    T::BlueOff(v) => {
                        t.blue_off = Some(per_mille(v.val, "a:blueOff")?);
                        t.order.push(TransformKind::BlueOff);
                    }
                    T::BlueMod(v) => {
                        t.blue_mod = Some(per_mille(v.val, "a:blueMod")?);
                        t.order.push(TransformKind::BlueMod);
                    }
                    T::Comp(_) => {
                        t.comp = true;
                        t.order.push(TransformKind::Comp);
                    }
                    T::Inv(_) => {
                        t.inv = true;
                        t.order.push(TransformKind::Inv);
                    }
                    T::Gray(_) => {
                        t.gray = true;
                        t.order.push(TransformKind::Gray);
                    }
                    T::Gamma(_) => {
                        t.gamma = true;
                        t.order.push(TransformKind::Gamma);
                    }
                    T::InvGamma(_) => {
                        t.inv_gamma = true;
                        t.order.push(TransformKind::InvGamma);
                    }
                    T::Alpha(v) => t.alpha = Some(per_mille(v.val, "a:alpha")?),
                    T::AlphaOff(v) => t.alpha_off = Some(per_mille(v.val, "a:alphaOff")?),
                    T::AlphaMod(v) => t.alpha_mod = Some(per_mille(v.val, "a:alphaMod")?),
                }
            }
            Ok(t)
        }
    };
}

transforms_of!(scrgb_transforms, a::ScRgbColorChoiceChoice);
transforms_of!(srgb_transforms, a::SRgbColorChoiceChoice);
transforms_of!(hsl_transforms, a::HslColorChoiceChoice);
transforms_of!(system_transforms, a::SystemColorChoiceChoice);
transforms_of!(scheme_transforms, a::SchemeColorChoiceChoice);
transforms_of!(preset_transforms, a::PresetColorChoiceChoice);

pub(super) fn missing(element: &'static str, attribute: &str) -> ColorError {
    ColorError::Malformed {
        element,
        detail: format!("no {attribute}"),
    }
}

/// A transform amount in 1/1000 of a percent.
fn per_mille(
    v: Option<typecore_ooxml::value::Percent>,
    element: &'static str,
) -> Result<PerMille, ColorError> {
    let v = v.ok_or_else(|| missing(element, "val"))?;
    i32::try_from(v.0)
        .map(PerMille::new)
        .map_err(|_| ColorError::Malformed {
            element,
            detail: format!("{} is out of range", v.0),
        })
}

/// A transform angle in 1/60000 of a degree.
fn angle(
    v: Option<typecore_ooxml::value::Angle>,
    element: &'static str,
) -> Result<Angle60k, ColorError> {
    let v = v.ok_or_else(|| missing(element, "val"))?;
    i32::try_from(v.0)
        .map(Angle60k::new)
        .map_err(|_| ColorError::Malformed {
            element,
            detail: format!("{} is out of range", v.0),
        })
}

/// An `a:hslClr` component: the converter reads 0 and up, so a negative one reads as 0,
/// the least the component means.
pub(super) fn hsl_component(
    v: Option<i64>,
    element: &'static str,
    attribute: &str,
) -> Result<u32, ColorError> {
    let v = v.ok_or_else(|| missing(element, attribute))?;
    u32::try_from(v.max(0)).map_err(|_| ColorError::Malformed {
        element,
        detail: format!("{attribute} {v} is out of range"),
    })
}

pub(super) fn scrgb_component(
    v: Option<typecore_ooxml::value::Percent>,
    attribute: &str,
) -> Result<i32, ColorError> {
    let v = v.ok_or_else(|| missing("a:scrgbClr", attribute))?;
    i32::try_from(v.0).map_err(|_| ColorError::Malformed {
        element: "a:scrgbClr",
        detail: format!("{attribute} {} is out of range", v.0),
    })
}

pub(super) fn hex(
    v: Option<&str>,
    element: &'static str,
    attribute: &str,
) -> Result<Rgb, ColorError> {
    let v = v.ok_or_else(|| missing(element, attribute))?;
    Rgb::from_hex(v).map_err(|e| ColorError::Malformed {
        element,
        detail: format!("{attribute} {v}: {e}"),
    })
}
