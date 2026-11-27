//! Translation units (`docs/design/deck-inputs.md`, 「변형 파일」): one paragraph's text as a
//! translation reads and writes it, and a translation written back as the paragraph's children.
//!
//! A unit is a JSX element that holds the text of a paragraph: an element written with JSX
//! text, a string literal child or a run child, which is not itself a run. A run is a component
//! a paragraph takes as a child ([`ProductLibrary::paragraph_runs`]). The unit's text writes its
//! runs in source order as `<n>…</n>` (from 1; `<n/>` for one with no children), every other
//! `{...}` child as its expression as written (`{balpyoil}`), and its JSX text with JSX's whitespace
//! rule applied, so the text reads as the paragraph shows it.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::ops::Range;

use super::{ProvenanceKey, ValuePath, children_of, element_steps};
use crate::find::{ChildPart, Literal, Value};
use crate::index::StructureIndex;
#[cfg(doc)]
use crate::library::ProductLibrary;

/// One paragraph's text, a translation unit.
#[derive(Debug, Clone, PartialEq)]
pub struct TextUnit {
    pub key: ProvenanceKey,
    /// The unit's element in the index.
    pub element: usize,
    /// Between its opening and closing tags.
    pub children: Range<usize>,
    /// The text as a translation's `source` writes it.
    pub text: String,
}

/// Whether the element is a run.
fn is_run(index: &StructureIndex, element: usize) -> bool {
    index.elements[element].paragraph_run
}

/// The child element of `parent` whose range is `range`.
fn child_at(index: &StructureIndex, parent: usize, range: &Range<usize>) -> Option<usize> {
    children_of(index, parent)
        .into_iter()
        .find(|&c| index.elements[c].ranges.range == *range)
}

/// Whether a part is text a paragraph shows: JSX text that is not whitespace alone, or a
/// string literal.
fn is_text(part: &ChildPart) -> bool {
    match part {
        ChildPart::Text(t) => match &t.value {
            Literal::String(s) => !clean_jsx_text(s).is_empty(),
            _ => false,
        },
        ChildPart::Expression {
            value: Value::Literal(l),
            ..
        } => matches!(l.value, Literal::String(_)),
        _ => false,
    }
}

/// The elements of `index` that are translation units.
pub(crate) fn unit_elements(index: &StructureIndex) -> BTreeSet<usize> {
    (0..index.elements.len())
        .filter(|&i| is_unit(index, i))
        .collect()
}

fn is_unit(index: &StructureIndex, i: usize) -> bool {
    let e = &index.elements[i];
    if e.ranges.children.is_none() || is_run(index, i) {
        return false;
    }
    e.ranges.parts.iter().any(|p| match p {
        ChildPart::Element(r) => child_at(index, i, r).is_some_and(|c| is_run(index, c)),
        part => is_text(part),
    })
}

/// JSX text as the JSX transform reads it: lines trimmed where they meet a line break, lines
/// left empty dropped, the rest joined by one space. Text with no line break is kept as is.
pub fn clean_jsx_text(raw: &str) -> String {
    let lines: Vec<&str> = raw.split('\n').collect();
    if lines.len() == 1 {
        return raw.to_string();
    }
    let last = lines.len() - 1;
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        let mut l = line.trim_end_matches('\r');
        if i > 0 {
            l = l.trim_start_matches([' ', '\t']);
        }
        if i < last {
            l = l.trim_end_matches([' ', '\t']);
        }
        if l.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(l);
    }
    out
}

/// What one piece of a unit is.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Text(String),
    /// A `{...}` child that is not a string literal, by its expression as written.
    Expression(String),
    /// A run, by its element.
    Run(usize),
}

/// The pieces of a unit, or none when it holds a child element that is not a run.
fn pieces(index: &StructureIndex, source: &str, element: usize) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    for part in &index.elements[element].ranges.parts {
        match part {
            ChildPart::Text(t) => {
                if let Literal::String(s) = &t.value {
                    let text = clean_jsx_text(s);
                    if !text.is_empty() {
                        out.push(Piece::Text(text));
                    }
                }
            }
            ChildPart::Expression {
                value:
                    Value::Literal(crate::find::LiteralRange {
                        value: Literal::String(s),
                        ..
                    }),
                ..
            } => out.push(Piece::Text(s.clone())),
            ChildPart::Expression { value, .. } => {
                out.push(Piece::Expression(source[value.range()].trim().to_string()));
            }
            ChildPart::Element(r) => {
                let c = child_at(index, element, r)?;
                if !is_run(index, c) {
                    return None;
                }
                out.push(Piece::Run(c));
            }
        }
    }
    Some(out)
}

