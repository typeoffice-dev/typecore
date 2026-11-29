//! The authoring queries every product shares: the lengths a query returns in the unit the
//! sources write them in, and the rows and values a batch reads.

pub mod batch;
mod error;
mod units;

pub use error::{CheckReport, ProductQueryError, QueryError};
pub use units::{AuthoringUnit, EmuRect, Length, Rect, Size, authoring_unit};
