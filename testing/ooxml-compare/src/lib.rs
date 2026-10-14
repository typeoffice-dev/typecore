//! Compares OOXML parts and packages as normalized XML infosets.
//!
//! Two documents are equal when their trees match after these normalizations:
//! names compare by namespace URI and local name, never by prefix; attribute order
//! is ignored and `xmlns` declarations are not attributes; whitespace-only text is
//! dropped inside an element that has element children; and attribute values
//! compare in their value space, so `true`/`1`, `50%`/`50000`, `1in`/`914400` and
//! `05`/`5` are equal. In a package, an `r:` attribute that names a relationship
//! compares by the relationship's type and target, not by its id.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;

const RELATIONSHIPS_NS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A qualified name: namespace URI (empty for none) and local name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    pub ns: String,
    pub local: String,
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ns.is_empty() {
            write!(f, "{}", self.local)
        } else {
            write!(f, "{{{}}}{}", self.ns, self.local)
        }
    }
}

/// One node of a normalized tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

/// An element with normalized attributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub name: Name,
    pub attributes: BTreeMap<Name, String>,
    pub children: Vec<Node>,
}

/// Why two documents differ, with the element path where they first part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub path: String,
    pub detail: String,
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.detail)
    }
}

/// A failure to read the input, as opposed to a difference between inputs.
#[derive(Debug)]
pub enum Error {
    Xml(String),
    Zip(String),
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Xml(m) => write!(f, "xml: {m}"),
            Error::Zip(m) => write!(f, "zip: {m}"),
            Error::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Maps a relationship id to the relationship's `type` and resolved target.
pub type Relationships = BTreeMap<String, (String, String)>;

/// Parses XML into a normalized tree. `rels` resolves `r:` attribute values.
pub fn parse(xml: &[u8], rels: Option<&Relationships>) -> Result<Element, Error> {
    parse_with(xml, rels, true)
}

/// Parses XML with attribute values as written, for a comparison whose expected side
/// already holds the canonical form of every value.
pub fn parse_exact(xml: &[u8]) -> Result<Element, Error> {
    parse_with(xml, None, false)
}

fn parse_with(xml: &[u8], rels: Option<&Relationships>, normalize: bool) -> Result<Element, Error> {
    let mut reader = NsReader::from_reader(xml);
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    let mut buf = Vec::new();
    loop {
        let (resolved, event) = reader
            .read_resolved_event_into(&mut buf)
            .map_err(|e| Error::Xml(e.to_string()))?;
        match event {
            Event::Start(ref s) | Event::Empty(ref s) => {
                let name = Name {
                    ns: ns_of(&resolved)?,
                    local: utf8(s.local_name().as_ref())?,
                };
                let mut attributes = BTreeMap::new();
                for a in s.attributes() {
                    let a = a.map_err(|e| Error::Xml(e.to_string()))?;
                    let key = a.key;
                    if key.as_ref() == b"xmlns" || key.as_ref().starts_with(b"xmlns:") {
                        continue;
                    }
                    let (res, local) = reader.resolve_attribute(key);
                    let ns = ns_of(&res)?;
                    let raw = a
                        .unescape_value()
                        .map_err(|e| Error::Xml(e.to_string()))?
                        .into_owned();
                    let value = if ns == RELATIONSHIPS_NS {
                        match rels.and_then(|r| r.get(&raw)) {
                            Some((ty, target)) => format!("rel({ty} -> {target})"),
                            None => raw,
                        }
                    } else if normalize {
                        normalize_value(&raw)
                    } else {
                        raw
                    };
                    attributes.insert(
                        Name {
                            ns,
                            local: utf8(local.as_ref())?,
                        },
                        value,
                    );
                }
                let element = Element {
                    name,
                    attributes,
                    children: Vec::new(),
                };
                if matches!(event, Event::Start(_)) {
                    stack.push(element);
                } else {
                    attach(&mut stack, &mut root, element);
                }
            }
            Event::End(_) => {
                let mut element = stack
                    .pop()
                    .ok_or_else(|| Error::Xml("unbalanced end tag".into()))?;
                finish(&mut element);
                attach(&mut stack, &mut root, element);
            }
            Event::Text(t) => {
                let text = t
                    .unescape()
                    .map_err(|e| Error::Xml(e.to_string()))?
                    .into_owned();
                push_text(&mut stack, text);
            }
            Event::CData(c) => push_text(&mut stack, utf8(&c.into_inner())?),
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    root.ok_or_else(|| Error::Xml("no root element".into()))
}

fn ns_of(r: &ResolveResult<'_>) -> Result<String, Error> {
    match r {
        ResolveResult::Bound(ns) => utf8(ns.as_ref()),
        ResolveResult::Unbound => Ok(String::new()),
        ResolveResult::Unknown(p) => Err(Error::Xml(format!(
            "undeclared prefix {}",
            String::from_utf8_lossy(p)
        ))),
    }
}

fn utf8(b: &[u8]) -> Result<String, Error> {
    String::from_utf8(b.to_vec()).map_err(|e| Error::Xml(e.to_string()))
}

fn push_text(stack: &mut [Element], text: String) {
    if let Some(top) = stack.last_mut() {
        if let Some(Node::Text(prev)) = top.children.last_mut() {
            prev.push_str(&text);
        } else {
            top.children.push(Node::Text(text));
        }
    }
}

/// Drops whitespace-only text from an element that has element children.
fn finish(element: &mut Element) {
    if element
        .children
        .iter()
        .any(|c| matches!(c, Node::Element(_)))
    {
        element
            .children
            .retain(|c| !matches!(c, Node::Text(t) if t.trim().is_empty()));
    }
    if let [Node::Text(t)] = element.children.as_slice() {
        if t.is_empty() {
            element.children.clear();
        }
    }
}

fn attach(stack: &mut [Element], root: &mut Option<Element>, element: Element) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(Node::Element(element)),
        None => *root = Some(element),
    }
}

/// Maps a lexical form to a canonical form of its value space.
pub fn normalize_value(v: &str) -> String {
    match v {
        "true" | "on" => return "1".into(),
        "false" | "off" => return "0".into(),
        _ => {}
    }
    if let Some(num) = v.strip_suffix('%') {
        if let Ok(x) = num.parse::<f64>() {
            return canonical_number(x * 1000.0);
        }
    }
    for (unit, emu) in [
        ("in", 914400.0),
        ("cm", 360000.0),
        ("mm", 36000.0),
        ("pt", 12700.0),
        ("pc", 152400.0),
        ("pi", 152400.0),
    ] {
        if let Some(num) = v.strip_suffix(unit) {
            if let Ok(x) = num.parse::<f64>() {
                return canonical_number(x * emu);
            }
        }
    }
    let looks_numeric = !v.is_empty()
        && v.bytes()
            .all(|b| b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.');
    if looks_numeric {
        if let Ok(x) = v.parse::<f64>() {
            return canonical_number(x);
        }
    }
    v.to_string()
}

fn canonical_number(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e18 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

/// Compares two trees and returns every difference, in document order.
pub fn diff(a: &Element, b: &Element) -> Vec<Difference> {
    let mut out = Vec::new();
    diff_element(a, b, &format!("/{}", a.name.local), &mut out);
    out
}

fn diff_element(a: &Element, b: &Element, path: &str, out: &mut Vec<Difference>) {
    if a.name != b.name {
        out.push(Difference {
            path: path.into(),
            detail: format!("element {} != {}", a.name, b.name),
        });
        return;
    }
    let keys: BTreeSet<&Name> = a.attributes.keys().chain(b.attributes.keys()).collect();
    for k in keys {
        match (a.attributes.get(k), b.attributes.get(k)) {
            (Some(x), Some(y)) if x == y => {}
            (x, y) => out.push(Difference {
                path: format!("{path}/@{k}"),
                detail: format!("{x:?} != {y:?}"),
            }),
        }
    }
    let n = a.children.len().max(b.children.len());
    for i in 0..n {
        match (a.children.get(i), b.children.get(i)) {
            (Some(Node::Element(x)), Some(Node::Element(y))) => {
                diff_element(x, y, &format!("{path}/{}[{i}]", x.name.local), out)
            }
            (Some(Node::Text(x)), Some(Node::Text(y))) if x == y => {}
            (x, y) => {
                out.push(Difference {
                    path: format!("{path}/[{i}]"),
                    detail: format!("{} != {}", describe(x), describe(y)),
                });
                return;
            }
        }
    }
}

fn describe(n: Option<&Node>) -> String {
    match n {
        None => "nothing".into(),
        Some(Node::Text(t)) => format!("text {t:?}"),
        Some(Node::Element(e)) => format!("element {}", e.name),
    }
}

/// Compares two XML documents.
pub fn diff_xml(a: &[u8], b: &[u8]) -> Result<Vec<Difference>, Error> {
    Ok(diff(&parse(a, None)?, &parse(b, None)?))
}

/// Compares two XML documents without mapping attribute values to a value space.
pub fn diff_xml_exact(a: &[u8], b: &[u8]) -> Result<Vec<Difference>, Error> {
    Ok(diff(&parse_exact(a)?, &parse_exact(b)?))
}

/// A difference between two packages, keyed by part name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartDifference {
    pub part: String,
    pub detail: String,
}

/// Compares two packages part by part.
pub fn diff_packages(a: &[u8], b: &[u8]) -> Result<Vec<PartDifference>, Error> {
    let pa = read_package(a)?;
    let pb = read_package(b)?;
    let mut out = Vec::new();
    let names: BTreeSet<&String> = pa.keys().chain(pb.keys()).collect();
    for name in names {
        if name.ends_with(".rels") {
            continue;
        }
        let (x, y) = match (pa.get(name), pb.get(name)) {
            (Some(x), Some(y)) => (x, y),
            (x, _) => {
                let side = if x.is_some() {
                    "only in the first package"
                } else {
                    "only in the second package"
                };
                out.push(PartDifference {
                    part: name.clone(),
                    detail: side.into(),
                });
                continue;
            }
        };
        if is_xml(name) {
            let ta = relationships_of(&pa, name).and_then(|r| parse(x, Some(&r)));
            let tb = relationships_of(&pb, name).and_then(|r| parse(y, Some(&r)));
            match (ta, tb) {
                (Ok(ta), Ok(tb)) => {
                    let d = if name == "[Content_Types].xml" {
                        diff_content_types(&ta, &tb)
                    } else {
                        diff(&ta, &tb)
                    };
                    out.extend(d.into_iter().map(|d| PartDifference {
                        part: name.clone(),
                        detail: d.to_string(),
                    }));
                }
                // A part that is not well-formed XML on either side compares by its bytes.
                (ta, tb) if x != y => out.push(PartDifference {
                    part: name.clone(),
                    detail: format!(
                        "not comparable as XML ({}; {}) and the bytes differ",
                        ta.err()
                            .map_or("first parses".into(), |e| format!("first: {e}")),
                        tb.err()
                            .map_or("second parses".into(), |e| format!("second: {e}"))
                    ),
                }),
                _ => {}
            }
        } else if x != y {
            out.push(PartDifference {
                part: name.clone(),
                detail: "bytes differ".into(),
            });
        }
    }
    Ok(out)
}

fn is_xml(name: &str) -> bool {
    name.ends_with(".xml") || name.ends_with(".vml")
}

fn read_package(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let mut zip =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| Error::Zip(e.to_string()))?;
    let mut parts = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| Error::Zip(e.to_string()))?;
        if f.is_dir() {
            continue;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        parts.insert(f.name().to_string(), data);
    }
    Ok(parts)
}

