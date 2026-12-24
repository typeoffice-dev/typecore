//! The data queries (`docs/design/deck-inputs.md`, 「데이터 원본」 「질의」): every data file a
//! document reads with its status, sheets, reads, values and the elements that show them
//! ([`data_sources`]), the data read a value of an element came from ([`data_value`]), and a
//! sheet's cells for picking the cells to read ([`data_read`]). MCP answers the three as tools
//! of the same names; a product's command line answers the first and the last.
//!
//! The reads are the build's own (`typecore_doc::data::data_report`), so a document whose data
//! references do not resolve still answers what it reads and why it does not.

use schemars::JsonSchema;
use serde::Serialize;
use typecore_author::{data_of, position};
use typecore_data::{DataLimits, Problem, Value, is_data_path, read as read_data};
use typecore_doc::Files;
use typecore_doc::data::{DataFile, DataUse, data_report};
use typecore_registry::diagnostic::nearest;
use typecore_registry::{Child, Node, Prop, Source};

use crate::ast::node_at;
use crate::ast::ops::reader;
use crate::{ProductLang, QueryError};

/// The data files a document reads.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DataSources {
    pub files: Vec<DataSource>,
}

/// One data file, with every read of it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DataSource {
    #[serde(flatten)]
    pub file: DataFile,
    pub uses: Vec<DataSourceUse>,
}

/// One read, and the elements whose values were written at it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DataSourceUse {
    #[serde(flatten)]
    pub read: DataUse,
    /// The element paths of the elements the read is written in, a row's read on the
    /// element built for its row; empty for a read outside every element (a `const`).
    pub elements: Vec<String>,
}

/// Whether `inner` lies within `outer`.
fn within(inner: &Source, outer: &Source) -> bool {
    inner.file == outer.file
        && (outer.line, outer.column) <= (inner.line, inner.column)
        && (inner.end_line, inner.end_column) <= (outer.end_line, outer.end_column)
}

/// The length of a source range, for choosing the innermost of several.
fn extent(s: &Source) -> (u32, u32) {
    (s.end_line - s.line, s.end_column.wrapping_sub(s.column))
}

/// The paths of the innermost elements of `tree` written around `read`.
fn elements(tree: &Node, read: &DataUse) -> Vec<String> {
    let mut found: Vec<(&Node, (u32, u32))> = Vec::new();
    let mut stack = vec![tree];
    while let Some(node) = stack.pop() {
        if let Some(at) = &node.source
            && within(&read.site, at)
            && read.row.is_none_or(|row| {
                node.map_items.first().and_then(|items| items.first()) == Some(&row)
            })
        {
            found.push((node, extent(at)));
        }
        for c in &node.children {
            if let Child::Node(n) = c {
                stack.push(n);
            }
        }
    }
    let Some(least) = found.iter().map(|(_, e)| *e).min() else {
        return Vec::new();
    };
    let mut out: Vec<String> = found
        .into_iter()
        .filter(|(_, e)| *e == least)
        .map(|(n, _)| n.path.to_string())
        .collect();
    out.sort();
    out
}

/// Every data file `files` reads, with each read, its value and, given the tree the document
/// evaluated to, the elements that show it.
pub fn data_sources(product: &dyn ProductLang, files: &Files, tree: Option<&Node>) -> DataSources {
    let report = data_report(files, product.author().components);
    let files = report
        .files
        .into_iter()
        .map(|file| {
            let uses = report
                .uses
                .iter()
                .filter(|u| u.file == file.path)
                .map(|u| DataSourceUse {
                    elements: tree.map(|t| elements(t, u)).unwrap_or_default(),
                    read: u.clone(),
                })
                .collect();
            DataSource { file, uses }
        })
        .collect();
    DataSources { files }
}

/// What a value of an element is and the data read it came from.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DataValue {
    pub element: String,
    pub path: String,
    /// The value as the element has it.
    #[schemars(with = "serde_json::Value")]
    pub value: serde_json::Value,
    /// The read it came from: the file, the cell or range read, the format; absent for a value
    /// no data read gave.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<DataUse>,
}

/// The largest whole number below which every whole number is one an `f64` holds.
const WHOLE: f64 = 9_007_199_254_740_992.0;

