// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.
//
// MathML-to-OMML converter.
//
// This module parses MathML XML using `quick_xml::Reader` and builds a tree
// of `OmmlNode` values that can be serialised to Office MathML.
//
// Ported from the Python `mathml2omml` package.

pub mod elements;
pub mod op_dict;

use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::MathError;
use elements::{Attrs, OmmlNode, RunKind, RunStyle, make_run_style};
use op_dict::{OpAttrs as DictOpAttrs, OpForm, op_lookup};

mod builder;
mod frames;
mod merge;
use builder::*;
use frames::*;
use merge::*;

/// Common MathML named entities and their Unicode code points.
const MATH_ENTITIES: &[(&str, char)] = &[
    ("pi", '\u{03C0}'),
    ("ExponentialE", '\u{2147}'),
    ("ee", '\u{2147}'),
    ("ImaginaryI", '\u{2148}'),
    ("ii", '\u{2148}'),
    ("gamma", '\u{03B3}'),
    ("infin", '\u{221E}'),
    ("infty", '\u{221E}'),
];

/// Replace named entity references (`&pi;`, `&infin;`, etc.) with their
/// Unicode characters. `quick-xml` does not resolve custom DTD entities,
/// so we do it as a pre-processing step; this also reaches attribute
/// values, which the event loop below never sees as references.
fn resolve_entities(input: &str) -> String {
    let mut result = input.to_string();
    for &(name, ch) in MATH_ENTITIES {
        let entity = format!("&{name};");
        if result.contains(&entity) {
            result = result.replace(&entity, &ch.to_string());
        }
    }
    result
}

/// Resolve a `&name;` or `&#...;` reference the reader reports as its own
/// event: character references, the five predefined XML entities, and the
/// MathML names of [`MATH_ENTITIES`].
fn resolve_general_ref(r: &BytesRef<'_>) -> Result<String, MathError> {
    if let Some(ch) = r
        .resolve_char_ref()
        .map_err(|e| MathError::Xml(e.to_string()))?
    {
        return Ok(ch.to_string());
    }
    let name = r.decode().map_err(|e| MathError::Xml(e.to_string()))?;
    let ch = match name.as_ref() {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "apos" => '\'',
        "quot" => '"',
        other => MATH_ENTITIES
            .iter()
            .find(|(n, _)| *n == other)
            .map(|(_, c)| *c)
            .ok_or_else(|| MathError::Unsupported(format!("entity reference &{other};")))?,
    };
    Ok(ch.to_string())
}

/// Convert a MathML XML string to an Office MathML (OMML) XML string.
///
/// The input should be a `<math>` element (with or without namespace).
/// Common MathML named entities (`&pi;`, `&infin;`, etc.) are supported
/// automatically.
pub fn convert(mathml: &str) -> Result<String, MathError> {
    // Resolve named entities before parsing (quick-xml doesn't handle
    // custom DTD entities).
    let input = resolve_entities(mathml);

    let mut reader = Reader::from_str(&input);
    reader.config_mut().trim_text(false);

    let mut builder = Builder::new();

    loop {
        match reader
            .read_event()
            .map_err(|e| MathError::Xml(e.to_string()))?
        {
            Event::Start(e) => {
                let name = local_name(&e)?;
                let attrs = collect_attrs(&e)?;
                builder.start_element(&name, attrs);
            }
            Event::Empty(e) => {
                let name = local_name(&e)?;
                let attrs = collect_attrs(&e)?;
                builder.start_element(&name, attrs);
                builder.end_element(&name)?;
            }
            Event::End(e) => {
                let name = decode_name(e.local_name().as_ref())?;
                builder.end_element(&name)?;
            }
            Event::Text(e) => {
                let text = e.decode().map_err(|err| MathError::Xml(err.to_string()))?;
                builder.characters(&text);
            }
            Event::CData(e) => {
                let text = e.decode().map_err(|err| MathError::Xml(err.to_string()))?;
                builder.characters(&text);
            }
            Event::GeneralRef(e) => {
                let text = resolve_general_ref(&e)?;
                builder.characters(&text);
            }
            Event::Eof => break,
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) | Event::DocType(_) => {
                // skip
            }
        }
    }

    let root = builder.result()?;
    Ok(root.to_omml())
}

/// Decode a tag or attribute name the reader has already stripped of its
/// namespace prefix (`m:math` -> `math`, `mml:mrow` -> `mrow`).
fn decode_name(raw: &[u8]) -> Result<String, MathError> {
    std::str::from_utf8(raw)
        .map(str::to_string)
        .map_err(|e| MathError::Xml(format!("element name: {e}")))
}

fn local_name(e: &BytesStart<'_>) -> Result<String, MathError> {
    decode_name(e.local_name().as_ref())
}

/// Collect attributes from a `BytesStart` (opening or empty-element tag).
fn collect_attrs(e: &BytesStart<'_>) -> Result<Attrs, MathError> {
    let mut map = Attrs::new();
    for attr in e.attributes() {
        let attr = attr.map_err(|err| MathError::Xml(format!("attribute: {err}")))?;
        let key = decode_name(attr.key.local_name().as_ref())?;
        // MathML attribute values never carry a line break, so the XML 1.0
        // normalisation rules and the 1.1 rules agree on every input.
        let val = attr
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|err| MathError::Xml(err.to_string()))?;
        map.insert(key, val.into_owned());
    }
    Ok(map)
}

#[cfg(test)]
mod tests;
