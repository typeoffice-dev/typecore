//! The display list: paths, fills, strokes, clips, groups, filters, glyph runs and pictures.
//!
//! Every backend reads only the display list, so the screen, PNG, SVG and PDF draw the same thing.
//!
//! `typeslides-render` produces a [`DisplayList`] per slide; `typecore-svg`,
//! `typecore-raster` and `typecore-pdf` consume it. Each item states the
//! final drawing: what SVG let SlideGlance 1 leave to the viewer is decided
//! before an item is made.
//!
//! - Paths carry lines, quadratic and cubic curves only; render turns arcs into
//!   cubics ([`path`]), with the arc, flattening and stroke-outline geometry
//!   of [`curve`].
//! - Paints are in user space; render resolves bounding-box units ([`paint`]).
//! - Arrowheads and text decorations are paths; there are no markers ([`style`]).
//! - A drawing used twice is two subtrees; there are no references ([`item`]), but for a
//!   warp, which lays one drawing onto a bent sheet ([`warp`]) or a solid ([`solid`]).
//! - Effects are filter graphs of SVG's primitives ([`filter`]).
//! - Text is glyphs `typeslides-text` placed, never shaped again ([`text`]).
//! - Pictures map a source rectangle of pixels onto a destination ([`picture`]).
//! - A group names the deck element it draws by a key from provenance, and
//!   groups and glyph runs carry where a click goes ([`node`]).
//!
//! Every value whose range matters is checked when the item is made, so a
//! backend never meets a negative width, a gradient whose stops go backwards,
//! or a filter reading a result that does not exist yet.

pub mod curve;
pub mod error;
pub mod filter;
pub mod geom;
pub mod item;
pub mod list;
pub mod node;
pub mod paint;
pub mod path;
pub mod picture;
pub mod solid;
pub mod style;
pub mod text;
pub mod warp;

pub use curve::{Polyline, cut_into_lines};
pub use error::{DrawError, Opacity};
pub use filter::{
    BlendMode, Channel, ColorMatrix, CompositeOp, ConvolveEdge, Filter, FilterKind, FilterSpace,
    Input, Light, MAX_KERNEL, MAX_OCTAVES, MorphologyOp, NoiseKind, Primitive, Transfer,
};
pub use geom::{Affine, Point, Rect};
pub use item::{Clip, Compose, Group, Growth, Item, Mask, MaskKind, PathItem, Snap};
/// The `kurbo` [`Path::to_kurbo`] and [`Path::from_kurbo`] speak, so a caller
/// names its types through this crate and the version stays the one draw uses.
pub use kurbo;
pub use list::DisplayList;
pub use node::{Address, Jump, Link, NodeKey, Run};
pub use paint::{GradientStop, LinearGradient, Paint, Pattern, RadialGradient, Spread, Stops};
pub use path::{Path, PathBuilder, PathEl};
pub use picture::{Alpha, ImageData, ImageFormat, ImageId, Picture, SvgOrigin};
pub use solid::{
    Corner, MAX_SOLID_PLANES, Plane, PlaneOutline, PlanePaint, Shade, Shades, Shading, Sight, Solid,
};
pub use style::{Coverage, Dash, EdgeMode, Fill, FillRule, LineCap, LineJoin, Stroke, whole_width};
pub use text::{FaceId, FaceRef, Glyph, GlyphRun};
pub use warp::{MAX_WARP_CELLS, Surface, Warp, WarpCell};
