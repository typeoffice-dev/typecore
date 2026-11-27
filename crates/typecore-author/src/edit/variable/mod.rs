//! Document variables (`docs/design/agent-authoring.md`, 「문서 변수」): the `export const`s
//! of the module the document config's `variables` names, each initialised with a string or
//! number literal and described by an `@variable` comment, and literals pointed at one.

use std::collections::BTreeMap;
use std::ops::Range;

use oxc::ast::ast::{
    BindingPattern, Declaration, Expression, ImportDeclarationSpecifier, Statement, UnaryOperator,
};
use oxc::span::GetSpan;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_registry::{Code, Diagnostic, Source};

use super::{
    EditError, Patch, fail, import_name, is_identifier, js_string, parsed, relative_specifier,
};
use crate::find::Literal;
use crate::index::resolve_import;
use crate::position;
use crate::provenance::Form;

/// The variables module the first variable creates when the document config names none.
pub const VARIABLES: &str = "variables.ts";

/// What a variable holds, as the editor offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum VariableKind {
    Text,
    Date,
    Number,
}

/// What a variable's `@variable` comment states: its display name, its kind, and for a date
/// its display format and the date it writes in that format (`yyyy-mm-dd`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VariableMeta {
    pub label: String,
    pub kind: VariableKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

/// One variable of the variables module.
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    pub name: String,
    /// What its comment states; none for a variable without one or one that does not read.
    pub meta: Option<VariableMeta>,
    pub value: Literal,
    /// The literal as written.
    pub range: Range<usize>,
    /// Where its name is bound.
    pub binding: Range<usize>,
    /// Its `@variable` comment.
    pub comment: Option<Range<usize>>,
}

/// A literal to point at a variable: where it is written and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub file: String,
    pub range: Range<usize>,
    pub form: Form,
}

