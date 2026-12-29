//! Source edits stated by what they do to the document's code rather than by range: put an
//! element at a place among a parent's children or move it there, add, remove and reorder
//! the elements of an array literal, put in and take out the entries of an object literal,
//! rename a binding with its uses, make a function component of selected JSX, and give the
//! document a document variable; and the same of a JSON file kept beside the sources
//! ([`JsonText`]).
//!
//! Every operation answers [`Patch`]es: byte ranges of the files as they are and the text
//! that replaces each. A patch covers only what the operation changes, so the formatting
//! and comments outside it are kept; text an operation writes on lines of its own takes the
//! indentation of the lines it joins.

mod arrays;
mod children;
mod component;
mod imports;
mod items;
mod json;
mod key;
mod names;
mod objects;
mod rename;
mod variable;
mod written;

use std::error::Error;
use std::fmt::{self, Write};
use std::ops::Range;

use oxc::allocator::Allocator;
use oxc::ast::ast::Program;
use oxc::parser::Parser;
use oxc::semantic::{Semantic, SemanticBuilder};
use oxc::span::SourceType;
use oxc::syntax::identifier::is_identifier_name;

use typecore_registry::Prop;

use crate::syntax;
use crate::work::parsing;

pub use arrays::{
    array_add, array_items, array_move, array_remove, array_remove_all, array_reorder,
};
pub use children::{insert_child, is_child, move_element, move_written, written_children};
pub use component::{Checked, DesignParam, DesignParts, design_parts, make_component};
pub use imports::{import_component, import_component_of, import_name, relative_specifier};
pub use items::{ListItem, items_written};
pub use json::{JsonStep, JsonText, json_path};
pub use key::{ElementKey, ensure_element_key};
pub use names::{OuterNames, bound_around, outer_names};
pub use objects::{ObjectEntry, object_entries, object_put, object_remove};
pub use oxc::syntax::identifier::{is_identifier_part, is_identifier_start};
pub use rename::{
    Occurrence, OccurrenceKind, exported_at, exports, imported_specifiers, references,
    references_among, rename,
};
pub use variable::{
    NewVariable, Place, Use, VARIABLES, Variable, VariableChange, VariableKind, VariableMeta,
    equal_words, format_date, import_variable, read_date, remove_variable, set_variable,
    use_variable, variable_places, variable_problems, variable_uses, variables, variables_read,
};
pub use written::{WrittenEntry, WrittenItem, WrittenValue, written_value};

/// A change to one file: `range` of its text as it is becomes `text`, or, for a patch that
/// creates the file, the file does not exist yet and `text` is all of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    /// The document path of the file.
    pub file: String,
    pub range: Range<usize>,
    pub text: String,
    /// Whether the patch creates `file`; the range is `0..0`.
    pub create: bool,
}

impl Patch {
    pub fn new(file: &str, range: Range<usize>, text: impl Into<String>) -> Self {
        Patch {
            file: file.to_string(),
            range,
            text: text.into(),
            create: false,
        }
    }

    /// A patch that creates `file` holding `text`.
    pub fn create(file: &str, text: impl Into<String>) -> Self {
        Patch {
            create: true,
            ..Patch::new(file, 0..0, text)
        }
    }

    /// A patch that puts `text` at `at`.
    pub fn insert(file: &str, at: usize, text: impl Into<String>) -> Self {
        Patch::new(file, at..at, text)
    }
}

/// Why an operation cannot be applied to the sources as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditError(pub String);

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for EditError {}

/// An edit refused with `message`.
pub fn fail<T>(message: impl Into<String>) -> Result<T, EditError> {
    Err(EditError(message.into()))
}

/// Runs `f` over `source` parsed with its semantic, or answers why it does not parse.
pub fn parsed<R>(
    path: &str,
    source: &str,
    f: impl for<'a> FnOnce(&'a Program<'a>, &Semantic<'a>) -> R,
) -> Result<R, EditError> {
    let source_type = SourceType::from_path(path).map_err(|e| EditError(format!("{path}: {e}")))?;
    parsing(source);
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    let errors = syntax(path, source, &parsed.diagnostics);
    if let Some(first) = errors.first() {
        return fail(first.to_string());
    }
    let program = allocator.alloc(parsed.program);
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    Ok(f(program, &semantic))
}

