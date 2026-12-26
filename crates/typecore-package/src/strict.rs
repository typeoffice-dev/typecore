//! Strict (ECMA-376 Part 1) namespaces and relationship types mapped to their
//! transitional forms, and back: a package read Strict is written Strict, its namespaces and
//! relationship types in their Strict forms and every percentage restated as the percentage
//! string the Strict schemas require ([`PERCENTAGES`]).

use std::io::Cursor;

use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::{NsReader, Writer};
use typecore_ooxml::attribute_value;

use crate::strict_percentages::PERCENTAGES;

const STRICT: &str = "http://purl.oclc.org/ooxml/";

/// Whether an XML part uses Strict namespaces.
pub fn is_strict(xml: &[u8]) -> bool {
    xml.windows(STRICT.len()).any(|w| w == STRICT.as_bytes())
}

/// The Strict names whose transitional forms the general rule does not give (ECMA-376
/// Part 1, the namespace and relationship type tables of the Strict conformance class).
const EXCEPTIONS: &[(&str, &str)] = &[
    (
        "officeDocument/relationships/metadata/thumbnail",
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail",
    ),
    (
        "officeDocument/relationships/extendedProperties",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties",
    ),
    (
        "officeDocument/relationships/customProperties",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties",
    ),
    (
        "officeDocument/extendedProperties",
        "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
    ),
    (
        "officeDocument/customProperties",
        "http://schemas.openxmlformats.org/officeDocument/2006/custom-properties",
    ),
];