/// A prop value as JSON: a whole number without a fraction (`40`, not `40.0`), and `null` for
/// a number JSON has none for.
#[must_use]
pub fn prop_json(p: &Prop) -> serde_json::Value {
    match p {
        Prop::Null => serde_json::Value::Null,
        Prop::Bool(b) => (*b).into(),
        Prop::Number(n) if n.fract() == 0.0 && n.abs() < WHOLE => (*n as i64).into(),
        Prop::Number(n) => serde_json::Number::from_f64(*n)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        Prop::String(s) => s.clone().into(),
        Prop::List(l) => l.iter().map(prop_json).collect(),
        Prop::Object(m) => m
            .iter()
            .map(|(k, v)| (k.clone(), prop_json(v)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
    }
}

/// The value at `path` (a prop's name, then object keys and list indexes, or `children` and
/// a text child's index) of the element at `element` of `tree`, and the data read it came
/// from.
pub fn data_value(
    product: &dyn ProductLang,
    files: &Files,
    tree: &Node,
    element: &str,
    path: &[String],
) -> Result<DataValue, QueryError> {
    let node = node_at(tree, element).ok_or_else(|| QueryError::NoElement {
        element: element.to_string(),
    })?;
    let joined = path.join(".");
    let value = match path.split_first() {
        Some((first, rest)) if first == "children" => rest
            .first()
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| match node.children.get(i) {
                Some(Child::Text(t)) => Some(serde_json::Value::from(t.clone())),
                _ => None,
            })
            .unwrap_or_default(),
        Some((first, rest)) => {
            let mut at = node.props.get(first);
            for key in rest {
                at = match at {
                    Some(Prop::Object(m)) => m.get(key),
                    Some(Prop::List(l)) => key.parse::<usize>().ok().and_then(|i| l.get(i)),
                    _ => None,
                };
            }
            at.map(prop_json).unwrap_or_default()
        }
        None => serde_json::Value::Null,
    };
    let read = reader(files);
    let origin =
        data_of(node, &joined, &read, product.author().library).map_err(|ds| QueryError::Edit {
            message: ds.first().map(ToString::to_string).unwrap_or_default(),
        })?;
    let data = origin.and_then(|o| {
        let text = read(&o.file)?;
        let (line, column) = position(text, o.call.start);
        data_report(files, product.author().components)
            .uses
            .into_iter()
            .find(|u| {
                u.site.file == o.file
                    && (u.site.line, u.site.column) == (line, column)
                    && u.row == o.row
            })
    });
    Ok(DataValue {
        element: element.to_string(),
        path: joined,
        value,
        data,
    })
}

/// A sheet's cells, as a tool that picks the cells to read shows them.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DataGrid {
    pub file: String,
    pub sheet: String,
    /// The cells read (`A1:D5`); absent for a sheet with none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    /// Row by row, each cell's value: a number, text (a date as `YYYY-MM-DD`, an error value
    /// as its text), a truth value, or null for an empty cell.
    #[schemars(with = "Vec<Vec<serde_json::Value>>")]
    pub rows: Vec<Vec<serde_json::Value>>,
}

/// The cells of the data file `path` of `files`: of `sheet` (the first without one), within
/// `range` (every cell the sheet holds without one), a CSV decoded in `encoding`.
pub fn data_read(
    files: &Files,
    path: &str,
    sheet: Option<&str>,
    range: Option<&str>,
    encoding: Option<&str>,
) -> Result<DataGrid, QueryError> {
    let failed = |message: String, candidates: Vec<String>, looked: &str| QueryError::Data {
        message,
        nearest: nearest(looked, candidates.iter().map(String::as_str), 3),
    };
    let Some(bytes) = files.get(path) else {
        let candidates: Vec<String> = files.keys().filter(|p| is_data_path(p)).cloned().collect();
        return Err(failed(
            format!("{path}: the document folder has no such data file"),
            candidates,
            path,
        ));
    };
    let data = read_data(path, bytes, encoding, &DataLimits::default())
        .map_err(|e| failed(format!("{path}: {e}"), Vec::new(), path))?;
    let grid = data.grid(sheet, range).map_err(|p| {
        let candidates = match &p {
            Problem::Reference { candidates, .. } => candidates.clone(),
            _ => Vec::new(),
        };
        failed(
            format!("{path}: {}", p.message()),
            candidates,
            sheet.unwrap_or_default(),
        )
    })?;
    Ok(DataGrid {
        file: path.to_string(),
        sheet: grid.sheet,
        range: grid.area.map(|a| a.to_string()),
        rows: grid
            .rows
            .iter()
            .map(|r| r.iter().map(Value::to_json).collect())
            .collect(),
    })
}
