//! The edits stated by what they do to the document's code, lowered to source edits through the
//! patches of `typecore_author::edit` and the provenance of the evaluated tree.

use typecore_author::edit::{
    self, Checked, EditError, NewVariable, Patch, Use, VARIABLES, VariableChange, VariableKind,
    VariableMeta, written_children,
};
use typecore_author::{
    Extraction, Form, Literal, Value, array_in_prop, array_of, extract_prop, extract_props,
    inline_reference, literal_of, offset,
};
use typecore_doc::Files;
use typecore_registry::{Node, SourceEdit};

use super::{
    ArrayTarget, AstEdit, ParamValue, Target, ValueRef, literal_text, node_at, resolve,
    source_edit, text,
};
use crate::{ProductLang, QueryError};

pub fn failed(e: EditError) -> QueryError {
    QueryError::edit(e.0)
}

/// The text of a document file, for the readers provenance takes.
pub fn reader<'f>(files: &'f Files) -> impl Fn(&str) -> Option<&'f str> {
    move |p: &str| files.get(p).and_then(|b| std::str::from_utf8(b).ok())
}

/// The document's modules by path and text.
pub fn modules(files: &Files) -> Vec<(&str, &str)> {
    files
        .iter()
        .filter(|(p, _)| {
            [".tsx", ".ts", ".jsx", ".js"]
                .iter()
                .any(|e| p.ends_with(e))
        })
        .filter_map(|(p, b)| Some((p.as_str(), std::str::from_utf8(b).ok()?)))
        .collect()
}

/// `patches` as source edits. A patch that creates a file makes it hold the patch's text, so
/// the file must not be in the document; any other patch must name a file the document has.
pub fn source_edits(
    product: &dyn ProductLang,
    files: &Files,
    patches: Vec<Patch>,
) -> Result<Vec<SourceEdit>, QueryError> {
    patches
        .into_iter()
        .map(|p| match (files.get(&p.file), p.create) {
            (Some(_), false) => Ok(source_edit(
                &p.file,
                text(product, files, &p.file)?,
                p.range,
                p.text,
            )),
            (None, true) => Ok(SourceEdit {
                file: p.file,
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
                text: p.text,
                create: true,
                delete: false,
            }),
            (Some(_), true) => Err(QueryError::edit(format!(
                "{}: the document has this file already",
                p.file
            ))),
            (None, false) => Err(QueryError::edit(format!(
                "{}: no such file in the document",
                p.file
            ))),
        })
        .collect()
}

/// The node an element path names, which an edit that follows provenance needs.
pub fn node_named<'t>(tree: Option<&'t Node>, target: &Target) -> Result<&'t Node, QueryError> {
    match target {
        Target::Path { element } => tree
            .and_then(|t| node_at(t, element))
            .ok_or_else(|| QueryError::edit(format!("no element is at {element}"))),
        Target::At { file, line, column } => Err(QueryError::edit(format!(
            "{file}:{line}:{column}: this edit follows the element's provenance, so it names the element by its path"
        ))),
    }
}

/// The file and byte where the element `target` names starts.
pub fn start_of(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    target: &Target,
) -> Result<(String, usize), QueryError> {
    let (at, ranges) = resolve(product, files, tree, target)?;
    Ok((at.file, ranges.range.start))
}

/// The file and start of the array literal an array edit names.
fn array_start(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    array: &ArrayTarget,
) -> Result<(String, usize), QueryError> {
    let read = reader(files);
    match array {
        ArrayTarget::Map { element, site } => {
            let node = node_named(
                tree,
                &Target::Path {
                    element: element.clone(),
                },
            )?;
            let found = array_of(node, *site, &read, product.author().library).map_err(failed)?;
            Ok((found.file, found.range.start))
        }
        ArrayTarget::Prop { target, path } => {
            if let Target::Path { .. } = target {
                let node = node_named(tree, target)?;
                let found =
                    array_in_prop(node, path, &read, product.author().library).map_err(failed)?;
                return Ok((found.file, found.range.start));
            }
            let (at, ranges) = resolve(product, files, tree, target)?;
            let names: Vec<&str> = path.iter().map(String::as_str).collect();
            match ranges.value_at(&names) {
                Some(Value::Array { range, .. }) => Ok((at.file, range.start)),
                _ => Err(QueryError::edit(format!(
                    "{at}: <{}> has no array literal written at {}",
                    ranges.name,
                    path.join(".")
                ))),
            }
        }
        ArrayTarget::At { file, line, column } => {
            let source = text(product, files, file)?;
            let at = offset(source, *line, *column).ok_or_else(|| {
                QueryError::edit(format!("{file}:{line}:{column} is not in the file"))
            })?;
            Ok((file.clone(), at))
        }
    }
}