/// Rewrites every `http://purl.oclc.org/ooxml/{area}/{name}` to
/// `http://schemas.openxmlformats.org/{area}/2006/{name}`, which covers namespaces
/// and relationship types alike, except for the names [`EXCEPTIONS`] lists.
pub fn to_transitional(xml: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(xml);
    let mut out = String::with_capacity(text.len());
    let mut rest: &str = &text;
    while let Some(at) = rest.find(STRICT) {
        out.push_str(&rest[..at]);
        let tail = &rest[at + STRICT.len()..];
        let end = tail
            .find(|c: char| c == '"' || c == '\'' || c == '<' || c.is_whitespace())
            .unwrap_or(tail.len());
        let path = &tail[..end];
        if let Some((_, transitional)) = EXCEPTIONS.iter().find(|(strict, _)| *strict == path) {
            out.push_str(transitional);
            rest = &tail[end..];
            continue;
        }
        match path.split_once('/') {
            Some((area, name)) => out.push_str(&format!(
                "http://schemas.openxmlformats.org/{area}/2006/{name}"
            )),
            None => out.push_str(&format!("{STRICT}{path}")),
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out.into_bytes()
}

/// The transitional areas whose namespaces and relationship types have Strict forms.
const AREAS: [&str; 5] = [
    "drawingml",
    "presentationml",
    "officeDocument",
    "spreadsheetml",
    "wordprocessingml",
];

/// The XML part `xml`, written transitional, in its Strict form: each percentage of a type the
/// Strict schemas state only as a percentage string restated as one, then every transitional
/// namespace and relationship type of an area with a Strict form rewritten to it.
pub fn to_strict(xml: &[u8]) -> Vec<u8> {
    let restated = restate_percentages(xml).unwrap_or_else(|| xml.to_vec());
    let text = String::from_utf8_lossy(&restated);
    let mut out = String::with_capacity(text.len());
    let mut rest: &str = &text;
    const TRANSITIONAL: &str = "http://schemas.openxmlformats.org/";
    while let Some(at) = rest.find(TRANSITIONAL) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let end = tail
            .find(|c: char| c == '"' || c == '\'' || c == '<' || c.is_whitespace())
            .unwrap_or(tail.len());
        let uri = &tail[..end];
        out.push_str(&strict_uri(uri).unwrap_or_else(|| uri.to_string()));
        rest = &tail[end..];
    }
    out.push_str(rest);
    out.into_bytes()
}

/// The Strict form of a transitional namespace or relationship type, if it has one.
fn strict_uri(uri: &str) -> Option<String> {
    if let Some((strict, _)) = EXCEPTIONS.iter().find(|(_, t)| *t == uri) {
        return Some(format!("{STRICT}{strict}"));
    }
    let path = uri.strip_prefix("http://schemas.openxmlformats.org/")?;
    let (area, rest) = path.split_once('/')?;
    let name = rest.strip_prefix("2006/")?;
    AREAS
        .contains(&area)
        .then(|| format!("{STRICT}{area}/{name}"))
}

/// `xml` with every attribute [`PERCENTAGES`] lists restated as a percentage string; `None` when
/// none is found or the part cannot be read as XML.
fn restate_percentages(xml: &[u8]) -> Option<Vec<u8>> {
    let mut reader = NsReader::from_reader(xml);
    let mut writer = Writer::new(Cursor::new(Vec::with_capacity(xml.len())));
    let mut changed = false;
    loop {
        let (resolved, event) = reader.read_resolved_event().ok()?;
        let namespace = match resolved {
            ResolveResult::Bound(ns) => ns.as_ref().to_owned(),
            _ => String::new(),
        };
        let event = match event {
            Event::Eof => break,
            Event::Start(e) => match restated(&namespace, &e) {
                Some(new) => {
                    changed = true;
                    Event::Start(new)
                }
                None => Event::Start(e),
            },
            Event::Empty(e) => match restated(&namespace, &e) {
                Some(new) => {
                    changed = true;
                    Event::Empty(new)
                }
                None => Event::Empty(e),
            },
            other => other,
        };
        writer.write_event(event).ok()?;
    }
    changed.then(|| writer.into_inner().into_inner())
}

/// The element `e` of `namespace` with each listed attribute restated, if it has one.
fn restated(namespace: &str, e: &BytesStart<'_>) -> Option<BytesStart<'static>> {
    let local = e.local_name().as_ref().to_owned();
    let listed: Vec<(&str, bool)> = PERCENTAGES
        .iter()
        .filter(|(ns, el, _, _)| *ns == namespace && *el == local)
        .map(|(_, _, attr, whole)| (*attr, *whole))
        .collect();
    if listed.is_empty() {
        return None;
    }
    let mut changed = false;
    let name = e.name().as_ref().to_owned();
    let mut out = BytesStart::new(name);
    for a in e.attributes().with_checks(false).flatten() {
        let key = a.key.as_ref().to_owned();
        let value = attribute_value(&a).ok()?.into_owned();
        let whole = listed
            .iter()
            .find(|(attr, _)| *attr == key.as_str())
            .map(|(_, w)| *w);
        match (whole, value.trim().parse::<i64>()) {
            (Some(whole), Ok(v)) => {
                changed = true;
                out.push_attribute((key.as_str(), percent(v, whole).as_str()));
            }
            _ => out.push_attribute((key.as_str(), value.as_str())),
        }
    }
    changed.then_some(out)
}

/// A percentage string for a transitional integer: whole percents, or thousandths of one.
fn percent(v: i64, whole: bool) -> String {
    if whole {
        return format!("{v}%");
    }
    let sign = if v < 0 { "-" } else { "" };
    let v = v.unsigned_abs();
    let (int, frac) = (v / 1000, v % 1000);
    if frac == 0 {
        format!("{sign}{int}%")
    } else {
        let digits = format!("{frac:03}");
        format!("{sign}{int}.{}%", digits.trim_end_matches('0'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_properties_take_their_transitional_names() {
        let x = br#"<Relationship Type="http://purl.oclc.org/ooxml/officeDocument/relationships/extendedProperties"/><Properties xmlns="http://purl.oclc.org/ooxml/officeDocument/extendedProperties"/><Relationship Type="http://purl.oclc.org/ooxml/officeDocument/relationships/metadata/thumbnail"/>"#;
        let t = String::from_utf8(to_transitional(x)).unwrap();
        assert!(t.contains("http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties"), "{t}");
        assert!(t.contains(r#"xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties""#), "{t}");
        assert!(
            t.contains(
                "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail"
            ),
            "{t}"
        );
    }

    #[test]
    fn namespaces_and_relationship_types_map_to_transitional() {
        let x = br#"<p:sld xmlns:p="http://purl.oclc.org/ooxml/presentationml/main"><Relationship Type="http://purl.oclc.org/ooxml/officeDocument/relationships/slideLayout"/></p:sld>"#;
        let out = String::from_utf8(to_transitional(x)).unwrap();
        assert!(
            out.contains(r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#),
            "{out}"
        );
        assert!(
            out.contains(
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
            ),
            "{out}"
        );
        assert!(is_strict(x) && !is_strict(out.as_bytes()));
    }

    #[test]
    fn a_transitional_part_written_strict_reads_back_as_written() {
        let x = br#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><a:srgbClr val="FF0000"><a:alpha val="50000"/><a:lumMod val="12345"/></a:srgbClr><a:off x="1" y="2"/></p:sld>"#;
        let strict = String::from_utf8(to_strict(x)).unwrap();
        assert!(
            strict.contains(r#"xmlns:a="http://purl.oclc.org/ooxml/drawingml/main""#),
            "{strict}"
        );
        assert!(strict.contains(r#"<a:alpha val="50%"/>"#), "{strict}");
        assert!(strict.contains(r#"<a:lumMod val="12.345%"/>"#), "{strict}");
        assert!(strict.contains(r#"<a:off x="1" y="2"/>"#), "{strict}");
        assert_eq!(
            String::from_utf8(to_transitional(strict.as_bytes())).unwrap(),
            String::from_utf8(x.to_vec())
                .unwrap()
                .replace("50000", "50%")
                .replace("12345", "12.345%")
        );
    }

    #[test]
    fn chart_percentages_are_whole_percents() {
        let x = br#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:gapWidth val="150"/></c:chartSpace>"#;
        let strict = String::from_utf8(to_strict(x)).unwrap();
        assert!(strict.contains(r#"<c:gapWidth val="150%"/>"#), "{strict}");
    }

    #[test]
    fn document_property_namespaces_take_their_strict_exceptions() {
        let x = br#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"/>"#;
        let strict = String::from_utf8(to_strict(x)).unwrap();
        assert!(
            strict.contains(
                r#"xmlns="http://purl.oclc.org/ooxml/officeDocument/extendedProperties""#
            ),
            "{strict}"
        );
    }
}
