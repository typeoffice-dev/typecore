//! The authoring queries every product shares: the lengths a query returns in the unit the
//! sources write them in, and the rows and values a batch reads.

mod arrange;
pub mod ast;
pub mod batch;
pub mod check_kept;
mod error;
pub mod fixes;
mod product;
mod units;

pub use arrange::{BoxKind, box_kind_edits};
pub use error::{CheckReport, ProductQueryError, QueryError};
pub use fixes::{number, safe_paths};
pub use product::{LangConfig, ProductLang};
pub use units::{AuthoringUnit, EmuRect, Length, Rect, Size, authoring_unit};
