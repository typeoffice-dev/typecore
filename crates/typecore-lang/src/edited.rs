//! Source edits applied to a copy of a document's files ([`edited`]), and which of the
//! diagnostics after an edit it opened ([`opened`]) and which refuse it ([`refusing`])
//! (`docs/design/agent-authoring.md`, 「편집 검사」).

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Files;
use typecore_registry::{Code, Diagnostic, Measured, Profile, Profiles, Severity, SourceEdit};

use crate::QueryError;

/// The byte offset of `line:column` (from 1, the column in UTF-16 code units) in `text`.
fn offset(text: &str, line: u32, column: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let rest = &text[start..];
    let end_of_line = rest.find('\n').unwrap_or(rest.len());
    let mut units = 1;
    for (i, c) in rest[..end_of_line].char_indices() {
        if units >= column {
            return (units == column).then_some(start + i);
        }
        units += u32::try_from(c.len_utf16()).ok()?;
    }
    (units == column).then_some(start + end_of_line)
}

/// `files` with `edits` applied, and the paths they change (a product's edit command reads a
/// request's source edits so, and so does an owner applying a request to files it holds).
/// Every range is against the file before any edit; two edits whose ranges overlap are
/// refused. An edit with `create` set makes a file the document does not have hold its text,
/// at `1:1` to `1:1`, and no edit without it touches that file in the request; an edit without
/// it of a file the document lacks is refused. An edit with `delete` set takes a file the
/// document has out, and no other edit touches it.
pub fn edited(files: &Files, edits: &[SourceEdit]) -> Result<(Files, Vec<String>), QueryError> {
    let mut by_file: BTreeMap<&str, Vec<(usize, usize, &str)>> = BTreeMap::new();
    let mut created: BTreeSet<&str> = BTreeSet::new();
    let deleted: BTreeSet<&str> = edits
        .iter()
        .filter(|e| e.delete)
        .map(|e| e.file.as_str())
        .collect();
    let empty = Vec::new();
    for e in edits {
        if e.delete {
            if e.create
                || !e.text.is_empty()
                || (e.line, e.column, e.end_line, e.end_column) != (1, 1, 1, 1)
            {
                return Err(QueryError::edit(format!(
                    "{}: an edit that deletes a file ranges from 1:1 to 1:1, writes no text and creates nothing",
                    e.file
                )));
            }
            if !files.contains_key(&e.file) {
                return Err(QueryError::edit(format!(
                    "{}: no such file in the document to delete",
                    e.file
                )));
            }
            continue;
        }
        if deleted.contains(e.file.as_str()) {
            return Err(QueryError::edit(format!(
                "{}: the file is deleted and edited in one request",
                e.file
            )));
        }
        if e.create {
            if files.contains_key(&e.file) {
                return Err(QueryError::edit(format!(
                    "{}: the document has this file already, so an edit cannot create it",
                    e.file
                )));
            }
            if (e.line, e.column, e.end_line, e.end_column) != (1, 1, 1, 1) {
                return Err(QueryError::edit(format!(
                    "{}: an edit that creates a file ranges from 1:1 to 1:1",
                    e.file
                )));
            }
            created.insert(e.file.as_str());
        } else if created.contains(e.file.as_str()) {
            return Err(QueryError::edit(format!(
                "{}: the file is created and edited in one request",
                e.file
            )));
        }
        let bytes = match files.get(&e.file) {
            Some(bytes) => bytes,
            None if e.create => &empty,
            None => {
                return Err(QueryError::edit(format!(
                    "{}: no such file in the document; an edit that creates a file sets `create`",
                    e.file
                )));
            }
        };
        let text = std::str::from_utf8(bytes)
            .map_err(|_| QueryError::edit(format!("{}: not UTF-8", e.file)))?;
        let at = |line, column| {
            offset(text, line, column).ok_or_else(|| {
                QueryError::edit(format!("{}:{line}:{column} is not in the file", e.file))
            })
        };
        let (start, end) = (at(e.line, e.column)?, at(e.end_line, e.end_column)?);
        if end < start {
            return Err(QueryError::edit(format!(
                "{}:{}:{}: the range ends before it starts",
                e.file, e.line, e.column
            )));
        }
        by_file
            .entry(e.file.as_str())
            .or_default()
            .push((start, end, e.text.as_str()));
    }
    let mut out = files.clone();
    let mut changed = Vec::new();
    for file in &deleted {
        out.remove(*file);
        changed.push((*file).to_string());
    }
    for (file, mut ranges) in by_file {
        ranges.sort_by_key(|(start, end, _)| (*start, *end));
        if let Some(pair) = ranges.windows(2).find(|w| w[1].0 < w[0].1) {
            return Err(QueryError::edit(format!(
                "{file}: two edits overlap at byte {}",
                pair[1].0
            )));
        }
        let before = files.get(file).unwrap_or(&empty);
        let mut text = String::from_utf8(before.clone())
            .map_err(|_| QueryError::edit(format!("{file}: not UTF-8")))?;
        for (start, end, replacement) in ranges.into_iter().rev() {
            text.replace_range(start..end, replacement);
        }
        if text.as_bytes() != before.as_slice() || !files.contains_key(file) {
            changed.push(file.to_string());
        }
        out.insert(file.to_string(), text.into_bytes());
    }
    changed.sort();
    Ok((out, changed))
}

