//! The authoring queries every product shares: the lengths a query returns in the unit the
//! sources write them in, and the rows and values a batch reads.

mod arrange;
pub mod ast;
pub mod batch;
mod catalog;
mod check;
pub mod check_kept;
mod checking;
mod children;
mod data;
mod edit;
mod edited;
mod error;
pub mod fixes;
mod list_source;
mod product;
mod rekey;
mod safe;
mod schemas;
mod source;
mod source_index;
mod units;

pub use arrange::{BoxKind, box_kind_edits};
pub use catalog::{
    CardPage, CatalogFiles, ComponentHit, catalog_file, catalog_paths, get_component,
    is_language_tag, new_document, score, search_components, words,
};
pub use check::{Analyser, Analysis, Caches, Checked, Checker, Outcome, Reuse, finish};
pub use checking::{
    Answers, CheckOf, CheckSource, ProductAnswer, ProductCheck, ProductChecks, Run, Wants,
};
pub use children::{AllowedChildren, allowed_children};
pub use data::{
    DataGrid, DataSource, DataSourceUse, DataSources, DataValue, data_read, data_sources,
    data_value, prop_json,
};
pub use edit::{EditOutcome, Edits, Keep, LiveDocument, apply_edit};
pub use edited::{edited, identity, opened, refusing};
pub use error::{CheckReport, ProductQueryError, QueryError};
pub use fixes::{number, safe_paths};
pub use list_source::ListSource;
pub use product::{LangConfig, ProductLang, StructureValue};
pub use rekey::{Rekeyed, rekey_edits};
pub use safe::{FixOutcome, FixResult, Judgement, apply_safe_fixes, fix_document, safe_fix};
pub use schemas::{answer_schemas, error_schema};
pub use source::{
    Chip, ComputedReason, LiteralForm, ValueSource, VariantValue, component_props, value_source,
    value_source_in,
};
pub use source_index::{SourceIndex, SourceIndexHeld, SourceIndexWork};
pub use units::{AuthoringUnit, EmuRect, Length, Rect, Size, authoring_unit};