fn relationships_of(parts: &BTreeMap<String, Vec<u8>>, part: &str) -> Result<Relationships, Error> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels_name = if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    };
    let mut out = Relationships::new();
    let Some(bytes) = parts.get(&rels_name) else {
        return Ok(out);
    };
    let root = parse(bytes, None)?;
    for child in &root.children {
        let Node::Element(r) = child else { continue };
        let get = |k: &str| {
            r.attributes
                .get(&Name {
                    ns: String::new(),
                    local: k.into(),
                })
                .cloned()
                .unwrap_or_default()
        };
        let external = get("TargetMode") == "External";
        let target = if external {
            get("Target")
        } else {
            resolve(dir, &get("Target"))
        };
        out.insert(get("Id"), (get("Type"), target));
    }
    Ok(out)
}

fn resolve(dir: &str, target: &str) -> String {
    let mut segs: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        dir.split('/').filter(|s| !s.is_empty()).collect()
    };
    for s in target.trim_start_matches('/').split('/') {
        match s {
            ".." => {
                segs.pop();
            }
            "." | "" => {}
            s => segs.push(s),
        }
    }
    segs.join("/")
}

fn diff_content_types(a: &Element, b: &Element) -> Vec<Difference> {
    let set = |e: &Element| -> BTreeSet<String> {
        e.children
            .iter()
            .filter_map(|c| match c {
                Node::Element(x) => Some(format!("{}{:?}", x.name.local, x.attributes)),
                Node::Text(_) => None,
            })
            .collect()
    };
    let (sa, sb) = (set(a), set(b));
    sa.symmetric_difference(&sb)
        .map(|d| Difference {
            path: "/Types".into(),
            detail: format!("entry only on one side: {d}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

    #[test]
    fn prefixes_attribute_order_and_lexical_forms_are_normalized() {
        let x = format!(
            r#"<a:p xmlns:a="{A}"><a:pPr marL="0" algn="ctr" rtl="false"/>  <a:r><a:t> x </a:t></a:r></a:p>"#
        );
        let y = format!(
            r#"<d:p xmlns:d="{A}"><d:pPr rtl="0" algn="ctr" marL="00"/><d:r><d:t> x </d:t></d:r></d:p>"#
        );
        assert_eq!(diff_xml(x.as_bytes(), y.as_bytes()).unwrap(), vec![]);
    }

    #[test]
    fn percent_and_universal_measure_forms_equal_their_integers() {
        assert_eq!(normalize_value("50%"), "50000");
        assert_eq!(normalize_value("1in"), "914400");
        assert_eq!(normalize_value("2.5cm"), "900000");
        assert_eq!(normalize_value("accent1"), "accent1");
    }

    #[test]
    fn a_changed_value_a_lost_attribute_and_a_lost_child_are_reported() {
        let x = format!(
            r#"<a:p xmlns:a="{A}"><a:pPr algn="ctr" lvl="1"/><a:r><a:t>x</a:t></a:r></a:p>"#
        );
        let y = format!(r#"<a:p xmlns:a="{A}"><a:pPr algn="l"/></a:p>"#);
        let d = diff_xml(x.as_bytes(), y.as_bytes()).unwrap();
        assert!(d.iter().any(|d| d.path.ends_with("@algn")), "{d:?}");
        assert!(d.iter().any(|d| d.path.ends_with("@lvl")), "{d:?}");
        assert!(d.iter().any(|d| d.detail.contains("nothing")), "{d:?}");
    }

    #[test]
    fn text_inside_a_text_element_keeps_its_spaces() {
        let x = format!(r#"<a:t xmlns:a="{A}"> x</a:t>"#);
        let y = format!(r#"<a:t xmlns:a="{A}">x</a:t>"#);
        assert_eq!(diff_xml(x.as_bytes(), y.as_bytes()).unwrap().len(), 1);
    }

    #[test]
    fn ill_formed_parts_compare_by_bytes() {
        let pkg = |part: &[u8]| {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            zip.start_file("ppt/x.xml", zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, part).unwrap();
            zip.finish().unwrap().into_inner()
        };
        let bad = b"<a><b></a>";
        assert_eq!(diff_packages(&pkg(bad), &pkg(bad)).unwrap(), vec![]);
        assert_eq!(
            diff_packages(&pkg(bad), &pkg(b"<a><c></a>")).unwrap().len(),
            1
        );
    }

    #[test]
    fn relative_targets_resolve_against_the_source_part() {
        assert_eq!(
            resolve("ppt/slides", "../media/image1.png"),
            "ppt/media/image1.png"
        );
        assert_eq!(
            resolve("ppt", "/ppt/theme/theme1.xml"),
            "ppt/theme/theme1.xml"
        );
    }
}