/// The whitespace a line starts with, for the line that holds byte `at`.
pub fn indentation(source: &str, at: usize) -> &str {
    let start = line_start(source, at);
    let line = &source[start..];
    let end = line
        .find(|c: char| c != ' ' && c != '\t')
        .unwrap_or(line.len());
    &line[..end]
}

/// The byte where the line holding `at` starts.
pub(crate) fn line_start(source: &str, at: usize) -> usize {
    source[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// Whether only whitespace stands before `at` on its line.
pub(crate) fn starts_line(source: &str, at: usize) -> bool {
    source[line_start(source, at)..at]
        .chars()
        .all(|c| c == ' ' || c == '\t')
}

/// The range a construct written on lines of its own takes with those lines: from the start
/// of its first line to after the line break that ends its last. A construct sharing a line
/// with other text takes only its own range.
pub fn whole_lines(source: &str, range: &Range<usize>) -> Range<usize> {
    let after = &source[range.end..];
    let rest = after.find('\n').map(|i| &after[..i]);
    match rest {
        Some(rest) if starts_line(source, range.start) && rest.trim().is_empty() => {
            line_start(source, range.start)..range.end + rest.len() + 1
        }
        _ => range.clone(),
    }
}

/// `text` written at an indentation of its own: the lines after its first have the
/// indentation they share taken off, and then `indent` put before them.
pub fn reindent(text: &str, indent: &str) -> String {
    let mut lines = text.split('\n');
    let first = lines.next().unwrap_or("");
    let rest: Vec<&str> = lines.collect();
    let shared = rest
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start_matches([' ', '\t']).len())
        .min()
        .unwrap_or(0);
    let mut out = first.to_string();
    for line in rest {
        out.push('\n');
        if !line.trim().is_empty() {
            out.push_str(indent);
            out.push_str(&line[shared.min(line.len())..]);
        }
    }
    out
}

/// `text` as it stands at `at` of `source`, its lines after the first shifted left by the
/// indentation of the line it starts on, so [`reindent`] can put it anywhere.
pub fn lifted(source: &str, range: &Range<usize>) -> String {
    let base = indentation(source, range.start).len();
    let text = &source[range.clone()];
    let mut lines = text.split('\n');
    let mut out = lines.next().unwrap_or("").to_string();
    for line in lines {
        out.push('\n');
        let strip = line
            .len()
            .min(base)
            .min(line.len() - line.trim_start_matches([' ', '\t']).len());
        out.push_str(&line[strip..]);
    }
    out
}

/// The indentation one level deeper than `indent`, in the unit `source` indents with.
pub(crate) fn deeper(source: &str, indent: &str) -> String {
    let unit = if source.lines().any(|l| l.starts_with('\t')) {
        "\t"
    } else {
        "  "
    };
    format!("{indent}{unit}")
}

/// Whether `name` can name a thing of a module: an identifier, by the characters the language
/// takes for one ([`is_identifier_start`], [`is_identifier_part`]), that is none of its words.
pub fn is_identifier(name: &str) -> bool {
    is_identifier_name(name) && !RESERVED.contains(&name)
}

/// Whether `name` can be written as the name of a JSX attribute, by the grammar of the JSX
/// specification: identifiers with hyphens after their first letter, one with a namespace
/// before a colon. A word JavaScript reserves is one, and a letter outside ASCII is a letter.
/// A character written as an escape is a way to write a name and no name, so it is refused.
pub fn is_attribute_name(name: &str) -> bool {
    let is_jsx_identifier = |name: &str| {
        let mut chars = name.chars();
        chars.next().is_some_and(is_identifier_start)
            && chars.all(|c| c == '-' || is_identifier_part(c))
    };
    match name.split_once(':') {
        Some((namespace, name)) => is_jsx_identifier(namespace) && is_jsx_identifier(name),
        None => is_jsx_identifier(name),
    }
}

/// Whether `name` can be written as the tag of a component: an identifier that starts with a
/// capital letter, since the JSX runtime takes any other for an element of its own.
pub fn is_component_name(name: &str) -> bool {
    is_identifier(name) && name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// The words of the language, and the two names a module binds nothing to.
const RESERVED: &[&str] = &[
    "arguments",
    "eval",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "let",
    "static",
    "implements",
    "interface",
    "package",
    "private",
    "protected",
    "public",
    "await",
];

/// A JavaScript string literal of `s`.
pub fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A number as JavaScript reads it back.
pub fn js_number(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 9.0e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

/// Whether `value` is a double-quoted string a JSX attribute can hold as it is (no escape
/// and no line break, which a JSX attribute string does not read as JavaScript does).
pub fn is_plain_string(value: &str) -> bool {
    value.len() >= 2
        && value.starts_with('"')
        && value.ends_with('"')
        && !value[1..value.len() - 1].contains(['"', '\\', '\n', '&', '{', '}', '<', '>'])
}

/// The attribute that gives `prop` the TSX expression `value`: `prop="text"` for a plain
/// string, `prop={value}` else.
pub fn jsx_attribute(prop: &str, value: &str) -> String {
    if is_plain_string(value) {
        format!("{prop}={value}")
    } else {
        format!("{prop}={{{value}}}")
    }
}

/// The text that replaces a value written at `range`: inside a JSX attribute written as a
/// bare string (`prop="x"`), a value that is not a plain string goes in braces.
pub fn value_text(source: &str, range: &Range<usize>, value: &str) -> String {
    let bare = source[..range.start].ends_with('=');
    if bare && !is_plain_string(value) {
        format!("{{{value}}}")
    } else {
        value.to_string()
    }
}

/// What replaces the literal written at `range` with the TSX expression `value`, and the range
/// it replaces: a JSX text (text between tags, no quote around it) keeps the whitespace around
/// it and takes a plain string's text, or the expression in braces; any other literal is
/// replaced as a value is ([`value_text`]).
pub fn literal_text(source: &str, range: &Range<usize>, value: &str) -> (Range<usize>, String) {
    let raw = &source[range.clone()];
    let quoted = raw.trim_start().starts_with(['"', '\'', '`']);
    let before = source[..range.start].trim_end();
    if !quoted && (before.ends_with('>') || before.ends_with('}')) {
        let start = range.start + (raw.len() - raw.trim_start().len());
        let end = range.end - (raw.len() - raw.trim_end().len());
        let text = if is_plain_string(value) {
            value[1..value.len() - 1].to_string()
        } else {
            format!("{{{value}}}")
        };
        return (start..end, text);
    }
    (range.clone(), value_text(source, range, value))
}

/// A literal as code: a string as a JavaScript string literal, a number as JavaScript reads
/// it back.
pub fn code_of(literal: &crate::Literal) -> String {
    match literal {
        crate::Literal::String(s) => js_string(s),
        crate::Literal::Number(n) => js_number(*n),
        crate::Literal::Bool(b) => b.to_string(),
        crate::Literal::Null => "null".into(),
    }
}

/// `value` as a TypeScript expression: an object's entries in the order of their keys, a key
/// quoted where it is no identifier. `named` answers the name a value is written by instead of
/// itself, a constant the module holds it in.
pub fn value_code(value: &Prop, named: &dyn Fn(&Prop) -> Option<String>) -> String {
    let mut out = String::new();
    write_value(value, named, &mut out);
    out
}

fn write_value(value: &Prop, named: &dyn Fn(&Prop) -> Option<String>, out: &mut String) {
    if let Some(name) = named(value) {
        out.push_str(&name);
        return;
    }
    match value {
        Prop::Null => out.push_str("null"),
        Prop::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Prop::Number(n) => out.push_str(&js_number(*n)),
        Prop::String(s) => out.push_str(&js_string(s)),
        Prop::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(item, named, out);
            }
            out.push(']');
        }
        Prop::Object(o) if o.is_empty() => out.push_str("{}"),
        Prop::Object(o) => {
            out.push_str("{ ");
            for (i, (key, value)) in o.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&key_code(key));
                out.push_str(": ");
                write_value(value, named, out);
            }
            out.push_str(" }");
        }
    }
}

