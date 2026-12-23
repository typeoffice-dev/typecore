//! One data row as the document's variables module holds it ([`Prepared::row_module`]): what a
//! batch run builds for the row, and what a screen previewing the row builds.

use std::cmp::Reverse;

use typecore_author::edit::{Patch, VariableKind, set_variable};
use typecore_registry::{Code, Diagnostic};

use super::settings::{Mapped, Prepared};
use super::{DataRow, convert};

/// The document's variables module with one row's values set.
#[derive(Debug, Clone, PartialEq)]
pub struct RowModule {
    /// The module's document path.
    pub path: String,
    /// The module's text; a variable whose value does not go in keeps the document's.
    pub text: String,
    /// The values that do not go into their variables (`batch-value-type`).
    pub problems: Vec<Diagnostic>,
}

impl Prepared {
    /// The variables module holding `row`'s values; `None` when the settings map no variable.
    pub fn row_module(&self, row: &DataRow) -> Option<RowModule> {
        let (_, text) = self.variables.as_ref()?;
        self.row_module_of(row, text)
    }

    /// [`row_module`](Self::row_module) made of `text`, the variables module as it is written
    /// now rather than as the run read it.
    pub fn row_module_of(&self, row: &DataRow, text: &str) -> Option<RowModule> {
        let (path, _) = self.variables.as_ref()?;
        let mut patches = Vec::new();
        let mut problems = Vec::new();
        for m in &self.mapped {
            let cell = &row.cells[m.column];
            let wrong = |reason: String| {
                Diagnostic::new(
                    Code::BatchValueType,
                    format!(
                        "row {}: column `{}` does not go into the {} variable `{}`: {reason}",
                        row.number,
                        m.column_name,
                        kind_name(m),
                        m.name
                    ),
                )
                .prop(m.name.clone())
                .actual(cell.text())
            };
            match convert(&m.meta, cell, m.format.as_deref()) {
                Err(reason) => problems.push(wrong(reason)),
                Ok(change) => match set_variable(path, text, &m.name, &change) {
                    Ok(p) => patches.extend(p),
                    Err(e) => problems.push(wrong(e.0)),
                },
            }
        }
        Some(RowModule {
            path: path.clone(),
            text: patched(text, patches),
            problems,
        })
    }
}

/// `text` with `patches` made; they do not overlap.
fn patched(text: &str, mut patches: Vec<Patch>) -> String {
    patches.sort_by_key(|p| Reverse(p.range.start));
    let mut out = text.to_string();
    for p in patches {
        out.replace_range(p.range, &p.text);
    }
    out
}

fn kind_name(m: &Mapped) -> &'static str {
    match m.meta.kind {
        VariableKind::Text => "text",
        VariableKind::Date => "date",
        VariableKind::Number => "number",
    }
}
