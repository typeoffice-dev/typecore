//! Safe fixes applied unasked, each only after the judgement of 「수정안의 등급」
//! (`docs/design/agent-authoring.md`): the document rebuilt with the fix alone differs from
//! the document before it only under the paths the fix's code declares
//! ([`ProductLang::same_document`] at `Tier::Field`), and has no diagnostic the document did
//! not have. A product's fix command and `apply_edit` apply the fixes that pass; one that does
//! not is reported `MaybeIncorrect`.

use std::borrow::Borrow;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::{Built, Files};
use typecore_doc::{Difference, FieldPath, Tier};
use typecore_registry::{Applicability, Diagnostic, Fix, SourceEdit};

use crate::safe_paths;
use crate::{CheckReport, ProductLang, Run, edited, opened};

/// What became of one safe fix.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FixResult {
    /// The diagnostic the fix is for.
    pub diagnostic: Diagnostic,
    /// The fix, with the applicability the judgement gave it: `MachineApplicable` when it
    /// passed, `MaybeIncorrect` when it did not.
    pub fix: Fix,
    /// Whether the fix was applied.
    pub applied: bool,
    /// Where the document with the fix differed outside the paths the code declares.
    pub differences: Vec<Difference>,
    /// The diagnostics the fix brought in.
    pub brought_in: Vec<Diagnostic>,
    /// Why the fix could not be judged, where it could not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unjudged: Option<String>,
}

/// What a product's fix command came to.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FixOutcome {
    /// Every safe fix of the document, applied or not.
    pub fixes: Vec<FixResult>,
    /// The files the applied fixes change, by path in the document folder.
    pub changed: Vec<String>,
    /// The check of the document with the applied fixes.
    pub check: CheckReport,
}

/// The single machine-applicable fix of a diagnostic, the only kind applied unasked.
#[must_use]
pub fn safe_fix(d: &Diagnostic) -> Option<&Fix> {
    match d.fixes.as_slice() {
        [fix] if fix.applicability == Applicability::MachineApplicable => Some(fix),
        _ => None,
    }
}

/// The judgement of one safe fix, begun on the document without it: what the fix may change
/// there. A caller makes the document with the fix as it holds documents (every file built anew,
/// or an edit of a session) and ends the judgement with what that built.
#[derive(Debug, Clone)]
pub struct Judgement {
    result: FixResult,
    /// The paths of the built document the fix's code declares.
    declared: Vec<FieldPath>,
}

impl Judgement {
    /// Begins the judgement of `fix`, the safe fix of `d`, on the document `before` was built of.
    ///
    /// # Errors
    ///
    /// The result of a fix that cannot be judged: of a document that does not build, of a code
    /// that declares no paths, and of a diagnostic no element was written at.
    pub fn begin(
        product: &dyn ProductLang,
        before: Option<&Built>,
        d: &Diagnostic,
        fix: &Fix,
    ) -> Result<Self, Box<FixResult>> {
        let mut offered = fix.clone();
        offered.applicability = Applicability::MaybeIncorrect;
        let begun = Judgement {
            result: FixResult {
                diagnostic: d.clone(),
                fix: offered,
                applied: false,
                differences: Vec::new(),
                brought_in: Vec::new(),
                unjudged: None,
            },
            declared: Vec::new(),
        };
        let Some(before) = before else {
            let why = "the document does not build, so no model to compare with";
            return Err(Box::new(begun.unjudged(why)));
        };
        let Some(paths) = safe_paths(d.code, d.prop.as_deref()) else {
            let why = "the code declares no model paths for a safe fix";
            return Err(Box::new(begun.unjudged(why)));
        };
        // A code that declares no path changes nothing in the model, so there is no element whose
        // fields could differ: the two models are compared as they are.
        if paths.is_empty() {
            return Ok(begun);
        }
        let written = d.source.as_ref();
        let Some(element) = written.and_then(|s| product.element_field_path(before, s)) else {
            let why = "no shape-tree element was written at the diagnostic";
            return Err(Box::new(begun.unjudged(why)));
        };
        let declared = paths
            .iter()
            .map(|p| FieldPath::new(format!("{element}/{p}")))
            .collect();
        Ok(Judgement { declared, ..begun })
    }

    /// The result of a fix that cannot be judged, and `why`.
    #[must_use]
    pub fn unjudged(self, why: &str) -> FixResult {
        FixResult {
            unjudged: Some(why.to_string()),
            ..self.result
        }
    }

