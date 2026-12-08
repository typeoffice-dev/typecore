//! `apply_edit`: edits applied to a copy of a document's files, which are kept only when the
//! rebuilt document has no mistake the document did not have before and changes nothing the
//! request keeps (`docs/design/agent-authoring.md`, 「편집 검사」). The request's own type is the
//! product's; the engine takes its edits and the check of what it keeps.

use std::collections::BTreeSet;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_doc::Changed;
use typecore_doc::Difference;
use typecore_doc::Files;
use typecore_doc::PartMemo;
use typecore_doc::Work;
use typecore_doc::profiles;
use typecore_font::AppFonts;
use typecore_registry::{Diagnostic, SourceEdit};

use crate::ast::{AstEdit, lower};
use crate::{
    Analyser, CheckReport, FixResult, ProductAnswer, ProductLang, QueryError, Run, Wants,
    apply_safe_fixes, edited, opened, refusing,
};

/// The edits of a request: source ranges, or edits stated by element and prop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Edits {
    Source(Vec<SourceEdit>),
    Ast(Vec<AstEdit>),
}

/// Where the document after an edit (the second run) differs from what the request keeps of
/// the document before it (the first): what refuses the edit.
pub type Keep<'k> = &'k dyn Fn(&Run, &Run) -> Result<Vec<Difference>, QueryError>;

/// What an edit came to.
#[derive(Debug, Clone, PartialEq)]
pub struct EditOutcome {
    /// Whether the edits were kept.
    pub accepted: bool,
    /// The files the edits change, by path in the document folder, with the safe fixes applied
    /// after them.
    pub changed: Vec<String>,
    /// The diagnostics the edits brought in that refuse them ([`refusing`]). Edits that stop
    /// the document for a reason with no code are refused with none here and that reason in
    /// `check.failure`.
    pub refused_by: Vec<Diagnostic>,
    /// Where the edited document differs from what the request keeps; any refuses the edits.
    pub unexpected: Vec<Difference>,
    /// The safe fixes of the diagnostics the edits opened, judged, and applied where they
    /// passed.
    pub fixes: Vec<FixResult>,
    /// The product's report of what the kept edits changed against the document before them.
    pub diff: Option<Box<dyn ProductAnswer>>,
    /// The check of the edited document.
    pub check: CheckReport,
}

/// Applies `edits` to a copy of `files`, checks the document it makes and keeps it unless the
/// edits bring in a refusing diagnostic ([`refusing`]) or change what `keep` keeps. A mistake
/// the document already had does not refuse an edit, so a document read from another format
/// can be edited. When the edits are kept, the safe fixes of the diagnostics they opened are
/// judged and those that pass applied with them, and the outcome carries the product's diff
/// report. Returns the outcome and, when the edits are kept, the edited files.
pub fn apply_edit(
    product: &dyn ProductLang,
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    edits: &Edits,
    keep: Keep<'_>,
) -> Result<(EditOutcome, Option<Files>), QueryError> {
    let before = product.run(files, entry, fonts);
    apply_edit_by(product, files, entry, fonts, edits, keep, &before, |f| {
        product.run(f, entry, fonts)
    })
}

/// [`apply_edit`] with the document before the edits already run (`before`, of `files`), and
/// every later run made by `build`: a full run, or a live document's incremental one.
#[allow(clippy::too_many_arguments)]
fn apply_edit_by(
    product: &dyn ProductLang,
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    edits: &Edits,
    keep: Keep<'_>,
    before: &Run,
    mut build: impl FnMut(&Files) -> Run,
) -> Result<(EditOutcome, Option<Files>), QueryError> {
    let edits = match edits {
        Edits::Source(edits) => edits.clone(),
        Edits::Ast(edits) => lower(product, files, before.tree.as_ref(), edits)?,
    };
    let (after_files, mut changed) = edited(files, &edits)?;
    let mut after = build(&after_files);
    // The designs of the document's components the edits write are checked as a validation
    // checks them, before and after, so a design an edit breaks refuses it and one already
    // broken does not.
    let mut had = before.report.diagnostics.clone();
    had.extend(
        product
            .component_findings(files, before.tree.as_ref(), fonts, &changed)
            .into_iter()
            .map(Arc::new),
    );
    let written = product.component_findings(&after_files, after.tree.as_ref(), fonts, &changed);
    after.report = after.report.with(written);
    let config = product.config(&after_files).unwrap_or_default();
    let refused_by = refusing(
        &had,
        &after.report.diagnostics,
        &profiles(&after_files, &config.profiles),
    );
    let unexpected = keep(before, &after)?;
    // A document the edits stop for a reason that has no code (`check.failure`) is refused
    // too.
    let failed = before.report.failure.is_none() && after.report.failure.is_some();
    let accepted = refused_by.is_empty() && unexpected.is_empty() && !failed;
    if !accepted {
        let outcome = EditOutcome {
            accepted,
            changed,
            refused_by,
            unexpected,
            fixes: Vec::new(),
            diff: None,
            check: after.report,
        };
        return Ok((outcome, None));
    }
    let candidates = opened(&had, &after.report.diagnostics);
    let full = |f: &Files| product.run(f, entry, fonts);
    let (fixes, fixed) = apply_safe_fixes(product, &after_files, &full, &after, &candidates);
    let (kept, after) = match fixed {
        Some((fixed, fixed_changed)) => {
            for path in fixed_changed {
                if !changed.contains(&path) {
                    changed.push(path);
                }
            }
            let run = build(&fixed);
            (fixed, run)
        }
        None => (after_files, after),
    };
    let diff = product.edit_diff(before, files, &after, &kept, fonts);
    let outcome = EditOutcome {
        accepted,
        changed,
        refused_by,
        unexpected,
        fixes,
        diff,
        check: after.report,
    };
    Ok((outcome, Some(kept)))
}