/// What makes two diagnostics the same one across an edit: the code, the element (its
/// path, key and component), the prop and the file, never the message or the line, so a
/// diagnostic whose element only moved down the file is not new.
pub fn identity(d: &Diagnostic) -> (Code, Option<String>, Option<String>, Option<String>) {
    let element = d.element.as_ref().map(|e| {
        format!(
            "{}|{}|{}",
            e.path,
            e.key.as_deref().unwrap_or(""),
            e.component
        )
    });
    let file = match &d.element {
        Some(e) if !e.path.is_empty() => None,
        _ => d.source.as_ref().map(|s| s.file.clone()),
    };
    (d.code, element, d.prop.clone(), file)
}

/// Whether a diagnostic refuses an edit when the edit brings it in: an error, or a text
/// overflow measured in the document's faces in a module checked as authored. An estimated
/// overflow, and one in a module an import marker or the configuration makes imported, is
/// reported and refuses nothing.
fn refuses(d: &Diagnostic, profiles: &Profiles) -> bool {
    d.severity == Severity::Error
        || (d.code == Code::LayoutOverflow
            && d.measured == Some(Measured::Faces)
            && profiles.at(d.source.as_ref()) != Some(Profile::Imported))
}

/// The diagnostics of `after` that `keep` takes and `before` did not have, counted one for
/// one, so a second copy of a mistake the document had is new.
fn new_in<A: Borrow<Diagnostic>, B: Borrow<Diagnostic>>(
    before: &[A],
    after: &[B],
    keep: impl Fn(&Diagnostic) -> bool,
) -> Vec<Diagnostic> {
    let mut had: BTreeMap<_, usize> = BTreeMap::new();
    for d in before.iter().map(Borrow::borrow).filter(|d| keep(d)) {
        *had.entry(identity(d)).or_insert(0) += 1;
    }
    after
        .iter()
        .map(Borrow::borrow)
        .filter(|d| keep(d))
        .filter(|d| match had.get_mut(&identity(d)) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .cloned()
        .collect()
}

/// The diagnostics of `after` that refuse an edit: refusing ones `before` did not have;
/// and `plan-invalid` whether or not the document had it, so a plan file that does not read
/// refuses every edit until one fixes it. `profiles` are the edited document's module
/// profiles.
pub fn refusing<A: Borrow<Diagnostic>, B: Borrow<Diagnostic>>(
    before: &[A],
    after: &[B],
    profiles: &Profiles,
) -> Vec<Diagnostic> {
    let had: Vec<&Diagnostic> = before
        .iter()
        .map(Borrow::borrow)
        .filter(|d| d.code != Code::PlanInvalid)
        .collect();
    new_in(&had, after, |d| refuses(d, profiles))
}

/// The diagnostics `after` has that `before` did not: those an edit opened.
pub fn opened<A: Borrow<Diagnostic>, B: Borrow<Diagnostic>>(
    before: &[A],
    after: &[B],
) -> Vec<Diagnostic> {
    new_in(before, after, |_| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::ElementRef;
    use typecore_registry::{ElementPath, PathStep, ProfileRules, Source};

    fn source(line: u32) -> Source {
        Source {
            file: "pages/a.tsx".into(),
            line,
            column: 1,
            end_line: line,
            end_column: 2,
        }
    }

    fn at(code: Code, line: u32, index: usize) -> Diagnostic {
        let mut d = Diagnostic::new(code, format!("message {line}"));
        d.source = Some(source(line));
        d.element = Some(ElementRef {
            component: "TextBox".into(),
            key: None,
            path: ElementPath(vec![PathStep::new("TextBox", None, index)]),
        });
        d
    }

    #[test]
    fn an_offset_counts_columns_in_utf16_units() {
        let text = "ab\n한😀c\n";
        assert_eq!(offset(text, 1, 1), Some(0));
        assert_eq!(offset(text, 1, 3), Some(2));
        assert_eq!(offset(text, 2, 2), Some(6));
        // The emoji takes two units, so column 3 falls inside it.
        assert_eq!(offset(text, 2, 3), None);
        assert_eq!(offset(text, 2, 4), Some(10));
        assert_eq!(offset(text, 3, 1), Some(12));
        assert_eq!(offset(text, 4, 1), None);
    }

    #[test]
    fn edits_apply_against_the_file_before_any_of_them() {
        let files: Files = [("a.tsx".to_string(), b"one two\nthree\n".to_vec())].into();
        let edit = |line, column, end_line, end_column, text: &str| SourceEdit {
            file: "a.tsx".into(),
            line,
            column,
            end_line,
            end_column,
            text: text.into(),
            create: false,
            delete: false,
        };
        let (out, changed) = edited(
            &files,
            &[
                edit(2, 1, 2, 6, "3"),
                edit(1, 1, 1, 4, "1"),
                edit(1, 8, 1, 8, "!"),
            ],
        )
        .expect("the edits apply");
        assert_eq!(out["a.tsx"], b"1 two!\n3\n");
        assert_eq!(changed, ["a.tsx"]);
        assert!(edited(&files, &[edit(1, 1, 1, 5, "x"), edit(1, 3, 1, 6, "y")]).is_err());
        // A range in a file the document lacks is in no file.
        let missing = SourceEdit {
            file: "b.tsx".into(),
            ..edit(1, 1, 1, 2, "")
        };
        assert!(edited(&files, &[missing]).is_err());
    }

    #[test]
    fn only_an_edit_that_sets_delete_takes_a_file_out() {
        let files: Files = [
            ("a.tsx".to_string(), b"one\n".to_vec()),
            ("b.tsx".to_string(), b"two\n".to_vec()),
        ]
        .into();
        let delete = |file: &str| SourceEdit {
            file: file.into(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
            text: String::new(),
            create: false,
            delete: true,
        };
        let (out, changed) = edited(&files, &[delete("b.tsx")]).expect("the file is deleted");
        assert!(!out.contains_key("b.tsx") && out.contains_key("a.tsx"));
        assert_eq!(changed, ["b.tsx"]);
        // A file the document lacks, a file another edit touches, and a delete with text.
        assert!(edited(&files, &[delete("c.tsx")]).is_err());
        let touch = SourceEdit {
            text: "x".into(),
            delete: false,
            ..delete("b.tsx")
        };
        assert!(edited(&files, &[delete("b.tsx"), touch]).is_err());
        let worded = SourceEdit {
            text: "x".into(),
            ..delete("b.tsx")
        };
        assert!(edited(&files, &[worded]).is_err());
    }

    #[test]
    fn only_an_edit_that_sets_create_makes_a_file() {
        let files: Files = [("a.tsx".to_string(), b"one\n".to_vec())].into();
        let at_start = |file: &str, create: bool| SourceEdit {
            file: file.into(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
            text: "export const a = 1;\n".into(),
            create,
            delete: false,
        };
        let (out, changed) =
            edited(&files, &[at_start("variables.ts", true)]).expect("the file is created");
        assert_eq!(out["variables.ts"], b"export const a = 1;\n");
        assert_eq!(changed, ["variables.ts"]);
        // The same edit without the marker is a mistyped path and creates nothing.
        let refused = edited(&files, &[at_start("variables.ts", false)]).unwrap_err();
        assert!(refused.to_string().contains("no such file"), "{refused}");
        // The marker does not overwrite a file the document has.
        let refused = edited(&files, &[at_start("a.tsx", true)]).unwrap_err();
        assert!(refused.to_string().contains("already"), "{refused}");
        // A created file has no range but its start, and no other kind of edit follows it.
        let ranged = SourceEdit {
            end_column: 4,
            ..at_start("variables.ts", true)
        };
        assert!(edited(&files, &[ranged]).is_err());
        let after = SourceEdit {
            text: "x".into(),
            ..at_start("variables.ts", false)
        };
        assert!(edited(&files, &[at_start("variables.ts", true), after]).is_err());
        // Two creates of one file put their texts one after the other.
        let (out, _) = edited(
            &files,
            &[
                at_start("variables.ts", true),
                at_start("variables.ts", true),
            ],
        )
        .expect("both create");
        assert_eq!(
            out["variables.ts"],
            b"export const a = 1;\nexport const a = 1;\n"
        );
    }

    #[test]
    fn a_mistake_that_only_moved_does_not_refuse_and_a_new_one_does() {
        let authored = Profiles::default();
        let before = vec![at(Code::PropUnknown, 10, 0)];
        // The same element's mistake, its line moved by the edit.
        assert_eq!(
            refusing(&before, &[at(Code::PropUnknown, 12, 0)], &authored),
            Vec::new()
        );
        // The same mistake on another element is new.
        let other = at(Code::PropUnknown, 12, 1);
        assert_eq!(
            refusing(
                &before,
                &[at(Code::PropUnknown, 10, 0), other.clone()],
                &authored
            ),
            vec![other]
        );
        // A warning refuses nothing; an overflow measured in the faces does, an
        // estimated one does not.
        assert_eq!(
            refusing::<Diagnostic, _>(&[], &[at(Code::LayoutOverlap, 1, 0)], &authored),
            Vec::new()
        );
        let mut measured = at(Code::LayoutOverflow, 1, 0);
        measured.measured = Some(Measured::Faces);
        let mut estimated = measured.clone();
        estimated.measured = Some(Measured::Estimate);
        assert_eq!(
            refusing::<Diagnostic, _>(&[], &[estimated], &authored),
            Vec::new()
        );
        assert_eq!(
            refusing::<Diagnostic, _>(&[], std::slice::from_ref(&measured), &authored),
            vec![measured.clone()]
        );
        // The same overflow in a module the import marker makes imported refuses nothing,
        // and an error there still does.
        let imported = Profiles::new(
            [("pages/a.tsx", "// typecore: imported\nexport default 1;\n")],
            &ProfileRules::default(),
        );
        assert_eq!(
            refusing::<Diagnostic, _>(&[], std::slice::from_ref(&measured), &imported),
            Vec::new()
        );
        // So does one in a module the configuration's rules make imported.
        let by_rule = Profiles::new(
            [("pages/a.tsx", "export default 1;\n")],
            &ProfileRules {
                imported: vec!["pages/*.tsx".into()],
                authored: Vec::new(),
            },
        );
        assert_eq!(
            refusing::<Diagnostic, _>(&[], &[measured], &by_rule),
            Vec::new()
        );
        let error = at(Code::PropUnknown, 1, 0);
        assert_eq!(
            refusing::<Diagnostic, _>(&[], std::slice::from_ref(&error), &imported),
            vec![error]
        );
    }
}