/// The literal a value of an element was written as, as a use a variable takes.
fn use_of(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    value: &ValueRef,
) -> Result<(Use, Literal), QueryError> {
    let read = reader(files);
    if let Target::Path { .. } = value.target {
        let node = node_named(tree, &value.target)?;
        let path = value.path.join(".");
        let site = literal_of(node, &path, &read, product.author().library)
            .map_err(|ds| {
                QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default())
            })?
            .ok_or_else(|| QueryError::edit(format!("{path} was written as no literal")))?;
        return Ok((
            Use {
                file: site.file,
                range: site.range,
                form: site.form,
            },
            site.value,
        ));
    }
    let (at, ranges) = resolve(product, files, tree, &value.target)?;
    let names: Vec<&str> = value.path.iter().map(String::as_str).collect();
    let Some(Value::Literal(l)) = ranges.value_at(&names) else {
        return Err(QueryError::edit(format!(
            "{at}: <{}> has no literal written at {}",
            ranges.name,
            value.path.join(".")
        )));
    };
    let source = text(product, files, &at.file)?;
    let form = if names.len() == 1 && source[..l.range.start].ends_with('=') {
        Form::JsxAttribute
    } else if source[l.range.clone()].starts_with('`') {
        Form::Template
    } else if source[l.range.clone()].starts_with(['"', '\'']) {
        Form::Quoted
    } else {
        Form::Plain
    };
    Ok((
        Use {
            file: at.file,
            range: l.range.clone(),
            form,
        },
        l.value.clone(),
    ))
}

/// The range a parameter of a new component is written at in its element.
pub fn param_range(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    param: &ParamValue,
) -> Result<(String, Checked), QueryError> {
    let (at, ranges) = resolve(product, files, tree, &param.target)?;
    let source = text(product, files, &at.file)?;
    let range = match param.path.as_slice() {
        [children, i] if children == "children" => {
            let i: usize = i.parse().map_err(|_| {
                QueryError::edit(format!("{} names no child", param.path.join(".")))
            })?;
            let child = written_children(&at.file, source, ranges.range.start)
                .map_err(failed)?
                .get(i)
                .cloned()
                .ok_or_else(|| QueryError::edit(format!("<{}> has no child {i}", ranges.name)))?;
            if source[child.clone()].starts_with('{') {
                let inner = &source[child.start + 1..child.end - 1];
                let start = child.start + 1 + (inner.len() - inner.trim_start().len());
                start..child.end - 1 - (inner.len() - inner.trim_end().len())
            } else {
                child
            }
        }
        _ => {
            let names: Vec<&str> = param.path.iter().map(String::as_str).collect();
            ranges.value_at(&names).map(Value::range).ok_or_else(|| {
                QueryError::edit(format!(
                    "{at}: <{}> has no value written at {}",
                    ranges.name,
                    param.path.join(".")
                ))
            })?
        }
    };
    Ok((
        at.file,
        Checked {
            range,
            name: param.name.clone(),
            label: param.label.clone(),
        },
    ))
}

