//! Comparing two element trees.

use super::*;

/// Maps a lexical form to a canonical form of its value space.
pub fn normalize_value(v: &str) -> String {
    match v {
        "true" | "on" => return "1".into(),
        "false" | "off" => return "0".into(),
        _ => {}
    }
    if let Some(num) = v.strip_suffix('%')
        && let Ok(x) = num.parse::<f64>()
    {
        return canonical_number(x * 1000.0);
    }
    for (unit, emu) in [
        ("in", 914400.0),
        ("cm", 360000.0),
        ("mm", 36000.0),
        ("pt", 12700.0),
        ("pc", 152400.0),
        ("pi", 152400.0),
    ] {
        if let Some(num) = v.strip_suffix(unit)
            && let Ok(x) = num.parse::<f64>()
        {
            return canonical_number(x * emu);
        }
    }
    let looks_numeric = !v.is_empty()
        && v.bytes()
            .all(|b| b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.');
    if looks_numeric && let Ok(x) = v.parse::<f64>() {
        return canonical_number(x);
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
