//! Batch generation (`docs/design/deck-inputs.md`, 「일괄 생성」): one document file for each
//! row of a data file, made by setting the document's variables to the row's values.
//!
//! Rows are checked and written one after another. A row differs from the row before it in
//! the variables module alone, so each row is one incremental build told that one file
//! changed: the memo takes every part that does not read a changed variable from the build
//! before, and the build of a row is let go before the next row's starts. A row keeps its
//! diagnostics, not its document.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use slideglance_font::AppFonts;
use typecore_author::edit::{Patch, set_variable};
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DeckFaces;
use typecore_doc::Files;
use typecore_registry::batch::BatchExisting;
use typecore_registry::variants::{Axis, VariantSelection};
use typecore_registry::{Code, Diagnostic, Severity, StepName};

use super::settings::{self, Prepared, prepare};
use super::{DataRow, OutputFormat, convert};
use crate::{Analyser, ProductLang, Wants};

/// A document variant combination: the choice of each axis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    /// The combination's name, what `{변형}` in the file name becomes.
    pub name: String,
    pub axes: BTreeMap<String, String>,
}

impl Combo {
    /// The selection a row of this combination is built in; an axis the settings check refused
    /// is left at its default.
    pub fn selection(&self) -> VariantSelection {
        let mut selection = VariantSelection::default();
        for (axis, id) in &self.axes {
            if let Some(axis) = Axis::parse(axis) {
                selection.set(axis, Some(id.clone()));
            }
        }
        selection
    }
}

/// What a batch run is told besides the settings file; each field that is given takes
/// precedence over the settings.
#[derive(Debug, Clone, Default)]
pub struct BatchOptions {
    /// Check every row and write nothing.
    pub check: bool,
    /// Row keys: only these rows are checked and written.
    pub only: Vec<String>,
    /// File row numbers, both included: only these rows are checked and written.
    pub rows: Option<(usize, usize)>,
    pub existing: Option<BatchExisting>,
    /// The folder the files go to, a path from the document folder.
    pub out: Option<String>,
    /// Keys of the `held` rows that are written all the same.
    pub include_held: Vec<String>,
}

/// Where the files go.
pub trait BatchSink {
    /// Whether a file of this name is in the output folder already.
    fn exists(&mut self, file: &str) -> bool;
    /// Writes the document `built` from `files` as `file`, in `format`. `faces` holds the
    /// document's own faces the row's build parsed, for a drawing of `built` to take rather
    /// than parse again.
    fn write(
        &mut self,
        file: &str,
        format: OutputFormat,
        built: &Built,
        files: &Files,
        faces: &mut DeckFaces,
    ) -> Result<(), String>;
}

/// How a row came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RowStatus {
    /// Nothing to hold it back.
    Ok,
    /// Text overflows, an element overlaps or leaves its page, or a translation is missing:
    /// not written unless the run includes it.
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
    #[serde(rename = "slide", skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// Where the element stands in the evaluated tree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    pub message: String,
    /// The value written or measured (the lines a text takes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expected: Vec<String>,
}

impl RowDiagnostic {
    fn of(d: &Diagnostic, page: &str) -> Self {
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
            message: d.message.clone(),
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
    pub diagnostics: Vec<RowDiagnostic>,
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
    fn made(&self, check: bool, included: bool) -> bool {
        let writable = match self.status {
            RowStatus::Ok => true,
            RowStatus::Held => included,
            RowStatus::Error => false,
        };
        writable
            && (check
                || self
                    .files
                    .iter()
                    .all(|f| !matches!(f.outcome, FileOutcome::Failed { .. })))
    }
}

/// What the builds of the run did, summed over its rows: the incremental path keeps a row
/// from writing the parts its values do not reach.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BatchWork {
    /// Modules transformed.
    pub transforms: u64,
    /// Parts the build wrote.
    #[serde(rename = "slides_built")]
    pub parts_built: u64,
    /// Parts taken from the build of the row before.
    #[serde(rename = "slides_reused")]
    pub parts_reused: u64,
    /// Modules run again by the evaluations after the first.
    pub modules_rerun: u64,
    /// Parts whose texts the review measured; a part that reads no changed variable keeps
    /// the measures of the row before.
    #[serde(rename = "slides_measured")]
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

/// The warnings that hold a row back: the layout's, and a missing translation.
const HOLDING: &[Code] = &[
    Code::LayoutOverflow,
    Code::LayoutOverlap,
    Code::TranslationMissing,
];

/// `text` with `patches` made; they do not overlap.
fn patched(text: &str, mut patches: Vec<Patch>) -> String {
    patches.sort_by_key(|p| std::cmp::Reverse(p.range.start));
    let mut out = text.to_string();
    for p in patches {
        out.replace_range(p.range, &p.text);
    }
    out
}

/// The variables module's text for one row, or why a value cannot go in.
fn row_variables(
    prepared: &Prepared,
    row: &DataRow,
) -> Result<Option<(String, String)>, Vec<Diagnostic>> {
    let Some((path, text)) = &prepared.variables else {
        return Ok(None);
    };
    let mut patches = Vec::new();
    let mut problems = Vec::new();
    for m in &prepared.mapped {
        let cell = &row.cells[m.column];
        let wrong = |reason: String| {
            Diagnostic::new(
                Code::BatchValueType,
                format!(
                    "row {}: column `{}` does not go into the {} variable `{}`: {reason}",
                    row.number,
                    m.column_name,
                    kind_name(m),
                    m.name
                ),
            )
            .prop(m.name.clone())
            .actual(cell.text())
        };
        match convert(&m.meta, cell, m.format.as_deref()) {
            Err(reason) => problems.push(wrong(reason)),
            Ok(change) => match set_variable(path, text, &m.name, &change) {
                Ok(p) => patches.extend(p),
                Err(e) => problems.push(wrong(e.0)),
            },
        }
    }
    if problems.is_empty() {
        Ok(Some((path.clone(), patched(text, patches))))
    } else {
        Err(problems)
    }
}

fn kind_name(m: &settings::Mapped) -> &'static str {
    use typecore_author::edit::VariableKind;
    match m.meta.kind {
        VariableKind::Text => "text",
        VariableKind::Date => "date",
        VariableKind::Number => "number",
    }
}

