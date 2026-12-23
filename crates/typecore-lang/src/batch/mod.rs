//! Batch generation: the rows a batch reads, the values it sets from them, and the run that
//! checks and writes one document file per row ([`batch`]).

mod findings;
mod report;
mod row;
mod run;
mod settings;
mod sheet;
mod values;

use std::collections::BTreeMap;

use typecore_registry::batch::{BatchExisting, BatchRows, BatchVariable};

pub use report::{
    BatchReport, BatchWork, FileOutcome, FileReport, RowDiagnostic, RowReport, RowStatus,
};
pub use row::RowModule;
pub use run::{BatchOptions, BatchRun, BatchSink, Combo, HOLDING, batch};
pub use settings::{
    Mapped, Prepared, VARIANT_PLACEHOLDER, combo_name, name_of, out_escapes, out_inside_folder,
    out_inside_folder_problem, prepare,
};
pub use sheet::{
    Cell, DataRow, RangeKind, Ranges, SheetError, SheetProblem, Table, holds_rows, range_kind,
    read_ranges, read_table, sheet_range,
};
pub use values::{convert, file_name, format_number, placeholders};

/// A format a batch writes each file in, as the product names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputFormat {
    /// The name the settings write it by.
    pub name: &'static str,
    /// The extension of its files, without the dot.
    pub extension: &'static str,
}

/// The batch settings as the product reads them, the formats its own.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchSettings {
    /// The data rows, one file each.
    pub rows: BatchRows,
    /// Document variable to the column, or the column and format, its value comes from.
    pub variables: BTreeMap<String, BatchVariable>,
    /// Document variant combinations (axis to choice id).
    pub variants: Vec<BTreeMap<String, String>>,
    /// The file name without its extension.
    pub name: String,
    /// The formats written for each file.
    pub formats: Vec<OutputFormat>,
    /// The folder the files are written to.
    pub out: String,
    /// What happens to a file of the same name in `out`.
    pub existing: BatchExisting,
    /// The keys of the rows to check and write.
    pub only: Vec<String>,
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{BatchReport, Prepared, RowReport};

    fn shared<T: Send + Sync>() {}

    /// A window shows what the thread that runs the batch hands it.
    #[test]
    fn what_a_run_reads_and_reports_is_shared_between_threads() {
        shared::<Arc<Prepared>>();
        shared::<RowReport>();
        shared::<BatchReport>();
    }
}
