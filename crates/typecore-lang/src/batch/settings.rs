//! The batch settings read against the document and the data they name: everything that is
//! wrong before a row is built, as `batch-invalid`.

use std::collections::{BTreeMap, BTreeSet};

use typecore_author::edit::{VariableKind, VariableMeta, variables};
use typecore_doc::Files;
use typecore_registry::batch::BatchExisting;
use typecore_registry::variants::Axis;
use typecore_registry::{Code, Diagnostic, Source};

use super::run::{BatchOptions, Combo};
use super::{BatchSettings, DataRow, OutputFormat, Table, file_name, placeholders, read_table};
use crate::{LangConfig, ProductLang};

/// The placeholder of a file name that stands for the variant combination's name.
pub const VARIANT_PLACEHOLDER: &str = "변형";

/// A document variable a column goes to.
#[derive(Debug, Clone)]
pub struct Mapped {
    pub name: String,
    pub column: usize,
    pub column_name: String,
    pub format: Option<String>,
    pub meta: VariableMeta,
}

/// The settings checked against the document's variables and the data, ready to run rows.
#[derive(Debug, Clone)]
pub struct Prepared {
    /// The folder the files go to, a path from the document folder.
    pub out: String,
    pub formats: Vec<OutputFormat>,
    pub existing: BatchExisting,
    pub name: String,
    pub table: Table,
    pub key: usize,
    /// The variables module and its text, when any variable is mapped.
    pub variables: Option<(String, String)>,
    pub mapped: Vec<Mapped>,
    pub combos: Vec<Combo>,
    /// The rows and combinations to check and write, in the order they are done: indexes into
    /// the table's rows and into `combos`.
    pub selected: Vec<(usize, usize)>,
    /// For each row number and combination whose file name other rows make in that
    /// combination too, the numbers of those rows.
    pub clashes: BTreeMap<(usize, usize), Vec<usize>>,
    /// The diagnostics that do not stop the run.
    pub warnings: Vec<Diagnostic>,
}

/// A position in the settings file: the first place `needle` is written as a JSON string,
/// or the start of the file.
fn locate(path: &str, text: &str, needle: &str) -> Source {
    let quoted = serde_json::to_string(needle).unwrap_or_default();
    let (line, column) = text.find(&quoted).map_or((1, 1), |at| {
        let before = &text[..at];
        let line = before.matches('\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        (line, before[start..].chars().count() + 1)
    });
    let (line, column) = (
        u32::try_from(line).unwrap_or(1),
        u32::try_from(column).unwrap_or(1),
    );
    Source {
        file: path.to_string(),
        line,
        column,
        end_line: line,
        end_column: column + u32::try_from(quoted.chars().count()).unwrap_or(0),
    }
}

fn invalid(path: &str, text: &str, needle: &str, message: String) -> Diagnostic {
    Diagnostic::new(Code::BatchInvalid, message).at(Some(locate(path, text, needle)))
}

/// Whether `out`, a path from the document folder, stays inside that folder.
pub fn out_inside_folder(out: &str) -> bool {
    if out.starts_with('/') || out.contains(':') && out.chars().nth(1) == Some(':') {
        return false;
    }
    let mut depth = 0i64;
    for part in out.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => depth -= 1,
            _ => depth += 1,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

/// Whether `out`, a path from the document folder in the settings file, reaches past the
/// folder that holds the document folder, or is absolute: a document chooses where its files
/// go no farther than beside itself; the command line's `--out` chooses any other place.
pub fn out_escapes(out: &str) -> bool {
    let absolute = out.starts_with('/') || out.starts_with('\\') || out.chars().nth(1) == Some(':');
    let mut depth = 0i64;
    for part in out.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => depth -= 1,
            _ => depth += 1,
        }
        if depth < -1 {
            return true;
        }
    }
    absolute
}

/// The `batch-invalid` for an output folder inside the document folder.
pub fn out_inside_folder_problem(out: &str) -> Diagnostic {
    Diagnostic::new(
        Code::BatchInvalid,
        format!("`out` is `{out}`, a folder inside the document folder: the files go outside it"),
    )
    .actual(out)
}

