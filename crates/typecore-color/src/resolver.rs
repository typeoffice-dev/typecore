//! Resolves [`ColorRef`] values into concrete [`ResolvedColor`] values.

use crate::hsl::hsl_to_rgb;
use crate::presets::resolve_preset;
use crate::rgb::{ResolvedColor, Rgb};
use crate::scheme::{ColorMap, ColorRef, ColorScheme, scrgb_channel};
use crate::transforms::{ColorTransform, apply_color_transforms};

/// Pairs a [`ColorScheme`] with a [`ColorMap`] and resolves [`ColorRef`]
/// values against them.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ColorResolver {
    /// The 12 theme colors.
    pub scheme: ColorScheme,
    /// The mapping from document-level names to theme slots.
    pub map: ColorMap,
}

impl ColorResolver {
    /// Creates a resolver bound to a given scheme and color map.
    #[inline]
    #[must_use]
    pub const fn new(scheme: ColorScheme, map: ColorMap) -> Self {
        Self { scheme, map }
    }

    /// Resolves a [`ColorRef`] into a concrete [`ResolvedColor`].
    ///
    /// The base RGB is determined by the variant:
    /// - `Srgb` uses its embedded RGB directly.
    /// - `Scheme` looks up the name through the [`ColorMap`] then the
    ///   [`ColorScheme`] (falling back to `dk1` for unknown names).
    /// - `System` uses its `lastClr` value.
    /// - `Preset` looks the name up in the preset table (falling back to
    ///   black for unknown names).
    /// - `Hsl` converts its `hue` / `sat` / `lum` triple with
    ///   [`hsl_to_rgb`].
    /// - `ScRgb` reads its three percentages onto the channels' full scale.
    ///
    /// All variants then have their inline transforms applied. The initial
    /// alpha is `1.0`; an explicit `<a:alpha>` transform overrides it.
    #[must_use]
    pub fn resolve(&self, color_ref: &ColorRef) -> ResolvedColor {
        let (base, transform) = color_ref.base();
        let rgb = match base {
            Base::Rgb(rgb) => rgb,
            Base::Scheme(name) => self.scheme.get(self.map.resolve_name(name)),
        };
        apply_color_transforms(ResolvedColor::opaque(rgb), transform)
    }
}

/// The colour a reference starts from before its transforms.
enum Base<'a> {
    Rgb(Rgb),
    /// A scheme name, which only a scheme and a map turn into a colour.
    Scheme(&'a str),
}

impl ColorRef {
    /// The colour a reference names on its own, with its transforms applied: every
    /// variant but [`ColorRef::Scheme`], which needs a scheme and a map and answers
    /// `None`. The bases are those [`ColorResolver::resolve`] documents.
    #[must_use]
    pub fn resolve_absolute(&self) -> Option<ResolvedColor> {
        match self.base() {
            (Base::Rgb(rgb), transform) => Some(apply_color_transforms(
                ResolvedColor::opaque(rgb),
                transform,
            )),
            (Base::Scheme(_), _) => None,
        }
    }

    fn base(&self) -> (Base<'_>, &ColorTransform) {
        match self {
            ColorRef::Scheme { name, transform } => (Base::Scheme(name), transform),
            ColorRef::Srgb { rgb, transform } => (Base::Rgb(*rgb), transform),
            ColorRef::System { last, transform } => (Base::Rgb(*last), transform),
            // Unknown preset names fall back to black, matching the
            // resolver's existing convention for unknown scheme references.
            // Callers that need to skip an unknown preset instead of falling
            // back to black (e.g. the duotone parser) gate on the preset
            // lookup before constructing the ColorRef.
            ColorRef::Preset { name, transform } => (
                Base::Rgb(resolve_preset(name).unwrap_or(Rgb::new(0, 0, 0))),
                transform,
            ),
            ColorRef::Hsl {
                hue,
                sat,
                lum,
                transform,
            } => (Base::Rgb(hsl_to_rgb(*hue, *sat, *lum)), transform),
            ColorRef::ScRgb { r, g, b, transform } => (
                Base::Rgb(Rgb::new(
                    scrgb_channel(*r),
                    scrgb_channel(*g),
                    scrgb_channel(*b),
                )),
                transform,
            ),
        }
    }
}
