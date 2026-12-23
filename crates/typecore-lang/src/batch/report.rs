//! What a batch run reports: how each row came out, the files made of it, and the run's counts.

use std::collections::BTreeMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::DiagnosticPlace;
use typecore_registry::{Code, Diagnostic, Severity, StepName};

use super::run::HOLDING;
use crate::units::{AuthoringUnit, Length};

/// How a row came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RowStatus {
    /// Nothing to hold it back.
    Ok,
    /// Text overflows its box, elements overlap, or a translation is missing: not written
    /// unless the run includes it.
    Held,
    /// An error: not written.
    Error,
}

/// What became of one file of a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FileOutcome {
    Written,
    Skipped,
    Failed { reason: String },
}

/// A file of a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FileReport {
    pub name: String,
    pub outcome: FileOutcome,
}

/// One diagnostic of a row.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct RowDiagnostic {
    pub code: Code,
    pub severity: Severity,
    /// The key of the page the element stands on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// Where the element stands in the evaluated tree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// Where it stands as a person reading the row's document finds it: the page by its
    /// number, the element by its component and its words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<DiagnosticPlace>,
    /// The document variables it is about: the one a value does not go into, or those the
    /// words of the element read, of a finding that holds the row back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<String>,
    pub message: String,
    /// How much taller than its box the text is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overflow: Option<Length>,
    /// The value written or measured (the lines a text takes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expected: Vec<String>,
}

impl RowDiagnostic {
    /// The record of `d`, a finding of a row's document, whose pages are elements of the
    /// component `page` and whose lengths are written in `unit`; its place and the variables
    /// it is about are the caller's to add.
    pub(super) fn of(d: &Diagnostic, page: &str, unit: AuthoringUnit) -> Self {
        let path = d
            .element
            .as_ref()
            .map(|e| &e.path)
            .filter(|p| !p.is_empty());
        let on = path.and_then(|p| {
            p.0.iter()
                .find_map(|step| match (&step.name, step.component.as_str()) {
                    (StepName::Key(k), component) if component == page => Some(k.clone()),
                    _ => None,
                })
        });
        RowDiagnostic {
            code: d.code,
            severity: d.severity,
            page: on,
            element: path.map(ToString::to_string),
            place: None,
            variables: Vec::new(),
            message: d.message.clone(),
            overflow: d.overflow.map(|emu| Length::new(emu, unit)),
            actual: d.actual.clone(),
            expected: d.expected.clone(),
        }
    }

    /// The record of `d`, a problem of the row's own values, found before its document is
    /// built: its prop is the variable a value does not go into.
    pub(super) fn of_value(d: &Diagnostic) -> Self {
        RowDiagnostic {
            code: d.code,
            severity: d.severity,
            page: None,
            element: None,
            place: None,
            variables: d.prop.iter().cloned().collect(),
            message: d.message.clone(),
            overflow: None,
            actual: d.actual.clone(),
            expected: d.expected.clone(),
        }
    }
}

/// One row, in one variant combination.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct RowReport {
    /// The row's number in the data file.
    pub row: usize,
    /// The value of the key column.
    pub key: String,
    /// The combination's name.
    pub variant: String,
    pub status: RowStatus,
    pub diagnostics: Vec<Arc<RowDiagnostic>>,
    /// Why the document of the row could not be checked to the end, where what stopped it
    /// carries no code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    /// The files made or left in place; none for a row that is not written.
    pub files: Vec<FileReport>,
}

impl RowReport {
    /// Whether the row's files exist at the end of the run: the row is `ok`, or `held` and
    /// included, and none of its files failed.
    pub(super) fn made(&self, check: bool, included: bool) -> bool {
        let writable = match self.status {
            RowStatus::Ok => true,
            RowStatus::Held => included,
            RowStatus::Error => false,
        };
        writable && (check || !self.failed())
    }

    /// Whether a run that writes files made this row's: each written, or left in place.
    pub fn is_made(&self) -> bool {
        !self.files.is_empty() && !self.failed()
    }

    fn failed(&self) -> bool {
        self.files
            .iter()
            .any(|f| matches!(f.outcome, FileOutcome::Failed { .. }))
    }

    /// The findings that gave the row its status: the errors of a row in `error`, the
    /// warnings that hold a `held` one back.
    pub fn reasons(&self) -> impl Iterator<Item = &Arc<RowDiagnostic>> {
        let status = self.status;
        self.diagnostics.iter().filter(move |d| match status {
            RowStatus::Ok => false,
            RowStatus::Held => HOLDING.contains(&d.code),
            RowStatus::Error => d.severity == Severity::Error,
        })
    }
}

/// What the builds of the run did, summed over its rows: the incremental path keeps a row
/// from writing the parts its values do not reach.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BatchWork {
    /// Modules transformed.
    pub transforms: u64,
    /// Parts the build wrote.
    pub parts_built: u64,
    /// Parts taken from the build of the row before.
    pub parts_reused: u64,
    /// Modules run again by the evaluations after the first.
    pub modules_rerun: u64,
    /// Parts whose texts the review measured; a part that reads no changed variable keeps
    /// the measures of the row before.
    pub parts_measured: u64,
}

/// What a batch run found and did.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BatchReport {
    /// The folder the files go to, a path from the document folder.
    pub out: String,
    /// Settings problems (`batch-invalid`) that stopped the run before any row, and warnings
    /// about the data (`batch-range-below`).
    pub problems: Vec<Diagnostic>,
    pub rows: Vec<RowReport>,
    /// Rows that are not made: an error, a `held` row the run does not include, a file that
    /// could not be written.
    pub not_made: usize,
    pub written: usize,
    pub skipped: usize,
    pub work: BatchWork,
}

impl BatchReport {
    /// Whether every row is made (the process exits 0).
    pub fn complete(&self) -> bool {
        self.not_made == 0 && !self.problems.iter().any(|d| d.severity == Severity::Error)
    }

    /// The report of `checked`, the rows a check found, after this run made the files chosen
    /// of them: each row as this run did it, or as the check found it where the run did not
    /// take it.
    pub fn over(self, checked: &[RowReport]) -> Self {
        let taken = self.rows.len();
        let mut made: BTreeMap<(usize, String), RowReport> = self
            .rows
            .into_iter()
            .map(|row| ((row.row, row.variant.clone()), row))
            .collect();
        BatchReport {
            rows: checked
                .iter()
                .map(|row| {
                    made.remove(&(row.row, row.variant.clone()))
                        .unwrap_or_else(|| row.clone())
                })
                .collect(),
            not_made: self.not_made + checked.len().saturating_sub(taken),
            ..self
        }
    }

    /// The report of a run that stopped before any row, for these problems.
    pub fn stopped(problems: Vec<Diagnostic>) -> Self {
        BatchReport {
            out: String::new(),
            problems,
            rows: Vec::new(),
            not_made: 0,
            written: 0,
            skipped: 0,
            work: BatchWork::default(),
        }
    }
}
