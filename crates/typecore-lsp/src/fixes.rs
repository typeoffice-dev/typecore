//! The quick fixes of a module's findings (`docs/design/agent-authoring.md`, diagnostic record
//! `fixes`): each fix with its title in the reader's language and its edits moved over the edits
//! made since the build. A fix an edit went through is out of date and left out.

use std::ops::Range;

use typecore_author::position;
use typecore_model::language::Language;
use typecore_registry::{Applicability, Code, Source, SourceEdit};

use crate::place::{current, file_of, range_of};
use crate::snapshot::Snapshot;
use crate::{Documents, LspProduct};

/// A fix of a finding in a module.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickFix {
    /// The bytes of the module the finding is shown at.
    pub at: Range<usize>,
    /// The finding's code.
    pub code: Code,
    /// What the fix does, in the language asked for.
    pub title: String,
    /// Whether the fix may be applied unasked.
    pub preferred: bool,
    /// The fix's edits, in the positions of the files as they are now.
    pub edits: Vec<SourceEdit>,
}

/// `edits` of the build of `snapshot` in the positions of the files as they are now; none where
/// an edit since went through one of them. An edit that creates a file not held yet stands as
/// it is.
pub fn moved_edits<P: LspProduct>(
    docs: &Documents<P>,
    snapshot: &Snapshot<P>,
    edits: &[SourceEdit],
) -> Option<Vec<SourceEdit>> {
    edits
        .iter()
        .map(|e| {
            if e.create && docs.text(&e.file).is_none() {
                return Some(e.clone());
            }
            let source = Source {
                file: e.file.clone(),
                line: e.line,
                column: e.column,
                end_line: e.end_line,
                end_column: e.end_column,
            };
            let range = current(docs, snapshot, &source)?;
            let text = docs.text(&e.file)?;
            let (line, column) = position(&text, range.start);
            let (end_line, end_column) = position(&text, range.end);
            Some(SourceEdit {
                line,
                column,
                end_line,
                end_column,
                ..e.clone()
            })
        })
        .collect()
}

/// The fixes of the findings of the last build shown in the module at `path`, findings in the
/// build's order and each finding's fixes in its own.
pub fn quick_fixes<P: LspProduct>(
    docs: &mut Documents<P>,
    path: &str,
    language: Language,
) -> Vec<QuickFix> {
    let Some(snapshot) = docs.snapshot.clone() else {
        return Vec::new();
    };
    let entry = docs.lang.entry();
    let records = snapshot
        .report
        .diagnostics
        .iter()
        .map(AsRef::as_ref)
        .chain(&snapshot.types_stale);
    let mut out = Vec::new();
    for d in records {
        if file_of(d, entry) != path || d.fixes.is_empty() {
            continue;
        }
        let Some(at) = range_of(docs, &snapshot, d) else {
            continue;
        };
        for fix in &d.fixes {
            let Some(edits) = moved_edits(docs, &snapshot, &fix.edits) else {
                continue;
            };
            out.push(QuickFix {
                at: at.clone(),
                code: d.code,
                title: fix.title_in(language),
                preferred: fix.applicability == Applicability::MachineApplicable,
                edits,
            });
        }
    }
    out
}
