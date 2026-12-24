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

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_registry::batch::BatchExisting;
use typecore_registry::variants::{Axis, VariantSelection};
use typecore_registry::{Code, Diagnostic, Severity};

use super::OutputFormat;
use super::findings::{Findings, RowRead};
use super::report::{
    BatchReport, BatchWork, FileOutcome, FileReport, RowDiagnostic, RowReport, RowStatus,
};
use super::settings::{self, Prepared, prepare};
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
    /// The files to make, each by its row's number and the name of its combination: when
    /// given, only these are checked and written, a `held` one among them too.
    pub chosen: Option<BTreeSet<(usize, String)>>,
}

impl BatchOptions {
    /// Whether the run takes the row of this number in the combination of this name.
    pub(super) fn chooses(&self, row: usize, combo: &str) -> bool {
        self.chosen
            .as_ref()
            .is_none_or(|chosen| chosen.contains(&(row, combo.to_string())))
    }

    /// Whether the run writes the row of this key where it is `held`.
    fn includes_held(&self, key: &str) -> bool {
        self.chosen.is_some() || self.include_held.iter().any(|k| k == key)
    }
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
        faces: &mut DocumentFaces,
    ) -> Result<(), String>;
}

/// The warnings that hold a row back: the layout's, and a missing translation.
pub const HOLDING: &[Code] = &[
    Code::LayoutOverflow,
    Code::LayoutOverlap,
    Code::LayoutItemsOverflow,
    Code::TranslationMissing,
];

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
    let mut run = match BatchRun::new(product, files, fonts, options) {
        Ok(run) => run,
        Err(report) => return *report,
    };
    let mut rows = Vec::new();
    while let Some(row) = run.step(sink) {
        rows.push(row);
    }
    run.finish(rows)
}

/// A batch run taken one row at a time: what a caller that shows the run's progress, or stops
/// it between rows, steps through. [`batch`] is the run stepped to its end.
///
/// The run hands each row's report to its caller and keeps none of them, so what it holds does
/// not grow with the rows done.
pub struct BatchRun {
    product: &'static dyn ProductLang,
    fonts: Option<Arc<AppFonts>>,
    options: BatchOptions,
    prepared: Arc<Prepared>,
    analyser: Analyser,
    document: Files,
    analysed: bool,
    findings: Findings,
    /// How many of the selected rows and combinations are done.
    done: usize,
    written: usize,
    skipped: usize,
    not_made: usize,
}

impl BatchRun {
    /// Prepares the run of the document `files`; the report of a run stopped before any row
    /// when the settings or the data cannot be read.
    pub fn new(
        product: &'static dyn ProductLang,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
        options: &BatchOptions,
    ) -> Result<Self, Box<BatchReport>> {
        let prepared = prepare(product, files, options)
            .map_err(|problems| Box::new(BatchReport::stopped(problems)))?;
        Ok(BatchRun {
            product,
            fonts: fonts.cloned(),
            options: options.clone(),
            prepared: Arc::new(prepared),
            analyser: Analyser::new(product),
            document: files.clone(),
            analysed: false,
            findings: Findings::default(),
            done: 0,
            written: 0,
            skipped: 0,
            not_made: 0,
        })
    }

    /// The settings as the run checked them, with the rows it read.
    pub fn prepared(&self) -> &Arc<Prepared> {
        &self.prepared
    }

    /// How many rows are done and how many the run does, each combination of a row counted.
    pub fn progress(&self) -> (usize, usize) {
        (self.done, self.prepared.selected.len())
    }

    /// Checks the next row and combination, and writes its files unless the run only checks;
    /// its report, or `None` once every row is done.
    pub fn step(&mut self, sink: &mut dyn BatchSink) -> Option<RowReport> {
        let (index, c) = *self.prepared.selected.get(self.done)?;
        self.done += 1;
        Some(self.row(index, c, sink))
    }

    fn row(&mut self, index: usize, c: usize, sink: &mut dyn BatchSink) -> RowReport {
        let product = self.product;
        let options = &self.options;
        let prepared = Arc::clone(&self.prepared);
        let row = &prepared.table.rows[index];
        let combo = &prepared.combos[c];
        let key = row.cells[prepared.key].text();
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
        let mut module = prepared.row_module(row);
        if let Some(module) = &mut module {
            errors.append(&mut module.problems);
        }
        if !errors.is_empty() {
            report.status = RowStatus::Error;
            report.diagnostics = errors
                .iter()
                .map(|d| Arc::new(RowDiagnostic::of_value(d)))
                .collect();
            self.not_made += 1;
            return report;
        }
        let mut changed = BTreeSet::new();
        if let Some(module) = module {
            self.document
                .insert(module.path.clone(), module.text.into_bytes());
            changed.insert(module.path);
        }
        let told = if self.analysed {
            Changed::Files(changed)
        } else {
            Changed::All
        };
        self.analysed = true;
        let analysis = self.analyser.analyse_variant(
            &told,
            &self.document,
            product.entry(),
            self.fonts.as_ref(),
            Wants::default(),
            &combo.selection(),
        );
        let run = analysis.run;
        report.diagnostics = self.findings.of_row(
            &run.report.diagnostics,
            &RowRead {
                product,
                analyser: &self.analyser,
                files: &self.document,
                variables: prepared.variables.as_ref().map(|(path, _)| path.as_str()),
            },
            run.tree.as_ref(),
        );
        report.failure = run.report.failure.clone();
        let has = |severity: Severity| {
            run.report
                .diagnostics
                .iter()
                .any(|d| d.severity == severity)
        };
        report.status = if has(Severity::Error) || report.failure.is_some() || run.built.is_none() {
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
        let included = options.includes_held(&key);
        let writable =
            report.status == RowStatus::Ok || (report.status == RowStatus::Held && included);
        if writable
            && !options.check
            && let Some(built) = &run.built
        {
            for &format in &prepared.formats {
                let file = format!("{name}.{}", format.extension);
                let outcome = if prepared.existing == BatchExisting::Skip && sink.exists(&file) {
                    self.skipped += 1;
                    FileOutcome::Skipped
                } else {
                    match sink.write(
                        &file,
                        format,
                        built,
                        &self.document,
                        self.analyser.document_faces(),
                    ) {
                        Ok(()) => {
                            self.written += 1;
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
            self.not_made += 1;
        }
        report
    }

    /// The report of the run, `rows` being the reports [`BatchRun::step`] answered: every row's
    /// once it has answered `None`, those done when the run was stopped before.
    pub fn finish(self, rows: Vec<RowReport>) -> BatchReport {
        let work = self.analyser.work();
        BatchReport {
            out: self.prepared.out.clone(),
            problems: self.prepared.warnings.clone(),
            rows,
            not_made: self.not_made,
            written: self.written,
            skipped: self.skipped,
            work: BatchWork {
                transforms: work.transforms,
                parts_built: work.parts.parts_built,
                parts_reused: work.parts.parts_reused,
                modules_rerun: work.modules_rerun,
                parts_measured: self.analyser.parts_measured(),
            },
        }
    }
}
