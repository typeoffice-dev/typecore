//! Diagnostic records as protocol diagnostics and code actions
//! (`docs/design/agent-authoring.md`, diagnostic record): the record is converted, never
//! added to. A position from the last build is moved over the edits made since it; a
//! diagnostic whose element no longer starts where it moved to is dropped.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use lsp_server::ErrorCode;
use lsp_types::Uri;
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams,
    DiagnosticRelatedInformation, DiagnosticSeverity, Location, NumberOrString, TextEdit,
    WorkspaceEdit,
};
// The protocol's diagnostic and line range, beside the record's `Diagnostic` and byte `Range`.
use lsp_types::{Diagnostic as LspDiagnostic, Range as LspRange};
use serde::{Deserialize, Serialize};
use typecore_author::StructureIndex;
use typecore_registry::{Applicability, Code, Diagnostic, Severity, Source, SourceEdit};

use super::LspProduct;
use super::worker::Snapshot;
use super::{Deck, Server};
use crate::{LineIndex, lsp_words, shift, source_range};
use typecore_model::language::Language;

/// The file a diagnostic is shown in: where it was written, or the entry module `entry` for
/// one no source states.
pub(crate) fn file_of<'d>(d: &'d Diagnostic, entry: &'d str) -> &'d str {
    d.source.as_ref().map_or(entry, |s| s.file.as_str())
}

/// Where a source of the last build is in the text of its file now: its byte range, moved
/// over the edits since the build; none where an edit went through it.
pub fn current<P: LspProduct>(
    deck: &Deck<P>,
    snapshot: &Snapshot<P>,
    source: &Source,
) -> Option<Range<usize>> {
    let edits = deck.edits_since(&source.file, snapshot.generation);
    let range = match snapshot.text(&source.file) {
        Some(built) => source_range(built, source)?,
        // A file that is not a module (the document's declarations) is not built from; its
        // positions count in it as it is.
        None => source_range(&deck.text(&source.file)?, source)?,
    };
    let start = shift(&edits, range.start)?;
    let end = shift(&edits, range.end)?;
    Some(start..end.max(start))
}

/// The element a source of the last build starts, in its file now: its whole range and its
/// tag name range, where the same tag still starts there.
pub(crate) fn element_now<P: LspProduct>(
    deck: &mut Deck<P>,
    snapshot: &Snapshot<P>,
    source: &Source,
) -> Option<(usize, Arc<StructureIndex>)> {
    let range = current(deck, snapshot, source)?;
    let index = deck.index(&source.file)?;
    let i = index.element_starting_at(range.start)?;
    // The tag must be the one the build saw: an edit before it may have moved another
    // element to the same place.
    let built = snapshot.text(&source.file)?;
    let built_start = source_range(built, source)?.start;
    let name = &index.elements[i].ranges.name;
    built[built_start..]
        .strip_prefix('<')
        .is_some_and(|rest| rest.starts_with(name.as_str()))
        .then_some((i, index))
}