/// The patch that makes the configuration at `config`, whose text is `text`, name `module` as
/// the document's variables module: the key put first in its object, or a new file where the
/// document has no configuration.
///
/// # Errors
///
/// [`QueryError::Edit`] for a configuration that holds no object.
pub fn variables_key(config: &str, text: Option<&str>, module: &str) -> Result<Patch, QueryError> {
    let entry = format!(
        "\"variables\": {}",
        serde_json::Value::String(module.into())
    );
    let Some(text) = text else {
        return Ok(Patch::create(config, format!("{{\n  {entry}\n}}\n")));
    };
    let open = text
        .find('{')
        .ok_or_else(|| QueryError::edit(format!("{config}: holds no object")))?;
    let empty = text[open + 1..].trim_start().starts_with('}');
    Ok(if empty {
        let close = open + 1 + text[open + 1..].find('}').unwrap_or(0);
        Patch::new(config, open..close + 1, format!("{{ {entry} }}"))
    } else {
        Patch::insert(config, open + 1, format!("\n  {entry},"))
    })
}

/// The text of the document's configuration, `None` for a document without one.
fn config_text<'f>(
    product: &dyn ProductLang,
    files: &'f Files,
) -> Result<Option<&'f str>, QueryError> {
    let config = product.config_path();
    files
        .get(config)
        .map(|bytes| {
            std::str::from_utf8(bytes).map_err(|_| QueryError::edit(format!("{config}: not UTF-8")))
        })
        .transpose()
}

