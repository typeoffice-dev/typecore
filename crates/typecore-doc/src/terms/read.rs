//! The glossary file, `<deck>/.slideglance/glossary.json` (`docs/design/deck-inputs.md`,
//! 「덱 용어집」), read from among the deck's files: `glossary-invalid` at the entry that does
//! not read under `catalog/glossary.schema.json` or whose spellings contradict each other.
//!
//! The file travels among the deck's files as the deck config and the plan do
//! (the product's folder reading keeps it), so every query over the files sees the glossary they were
//! written against. It never reaches the model: the build reads modules and assets by extension
//! only.

use serde::Deserialize;
use serde_json::value::RawValue;
use typecore_registry::glossary::{GlossaryFile, Term};
use typecore_registry::{Code, Diagnostic, Source};

use crate::Files;

/// The file as it is read before its entries are: the entries stay text, so each one is read
/// and placed on its own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entries<'t> {
    #[serde(borrow)]
    terms: Vec<&'t RawValue>,
}

/// A position in the glossary file at `path`.
fn at(path: &str, line: u32, column: u32) -> Source {
    Source {
        file: path.to_string(),
        line,
        column,
        end_line: line,
        end_column: column,
    }
}

/// The line and column, from 1, of byte `offset` of `text`; columns count UTF-16 code units.
fn position(text: &str, offset: usize) -> (u32, u32) {
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let column: usize = before[line_start..]
        .chars()
        .map(char::len_utf16)
        .sum::<usize>()
        + 1;
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
    )
}

fn invalid(path: &str, source: Source, message: String) -> Diagnostic {
    Diagnostic::new(Code::GlossaryInvalid, format!("{path}: {message}")).at(Some(source))
}

/// A tag of a translation: dash-joined subtags of one to eight letters and digits.
fn is_language_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag
            .split('-')
            .all(|s| (1..=8).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// What is wrong with a term that reads under the schema, apart from the other terms.
fn term_problem(term: &Term) -> Option<String> {
    if term.use_.trim().is_empty() {
        return Some("`use` is empty".to_string());
    }
    for avoid in &term.avoid {
        if avoid.trim().is_empty() {
            return Some("`avoid` holds an empty spelling".to_string());
        }
        if avoid == &term.use_ {
            return Some(format!("{avoid:?} is both used and avoided"));
        }
    }
    for (tag, spelling) in &term.translations {
        if !is_language_tag(tag) {
            return Some(format!("{tag:?} in `translations` is not a language tag"));
        }
        if spelling.trim().is_empty() {
            return Some(format!("the translation into {tag:?} is empty"));
        }
    }
    None
}

/// What is wrong with a term against the terms before it: a spelling two terms state
/// differently, so a text could not be held to both.
fn clash(term: &Term, before: &[Term]) -> Option<String> {
    for other in before {
        if other.use_ == term.use_ {
            return Some(format!("{:?} is the `use` of two terms", term.use_));
        }
        if other.avoid.contains(&term.use_) {
            return Some(format!(
                "{:?} is used here and avoided for {:?}",
                term.use_, other.use_
            ));
        }
        if let Some(avoid) = term.avoid.iter().find(|a| **a == other.use_) {
            return Some(format!(
                "{avoid:?} is avoided here and used for {:?}",
                other.use_
            ));
        }
    }
    None
}

/// The glossary file at `path` among `files`: `None` when the deck has none, and a `glossary-invalid`
/// diagnostic at the place of each entry that does not read, or that contradicts the terms
/// before it, otherwise.
pub fn read_glossary(files: &Files, path: &str) -> Result<Option<GlossaryFile>, Vec<Diagnostic>> {
    let Some(bytes) = files.get(path) else {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(bytes);
    let entries: Entries<'_> = match serde_json::from_str(&text) {
        Ok(entries) => entries,
        Err(e) => {
            let line = u32::try_from(e.line()).unwrap_or(1).max(1);
            let column = u32::try_from(e.column()).unwrap_or(1).max(1);
            return Err(vec![invalid(path, at(path, line, column), e.to_string())]);
        }
    };
    let mut terms: Vec<Term> = Vec::new();
    let mut problems = Vec::new();
    for (index, raw) in entries.terms.iter().enumerate() {
        // The entry's own text lies inside `text`, so its offset is the difference of the two
        // addresses.
        let offset = raw.get().as_ptr() as usize - text.as_ptr() as usize;
        let (line, column) = position(&text, offset);
        let place = format!("terms[{index}]");
        match serde_json::from_str::<Term>(raw.get()) {
            Err(e) => {
                let (line, column) = match e.line() {
                    0 | 1 => (line, column + u32::try_from(e.column()).unwrap_or(1) - 1),
                    inner => (
                        line + u32::try_from(inner).unwrap_or(1) - 1,
                        u32::try_from(e.column()).unwrap_or(1),
                    ),
                };
                problems.push(invalid(
                    path,
                    at(path, line, column),
                    format!("{place}: {e}"),
                ));
            }
            Ok(term) => {
                match term_problem(&term).or_else(|| clash(&term, &terms)) {
                    Some(problem) => {
                        problems.push(invalid(
                            path,
                            at(path, line, column),
                            format!("{place}: {problem}"),
                        ));
                    }
                    None => terms.push(term),
                };
            }
        }
    }
    if problems.is_empty() {
        Ok(Some(GlossaryFile { terms }))
    } else {
        Err(problems)
    }
}