/// A string or number literal (a number may carry a leading `-`): what a variable holds.
fn literal_of(e: &Expression<'_>) -> Option<Literal> {
    match e {
        Expression::StringLiteral(s) => Some(Literal::String(s.value.to_string())),
        Expression::NumericLiteral(n) => Some(Literal::Number(n.value)),
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::UnaryNegation => {
            match &u.argument {
                Expression::NumericLiteral(n) => Some(Literal::Number(-n.value)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The JSON an `@variable` comment holds.
fn meta_of(comment: &str) -> Option<VariableMeta> {
    let at = comment.find("@variable")? + "@variable".len();
    let body = comment[at..].trim_end_matches("*/");
    let json: String = body
        .lines()
        .map(|l| l.trim().trim_start_matches('*').trim())
        .collect::<Vec<_>>()
        .join(" ");
    serde_json::from_str(json.trim()).ok()
}

/// What one top-level statement of a variables module is: its variables, or why it is not one.
enum Read {
    Variables(Vec<Variable>),
    Invalid(Range<usize>, String),
}

fn read(path: &str, source: &str) -> Result<Vec<Read>, EditError> {
    parsed(path, source, |program, _| {
        program
            .body
            .iter()
            .map(|statement| {
                let span = statement.span();
                let range = span.start as usize..span.end as usize;
                let Statement::ExportDeclaration(e) = statement else {
                    return Read::Invalid(
                        range,
                        "a variables module holds only `export const` declarations".into(),
                    );
                };
                let Declaration::VariableDeclaration(list) = &e.declaration else {
                    return Read::Invalid(
                        range,
                        "a variables module holds only `export const` declarations".into(),
                    );
                };
                if !list.kind.is_const() {
                    return Read::Invalid(range, "a document variable is a `const`".into());
                }
                let comment = program
                    .comments
                    .iter()
                    .filter(|c| c.attached_to == span.start)
                    .map(|c| c.span.start as usize..c.span.end as usize)
                    .rfind(|r| source[r.clone()].contains("@variable"));
                let mut found = Vec::new();
                for d in &list.declarations {
                    let BindingPattern::BindingIdentifier(id) = &d.id else {
                        return Read::Invalid(range, "a document variable is one name".into());
                    };
                    let Some(init) = d.init.as_ref() else {
                        return Read::Invalid(range, format!("`{}` has no value", id.name));
                    };
                    let Some(value) = literal_of(init.get_inner_expression()) else {
                        let s = init.span();
                        return Read::Invalid(
                            s.start as usize..s.end as usize,
                            format!("`{}` is not a string or number literal", id.name),
                        );
                    };
                    let s = init.get_inner_expression().span();
                    found.push(Variable {
                        name: id.name.to_string(),
                        meta: comment.as_ref().and_then(|c| meta_of(&source[c.clone()])),
                        value,
                        range: s.start as usize..s.end as usize,
                        binding: id.span.start as usize..id.span.end as usize,
                        comment: comment.clone(),
                    });
                }
                Read::Variables(found)
            })
            .collect()
    })
}

/// The variables of the variables module `path` (`source`), or why it is not one.
pub fn variables(path: &str, source: &str) -> Result<Vec<Variable>, EditError> {
    let mut out = Vec::new();
    for r in read(path, source)? {
        match r {
            Read::Variables(v) => out.extend(v),
            Read::Invalid(range, message) => {
                let (line, column) = position(source, range.start);
                return fail(format!("{path}:{line}:{column}: {message}"));
            }
        }
    }
    Ok(out)
}

/// The `value-invalid` diagnostics of the variables module `path` (`source`): every
/// statement that is not an `export const` of string or number literals, at its place. A
/// module that does not parse answers its `syntax` diagnostics.
pub fn variable_problems(path: &str, source: &str) -> Vec<Diagnostic> {
    let read = match read(path, source) {
        Ok(read) => read,
        Err(e) => {
            return vec![Diagnostic::new(Code::Syntax, e.0).at(Some(Source {
                file: path.to_string(),
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
            }))];
        }
    };
    read.into_iter()
        .filter_map(|r| match r {
            Read::Invalid(range, message) => {
                let (line, column) = position(source, range.start);
                let (end_line, end_column) = position(source, range.end);
                Some(
                    Diagnostic::new(Code::ValueInvalid, message).at(Some(Source {
                        file: path.to_string(),
                        line,
                        column,
                        end_line,
                        end_column,
                    })),
                )
            }
            Read::Variables(_) => None,
        })
        .collect()
}

/// How many places read each variable of `variables_module` among `modules`: the resolved
/// references of the local name each import of the module binds. A module is parsed only
/// when its text names the variables module's file stem, so a module that cannot import it
/// costs a substring search.
pub fn variable_uses(modules: &[(&str, &str)], variables_module: &str) -> BTreeMap<String, usize> {
    let stem = variables_module
        .rsplit('/')
        .next()
        .and_then(|f| f.split('.').next())
        .unwrap_or(variables_module);
    let exists = |c: &str| modules.iter().any(|(p, _)| *p == c);
    let mut out = BTreeMap::new();
    for (path, text) in modules {
        if *path == variables_module || !text.contains(stem) {
            continue;
        }
        let counted = parsed(path, text, |program, semantic| {
            let scoping = semantic.scoping();
            let mut found = Vec::new();
            for statement in &program.body {
                let Statement::ImportDeclaration(i) = statement else {
                    continue;
                };
                if resolve_import(path, &i.source.value, exists).as_deref()
                    != Some(variables_module)
                {
                    continue;
                }
                for s in i.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportSpecifier(s) = s
                        && let Some(symbol) = s.local.symbol_id.get()
                    {
                        found.push((
                            s.imported.name().to_string(),
                            scoping.get_resolved_reference_ids(symbol).len(),
                        ));
                    }
                }
            }
            found
        });
        for (name, n) in counted.unwrap_or_default() {
            *out.entry(name).or_insert(0) += n;
        }
    }
    out
}

/// `date` (`yyyy-mm-dd`) written in `format`: `yyyy` and `yy` the year, `MM` and `M` the
/// month, `dd` and `d` the day, two-letter forms padded with a zero; other text as written.
pub fn format_date(date: &str, format: &str) -> Result<String, EditError> {
    let parts: Vec<&str> = date.split('-').collect();
    let [y, m, d] = parts.as_slice() else {
        return fail(format!("`{date}` is not a date written yyyy-mm-dd"));
    };
    let number = |s: &str| s.parse::<u32>().ok();
    let (Some(year), Some(month), Some(day)) = (number(y), number(m), number(d)) else {
        return fail(format!("`{date}` is not a date written yyyy-mm-dd"));
    };
    if y.len() != 4 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return fail(format!("`{date}` is not a date written yyyy-mm-dd"));
    }
    let mut out = String::new();
    let mut rest = format;
    while !rest.is_empty() {
        let tokens: [(&str, String); 6] = [
            ("yyyy", format!("{year:04}")),
            ("yy", format!("{:02}", year % 100)),
            ("MM", format!("{month:02}")),
            ("M", month.to_string()),
            ("dd", format!("{day:02}")),
            ("d", day.to_string()),
        ];
        match tokens.iter().find(|(t, _)| rest.starts_with(t)) {
            Some((t, v)) => {
                out.push_str(v);
                rest = &rest[t.len()..];
            }
            None => {
                let c = rest.chars().next().unwrap_or_default();
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    Ok(out)
}

/// A variable to create: its comment and its value, a string or number literal as written.
/// A date variable's value is its date in its format, so it gives none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewVariable {
    pub meta: VariableMeta,
    pub value: Option<String>,
}

/// The value a variable of `meta` holds, as code: its date in its format for a date, else
/// `value`, which must be a literal of the kind (a string for text, a number for a number).
fn value_code(meta: &VariableMeta, value: Option<&str>) -> Result<String, EditError> {
    if meta.kind == VariableKind::Date {
        let (Some(date), Some(format)) = (&meta.date, &meta.format) else {
            return fail("a date variable has a date and a format");
        };
        return Ok(js_string(&format_date(date, format)?));
    }
    let Some(value) = value.map(str::trim) else {
        return fail("the variable has no value");
    };
    let parsed = parsed(
        "value.ts",
        &format!("const v = {value};"),
        |program, _| match program.body.first() {
            Some(Statement::VariableDeclaration(list)) => list
                .declarations
                .first()
                .and_then(|d| d.init.as_ref())
                .and_then(|e| literal_of(e.get_inner_expression())),
            _ => None,
        },
    )?;
    match (meta.kind, parsed) {
        (VariableKind::Text, Some(Literal::String(_)))
        | (VariableKind::Number, Some(Literal::Number(_))) => Ok(value.to_string()),
        _ => fail(format!(
            "`{value}` is not a {} literal",
            if meta.kind == VariableKind::Number {
                "number"
            } else {
                "string"
            }
        )),
    }
}

/// The comment a variable's metadata is written as.
fn comment(meta: &VariableMeta) -> String {
    let json = serde_json::to_string(meta).unwrap_or_default();
    format!("/** @variable {} */", json.replace("*/", "*\\/"))
}

/// The text a literal written in `form` is replaced by to read `name` instead.
fn reference(form: Form, name: &str) -> String {
    match form {
        Form::JsxAttribute | Form::JsxText => format!("{{{name}}}"),
        Form::Quoted | Form::Template | Form::Plain => name.to_string(),
    }
}

/// Points each of `uses` at the variable `name` of the variables module `variables`, which
/// `create` declares there with its `@variable` comment (creating the module when the document
/// has none); with nothing to create the module must hold the variable already. Each module
/// a use stands in imports the name by a relative path, through its import of the variables
/// module where it has one. JSX text keeps the whitespace around it.
pub fn use_variable(
    modules: &[(&str, &str)],
    variables_module: &str,
    name: &str,
    create: Option<&NewVariable>,
    uses: &[Use],
) -> Result<Vec<Patch>, EditError> {
    if !is_identifier(name) {
        return fail(format!("`{name}` is not an identifier"));
    }
    let module = modules
        .iter()
        .find(|(p, _)| *p == variables_module)
        .map(|(_, s)| *s);
    let declared = match module {
        Some(source) => variables(variables_module, source)?
            .iter()
            .any(|v| v.name == name),
        None => false,
    };
    let mut patches = Vec::new();
    match create {
        Some(new) => {
            if declared {
                return fail(format!(
                    "{variables_module}: `{name}` is already a variable"
                ));
            }
            let value = value_code(&new.meta, new.value.as_deref())?;
            let text = format!("{}\nexport const {name} = {value};\n", comment(&new.meta));
            match module {
                Some(source) => {
                    let lead = if source.is_empty() || source.ends_with('\n') {
                        ""
                    } else {
                        "\n"
                    };
                    patches.push(Patch::insert(
                        variables_module,
                        source.len(),
                        format!("{lead}{text}"),
                    ));
                }
                None => patches.push(Patch::create(variables_module, text)),
            }
        }
        None if module.is_none() => {
            return fail(format!(
                "the document has no variables module {variables_module}"
            ));
        }
        None if !declared => {
            return fail(format!("{variables_module}: exports no variable `{name}`"));
        }
        None => {}
    }
    let exists = |c: &str| c == variables_module || modules.iter().any(|(p, _)| *p == c);
    let mut imported: Vec<&str> = Vec::new();
    for u in uses {
        let Some((_, source)) = modules.iter().find(|(p, _)| *p == u.file) else {
            return fail(format!("{}: no such module in the document", u.file));
        };
        let range = match u.form {
            Form::JsxText => {
                let raw = &source[u.range.clone()];
                let start = u.range.start + (raw.len() - raw.trim_start().len());
                let end = u.range.end - (raw.len() - raw.trim_end().len());
                start..end
            }
            _ => u.range.clone(),
        };
        patches.push(Patch::new(&u.file, range, reference(u.form, name)));
        if u.file != variables_module && !imported.contains(&u.file.as_str()) {
            imported.push(&u.file);
            let file = u.file.as_str();
            let names =
                |s: &str| resolve_import(file, s, exists).as_deref() == Some(variables_module);
            if let Some(p) = import_name(
                file,
                source,
                name,
                &relative_specifier(file, variables_module),
                &names,
            )? {
                patches.push(p);
            }
        }
    }
    Ok(patches)
}

/// What changes in a variable: its display name, its value (text and number), or the date
/// and the format a date variable writes its value from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariableChange {
    pub label: Option<String>,
    pub value: Option<String>,
    pub date: Option<String>,
    pub format: Option<String>,
}

/// Rewrites the variable `name` of the variables module `path` (`source`): its comment with
/// the changed metadata, and its literal with the new value, or for a date variable with its
/// date in its format.
pub fn set_variable(
    path: &str,
    source: &str,
    name: &str,
    change: &VariableChange,
) -> Result<Vec<Patch>, EditError> {
    let all = variables(path, source)?;
    let Some(v) = all.iter().find(|v| v.name == name) else {
        return fail(format!("{path}: exports no variable `{name}`"));
    };
    let Some(mut meta) = v.meta.clone() else {
        return fail(format!(
            "{path}: `{name}` has no `@variable` comment that reads"
        ));
    };
    if let Some(label) = &change.label {
        meta.label = label.clone();
    }
    if meta.kind == VariableKind::Date {
        if change.value.is_some() {
            return fail(format!(
                "`{name}` is a date: its value is written from its date and format"
            ));
        }
        if let Some(date) = &change.date {
            meta.date = Some(date.clone());
        }
        if let Some(format) = &change.format {
            meta.format = Some(format.clone());
        }
    } else if change.date.is_some() || change.format.is_some() {
        return fail(format!("`{name}` is not a date"));
    }
    let value = match (meta.kind, &change.value) {
        (VariableKind::Date, _) => Some(value_code(&meta, None)?),
        (_, Some(value)) => Some(value_code(&meta, Some(value))?),
        (_, None) => None,
    };
    let mut patches = Vec::new();
    if let Some(value) = value {
        patches.push(Patch::new(path, v.range.clone(), value));
    }
    if let Some(range) = &v.comment
        && Some(&meta) != v.meta.as_ref()
    {
        patches.push(Patch::new(path, range.clone(), comment(&meta)));
    }
    Ok(patches)
}

#[cfg(test)]
mod tests;
