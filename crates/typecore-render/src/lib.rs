//! Drawing every document shares: the DrawingML values a document states turned into
//! `typecore-draw` display list items.
//!
//! A fill, a line and its heads ([`fill`]), an effect list or container ([`effects`]), a preset
//! or custom geometry ([`geometry`]) and a picture's bytes ([`picture_data`], [`pixels`],
//! [`svg_picture`]) are drawn here from the values [`spec`] reads, against the document's files
//! ([`resources`]). A product walks its own tree, resolves what its stages state and calls these
//! with the result; what it fails to read of its document it reports as a
//! [`RenderError::Product`].

// The DrawingML model nests deep enough that proving a static value of it `Sync` (the fills and
// the line of a chart in black and white) takes more than the compiler's default depth.
#![recursion_limit = "256"]

pub mod boxes;
pub mod chart;
pub mod connector;
mod copies;
pub mod diagram;
pub mod effects;
pub mod element_style;
pub mod error;
pub mod fields;
pub mod fill;
pub mod frame_content;
pub mod geometry;
pub mod inheritance;
pub mod merge;
pub mod model3d;
pub mod page_pictures;
pub mod page_work;
pub mod picture;
pub mod picture_data;
pub mod pixels;
pub mod polygons;
pub mod renderer;
pub mod resources;
pub mod shape;
pub mod spec;
pub mod svg_fonts;
pub mod svg_picture;
pub mod text;
pub mod three_d;
pub mod tones;
pub mod transform;
pub mod ui_language;
pub mod units;

/// The picture files and DrawingML fragments this crate's tests build, shared with the tests
/// of a product that draws with this crate: the product enables the `test-support` feature in
/// its dev-dependencies only, so no build that ships carries it.
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use error::{ProductError, RenderError};
pub use fields::{
    FIELD_SLIDE_NUMBER, FieldContext, NUMBER_MARK, PageNumber, Timestamp, format_field,
};
pub use picture_data::{PictureSize, picture_size};
pub use ui_language::UiLanguage;
