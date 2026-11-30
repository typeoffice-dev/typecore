//! JSON files (`serde_json`) and the paths a deck writes into them: keys joined by `.` and
//! array items as `[n]` (`items[2].name`).

use serde_json::Value as Json;

use crate::DataError;

pub(crate) fn read(bytes: &[u8]) -> Result<Json, DataError> {
    serde_json::from_slice(bytes).map_err(|e| DataError::format(format!("not JSON: {e}")))
}

/// One step of a path.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    Key(String),
    Index(usize),
}

/// Reads a path: keys joined by `.`, an index as `[n]`.
pub(crate) fn parse_path(path: &str) -> Result<Vec<Step>, String> {
    let mut out = Vec::new();
    let mut key = String::new();
    let mut chars = path.chars().peekable();
    let bad = || format!("{path:?} is not a JSON path (keys joined by `.`, items as `[n]`)");
    while let Some(c) = chars.next() {
        match c {
            '.' => {
                if key.is_empty() && !matches!(out.last(), Some(Step::Index(_))) {
                    return Err(bad());
                }
                if !key.is_empty() {
                    out.push(Step::Key(std::mem::take(&mut key)));
                }
            }
            '[' => {
                if !key.is_empty() {
                    out.push(Step::Key(std::mem::take(&mut key)));
                }
                let mut digits = String::new();
                for d in chars.by_ref() {
                    if d == ']' {
                        break;
                    }
                    digits.push(d);
                }
                out.push(Step::Index(digits.parse().map_err(|_| bad())?));
            }
            c => key.push(c),
        }
    }
    if !key.is_empty() {
        out.push(Step::Key(key));
    }
    if out.is_empty() || path.ends_with('.') {
        return Err(bad());
    }
    Ok(out)
}

/// The value at `path`; the error says which step finds nothing.
pub(crate) fn at<'j>(json: &'j Json, path: &str) -> Result<&'j Json, (String, Vec<String>)> {
    let steps = parse_path(path).map_err(|e| (e, Vec::new()))?;
    let mut here = json;
    let mut walked = String::new();
    for step in steps {
        here = match (&step, here) {
            (Step::Key(k), Json::Object(map)) => match map.get(k) {
                Some(v) => v,
                None => {
                    return Err((
                        format!("{path:?}: {} has no key {k:?}", place(&walked)),
                        map.keys().cloned().collect(),
                    ));
                }
            },
            (Step::Index(i), Json::Array(items)) => match items.get(*i) {
                Some(v) => v,
                None => {
                    return Err((
                        format!(
                            "{path:?}: {} has {} items, no [{i}]",
                            place(&walked),
                            items.len()
                        ),
                        Vec::new(),
                    ));
                }
            },
            (_, other) => {
                let kind = match other {
                    Json::Object(_) => "an object",
                    Json::Array(_) => "an array",
                    Json::String(_) => "a string",
                    Json::Number(_) => "a number",
                    Json::Bool(_) => "a truth value",
                    Json::Null => "null",
                };
                return Err((
                    format!("{path:?}: {} is {kind}", place(&walked)),
                    Vec::new(),
                ));
            }
        };
        match step {
            Step::Key(k) if walked.is_empty() => walked = k,
            Step::Key(k) => walked = format!("{walked}.{k}"),
            Step::Index(i) => walked = format!("{walked}[{i}]"),
        }
    }
    Ok(here)
}

fn place(walked: &str) -> String {
    if walked.is_empty() {
        "the file".to_string()
    } else {
        walked.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_walks_keys_and_items() {
        let json: Json =
            serde_json::from_str(r#"{"revenue":{"q3":12.5},"items":[{"name":"a"},{"name":"b"}]}"#)
                .unwrap();
        assert_eq!(at(&json, "revenue.q3").unwrap(), &Json::from(12.5));
        assert_eq!(at(&json, "items[1].name").unwrap(), &Json::from("b"));
        let (message, keys) = at(&json, "revenue.q4").unwrap_err();
        assert!(message.contains("no key \"q4\""), "{message}");
        assert_eq!(keys, vec!["q3".to_string()]);
        assert!(at(&json, "items[5]").is_err());
        assert!(at(&json, "revenue..q3").is_err());
        assert!(at(&json, "").is_err());
    }
}