/// The text of a run's children; none for a run holding an element.
fn run_text(index: &StructureIndex, source: &str, run: usize) -> Option<String> {
    let mut out = String::new();
    for part in &index.elements[run].ranges.parts {
        match part {
            ChildPart::Text(t) => {
                if let Literal::String(s) = &t.value {
                    out.push_str(&clean_jsx_text(s));
                }
            }
            ChildPart::Expression {
                value:
                    Value::Literal(crate::find::LiteralRange {
                        value: Literal::String(s),
                        ..
                    }),
                ..
            } => out.push_str(s),
            ChildPart::Expression { value, .. } => {
                out.push('{');
                out.push_str(source[value.range()].trim());
                out.push('}');
            }
            ChildPart::Element(_) => return None,
        }
    }
    Some(out)
}

/// Every translation unit of the module at document path `module`, whose source is `source` and
/// whose index is `index`, in source order. A paragraph holding a child element that is not a
/// run, or a run holding an element, has no text a translation can write back and is left out.
pub fn text_units(module: &str, index: &StructureIndex, source: &str) -> Vec<TextUnit> {
    let mut out = Vec::new();
    for i in 0..index.elements.len() {
        if !is_unit(index, i) {
            continue;
        }
        let Some(text) = unit_text(index, source, i) else {
            continue;
        };
        let Some((declaration, steps)) = element_steps(index, i) else {
            continue;
        };
        let Some(children) = index.elements[i].ranges.children.clone() else {
            continue;
        };
        out.push(TextUnit {
            key: ProvenanceKey {
                module: module.to_string(),
                declaration,
                steps,
                value: ValuePath::Text,
            },
            element: i,
            children,
            text,
        });
    }
    out
}

fn unit_text(index: &StructureIndex, source: &str, element: usize) -> Option<String> {
    let mut out = String::new();
    let mut n = 0;
    for piece in pieces(index, source, element)? {
        match piece {
            Piece::Text(t) => out.push_str(&t),
            Piece::Expression(e) => {
                out.push('{');
                out.push_str(&e);
                out.push('}');
            }
            Piece::Run(r) => {
                n += 1;
                if index.elements[r].ranges.children.is_none() {
                    out.push_str(&format!("<{n}/>"));
                } else {
                    out.push_str(&format!("<{n}>{}</{n}>", run_text(index, source, r)?));
                }
            }
        }
    }
    Some(out)
}

/// One piece of a translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslationPart {
    Text(String),
    /// `{expression}`, by the expression as written.
    Expression(String),
    /// `<n>…</n>`, or `<n/>` with no content.
    Run {
        n: usize,
        content: Option<String>,
    },
}

/// Why a translation does not fit its unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationError(pub String);

impl fmt::Display for TranslationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for TranslationError {}

/// A translation's text read into its pieces: `<n>…</n>` and `<n/>` runs (`n` a number),
/// `{...}` expressions with their braces balanced, and text between them. A `<` that starts
/// no run marker is text.
pub fn parse_translation(text: &str) -> Result<Vec<TranslationPart>, TranslationError> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    let flush = |plain: &mut String, out: &mut Vec<TranslationPart>| {
        if !plain.is_empty() {
            out.push(TranslationPart::Text(std::mem::take(plain)));
        }
    };
    while let Some(c) = rest.chars().next() {
        if c == '{' {
            let mut depth = 0usize;
            let mut end = None;
            for (i, ch) in rest.char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let end = end.ok_or_else(|| {
                TranslationError(format!("an unclosed `{{` in the translation {text:?}"))
            })?;
            flush(&mut plain, &mut out);
            out.push(TranslationPart::Expression(rest[1..end].trim().to_string()));
            rest = &rest[end + 1..];
            continue;
        }
        if c == '<'
            && let Some((n, closed, after)) = marker(rest)
            && !closed.is_close()
        {
            flush(&mut plain, &mut out);
            match closed {
                Marker::SelfClosing => {
                    out.push(TranslationPart::Run { n, content: None });
                    rest = after;
                }
                _ => {
                    let close = format!("</{n}>");
                    let end = after.find(&close).ok_or_else(|| {
                        TranslationError(format!(
                            "the run <{n}> has no </{n}> in the translation {text:?}"
                        ))
                    })?;
                    let content = &after[..end];
                    if marker_in(content) {
                        return Err(TranslationError(format!(
                            "the run <{n}> holds another run in the translation {text:?}"
                        )));
                    }
                    out.push(TranslationPart::Run {
                        n,
                        content: Some(content.to_string()),
                    });
                    rest = &after[end + close.len()..];
                }
            }
            continue;
        }
        if c == '<'
            && let Some((n, Marker::Close, _)) = marker(rest)
        {
            return Err(TranslationError(format!(
                "</{n}> closes no run in the translation {text:?}"
            )));
        }
        plain.push(c);
        rest = &rest[c.len_utf8()..];
    }
    flush(&mut plain, &mut out);
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Open,
    Close,
    SelfClosing,
}