    /// Ends the judgement: `before` and `after` are the document without and with the fix, and
    /// `known` and `found` what the check of each reported.
    #[must_use]
    pub fn end<A: Borrow<Diagnostic>, B: Borrow<Diagnostic>>(
        mut self,
        product: &dyn ProductLang,
        before: &Built,
        known: &[A],
        after: Option<&Built>,
        found: &[B],
    ) -> FixResult {
        self.result.brought_in = opened(known, found);
        let Some(after) = after else {
            return self.unjudged("the document with the fix does not build");
        };
        let mut result = self.result;
        let compared = product.same_document(before, after, &Tier::Field(self.declared));
        result.differences = compared.err().unwrap_or_default();
        if result.differences.is_empty() && result.brought_in.is_empty() {
            result.fix.applicability = Applicability::MachineApplicable;
        }
        result
    }
}

/// Judges one safe fix against the document of `base`, built from `files`, each run of the files
/// with the fix made by `run`.
fn judge(
    product: &dyn ProductLang,
    files: &Files,
    run: &dyn Fn(&Files) -> Run,
    base: &Run,
    d: &Diagnostic,
    fix: &Fix,
) -> FixResult {
    let before = base.built.as_ref();
    let (begun, before) = match (Judgement::begin(product, before, d, fix), before) {
        (Ok(begun), Some(before)) => (begun, before),
        (Ok(begun), None) => return begun.unjudged("the document does not build"),
        (Err(result), _) => return *result,
    };
    let fixed = match edited(files, &fix.edits) {
        Ok((fixed, _)) => fixed,
        Err(e) => return begun.unjudged(&e.to_string()),
    };
    let after = run(&fixed);
    let (known, found) = (&base.report.diagnostics, &after.report.diagnostics);
    begun.end(product, before, known, after.built.as_ref(), found)
}

/// Judges every safe fix among `candidates`, diagnostics of the document `base` was built from
/// `files`, and applies those that pass together, each run of fixed files made by `run`. Two
/// passing fixes whose edits overlap keep the first. Returns the judgements and, when any fix
/// was applied, the fixed files and the paths they change.
pub fn apply_safe_fixes<D: Borrow<Diagnostic>>(
    product: &dyn ProductLang,
    files: &Files,
    run: &dyn Fn(&Files) -> Run,
    base: &Run,
    candidates: &[D],
) -> (Vec<FixResult>, Option<(Files, Vec<String>)>) {
    let mut results: Vec<FixResult> = candidates
        .iter()
        .map(Borrow::borrow)
        .filter_map(|d| safe_fix(d).map(|f| judge(product, files, run, base, d, f)))
        .collect();
    let mut chosen: Vec<SourceEdit> = Vec::new();
    for r in results
        .iter_mut()
        .filter(|r| r.fix.applicability == Applicability::MachineApplicable)
    {
        let mut together = chosen.clone();
        together.extend(r.fix.edits.iter().cloned());
        if edited(files, &together).is_ok() {
            chosen = together;
            r.applied = true;
        }
    }
    if chosen.is_empty() {
        return (results, None);
    }
    match edited(files, &chosen) {
        Ok((fixed, changed)) => {
            // Fixes that each pass alone may still meet: the document with all of them has no
            // diagnostic the document did not have, or none is applied.
            let together = run(&fixed);
            let brought_in = opened(&base.report.diagnostics, &together.report.diagnostics);
            if brought_in.is_empty() {
                (results, Some((fixed, changed)))
            } else {
                for r in results.iter_mut().filter(|r| r.applied) {
                    r.applied = false;
                    r.brought_in = brought_in.clone();
                    r.unjudged = Some("the passing fixes together bring in diagnostics".into());
                }
                (results, None)
            }
        }
        Err(_) => (results, None),
    }
}

/// The safe fixes of the document `files`, each judged and those that pass applied, every run of
/// the files made by `run`. Returns the outcome and, when a fix was applied, the fixed files.
pub fn fix_document(
    product: &dyn ProductLang,
    files: &Files,
    run: &dyn Fn(&Files) -> Run,
) -> (FixOutcome, Option<Files>) {
    let base = run(files);
    let (fixes, fixed) = apply_safe_fixes(product, files, run, &base, &base.report.diagnostics);
    match fixed {
        Some((fixed, changed)) => {
            let check = run(&fixed).report;
            (
                FixOutcome {
                    fixes,
                    changed,
                    check,
                },
                Some(fixed),
            )
        }
        None => (
            FixOutcome {
                fixes,
                changed: Vec::new(),
                check: base.report,
            },
            None,
        ),
    }
}
