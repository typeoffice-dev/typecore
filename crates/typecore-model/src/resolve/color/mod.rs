//! Colours: a schema colour (`a:srgbClr`, `a:scrgbClr`, `a:hslClr`, `a:sysClr`,
//! `a:schemeClr`, `a:prstClr`, each with its transform children) resolved against a
//! theme's colour scheme and colour map.
//!
//! A scheme colour is looked up through the theme's colour map ([`Theme::color_map`]) and then
//! in its colour scheme ([`Theme::colors`]). `phClr`, which a theme format leaves open, takes
//! the colour of the style reference that reached the format
//! ([`super::Themed::placeholder_color`]) and then its own transforms.

use std::fmt;

use typecore_color::{
    Angle60k, ColorMap, ColorRef, ColorResolver, ColorScheme, ColorTransform, PerMille,
    ResolvedColor, Rgb, SchemeColorKey, TransformKind, apply_color_transforms,
};

use super::Theme;
use crate::schema::{a, cs, dgm};

mod transforms;

use transforms::*;

/// One of the six colour elements, whichever of the schema's identical colour choices it
/// was stated in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SchemaColor<'a> {
    ScRgb(&'a a::ScRgbColor),
    Srgb(&'a a::SRgbColor),
    Hsl(&'a a::HslColor),
    System(&'a a::SystemColor),
    Scheme(&'a a::SchemeColor),
    Preset(&'a a::PresetColor),
}

macro_rules! schema_color_from {
    ($($ty:ty),*) => {$(
        impl<'a> From<&'a $ty> for SchemaColor<'a> {
            fn from(c: &'a $ty) -> Self {
                type C = $ty;
                match c {
                    C::ScrgbClr(v) => SchemaColor::ScRgb(v),
                    C::SrgbClr(v) => SchemaColor::Srgb(v),
                    C::HslClr(v) => SchemaColor::Hsl(v),
                    C::SysClr(v) => SchemaColor::System(v),
                    C::SchemeClr(v) => SchemaColor::Scheme(v),
                    C::PrstClr(v) => SchemaColor::Preset(v),
                }
            }
        }
    )*};
}

schema_color_from!(
    a::ColorChoiceChoice,
    a::Color2ChoiceChoice,
    a::Color3ChoiceChoice,
    a::SolidColorFillPropertiesChoiceChoice,
    a::GradientStopChoiceChoice,
    a::StyleMatrixReferenceChoiceChoice,
    a::FontReferenceChoiceChoice,
    a::TableStyleTextStyleChoice2Choice,
    a::CustomColorChoiceChoice,
    a::ColorMRUChoiceChoice,
    a::AlphaInverseEffectChoiceChoice,
    a::ColorReplaceEffectChoiceChoice,
    a::DuotoneEffectChoiceChoice,
    a::GlowEffectChoiceChoice,
    a::InnerShadowEffectChoiceChoice,
    a::OuterShadowEffectChoiceChoice,
    a::PresetShadowEffectChoiceChoice,
    cs::StyleReferenceChoiceChoice,
    cs::FontReferenceChoiceChoice,
    cs::ColorStyleChoiceChoice,
    dgm::ColorsChoiceChoice
);

impl<'a> SchemaColor<'a> {
    /// The colour an `a:CT_Color` element holds; `None` for one holding no colour
    /// element, which the schema does not allow.
    pub fn of(color: &'a a::Color) -> Option<Self> {
        color.choice.as_ref().map(Self::from)
    }
}

/// A colour that cannot be resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorError {
    /// A required attribute is missing or holds no value the element accepts.
    Malformed {
        element: &'static str,
        detail: String,
    },
    /// A token the schema does not list (`a:schemeClr val`, `a:prstClr val`, a colour
    /// map entry).
    UnknownToken {
        element: &'static str,
        token: String,
    },
    /// A scheme colour where the theme states no colour scheme.
    NoColorScheme,
    /// A scheme colour where no colour map is stated.
    NoColorMap,
    /// A `phClr` reached with no style reference colour to stand for it: a colour
    /// stated outside a theme format, or a format reached by no reference.
    NoPlaceholderColor,
    /// An `a:sysClr` with no `lastClr` naming no token the schema lists, so no colour
    /// stands for it.
    NoSystemColor(String),
    /// A solid fill holding no colour element.
    NoColor,
}

impl fmt::Display for ColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ColorError::Malformed { element, detail } => write!(f, "{element}: {detail}"),
            ColorError::UnknownToken { element, token } => {
                write!(f, "{element} names {token}, which the schema does not list")
            }
            ColorError::NoColorScheme => write!(f, "the theme states no colour scheme"),
            ColorError::NoColorMap => write!(f, "the master states no colour map"),
            ColorError::NoPlaceholderColor => {
                write!(f, "phClr is used where no style reference names a colour")
            }
            ColorError::NoSystemColor(name) => {
                write!(f, "a:sysClr {name} states no lastClr")
            }
            ColorError::NoColor => write!(f, "a solid fill holds no colour"),
        }
    }
}

