//! The authoring queries every product shares: the lengths a query returns in the unit the
//! sources write them in, and the rows and values a batch reads.

pub mod batch;
mod units;

pub use units::{AuthoringUnit, EmuRect, Length, Rect, Size, authoring_unit};