/// The protocol diagnostics of one file: its syntax as it is now where it is open, and the
/// last build's records placed in it.
pub(crate) fn diagnostics_of<P: LspProduct>(
    deck: &mut Deck<P>,
    path: &str,
    report_type_expressible: bool,
    language: Language,
) -> Vec<LspDiagnostic> {
    let source = deck.source;
    let mut out = Vec::new();
    let open_syntax = deck.open.get(path).map(|o| o.syntax.clone());
    let is_open = deck.open.contains_key(path);
    if let (Some(syntax), Some(open)) = (&open_syntax, deck.open.get(path)) {
        for d in syntax {
            if let Some(range) = d.source.as_ref().and_then(|s| source_range(&open.text, s)) {
                out.push(protocol(
                    d,
                    source,
                    open.lines.range(&open.text, range),
                    Vec::new(),
                    None,
                ));
            }
        }
    }
    let Some(snapshot) = deck.snapshot.clone() else {
        return out;
    };
    let records = snapshot
        .report
        .diagnostics
        .iter()
        .map(AsRef::as_ref)
        .chain(&snapshot.types_stale)
        .enumerate();
    for (i, d) in records {
        if file_of(d, deck.lang.entry()) != path
            || (d.code == Code::Syntax && is_open)
            || (d.code.type_expressible() && !report_type_expressible)
        {
            continue;
        }
        let Some(range) = range_of(deck, &snapshot, d) else {
            continue;
        };
        let Some(text) = deck.text(path).map(|t| t.into_owned()) else {
            continue;
        };
        let lines = LineIndex::new(&text);
        let related = d
            .call_stack
            .iter()
            .filter_map(|call| {
                let range = current(deck, &snapshot, call)?;
                let call_text = deck.text(&call.file)?;
                let call_lines = LineIndex::new(&call_text);
                Some(DiagnosticRelatedInformation {
                    location: Location::new(
                        deck.uri(&call.file)?,
                        call_lines.range(&call_text, range),
                    ),
                    message: lsp_words().say(language, "lsp-called-here", &[]),
                })
            })
            .collect();
        let data = Data {
            generation: snapshot.generation,
            index: i,
        };
        out.push(protocol(
            d,
            source,
            lines.range(&text, range),
            related,
            Some(data),
        ));
    }
    out
}

/// Where a record is shown in its file now: the attribute of its prop or its element's tag
/// name, where its element still starts where the build put it; its own range for a record
/// that is not about an element (a syntax error, the declarations file); none where an edit
/// went through it.
fn range_of<P: LspProduct>(
    deck: &mut Deck<P>,
    snapshot: &Snapshot<P>,
    d: &Diagnostic,
) -> Option<Range<usize>> {
    let Some(source) = &d.source else {
        return Some(0..0);
    };
    if d.element.is_none() || snapshot.text(&source.file).is_none() {
        return current(deck, snapshot, source);
    }
    if let Some((i, index)) = element_now(deck, snapshot, source) {
        let e = &index.elements[i].ranges;
        let attribute = d.prop.as_deref().and_then(|p| e.attribute(p));
        return Some(attribute.map_or(e.name_range.clone(), |a| a.range.clone()));
    }
    // A record of an element in a file that does not parse now waits there for the next
    // build; in a file that parses, its element is gone.
    let range = current(deck, snapshot, source)?;
    let broken = deck
        .open
        .get(&source.file)
        .is_some_and(|o| !o.syntax.is_empty());
    broken.then_some(range)
}

/// What a published diagnostic carries back in `data`: the build and the record's place in
/// its list, so a code action finds the record's fixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Data {
    generation: u64,
    index: usize,
}

fn protocol(
    d: &Diagnostic,
    source: &str,
    range: LspRange,
    related: Vec<DiagnosticRelatedInformation>,
    data: Option<Data>,
) -> LspDiagnostic {
    LspDiagnostic {
        range,
        severity: Some(match d.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
            Severity::Info => DiagnosticSeverity::INFORMATION,
        }),
        code: Some(NumberOrString::String(d.code.as_str().to_string())),
        source: Some(source.to_string()),
        message: d.message.clone(),
        related_information: (!related.is_empty()).then_some(related),
        data: data.and_then(|d| serde_json::to_value(d).ok()),
        ..LspDiagnostic::default()
    }
}

/// What a code action carries until it is resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ActionData {
    root: String,
    generation: u64,
    index: usize,
    fix: usize,
}