impl std::error::Error for ColorError {}

/// `rgb` as an `a:srgbClr`, stated without a transform.
pub fn srgb_color(rgb: Rgb) -> a::SRgbColor {
    a::SRgbColor {
        val: Some(rgb.to_hex_upper().trim_start_matches('#').to_owned()),
        ..a::SRgbColor::default()
    }
}

/// The colour PowerPoint 16.114 for Mac draws for a system colour stating no `lastClr`:
/// Windows' default scheme for each token, but `highlight`
/// (testing/powerpoint-probes/pictures-text, `sysclr`, slide 2). `None` for a token the
/// schema does not list.
fn system_default(token: &a::SystemColorVal) -> Option<&'static str> {
    use a::SystemColorVal as S;
    Some(match token {
        S::ScrollBar => "C8C8C8",
        S::Background => "000000",
        S::ActiveCaption => "99B4D1",
        S::InactiveCaption => "BFCDDB",
        S::Menu | S::BtnFace | S::MenuBar => "F0F0F0",
        S::Window | S::BtnHighlight => "FFFFFF",
        S::WindowFrame => "646464",
        S::MenuText
        | S::WindowText
        | S::CaptionText
        | S::HighlightText
        | S::BtnText
        | S::InactiveCaptionText
        | S::InfoText => "000000",
        S::ActiveBorder => "B4B4B4",
        S::InactiveBorder => "F4F7FC",
        S::AppWorkspace => "ABABAB",
        S::Highlight => "E7B7AD",
        S::BtnShadow => "A0A0A0",
        S::GrayText => "6D6D6D",
        S::V3dDkShadow => "696969",
        S::V3dLight => "E3E3E3",
        S::InfoBk => "FFFFE1",
        S::HotLight => "0066CC",
        S::GradientActiveCaption => "B9D1EA",
        S::GradientInactiveCaption => "D7E4F2",
        S::MenuHighlight => "3399FF",
        S::Unknown(_) => return None,
    })
}

/// The `typecore-color` reference for a schema colour. A `phClr` has none: it stands
/// for a colour only a style reference supplies ([`Palette::resolve_with`]).
pub fn color_ref(color: SchemaColor<'_>) -> Result<ColorRef, ColorError> {
    Ok(match color {
        SchemaColor::Srgb(c) => ColorRef::Srgb {
            rgb: hex(c.val.as_deref(), "a:srgbClr", "val")?,
            transform: srgb_transforms(&c.choice)?,
        },
        SchemaColor::ScRgb(c) => ColorRef::ScRgb {
            r: scrgb_component(c.r, "r")?,
            g: scrgb_component(c.g, "g")?,
            b: scrgb_component(c.b, "b")?,
            transform: scrgb_transforms(&c.choice)?,
        },
        SchemaColor::Hsl(c) => ColorRef::Hsl {
            hue: hsl_component(c.hue.map(|v| v.0), "a:hslClr", "hue")?,
            sat: hsl_component(c.sat.map(|v| v.0), "a:hslClr", "sat")?,
            lum: hsl_component(c.lum.map(|v| v.0), "a:hslClr", "lum")?,
            transform: hsl_transforms(&c.choice)?,
        },
        SchemaColor::System(c) => {
            let name = c
                .val
                .as_ref()
                .map_or_else(String::new, typecore_ooxml::Value::format);
            // PowerPoint 16.114 for Mac draws `lastClr` whenever it is stated, and without it
            // a fixed colour for the token, whatever the system appearance
            // (testing/powerpoint-probes/pictures-text, `sysclr`).
            let last = match (
                c.last_clr.as_deref(),
                c.val.as_ref().and_then(system_default),
            ) {
                (Some(last), _) => last,
                (None, Some(fixed)) => fixed,
                (None, None) => return Err(ColorError::NoSystemColor(name)),
            };
            ColorRef::System {
                last: hex(Some(last), "a:sysClr", "lastClr")?,
                transform: system_transforms(&c.choice)?,
            }
        }
        SchemaColor::Preset(c) => {
            let name = match c.val.as_ref().ok_or_else(|| missing("a:prstClr", "val"))? {
                a::PresetColorVal::Unknown(token) => {
                    return Err(ColorError::UnknownToken {
                        element: "a:prstClr",
                        token: token.clone(),
                    });
                }
                known => typecore_ooxml::Value::format(known),
            };
            ColorRef::Preset {
                name,
                transform: preset_transforms(&c.choice)?,
            }
        }
        SchemaColor::Scheme(c) => {
            let name = match c
                .val
                .as_ref()
                .ok_or_else(|| missing("a:schemeClr", "val"))?
            {
                a::SchemeColorVal::PhClr => return Err(ColorError::NoPlaceholderColor),
                a::SchemeColorVal::Unknown(token) => {
                    return Err(ColorError::UnknownToken {
                        element: "a:schemeClr",
                        token: token.clone(),
                    });
                }
                known => typecore_ooxml::Value::format(known),
            };
            ColorRef::Scheme {
                name,
                transform: scheme_transforms(&c.choice)?,
            }
        }
    })
}