/// An object key as code: as it is where it is an ASCII identifier, else as a string.
pub fn key_code(key: &str) -> String {
    let mut chars = key.chars();
    let name = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    match name {
        true => key.to_string(),
        false => js_string(key),
    }
}

#[cfg(test)]
pub(crate) mod support {
    use super::Patch;

    /// `source` with `patches` (all of one file) applied.
    pub(crate) fn apply(source: &str, patches: &[Patch]) -> String {
        let mut sorted: Vec<&Patch> = patches.iter().collect();
        sorted.sort_by_key(|p| (p.range.start, p.range.end));
        for w in sorted.windows(2) {
            assert!(w[1].range.start >= w[0].range.end, "patches overlap: {w:?}");
        }
        let mut out = source.to_string();
        for p in sorted.into_iter().rev() {
            out.replace_range(p.range.clone(), &p.text);
        }
        out
    }

    /// The text of `file` with the patches of that file applied.
    pub(crate) fn apply_to(file: &str, source: &str, patches: &[Patch]) -> String {
        let own: Vec<Patch> = patches.iter().filter(|p| p.file == file).cloned().collect();
        apply(source, &own)
    }
}

#[cfg(test)]
mod tests {
    use typecore_registry::node::object;

    use super::*;

    #[test]
    fn reindent_moves_a_block_to_another_indentation() {
        assert_eq!(
            reindent("<A>\n    <B />\n  </A>", "      "),
            "<A>\n        <B />\n      </A>"
        );
        assert_eq!(reindent("<A />", "  "), "<A />");
        let source = "x\n    <A>\n      <B />\n    </A>\n";
        let start = source.find("<A>").unwrap();
        let end = source.find("</A>").unwrap() + 4;
        assert_eq!(lifted(source, &(start..end)), "<A>\n  <B />\n</A>");
        assert_eq!(whole_lines(source, &(start..end)), 2..source.len());
    }

