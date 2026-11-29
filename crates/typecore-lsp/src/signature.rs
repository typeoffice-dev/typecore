//! Signature help inside a props object literal (`docs/design/agent-authoring.md`, language
//! server, features): in `spPr={{ ln: { | } }}` the fields of the object's type with their
//! types and units, the field being written active, from the registry's schema fields.

use std::ops::Range;

use lsp_server::ErrorCode;
use lsp_types::{
    Documentation, MarkupContent, MarkupKind, ParameterInformation, ParameterLabel, SignatureHelp,
    SignatureHelpParams, SignatureInformation,
};
use typecore_author::{Tag, Value};

use super::Server;
use super::navigate::at;
use super::{LspProduct, PropField};

/// Whether `offset` is between a value's opening and closing brackets.
fn within(range: &Range<usize>, offset: usize) -> bool {
    range.start < offset && offset < range.end
}

/// The object literal of `value` innermost around `offset`: the keys leading to it and the
/// key whose value holds `offset`, where one does.
fn object_at(value: &Value, offset: usize) -> Option<(Vec<String>, Option<String>)> {
    match value {
        Value::Object { range, entries } if within(range, offset) => {
            for (key, v) in entries {
                if let Some((mut path, active)) = object_at(v, offset) {
                    path.insert(0, key.clone());
                    return Some((path, active));
                }
            }
            let active = entries
                .iter()
                .find(|(_, v)| {
                    let r = v.range();
                    r.start <= offset && offset <= r.end
                })
                .map(|(k, _)| k.clone());
            Some((Vec::new(), active))
        }
        Value::Array { range, items } if within(range, offset) => {
            items.iter().find_map(|v| object_at(v, offset))
        }
        _ => None,
    }
}

/// The signature of the object literal around the position: one label listing the fields
/// of its type, each field a parameter documented by the schema row it writes.
pub(crate) fn signature_help<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: SignatureHelpParams,
) -> Result<Option<SignatureHelp>, (ErrorCode, String)> {
    let pos = p.text_document_position_params;
    let Some(at) = at(server, &pos.text_document.uri, pos.position) else {
        return Ok(None);
    };
    let Server { decks, product, .. } = server;
    let Some(deck) = decks.get_mut(&at.root) else {
        return Ok(None);
    };
    let Some(index) = deck.index(&at.path) else {
        return Ok(None);
    };
    let found = index.elements.iter().find_map(|e| {
        e.ranges.attributes.iter().find_map(|a| {
            let (keys, active) = object_at(a.value.as_ref()?, at.offset)?;
            Some((e, a.name.clone(), keys, active))
        })
    });
    let Some((element, prop, keys, active)) = found else {
        return Ok(None);
    };
    // The props of a document's own function component are its own, which tsserver knows.
    let Tag::Runtime(component) = &element.tag else {
        return Ok(None);
    };
    let mut path: Vec<&str> = vec![prop.as_str()];
    path.extend(keys.iter().map(String::as_str));
    let Some(fields) = product.prop_fields(component, &path) else {
        return Ok(None);
    };
    if fields.is_empty() {
        return Ok(None);
    }
    Ok(Some(signature(&fields, active.as_deref())))
}

/// `{ w?: Length; cap?: "rnd" | "sq" | "flat"; … }`, each field a parameter.
fn signature(fields: &[PropField], active: Option<&str>) -> SignatureHelp {
    let mut label = String::from("{ ");
    let mut parameters = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            label.push_str("; ");
        }
        let start = label.encode_utf16().count() as u32;
        label.push_str(&format!(
            "{}{}: {}",
            f.name,
            if f.optional { "?" } else { "" },
            f.ts
        ));
        let end = label.encode_utf16().count() as u32;
        parameters.push(ParameterInformation {
            label: ParameterLabel::LabelOffsets([start, end]),
            documentation: (!f.doc.is_empty()).then(|| {
                Documentation::MarkupContent(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: f.doc.clone(),
                })
            }),
        });
    }
    label.push_str(" }");
    // Past the last parameter where no field is being written, so none shows active.
    let active_parameter = Some(
        active
            .and_then(|a| fields.iter().position(|f| f.name == a))
            .unwrap_or(fields.len()) as u32,
    );
    SignatureHelp {
        signatures: vec![SignatureInformation {
            label,
            documentation: None,
            parameters: Some(parameters),
            active_parameter,
        }],
        active_signature: Some(0),
        active_parameter,
    }
}