/// A document edited live, as edit mode edits one: every edit is checked by the incremental
/// build ([`Analyser`]), told the files the edit changes, never by a full rebuild. The document
/// before an edit is the run kept from the last one, so an edit runs one incremental build of
/// the edited files, and one more when safe fixes are applied; the memo reuses every part the
/// changed files do not reach. A refused edit leaves the memo at the edited files, so the next
/// build is told the refused edit's files changed back.
pub struct LiveDocument {
    product: &'static dyn ProductLang,
    entry: String,
    fonts: Option<Arc<AppFonts>>,
    analyser: Analyser,
    /// The files the document holds: the kept edits made.
    files: Files,
    /// The files the analyser ran last, and that run.
    analysed: Files,
    last: Run,
}

impl LiveDocument {
    /// The document `files` of `product` with its entry module, built once in full.
    pub fn new(
        product: &'static dyn ProductLang,
        files: Files,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
    ) -> LiveDocument {
        let mut analyser = Analyser::new(product);
        let last = analyser
            .analyse(&Changed::All, &files, entry, fonts, Wants::default())
            .run;
        LiveDocument {
            product,
            entry: entry.to_string(),
            fonts: fonts.cloned(),
            analyser,
            analysed: files.clone(),
            files,
            last,
        }
    }

    /// The files the document holds.
    pub fn files(&self) -> &Files {
        &self.files
    }

    /// The run of the files the document holds.
    pub fn run(&mut self) -> Run {
        let files = self.files.clone();
        self.build(&files)
    }

    /// The work the incremental build has done.
    pub fn work(&self) -> Work {
        self.analyser.work()
    }

    /// What the product's step of the incremental build keeps, read as its own type `T`.
    pub fn part_memo<T: PartMemo>(&self) -> Option<&T> {
        self.analyser.part_memo()
    }

    /// The incremental run of `files`, told what differs from the files it ran last.
    fn build(&mut self, files: &Files) -> Run {
        if *files == self.analysed {
            return self.last.clone();
        }
        let changed: BTreeSet<String> = files
            .keys()
            .chain(self.analysed.keys())
            .filter(|p| files.get(*p) != self.analysed.get(*p))
            .cloned()
            .collect();
        let fonts = self.fonts.clone();
        let run = self
            .analyser
            .analyse(
                &Changed::Files(changed),
                files,
                &self.entry,
                fonts.as_ref(),
                Wants::default(),
            )
            .run;
        self.analysed = files.clone();
        self.last = run.clone();
        run
    }

    /// [`apply_edit`] on the live document: the same outcome, every run incremental. `creates`
    /// names files the edits write that the document does not hold yet (a new page module):
    /// they are added empty before the edits and dropped again when the edits are refused.
    /// Kept edits become the document's files.
    pub fn apply_edit(
        &mut self,
        creates: &[String],
        edits: &Edits,
        keep: Keep<'_>,
    ) -> Result<EditOutcome, QueryError> {
        let mut files = self.files.clone();
        for path in creates {
            files.entry(path.clone()).or_default();
        }
        let before = self.build(&files);
        let entry = self.entry.clone();
        let fonts = self.fonts.clone();
        let product = self.product;
        let (outcome, kept) = apply_edit_by(
            product,
            &files,
            &entry,
            fonts.as_ref(),
            edits,
            keep,
            &before,
            |f| self.build(f),
        )?;
        if let Some(kept) = kept {
            self.files = kept;
        }
        Ok(outcome)
    }
}