/// What scheme colours resolve against: a theme's colour scheme and colour map, each `None`
/// where the document states none. Only a scheme colour needs them, so an
/// absent one is reported when a scheme colour asks ([`ColorError::NoColorScheme`],
/// [`ColorError::NoColorMap`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub scheme: Option<ColorScheme>,
    pub map: Option<ColorMap>,
}

impl Palette {
    /// `color` resolved; a `phClr` is an error ([`ColorError::NoPlaceholderColor`]).
    pub fn resolve<'c>(
        &self,
        color: impl Into<SchemaColor<'c>>,
    ) -> Result<ResolvedColor, ColorError> {
        self.resolve_with(color, None)
    }

    /// `color` resolved, a `phClr` standing for `placeholder` (a style reference's
    /// colour, [`super::Themed::placeholder_color`]) with the `phClr`'s own transforms
    /// applied over it.
    pub fn resolve_with<'c, 'p>(
        &self,
        color: impl Into<SchemaColor<'c>>,
        placeholder: Option<SchemaColor<'p>>,
    ) -> Result<ResolvedColor, ColorError> {
        let color = color.into();
        if let SchemaColor::Scheme(c) = color
            && c.val == Some(a::SchemeColorVal::PhClr)
        {
            let base = self.resolve(placeholder.ok_or(ColorError::NoPlaceholderColor)?)?;
            return Ok(apply_color_transforms(base, &scheme_transforms(&c.choice)?));
        }
        let reference = color_ref(color)?;
        if let Some(resolved) = reference.resolve_absolute() {
            return Ok(resolved);
        }
        let scheme = self.scheme.ok_or(ColorError::NoColorScheme)?;
        let map = self.map.ok_or(ColorError::NoColorMap)?;
        Ok(ColorResolver::new(scheme, map).resolve(&reference))
    }

    /// A solid fill's colour, a `phClr` standing for `placeholder`.
    pub fn solid(
        &self,
        fill: &a::SolidColorFillProperties,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<ResolvedColor, ColorError> {
        let color = fill.choice.as_ref().ok_or(ColorError::NoColor)?;
        self.resolve_with(color, placeholder)
    }

    /// A gradient's stops in the order stated, a `phClr` standing for `placeholder`: of more
    /// than [`MOST_STOPS`], as many of them evenly apart, the first and the last included.
    pub fn gradient_stops(
        &self,
        fill: &a::GradientFillProperties,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Vec<GradientStop>, ColorError> {
        let stated = fill.gs_lst.as_deref().map_or(&[][..], |l| &l.gs[..]);
        let taken = stated.len().min(MOST_STOPS);
        let at = |i: usize| {
            if taken == stated.len() {
                i
            } else {
                i * (stated.len() - 1) / (taken - 1)
            }
        };
        (0..taken)
            .map(|i| {
                let gs = &stated[at(i)];
                let pos = gs.pos.ok_or_else(|| missing("a:gs", "pos"))?;
                let color = gs
                    .choice
                    .as_ref()
                    .ok_or_else(|| missing("a:gs", "colour"))?;
                Ok(GradientStop {
                    position: pos.0 as f64 / 100_000.0,
                    color: self.resolve_with(color, placeholder)?,
                })
            })
            .collect()
    }
}

/// The most stops a gradient is painted with, a step for each level of a channel. A theme's
/// gradient, or a table style's, is painted in everything that names it.
pub const MOST_STOPS: usize = 256;

/// A gradient stop, resolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    /// Where the stop stands along the gradient, from 0 to 1.
    pub position: f64,
    pub color: ResolvedColor,
}

