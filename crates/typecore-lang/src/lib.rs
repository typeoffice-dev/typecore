//! The authoring queries every product shares: the lengths a query returns in the unit the
//! sources write them in, and the rows and values a batch reads.

pub mod ast;
pub mod batch;
mod error;
mod product;
mod units;

pub use error::{CheckReport, ProductQueryError, QueryError};
pub use product::{LangConfig, ProductLang};
pub use units::{AuthoringUnit, EmuRect, Length, Rect, Size, authoring_unit};
