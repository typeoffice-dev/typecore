//! The DrawingML model every document shares: the schema-bound types of drawings, charts,
//! diagrams, ink and equations, preset and custom geometry, assets, the theme and its colours,
//! and the views the drawers read of one drawing element. A product adds its own namespaces and
//! its inheritance beside it.
//!
//! Element identifiers are made from provenance (source file, JSX element path, explicit key),
//! never from build order, so undo, copy and insert never renumber other elements.

// The DrawingML model nests deep enough that the compiler checks a shared value is `Send` and
// `Sync` past its default depth.
#![recursion_limit = "256"]

pub mod assets;
pub mod chart;
pub mod chartex;
pub mod element;
pub mod facets;
pub mod geometry;
pub mod held;
pub mod ids;
pub mod ink;
pub mod language;
pub mod linked;
pub mod parts;
pub mod references;
pub mod relationship;
pub mod resolve;
pub mod schema;