/// Checks every selected row of the document `files` and, unless `options.check`, writes the
/// files of the rows that are `ok` (and the `held` ones `options.include_held` names)
/// through `sink`. `files` holds the document folder with its data files.
pub fn batch(
    product: &'static dyn ProductLang,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    options: &BatchOptions,
    sink: &mut dyn BatchSink,
) -> BatchReport {
    let prepared = match prepare(product, files, options) {
        Ok(p) => p,
        Err(problems) => return BatchReport::stopped(problems),
    };
    let page = product.page_component();
    let mut analyser = Analyser::new(product);
    let mut document = files.clone();
    let mut analysed = false;
    let mut rows = Vec::new();
    let (mut written, mut skipped, mut not_made) = (0, 0, 0);
    for &index in &prepared.selected {
        let row = &prepared.table.rows[index];
        let key = row.cells[prepared.key].text();
        for (c, combo) in prepared.combos.iter().enumerate() {
            let mut report = RowReport {
                row: row.number,
                key: key.clone(),
                variant: combo.name.clone(),
                status: RowStatus::Ok,
                diagnostics: Vec::new(),
                failure: None,
                files: Vec::new(),
            };
            let name = settings::name_of(&prepared.name, &prepared.table, row, &combo.name);
            let mut errors = Vec::new();
            if let Some(others) = prepared.clashes.get(&(row.number, c)) {
                errors.push(
                    Diagnostic::new(
                        Code::BatchNameDuplicate,
                        format!(
                            "row {} makes the file name `{name}`, which row {} makes too",
                            row.number,
                            others
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )
                    .expected(others.iter().map(ToString::to_string))
                    .actual(name.clone()),
                );
            }
            let module = match row_variables(&prepared, row) {
                Ok(m) => m,
                Err(problems) => {
                    errors.extend(problems);
                    None
                }
            };
            if !errors.is_empty() {
                report.status = RowStatus::Error;
                report.diagnostics = errors.iter().map(|d| RowDiagnostic::of(d, page)).collect();
                not_made += 1;
                rows.push(report);
                continue;
            }
            let mut changed = BTreeSet::new();
            if let Some((path, text)) = module {
                document.insert(path.clone(), text.into_bytes());
                changed.insert(path);
            }
            let told = if analysed {
                Changed::Files(changed)
            } else {
                Changed::All
            };
            analysed = true;
            let analysis = analyser.analyse_variant(
                &told,
                &document,
                product.entry(),
                fonts,
                Wants::default(),
                &combo.selection(),
            );
            let run = analysis.run;
            report.diagnostics = run
                .report
                .diagnostics
                .iter()
                .map(|d| RowDiagnostic::of(d, page))
                .collect();
            report.failure = run.report.failure.clone();
            let has = |severity: Severity| {
                run.report
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == severity)
            };
            report.status =
                if has(Severity::Error) || report.failure.is_some() || run.built.is_none() {
                    RowStatus::Error
                } else if run
                    .report
                    .diagnostics
                    .iter()
                    .any(|d| HOLDING.contains(&d.code))
                {
                    RowStatus::Held
                } else {
                    RowStatus::Ok
                };
            let included = prepared.included(&options.include_held, &key);
            let writable =
                report.status == RowStatus::Ok || (report.status == RowStatus::Held && included);
            if writable
                && !options.check
                && let Some(built) = &run.built
            {
                for &format in &prepared.formats {
                    let file = format!("{name}.{}", format.extension);
                    let outcome = if prepared.existing == BatchExisting::Skip && sink.exists(&file)
                    {
                        skipped += 1;
                        FileOutcome::Skipped
                    } else {
                        match sink.write(&file, format, built, &document, analyser.deck_faces()) {
                            Ok(()) => {
                                written += 1;
                                FileOutcome::Written
                            }
                            Err(reason) => FileOutcome::Failed { reason },
                        }
                    };
                    report.files.push(FileReport {
                        name: file,
                        outcome,
                    });
                }
            }
            if !report.made(options.check, included) {
                not_made += 1;
            }
            rows.push(report);
        }
    }
    let work = analyser.work();
    BatchReport {
        out: prepared.out.clone(),
        problems: prepared.warnings.clone(),
        rows,
        not_made,
        written,
        skipped,
        work: BatchWork {
            transforms: work.transforms,
            parts_built: work.parts.parts_built,
            parts_reused: work.parts.parts_reused,
            modules_rerun: work.modules_rerun,
            parts_measured: analyser.parts_measured(),
        },
    }
}

impl Prepared {
    /// Whether the run writes the `held` row with this key.
    fn included(&self, include_held: &[String], key: &str) -> bool {
        include_held.iter().any(|k| k == key)
    }
}