    #[test]
    fn a_value_is_written_as_the_code_that_gives_it() {
        let value = object([
            ("b-c", Prop::List(vec![Prop::Null, Prop::Bool(true)])),
            ("a", object([])),
            ("size", Prop::Number(1.5)),
            ("text", Prop::String("a \"b\"".into())),
        ]);
        assert_eq!(
            value_code(&value, &|_| None),
            r#"{ a: {}, "b-c": [null, true], size: 1.5, text: "a \"b\"" }"#
        );
        // A value a constant of the module holds is the constant's name.
        let named = |v: &Prop| (*v == Prop::Number(1.5)).then(|| "styles.size".to_string());
        assert_eq!(
            value_code(&object([("size", Prop::Number(1.5))]), &named),
            "{ size: styles.size }"
        );
    }

    #[test]
    fn an_attribute_is_named_by_the_grammar_of_jsx() {
        for name in [
            "size",
            "data-page",
            "a-",
            "class",
            "xlink:href",
            "제목",
            "größe",
            "$_1",
        ] {
            assert!(is_attribute_name(name), "{name}");
        }
        for name in [
            "",
            " size",
            "size ",
            "1x",
            "-a",
            "a:",
            ":a",
            "a:b:c",
            "a.b",
            "a\u{2028}b",
            "x½",
            "a={alert()} b",
            "a/",
            "a>",
            "\\u0061",
            "a\"",
            "a\nb",
        ] {
            assert!(!is_attribute_name(name), "{name:?}");
        }
    }

    #[test]
    fn a_component_is_named_by_an_identifier_with_a_capital() {
        for name in ["Badge", "KPI_2", "T제목"] {
            assert!(is_component_name(name), "{name}");
        }
        for name in [
            "",
            "badge",
            "Badge.Item",
            "Badge-2",
            "Badge {...evil}",
            "Badge><X",
            "제목",
        ] {
            assert!(!is_component_name(name), "{name:?}");
        }
    }

    #[test]
    fn identifiers_exclude_reserved_words() {
        assert!(is_identifier("brand"));
        assert!(is_identifier("_x1"));
        assert!(!is_identifier("1x"));
        assert!(!is_identifier("class"));
        assert!(!is_identifier("eval"));
        assert!(!is_identifier("a-b"));
        assert!(!is_identifier(""));
    }

    #[test]
    fn an_identifier_holds_what_the_parser_takes_for_one() {
        // A vowel sign and a virama belong to the letters they are written on.
        for name in ["売上", "실적", "हिन्दी", "caf\u{e9}2", "Ⅷ", "x٣"] {
            assert!(is_identifier(name), "{name}");
            let module = format!("const {name} = 1;");
            assert!(parsed("x.tsx", &module, |_, _| ()).is_ok(), "{name}");
        }
        // A digit in a circle or above the line is a number and no part of a name.
        for name in ["売上①", "x²", "a½", "①", "٣x", "a b", "a\u{2028}b"] {
            assert!(!is_identifier(name), "{name}");
        }
    }
}