impl Marker {
    fn is_close(self) -> bool {
        self == Marker::Close
    }
}

/// The run marker `text` starts with: its number, its kind and the text after it.
fn marker(text: &str) -> Option<(usize, Marker, &str)> {
    let body = text.strip_prefix('<')?;
    let (close, body) = match body.strip_prefix('/') {
        Some(b) => (true, b),
        None => (false, body),
    };
    let digits = body.len() - body.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    let n: usize = body[..digits].parse().ok()?;
    let after = &body[digits..];
    if let Some(rest) = after.strip_prefix("/>") {
        return (!close).then_some((n, Marker::SelfClosing, rest));
    }
    let rest = after.strip_prefix('>')?;
    Some((n, if close { Marker::Close } else { Marker::Open }, rest))
}

fn marker_in(text: &str) -> bool {
    text.char_indices()
        .any(|(i, c)| c == '<' && marker(&text[i..]).is_some())
}

/// A translation written back: the text that replaces the unit's children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translated {
    pub children: String,
    /// `(offset in children, source offset)` of each run's start and end: the runs are the
    /// source's elements, written again.
    pub anchors: Vec<(usize, usize)>,
    /// Whether the children name `run_tag`, the run component the plain text was wrapped in,
    /// which the module then imports.
    pub wraps: bool,
}

