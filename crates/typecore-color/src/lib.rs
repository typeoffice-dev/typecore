//! OOXML theme color resolution and color transforms.
//!
//! Implements ECMA-376 §20.1.2.3 (color transforms: the whole
//! `EG_ColorTransform` choice) and §20.1.6 (theme color schemes).
//!
//! The crate is purely model-level: it does not parse XML. Phase 3 (parser)
//! constructs [`ColorRef`] values and feeds them through [`ColorResolver`] to
//! obtain the final [`ResolvedColor`] (RGB + alpha) used by the renderer.
//!
//! ## Color spaces
//!
//! - [`Rgb`] - sRGB triple (8 bits per channel).
//! - [`Hsl`] - HSL triple (each component in `[0, 1]`), per W3C CSS Color
//!   Module Level 3 §4.2.4. [`hsl_to_rgb`] reads an `<a:hslClr>` in the
//!   schema's own units.
//!
//! ## Spec conformance
//!
//! Behavior follows ECMA-376 §20.1.2.3 bit-for-bit on IEEE-754 inputs, and
//! [`apply_color_transforms`] documents the order the transforms are applied
//! in. `PresetColor` is supported with the eight-name table
//! [`presets::resolve_preset`] resolves.

#![deny(missing_docs)]

mod chart_cycle;
mod hsl;
mod presets;
mod resolver;
mod rgb;
mod scheme;
mod transforms;

pub use chart_cycle::{OFFICE_ACCENTS, automatic_chart_color, styled_chart_color};
pub use hsl::{Hsl, hsl_to_rgb};
pub use presets::{PRESET_COLOR_TOKENS, resolve_preset};
pub use resolver::ColorResolver;
pub use rgb::{ColorParseError, ResolvedColor, Rgb};
pub use scheme::{
    ColorMap, ColorRef, ColorScheme, SchemeColorKey, UnknownSchemeName, scrgb_channel,
};
pub use transforms::{
    Angle60k, ColorTransform, PerMille, TransformKind, WrittenOrder, apply_color_transforms,
    srgb_decode, srgb_encode,
};
