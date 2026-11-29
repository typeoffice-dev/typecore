//! `rekey_edits` (`docs/design/component-model.md`, 「문서 변수, 데이터 연결, 문서 변형」): an
//! edit that changes an element's tag changes its element path, and with it the provenance
//! keys of the variant files that name the element or anything under it. The edits that
//! write those keys anew go into the same source patch as the tag change, so a variant value
//! and a translation still find their literal. A swap within one component changes no tag
//! and no key.

use std::str;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_author::{ProvenanceKey, ValuePath, ValueStep, element_steps, index, offset};
use typecore_doc::Files;
use typecore_registry::variants::is_variant_path;
use typecore_registry::{Node, SourceEdit};

use crate::ast::{node_at, source_edit, text};
use crate::{ProductLang, QueryError};

/// One provenance key written anew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Rekeyed {
    /// The variant file that holds the key.
    pub file: String,
    pub from: String,
    pub to: String,
}

/// The JSON string tokens of `text`, each with its byte range.
fn strings(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'"' {
            at += 1;
            continue;
        }
        let start = at;
        at += 1;
        while at < bytes.len() && bytes[at] != b'"' {
            at += if bytes[at] == b'\\' { 2 } else { 1 };
        }
        at += 1;
        out.push((start, at.min(bytes.len())));
    }
    out
}

/// The edits that write anew the variant-file keys naming the element at `element` or what
/// it holds, once its tag is `tag` and its props `renamed` (`(from, to)`) are written under
/// their new names. None where the element is written nowhere a key can name.
pub fn rekey_edits(
    product: &dyn ProductLang,
    files: &Files,
    tree: &Node,
    element: &str,
    tag: &str,
    renamed: &[(&str, &str)],
) -> Result<(Vec<SourceEdit>, Vec<Rekeyed>), QueryError> {
    let node = node_at(tree, element).ok_or_else(|| QueryError::NoElement {
        element: element.to_string(),
    })?;
    let Some(at) = &node.source else {
        return Ok((Vec::new(), Vec::new()));
    };
    let module = text(product, files, &at.file)?;
    let own = index(&at.file, module, product.author())
        .map_err(|ds| QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default()))?;
    let start = offset(module, at.line, at.column);
    let Some((declaration, steps)) = own
        .elements
        .iter()
        .position(|e| Some(e.ranges.range.start) == start)
        .and_then(|i| element_steps(&own, i))
    else {
        return Ok((Vec::new(), Vec::new()));
    };
    let depth = steps.len();
    let rekeyed = |key: &ProvenanceKey| -> Option<ProvenanceKey> {
        if key.module != at.file
            || key.declaration != declaration
            || key.steps.len() < depth
            || key.steps[..depth] != steps[..]
        {
            return None;
        }
        let mut new = key.clone();
        new.steps[depth - 1].component = tag.to_string();
        if key.steps.len() == depth
            && let ValuePath::Path(path) = &mut new.value
            && let Some(ValueStep::Name(prop)) = path.first_mut()
            && let Some((_, to)) = renamed.iter().find(|(from, _)| from == prop)
        {
            *prop = (*to).to_string();
        }
        (new != *key).then_some(new)
    };
    let mut edits = Vec::new();
    let mut report = Vec::new();
    for (file, bytes) in files
        .iter()
        .filter(|(f, _)| is_variant_path(f) && f.ends_with(".json"))
    {
        let Ok(source) = str::from_utf8(bytes) else {
            continue;
        };
        for (s, e) in strings(source) {
            let Ok(found) = serde_json::from_str::<String>(&source[s..e]) else {
                continue;
            };
            let Some(new) = found
                .parse::<ProvenanceKey>()
                .ok()
                .and_then(|k| rekeyed(&k))
            else {
                continue;
            };
            let to = new.to_string();
            let written =
                serde_json::to_string(&to).map_err(|e| QueryError::edit(format!("{file}: {e}")))?;
            edits.push(source_edit(file, source, s..e, written));
            report.push(Rekeyed {
                file: file.clone(),
                from: found,
                to,
            });
        }
    }
    Ok((edits, report))
}