/// The fixes of the diagnostics in the request, as quick fixes resolved later.
pub(crate) fn code_actions<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: CodeActionParams,
) -> Result<Vec<CodeActionOrCommand>, (ErrorCode, String)> {
    let Some((root, _)) = server.locate(&p.text_document.uri) else {
        return Ok(Vec::new());
    };
    let Some(snapshot) = server.decks.get(&root).and_then(|d| d.snapshot.clone()) else {
        return Ok(Vec::new());
    };
    let records: Vec<&Diagnostic> = snapshot
        .report
        .diagnostics
        .iter()
        .map(AsRef::as_ref)
        .chain(&snapshot.types_stale)
        .collect();
    let mut out = Vec::new();
    for diagnostic in p.context.diagnostics {
        let Some(data) = diagnostic
            .data
            .clone()
            .and_then(|v| serde_json::from_value::<Data>(v).ok())
        else {
            continue;
        };
        if data.generation != snapshot.generation {
            continue;
        }
        let Some(record) = records.get(data.index) else {
            continue;
        };
        for (fi, fix) in record.fixes.iter().enumerate() {
            out.push(CodeActionOrCommand::CodeAction(CodeAction {
                title: fix.title_in(server.language()),
                kind: Some(CodeActionKind::QUICKFIX),
                diagnostics: Some(vec![diagnostic.clone()]),
                is_preferred: Some(fix.applicability == Applicability::MachineApplicable),
                data: serde_json::to_value(ActionData {
                    root: root.to_string_lossy().into_owned(),
                    generation: data.generation,
                    index: data.index,
                    fix: fi,
                })
                .ok(),
                ..CodeAction::default()
            }));
        }
    }
    Ok(out)
}

/// A quick fix with its workspace edit: the fix's source edits moved over the edits made
/// since the build. A fix an edit went through is out of date and fails.
pub(crate) fn resolve_action<P: LspProduct>(
    server: &mut Server<'_, P>,
    mut action: CodeAction,
) -> Result<CodeAction, (ErrorCode, String)> {
    let data: ActionData = action
        .data
        .clone()
        .and_then(|v| serde_json::from_value(v).ok())
        .ok_or_else(|| super::invalid("the code action carries no fix"))?;
    let stale = || {
        (
            ErrorCode::ContentModified,
            "the document changed since the fix was offered".to_string(),
        )
    };
    let deck = server
        .decks
        .get_mut(Path::new(&data.root))
        .ok_or_else(stale)?;
    let snapshot = deck.snapshot.clone().ok_or_else(stale)?;
    if snapshot.generation != data.generation {
        return Err(stale());
    }
    let record = snapshot
        .report
        .diagnostics
        .iter()
        .map(AsRef::as_ref)
        .chain(&snapshot.types_stale)
        .nth(data.index)
        .ok_or_else(stale)?;
    let fix = record.fixes.get(data.fix).ok_or_else(stale)?;
    action.edit = Some(workspace_edit(deck, &snapshot, &fix.edits).ok_or_else(stale)?);
    Ok(action)
}

/// Source edits of the last build as a workspace edit on the files as they are now.
pub(crate) fn workspace_edit<P: LspProduct>(
    deck: &Deck<P>,
    snapshot: &Snapshot<P>,
    edits: &[SourceEdit],
) -> Option<WorkspaceEdit> {
    let mut changes: Vec<(Uri, Vec<TextEdit>)> = Vec::new();
    for e in edits {
        let source = Source {
            file: e.file.clone(),
            line: e.line,
            column: e.column,
            end_line: e.end_line,
            end_column: e.end_column,
        };
        let range = current(deck, snapshot, &source)?;
        let text = deck.text(&e.file)?;
        let lines = LineIndex::new(&text);
        add(
            &mut changes,
            deck.uri(&e.file)?,
            TextEdit::new(lines.range(&text, range), e.text.clone()),
        );
    }
    Some(edit_of(changes))
}

/// Adds an edit to the edits of its document.
pub fn add(changes: &mut Vec<(Uri, Vec<TextEdit>)>, uri: Uri, edit: TextEdit) {
    match changes.iter_mut().find(|(u, _)| *u == uri) {
        Some((_, edits)) => edits.push(edit),
        None => changes.push((uri, vec![edit])),
    }
}

/// The edits of each document as one workspace edit.
pub fn edit_of(changes: Vec<(Uri, Vec<TextEdit>)>) -> WorkspaceEdit {
    WorkspaceEdit {
        changes: Some(changes.into_iter().collect()),
        ..WorkspaceEdit::default()
    }
}