impl Palette {
    /// This palette with `map` in place of its colour map: a chart space's `c:clrMapOvr`.
    pub fn with_map(self, map: &a::ColorMapping) -> Result<Palette, ColorError> {
        Ok(Palette {
            map: Some(color_map(map)?),
            ..self
        })
    }
}

impl Theme<'_> {
    /// The palette scheme colours resolve in: the colour scheme through the colour map.
    pub fn palette(&self) -> Result<Palette, ColorError> {
        let scheme = self.colors.map(color_scheme).transpose()?;
        let map = self.color_map.map(color_map).transpose()?;
        Ok(Palette { scheme, map })
    }
}

/// A theme's `a:clrScheme`. A slot holds a colour of its own, never a scheme colour; its
/// transforms are applied and its alpha dropped, a scheme slot being an RGB colour.
fn color_scheme(s: &a::ColorScheme) -> Result<ColorScheme, ColorError> {
    let slot = |c: &Option<Box<a::Color2>>, name: &'static str| -> Result<Rgb, ColorError> {
        let color = c
            .as_deref()
            .and_then(|c| c.choice.as_ref())
            .ok_or_else(|| missing("a:clrScheme", name))?;
        color_ref(color.into())?
            .resolve_absolute()
            .map(|c| c.rgb)
            .ok_or_else(|| ColorError::Malformed {
                element: "a:clrScheme",
                detail: format!("{name} names a scheme colour"),
            })
    };
    Ok(ColorScheme {
        dk1: slot(&s.dk1, "dk1")?,
        lt1: slot(&s.lt1, "lt1")?,
        dk2: slot(&s.dk2, "dk2")?,
        lt2: slot(&s.lt2, "lt2")?,
        accent1: slot(&s.accent1, "accent1")?,
        accent2: slot(&s.accent2, "accent2")?,
        accent3: slot(&s.accent3, "accent3")?,
        accent4: slot(&s.accent4, "accent4")?,
        accent5: slot(&s.accent5, "accent5")?,
        accent6: slot(&s.accent6, "accent6")?,
        hlink: slot(&s.hlink, "hlink")?,
        fol_hlink: slot(&s.fol_hlink, "folHlink")?,
    })
}

/// A `p:clrMap` or a `p:clrMapOvr`'s `a:overrideClrMapping`.
fn color_map(m: &a::ColorMapping) -> Result<ColorMap, ColorError> {
    let key = |v: &Option<a::ColorSchemeIndex>, name: &'static str| {
        use a::ColorSchemeIndex as I;
        Ok(match v.as_ref().ok_or_else(|| missing("p:clrMap", name))? {
            I::Dk1 => SchemeColorKey::Dk1,
            I::Lt1 => SchemeColorKey::Lt1,
            I::Dk2 => SchemeColorKey::Dk2,
            I::Lt2 => SchemeColorKey::Lt2,
            I::Accent1 => SchemeColorKey::Accent1,
            I::Accent2 => SchemeColorKey::Accent2,
            I::Accent3 => SchemeColorKey::Accent3,
            I::Accent4 => SchemeColorKey::Accent4,
            I::Accent5 => SchemeColorKey::Accent5,
            I::Accent6 => SchemeColorKey::Accent6,
            I::Hlink => SchemeColorKey::Hlink,
            I::FolHlink => SchemeColorKey::FolHlink,
            I::Unknown(token) => {
                return Err(ColorError::UnknownToken {
                    element: "p:clrMap",
                    token: token.clone(),
                });
            }
        })
    };
    Ok(ColorMap {
        bg1: key(&m.bg1, "bg1")?,
        tx1: key(&m.tx1, "tx1")?,
        bg2: key(&m.bg2, "bg2")?,
        tx2: key(&m.tx2, "tx2")?,
        accent1: key(&m.accent1, "accent1")?,
        accent2: key(&m.accent2, "accent2")?,
        accent3: key(&m.accent3, "accent3")?,
        accent4: key(&m.accent4, "accent4")?,
        accent5: key(&m.accent5, "accent5")?,
        accent6: key(&m.accent6, "accent6")?,
        hlink: key(&m.hlink, "hlink")?,
        fol_hlink: key(&m.fol_hlink, "folHlink")?,
    })
}

#[cfg(test)]
mod tests;
