//! What a drawing's values come to against its theme: scheme colours through the colour map,
//! theme fonts through the font scheme, and the fills, lines and effects a style reference names
//! in the format scheme. A product's inheritance chooses the theme ([`Theme`]).

mod applied;
mod body;
mod color;
pub mod fonts;
mod formats;
mod run;
mod text;
mod theme;

pub use applied::{Applied, DefaultRule, Origin, Source};
pub use body::AppliedBody;
pub use color::{ColorError, GradientStop, Palette, SchemaColor, color_ref, srgb_color};
pub use fonts::Typeface;
pub use formats::{
    AppliedLine, AppliedShape, DrawingDefaults, Effects, Fill, LineJoin, Themed, group_effects,
    group_fill,
};
pub use run::{AppliedRun, RunFill};
pub use text::{AppliedParagraph, Carrier, Stage, TextChain, paragraph_level, stated_language};
pub use theme::Theme;