pub(super) fn lower(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    edit: &AstEdit,
) -> Result<Vec<SourceEdit>, QueryError> {
    let read = reader(files);
    let patches = match edit {
        AstEdit::Insert { target, index, tsx } => {
            let (file, start) = start_of(product, files, tree, target)?;
            vec![
                edit::insert_child(&file, text(product, files, &file)?, start, *index, tsx)
                    .map_err(failed)?,
            ]
        }
        AstEdit::Move { target, to, index } => {
            let (from, start) = start_of(product, files, tree, target)?;
            let (into, parent) = start_of(product, files, tree, to)?;
            edit::move_element(
                &from,
                text(product, files, &from)?,
                start,
                &into,
                text(product, files, &into)?,
                parent,
                *index,
            )
            .map_err(failed)?
        }
        AstEdit::ArrayAdd {
            array,
            index,
            value,
        } => {
            let (file, start) = array_start(product, files, tree, array)?;
            vec![
                edit::array_add(
                    &file,
                    text(product, files, &file)?,
                    start,
                    *index,
                    value.as_deref(),
                )
                .map_err(failed)?,
            ]
        }
        AstEdit::ArrayRemove { array, index } => {
            let (file, start) = array_start(product, files, tree, array)?;
            vec![
                edit::array_remove(&file, text(product, files, &file)?, start, *index)
                    .map_err(failed)?,
            ]
        }
        AstEdit::ArrayMove { array, from, to } => {
            let (file, start) = array_start(product, files, tree, array)?;
            edit::array_move(&file, text(product, files, &file)?, start, *from, *to)
                .map_err(failed)?
        }
        AstEdit::ExtractProp {
            target,
            path,
            name,
            value,
        } => {
            let node = node_named(tree, target)?;
            extract_prop(
                node,
                &path.join("."),
                name,
                value.as_deref(),
                &read,
                product.author().library,
            )
            .map_err(failed)?
        }
        AstEdit::ExtractProps { props } => {
            let paths: Vec<String> = props.iter().map(|p| p.path.join(".")).collect();
            let mut wanted = Vec::with_capacity(props.len());
            for (p, path) in props.iter().zip(&paths) {
                wanted.push(Extraction {
                    node: node_named(tree, &p.target)?,
                    path,
                    name: &p.name,
                    value: p.value.as_deref(),
                });
            }
            extract_props(&wanted, &read, product.author().library).map_err(failed)?
        }
        AstEdit::InlineReference {
            target,
            path,
            value,
        } => {
            let node = node_named(tree, target)?;
            inline_reference(
                node,
                &path.join("."),
                value.as_deref(),
                &read,
                product.author().library,
            )
            .map_err(failed)?
        }
        AstEdit::Expand { call } => super::expand::expand(product, files, tree, call)?,
        AstEdit::MakeComponent {
            targets,
            name,
            params,
        } => {
            let mut file = None;
            let mut starts = Vec::new();
            for t in targets {
                let (f, start) = start_of(product, files, tree, t)?;
                if file.as_ref().is_some_and(|g| *g != f) {
                    return Err(QueryError::edit(
                        "the selected elements are in different modules".into(),
                    ));
                }
                file = Some(f);
                starts.push(start);
            }
            let Some(file) = file else {
                return Err(QueryError::edit("no element is selected".into()));
            };
            let mut checked = Vec::new();
            for p in params {
                let (f, c) = param_range(product, files, tree, p)?;
                if f != file {
                    return Err(QueryError::edit(format!(
                        "the value `{}` is not in the selected elements' module",
                        p.name
                    )));
                }
                checked.push(c);
            }
            edit::make_component(&file, text(product, files, &file)?, &starts, name, &checked)
                .map_err(failed)?
        }
        AstEdit::Rename {
            file,
            line,
            column,
            to,
        } => {
            let source = text(product, files, file)?;
            let at = offset(source, *line, *column).ok_or_else(|| {
                QueryError::edit(format!("{file}:{line}:{column} is not in the file"))
            })?;
            edit::rename(&modules(files), file, at, to).map_err(failed)?
        }
        AstEdit::CreateVariable {
            name,
            label,
            kind,
            value,
            format,
            date,
            module,
            uses,
        } => {
            let mut found = Vec::new();
            let mut first = None;
            for u in uses {
                let (u, literal) = use_of(product, files, tree, u)?;
                first.get_or_insert(literal);
                found.push(u);
            }
            let value = match (value, first) {
                (Some(v), _) => Some(v.clone()),
                (None, Some(l)) if *kind != VariableKind::Date => Some(edit::code_of(&l)),
                _ => None,
            };
            let new = NewVariable {
                meta: VariableMeta {
                    label: label.clone(),
                    kind: *kind,
                    format: format.clone(),
                    date: date.clone(),
                },
                value,
            };
            let (variables, key) = match product.config(files).ok().and_then(|c| c.variables) {
                Some(m) => (m, None),
                None => {
                    let m = module.clone().unwrap_or_else(|| VARIABLES.to_string());
                    let text = config_text(product, files)?;
                    let key = variables_key(product.config_path(), text, &m)?;
                    (m, Some(key))
                }
            };
            let mut patches =
                edit::use_variable(&modules(files), &variables, name, Some(&new), &found)
                    .map_err(failed)?;
            patches.extend(key);
            patches
        }
        AstEdit::SetVariable {
            name,
            label,
            value,
            date,
            format,
        } => {
            let module = product
                .config(files)
                .ok()
                .and_then(|c| c.variables)
                .ok_or_else(|| {
                    QueryError::edit("the configuration names no variables module".into())
                })?;
            let change = VariableChange {
                label: label.clone(),
                value: value.clone(),
                date: date.clone(),
                format: format.clone(),
            };
            edit::set_variable(&module, text(product, files, &module)?, name, &change)
                .map_err(failed)?
        }
        AstEdit::UseVariable { name, uses } => {
            let module = product
                .config(files)
                .ok()
                .and_then(|c| c.variables)
                .ok_or_else(|| {
                    QueryError::edit("the configuration names no variables module".into())
                })?;
            let mut found = Vec::new();
            for u in uses {
                found.push(use_of(product, files, tree, u)?.0);
            }
            edit::use_variable(&modules(files), &module, name, None, &found).map_err(failed)?
        }
        AstEdit::SetLiteral {
            file,
            line,
            column,
            end_line,
            end_column,
            value,
        } => {
            let source = text(product, files, file)?;
            let at = |line: u32, column: u32| {
                offset(source, line, column).ok_or_else(|| {
                    QueryError::edit(format!("{file}:{line}:{column} is not in the file"))
                })
            };
            let (range, written) = literal_text(
                source,
                &(at(*line, *column)?..at(*end_line, *end_column)?),
                value,
            );
            vec![Patch::new(file, range, written)]
        }
        AstEdit::SetLibraryPins { pins } => {
            let pins: Vec<(String, u32)> =
                pins.iter().map(|p| (p.key.clone(), p.version)).collect();
            vec![product.set_library_pins(files, &pins)?]
        }
        _ => {
            return Err(QueryError::edit(
                "this edit names an element and is lowered by its range".into(),
            ));
        }
    };
    source_edits(product, files, patches)
}