/// The variant axes with options and their option ids, as the configuration's `variants` names
/// them; none where the settings do not read, which the build reports as `variant-invalid`.
fn declared_variants(
    product: &dyn ProductLang,
    files: &Files,
    config: &LangConfig,
) -> BTreeMap<String, BTreeSet<String>> {
    let Some(settings) = product.variant_choices(files, config.variants.as_ref()) else {
        return BTreeMap::new();
    };
    Axis::ALL
        .into_iter()
        .filter_map(|axis| {
            let ids: BTreeSet<String> = settings
                .options(axis)
                .into_iter()
                .map(|(id, _)| id.to_string())
                .collect();
            (!ids.is_empty()).then(|| (axis.as_str().to_string(), ids))
        })
        .collect()
}

/// The combination name: its choices in the order of the axes the design names, then the
/// others by name, joined by `-`; `default` for a combination that chooses nothing.
pub fn combo_name(axes: &BTreeMap<String, String>) -> String {
    let mut parts = Vec::new();
    for axis in ["size", "language", "audience"] {
        if let Some(id) = axes.get(axis) {
            parts.push(id.as_str());
        }
    }
    for (axis, id) in axes {
        if !["size", "language", "audience"].contains(&axis.as_str()) {
            parts.push(id);
        }
    }
    if parts.is_empty() {
        "default".to_string()
    } else {
        parts.join("-")
    }
}

