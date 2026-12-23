//! The diagnostics of a row's report, made from what the row's check found: where each stands
//! in the row's document, how far a text runs past its box, and the document variables the
//! words of the element read, which say what value of the row a finding is about.

use std::collections::HashMap;
use std::sync::Arc;

use typecore_author::edit::{Variable, variables};
use typecore_author::{Hop, Literal, literal_of};
use typecore_doc::{DiagnosticPlace, Files};
use typecore_registry::{Child, Diagnostic, Node, Prop};

use super::report::RowDiagnostic;
use super::run::HOLDING;
use crate::units::{AuthoringUnit, authoring_unit};
use crate::{Analyser, ProductLang};

/// What a row's findings are read against.
pub(super) struct RowRead<'r> {
    pub product: &'static dyn ProductLang,
    pub analyser: &'r Analyser,
    /// The document with the row's values.
    pub files: &'r Files,
    /// The variables module's path; none when the run sets no variable.
    pub variables: Option<&'r str>,
}

/// Makes the diagnostics of each row's report, sharing one record between the rows a finding is
/// handed on through: a check hands on the findings of the pages a row's values do not reach,
/// so what the document itself has wrong is held once however many rows a run does.
///
/// Bound: the findings of the last row.
#[derive(Default)]
pub(super) struct Findings {
    /// The last row's findings by their pointers, with the record made of each.
    last: HashMap<usize, (Arc<Diagnostic>, Arc<RowDiagnostic>)>,
    /// The unit the document writes its lengths in, read from the first row's tree.
    unit: Option<AuthoringUnit>,
}

impl Findings {
    /// The records of `found`, what the check of a row found, its files evaluated to `tree`.
    pub(super) fn of_row(
        &mut self,
        found: &[Arc<Diagnostic>],
        read: &RowRead<'_>,
        tree: Option<&Node>,
    ) -> Vec<Arc<RowDiagnostic>> {
        let placed = tree.map_or_else(Vec::new, |tree| read.analyser.place(tree, found));
        let last = std::mem::take(&mut self.last);
        found
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let place = placed
                    .get(i)
                    .map(|p| &p.place)
                    .filter(|place| place.page.is_some() || place.element.is_some());
                let at = Arc::as_ptr(d) as usize;
                let record = match last.get(&at) {
                    Some((_, record)) if record.place.as_ref() == place => Arc::clone(record),
                    _ => Arc::new(self.record(d, place.cloned(), read, tree)),
                };
                self.last.insert(at, (Arc::clone(d), Arc::clone(&record)));
                record
            })
            .collect()
    }

    fn record(
        &mut self,
        d: &Diagnostic,
        place: Option<DiagnosticPlace>,
        read: &RowRead<'_>,
        tree: Option<&Node>,
    ) -> RowDiagnostic {
        let element = d
            .element
            .as_ref()
            .filter(|_| HOLDING.contains(&d.code))
            .zip(tree)
            .and_then(|(element, tree)| tree.at(&element.path.0));
        let unit = *self
            .unit
            .get_or_insert_with(|| tree.map_or(AuthoringUnit::Cm, authoring_unit));
        RowDiagnostic {
            place,
            variables: element.map_or_else(Vec::new, |node| variables_read(node, read)),
            ..RowDiagnostic::of(d, read.product.page_component(), unit)
        }
    }
}

/// The document variables the words of `element` read, by their names in the variables module,
/// in the order the words stand.
///
/// A text is looked up in the sources only where it is the very value of a variable, so the
/// cost is one reading of the variables module and one lookup for each such text. A text
/// computed from a variable and more (`${client} 귀중`) names none.
fn variables_read(element: &Node, read: &RowRead<'_>) -> Vec<String> {
    let source = |path: &str| {
        read.files
            .get(path)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
    };
    let Some((module, text)) = read.variables.and_then(|m| Some((m, source(m)?))) else {
        return Vec::new();
    };
    let Ok(declared) = variables(module, text) else {
        return Vec::new();
    };
    let library = read.product.author().library;
    let mut names = Vec::new();
    each_value(element, &declared, &mut |node, path| {
        let Ok(Some(site)) = literal_of(node, path, source, library) else {
            return;
        };
        let name = site.hops.iter().rev().find_map(|hop| match hop {
            Hop::Binding { file, range } if file == module => text.get(range.clone()),
            _ => None,
        });
        if let Some(name) = name.filter(|name| !names.iter().any(|n| n == name)) {
            names.push(name.to_string());
        }
    });
    names
}

/// Calls `take` with each value under `node` that is the value of one of `variables`: the node
/// that holds it and its path there, as [`literal_of`] names it.
fn each_value(node: &Node, variables: &[Variable], take: &mut dyn FnMut(&Node, &str)) {
    for (name, prop) in &node.props {
        each_leaf(node, name, prop, variables, take);
    }
    for (i, child) in node.children.iter().enumerate() {
        match child {
            Child::Text(text) => {
                let is_value = variables.iter().any(|v| match &v.value {
                    Literal::String(s) => s == text,
                    Literal::Number(n) => text.parse() == Ok(*n),
                    Literal::Bool(_) | Literal::Null => false,
                });
                if is_value {
                    take(node, &format!("children.{i}"));
                }
            }
            Child::Node(n) => each_value(n, variables, take),
        }
    }
}

/// [`each_value`] of the values under one prop, `path` naming the prop or a value in it.
fn each_leaf(
    node: &Node,
    path: &str,
    prop: &Prop,
    variables: &[Variable],
    take: &mut dyn FnMut(&Node, &str),
) {
    let is = |value: &Literal| variables.iter().any(|v| v.value == *value);
    match prop {
        Prop::String(s) if is(&Literal::String(s.clone())) => take(node, path),
        Prop::Number(n) if is(&Literal::Number(*n)) => take(node, path),
        Prop::List(items) => {
            for (i, item) in items.iter().enumerate() {
                each_leaf(node, &format!("{path}.{i}"), item, variables, take);
            }
        }
        Prop::Object(fields) => {
            for (key, value) in fields {
                each_leaf(node, &format!("{path}.{key}"), value, variables, take);
            }
        }
        Prop::Null | Prop::Bool(_) | Prop::Number(_) | Prop::String(_) => {}
    }
}
