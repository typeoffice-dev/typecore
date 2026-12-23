//! Safe fixes applied unasked, each only after the judgement of 「수정안의 등급」
//! (`docs/design/agent-authoring.md`): the document rebuilt with the fix alone differs from
//! the document before it only under the paths the fix's code declares
//! ([`ProductLang::same_document`] at `Tier::Field`), and has no diagnostic the document did
//! not have. A product's fix command and `apply_edit` apply the fixes that pass; one that does
//! not is reported `MaybeIncorrect`.

use std::borrow::Borrow;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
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
fn safe_fix(d: &Diagnostic) -> Option<&Fix> {
    match d.fixes.as_slice() {
        [fix] if fix.applicability == Applicability::MachineApplicable => Some(fix),
        _ => None,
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
    let mut offered = fix.clone();
    offered.applicability = Applicability::MaybeIncorrect;
    let mut result = FixResult {
        diagnostic: d.clone(),
        fix: offered,
        applied: false,
        differences: Vec::new(),
        brought_in: Vec::new(),
        unjudged: None,
    };
    let unjudged = |mut r: FixResult, why: &str| {
        r.unjudged = Some(why.to_string());
        r
    };
    let Some(before) = &base.built else {
        return unjudged(
            result,
            "the document does not build, so no model to compare with",
        );
    };
    let Some(paths) = safe_paths(d.code, d.prop.as_deref()) else {
        return unjudged(result, "the code declares no model paths for a safe fix");
    };
    // A code that declares no path changes nothing in the model, so there is no element whose
    // fields could differ: the two models are compared as they are.
    let declared = if paths.is_empty() {
        Vec::new()
    } else {
        let Some(element) = d
            .source
            .as_ref()
            .and_then(|s| product.element_field_path(before, s))
        else {
            return unjudged(
                result,
                "no shape-tree element was written at the diagnostic",
            );
        };
        paths
            .iter()
            .map(|p| FieldPath::new(format!("{element}/{p}")))
            .collect()
    };
    let fixed = match edited(files, &fix.edits) {
        Ok((fixed, _)) => fixed,
        Err(e) => return unjudged(result, &e.to_string()),
    };
    let after = run(&fixed);
    result.brought_in = opened(&base.report.diagnostics, &after.report.diagnostics);
    let Some(after_built) = &after.built else {
        return unjudged(result, "the document with the fix does not build");
    };
    if let Err(differences) = product.same_document(before, after_built, &Tier::Field(declared)) {
        result.differences = differences;
    }
    if result.differences.is_empty() && result.brought_in.is_empty() {
        result.fix.applicability = Applicability::MachineApplicable;
    }
    result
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
