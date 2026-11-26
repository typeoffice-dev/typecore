//! What a drawing's values come to against its theme: scheme colours through the colour map,
//! theme fonts through the font scheme, and the fills, lines and effects a style reference names
//! in the format scheme. A product's inheritance chooses the theme ([`Theme`]).

mod applied;
mod color;
pub mod fonts;
mod formats;
mod theme;

pub use applied::{Applied, DefaultRule, Origin, Source};
pub use color::{ColorError, GradientStop, Palette, SchemaColor, color_ref};
pub use fonts::Typeface;
pub use formats::{
    AppliedLine, AppliedShape, DrawingDefaults, Effects, Fill, LineJoin, Themed, group_effects,
    group_fill,
};
pub use theme::Theme;