/// The children of `unit` written as `translation` says, or why it does not fit the unit: the
/// translation must hold every run marker of the unit once and the unit's expressions as many
/// times each. With `lang`, a run that writes no `lang` prop takes it, and where the unit's
/// component takes a run, its plain text is wrapped in `run_tag` (a binding of a run
/// component) with it.
pub fn translate_unit(
    index: &StructureIndex,
    source: &str,
    unit: &TextUnit,
    translation: &str,
    lang: Option<&str>,
    run_tag: &str,
) -> Result<Translated, TranslationError> {
    let pieces = pieces(index, source, unit.element)
        .ok_or_else(|| TranslationError(format!("{} holds a child that is not a run", unit.key)))?;
    let run_elements: Vec<usize> = pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Run(r) => Some(*r),
            _ => None,
        })
        .collect();
    let mut expressions: Vec<String> = Vec::new();
    for piece in &pieces {
        match piece {
            Piece::Expression(e) => expressions.push(e.clone()),
            Piece::Run(r) => {
                for part in &index.elements[*r].ranges.parts {
                    if let ChildPart::Expression { value, .. } = part
                        && !matches!(
                            value,
                            Value::Literal(crate::find::LiteralRange {
                                value: Literal::String(_),
                                ..
                            })
                        )
                    {
                        expressions.push(source[value.range()].trim().to_string());
                    }
                }
            }
            Piece::Text(_) => {}
        }
    }
    let parts = parse_translation(translation)?;
    let mut seen = vec![false; run_elements.len()];
    let mut written: Vec<String> = Vec::new();
    for part in &parts {
        match part {
            TranslationPart::Run { n, .. } => {
                let slot = n
                    .checked_sub(1)
                    .and_then(|i| seen.get_mut(i))
                    .ok_or_else(|| {
                        TranslationError(format!(
                            "the translation names run <{n}>, and the source has {} runs",
                            run_elements.len()
                        ))
                    })?;
                if *slot {
                    return Err(TranslationError(format!(
                        "the translation names run <{n}> twice"
                    )));
                }
                *slot = true;
            }
            TranslationPart::Expression(e) => written.push(e.clone()),
            TranslationPart::Text(_) => {}
        }
        if let TranslationPart::Run {
            content: Some(content),
            ..
        } = part
        {
            written.extend(expressions_in(content));
        }
    }
    if let Some(i) = seen.iter().position(|s| !s) {
        return Err(TranslationError(format!(
            "the translation leaves out run <{}>",
            i + 1
        )));
    }
    expressions.sort();
    written.sort();
    if expressions != written {
        return Err(TranslationError(format!(
            "the translation writes the expressions {written:?}, and the source {expressions:?}"
        )));
    }
    let wrap_text = lang.is_some() && index.elements[unit.element].takes_runs;
    let lang_attribute = |run: usize| -> String {
        match lang {
            Some(l) if index.elements[run].ranges.attribute("lang").is_none() => {
                format!(" lang={}", jsx_attribute_string(l))
            }
            _ => String::new(),
        }
    };
    let mut out = String::new();
    let mut wraps = false;
    let mut anchors = Vec::new();
    for part in &parts {
        match part {
            TranslationPart::Text(t) if wrap_text => {
                wraps = true;
                out.push_str(&format!(
                    "<{run_tag} lang={}>{}</{run_tag}>",
                    jsx_attribute_string(lang.unwrap_or_default()),
                    text_expression(t)
                ));
            }
            TranslationPart::Text(t) => out.push_str(&text_expression(t)),
            TranslationPart::Expression(e) => {
                out.push('{');
                out.push_str(e);
                out.push('}');
            }
            TranslationPart::Run { n, content } => {
                let run = &index.elements[run_elements[n - 1]].ranges;
                let opening_end = match &run.children {
                    Some(c) => c.start,
                    None => run.range.end,
                };
                let name_end = run.name_range.end;
                let opening = format!(
                    "{}{}{}",
                    &source[run.range.start..name_end],
                    lang_attribute(run_elements[n - 1]),
                    &source[name_end..opening_end]
                );
                anchors.push((out.len(), run.range.start));
                match (&run.children, content) {
                    (Some(c), Some(text)) => {
                        out.push_str(&opening);
                        out.push_str(&run_children(text));
                        out.push_str(&source[c.end..run.range.end]);
                    }
                    (Some(c), None) => {
                        out.push_str(&opening);
                        out.push_str(&source[c.end..run.range.end]);
                    }
                    (None, Some(text)) if !text.is_empty() => {
                        return Err(TranslationError(format!(
                            "run <{n}> holds no text in the source, and {text:?} in the translation"
                        )));
                    }
                    (None, _) => out.push_str(&opening),
                }
                anchors.push((out.len(), run.range.end));
            }
        }
    }
    Ok(Translated {
        children: out,
        anchors,
        wraps,
    })
}

/// The `{...}` expressions of a run's translated text, as written.
fn expressions_in(text: &str) -> Vec<String> {
    split_expressions(text)
        .into_iter()
        .filter(|(is_expression, _)| *is_expression)
        .map(|(_, piece)| piece[1..piece.len() - 1].trim().to_string())
        .collect()
}

/// A run's translated text split into its text and its `{...}` expressions, braces kept.
fn split_expressions(text: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        if open > 0 {
            out.push((false, &rest[..open]));
        }
        let mut depth = 0usize;
        let mut end = rest.len();
        for (i, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push((
            end > open + 1 && rest[..end].ends_with('}'),
            &rest[open..end],
        ));
        rest = &rest[end..];
    }
    if !rest.is_empty() {
        out.push((false, rest));
    }
    out
}

/// A run's translated text as JSX children: its `{expression}`s as written, its text as string
/// expressions.
fn run_children(text: &str) -> String {
    split_expressions(text)
        .into_iter()
        .map(|(is_expression, piece)| {
            if is_expression {
                piece.to_string()
            } else {
                text_expression(piece)
            }
        })
        .collect()
}

/// Text written as a JSX child that holds it exactly: a string literal in braces, which JSX
/// reads with no whitespace rule and no entities.
fn text_expression(text: &str) -> String {
    format!("{{{}}}", json_string(text))
}

/// A JSX attribute value holding `text`: a string literal in braces.
fn jsx_attribute_string(text: &str) -> String {
    format!("{{{}}}", json_string(text))
}

fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}