/// Reads the batch settings file of `files` and the data it names, and checks them.
pub fn prepare(
    product: &dyn ProductLang,
    files: &Files,
    options: &BatchOptions,
) -> Result<Prepared, Vec<Diagnostic>> {
    let path = product.batch_path();
    let Some(bytes) = files.get(path) else {
        return Err(vec![
            Diagnostic::new(
                Code::BatchInvalid,
                format!("the document has no {path}: the batch reads its settings there"),
            )
            .expected([path]),
        ]);
    };
    let text = String::from_utf8_lossy(bytes).into_owned();
    let settings: BatchSettings = product.read_batch(bytes).map_err(|e| {
        let line = u32::try_from(e.line()).unwrap_or(1).max(1);
        let column = u32::try_from(e.column()).unwrap_or(1).max(1);
        vec![
            Diagnostic::new(Code::BatchInvalid, format!("{path}: {e}")).at(Some(Source {
                file: path.to_string(),
                line,
                column,
                end_line: line,
                end_column: column,
            })),
        ]
    })?;
    let mut problems = Vec::new();
    let mut warnings = Vec::new();
    let out = options.out.clone().unwrap_or_else(|| settings.out.clone());
    if options.out.is_none() && out_inside_folder(&out) {
        problems.push(out_inside_folder_problem(&out).at(Some(locate(path, &text, "out"))));
    }
    if options.out.is_none() && out_escapes(&out) {
        problems.push(
            invalid(
                path,
                &text,
                "out",
                format!(
                    "`out` is `{out}`: a document's settings name a folder no farther than beside the document folder; pass --out for another place"
                ),
            )
            .actual(out.clone()),
        );
    }
    if settings.formats.is_empty() {
        let names: Vec<String> = product
            .batch_formats()
            .iter()
            .map(|f| format!("`{}`", f.name))
            .collect();
        problems.push(invalid(
            path,
            &text,
            "formats",
            format!(
                "`formats` names no format: it takes {}",
                names.join(" and ")
            ),
        ));
    }
    let table = match files.get(&settings.rows.file) {
        None => {
            problems.push(invalid(
                path,
                &text,
                &settings.rows.file,
                format!("`{}` is not among the document's files", settings.rows.file),
            ));
            None
        }
        Some(data) => match read_table(&settings.rows.file, data, settings.rows.range.as_deref()) {
            Ok(table) => Some(table),
            Err(e) => {
                problems.push(invalid(
                    path,
                    &text,
                    &settings.rows.file,
                    format!("{}: {}", settings.rows.file, e.message),
                ));
                None
            }
        },
    };
    let config = product.config(files).unwrap_or_default();
    let module = config.variables.clone();
    let module_text = module
        .as_ref()
        .and_then(|m| files.get(m))
        .map(|b| String::from_utf8_lossy(b).into_owned());
    let known = match (&module, &module_text) {
        (Some(m), Some(t)) => variables(m, t).ok(),
        _ => None,
    };
    let find = |column: &str, table: &Table| table.header.iter().position(|h| h == column);
    let mut mapped = Vec::new();
    for (name, variable) in &settings.variables {
        let Some(known) = &known else {
            problems.push(invalid(
                path,
                &text,
                name,
                format!(
                    "`{name}` is not a document variable: the document has no readable variables module"
                ),
            ));
            continue;
        };
        let Some(v) = known.iter().find(|v| &v.name == name) else {
            let names: Vec<&str> = known.iter().map(|v| v.name.as_str()).collect();
            problems.push(
                invalid(
                    path,
                    &text,
                    name,
                    format!("`{name}` is not a document variable"),
                )
                .expected(names.iter().copied()),
            );
            continue;
        };
        let Some(meta) = v.meta.clone() else {
            problems.push(invalid(
                path,
                &text,
                name,
                format!("`{name}` has no `@variable` comment that reads: its kind is unknown"),
            ));
            continue;
        };
        if meta.kind == VariableKind::Number && variable.format().is_some() {
            problems.push(invalid(
                path,
                &text,
                name,
                format!(
                    "`{name}` is a number variable, which holds the number itself: its column takes no `format`"
                ),
            ));
            continue;
        }
        let Some(table) = &table else { continue };
        let Some(column) = find(variable.column(), table) else {
            problems.push(
                invalid(
                    path,
                    &text,
                    variable.column(),
                    format!("`{}` is not a column of the range", variable.column()),
                )
                .expected(table.header.iter().cloned()),
            );
            continue;
        };
        mapped.push(Mapped {
            name: name.clone(),
            column,
            column_name: variable.column().to_string(),
            format: variable.format().map(str::to_string),
            meta,
        });
    }
    let mut key = 0;
    let mut clashes = BTreeMap::new();
    let mut combos = Vec::new();
    let mut selected = Vec::new();
    if let Some(table) = &table {
        match find(&settings.rows.key, table) {
            Some(k) => key = k,
            None => problems.push(
                invalid(
                    path,
                    &text,
                    &settings.rows.key,
                    format!(
                        "the key `{}` is not a column of the range",
                        settings.rows.key
                    ),
                )
                .expected(table.header.iter().cloned()),
            ),
        }
        match placeholders(&settings.name) {
            Err(e) => problems.push(invalid(path, &text, "name", format!("`name`: {e}"))),
            Ok(names) => {
                // Without the combination's name in it, a row's files of every combination
                // have one name and each is written over the one before.
                if settings.variants.len() > 1
                    && !names.iter().any(|name| name == VARIANT_PLACEHOLDER)
                {
                    problems.push(
                        invalid(
                            path,
                            &text,
                            "name",
                            format!(
                                "`name` has no `{{{VARIANT_PLACEHOLDER}}}`: the {} combinations of a row would make one file name",
                                settings.variants.len()
                            ),
                        )
                        .expected([format!("{{{VARIANT_PLACEHOLDER}}}")])
                        .actual(settings.name.clone()),
                    );
                }
                for name in names {
                    if name != VARIANT_PLACEHOLDER && find(&name, table).is_none() {
                        problems.push(
                            invalid(
                                path,
                                &text,
                                "name",
                                format!(
                                    "`name` has `{{{name}}}`, which is not a column of the range"
                                ),
                            )
                            .expected(table.header.iter().cloned()),
                        );
                    }
                }
            }
        }
        let declared = declared_variants(product, files, &config);
        let wanted: Vec<BTreeMap<String, String>> = if settings.variants.is_empty() {
            vec![BTreeMap::new()]
        } else {
            settings.variants.clone()
        };
        for axes in wanted {
            for (axis, id) in &axes {
                match declared.get(axis) {
                    None => problems.push(
                        invalid(
                            path,
                            &text,
                            axis,
                            format!("the configuration declares no variant axis `{axis}`"),
                        )
                        .expected(declared.keys().cloned()),
                    ),
                    Some(ids) if !ids.contains(id) => problems.push(
                        invalid(
                            path,
                            &text,
                            id,
                            format!("the axis `{axis}` has no choice `{id}`"),
                        )
                        .expected(ids.iter().cloned()),
                    ),
                    Some(_) => {}
                }
            }
            let name = combo_name(&axes);
            if combos
                .iter()
                .any(|c: &Combo| c.name.to_lowercase() == name.to_lowercase())
            {
                problems.push(
                    invalid(
                        path,
                        &text,
                        "variants",
                        format!("`variants` has two combinations named `{name}`"),
                    )
                    .actual(name.clone()),
                );
            }
            combos.push(Combo { name, axes });
        }
        let keys: BTreeSet<String> = table
            .rows
            .iter()
            .map(|r| r.cells[key.min(r.cells.len() - 1)].text())
            .collect();
        let only: Vec<&String> = if options.only.is_empty() {
            settings.only.iter().collect()
        } else {
            options.only.iter().collect()
        };
        for wanted in &only {
            if !keys.contains(*wanted) {
                problems.push(
                    invalid(
                        path,
                        &text,
                        wanted,
                        format!("the rows have no key `{wanted}`"),
                    )
                    .expected(keys.iter().take(8).cloned()),
                );
            }
        }
        let wanted_keys: BTreeSet<&str> = only.iter().map(|k| k.as_str()).collect();
        for (index, row) in table.rows.iter().enumerate() {
            let key_text = row.cells[key.min(row.cells.len() - 1)].text();
            let in_only = wanted_keys.is_empty() || wanted_keys.contains(key_text.as_str());
            let in_rows = options
                .rows
                .is_none_or(|(from, to)| (from..=to).contains(&row.number));
            if in_only && in_rows {
                selected.extend(
                    combos
                        .iter()
                        .enumerate()
                        .filter(|(_, combo)| options.chooses(row.number, &combo.name))
                        .map(|(c, _)| (index, c)),
                );
            }
        }
        if let Some(number) = table.below.first() {
            warnings.push(
                Diagnostic::new(
                    Code::BatchRangeBelow,
                    format!(
                        "row {number} directly under the range holds a value: the range may end too early"
                    ),
                )
                .actual(number.to_string()),
            );
        }
        if problems.is_empty() {
            // File names clash across every row, not the selected ones, so a partial run
            // refuses the files a full run refuses.
            let mut by_name: BTreeMap<(String, usize), Vec<usize>> = BTreeMap::new();
            for row in &table.rows {
                for (c, combo) in combos.iter().enumerate() {
                    let name = name_of(&settings.name, table, row, &combo.name);
                    by_name
                        .entry((name.to_lowercase(), c))
                        .or_default()
                        .push(row.number);
                }
            }
            for ((_, c), numbers) in by_name {
                if numbers.len() > 1 {
                    for number in &numbers {
                        let others = numbers.iter().copied().filter(|n| n != number).collect();
                        clashes.insert((*number, c), others);
                    }
                }
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let Some(table) = table else {
        return Err(Vec::new());
    };
    let variables = match (&module, module_text) {
        (Some(m), Some(t)) if !mapped.is_empty() => Some((m.clone(), t)),
        _ => None,
    };
    Ok(Prepared {
        out,
        formats: settings.formats,
        existing: options.existing.unwrap_or(settings.existing),
        name: settings.name,
        table,
        key,
        variables,
        mapped,
        combos,
        selected,
        clashes,
        warnings,
    })
}

/// The file name (without its extension) of `row` in the combination `variant`.
pub fn name_of(template: &str, table: &Table, row: &DataRow, variant: &str) -> String {
    file_name(template, |placeholder| {
        if placeholder == VARIANT_PLACEHOLDER {
            return variant.to_string();
        }
        table
            .header
            .iter()
            .position(|h| h == placeholder)
            .map_or_else(String::new, |c| row.cells[c].text())
    })
}
