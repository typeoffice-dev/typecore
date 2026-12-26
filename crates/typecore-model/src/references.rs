//! Shape references whose shape is missing: an element that names a shape of its part by an
//! attribute, read against the ids the part's elements state.

use std::collections::HashSet;

/// Whether `value` is the id of a VML shape of the part's legacy drawing
/// (`_x0000_s1026`: the escaped NUL character, a letter and a number). A reference field typed
/// as a shape id (`p:oleObj@spid`) holds one where the shape is drawn in VML; it names no
/// DrawingML shape of the part, so it is neither a shape number nor a key.
pub fn is_vml_shape_id(value: &str) -> bool {
    value
        .strip_prefix("_x0000_")
        .and_then(|rest| {
            let mut chars = rest.chars();
            chars.next().filter(char::is_ascii_alphabetic)?;
            let number = chars.as_str();
            (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(())
        })
        .is_some()
}

/// A shape reference that names no shape of its part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dangling {
    /// The element, as `p:spTgt`.
    pub element: &'static str,
    /// The attribute that names the shape.
    pub attribute: &'static str,
    /// The shape id it names.
    pub id: String,
}

/// Every reference of a part's XML, by the `references` rules (an element and the attribute
/// that names a shape), whose id no `id_element` of the part states, in document order.
/// `id_element` is the start of the element that states a shape's id, as `"<p:cNvPr "`. A
/// reference to a VML shape ([`is_vml_shape_id`]) names no such element and is not reported.
pub fn dangling_in(
    xml: &str,
    id_element: &str,
    references: &'static [(&'static str, &'static str)],
) -> Vec<Dangling> {
    let ids: HashSet<&str> = xml
        .split(id_element)
        .skip(1)
        .filter_map(|tag| attribute(tag, "id"))
        .collect();
    let mut found: Vec<(usize, Dangling)> = Vec::new();
    for (element, attr) in references {
        let open = format!("<{element}");
        for (at, _) in xml.match_indices(&open) {
            let tag = &xml[at + open.len()..];
            // The element itself, not one whose name only starts the same.
            if !tag.starts_with([' ', '/', '>']) {
                continue;
            }
            let Some(id) = attribute(tag, attr) else {
                continue;
            };
            if !ids.contains(id) && !is_vml_shape_id(id) {
                found.push((
                    at,
                    Dangling {
                        element,
                        attribute: attr,
                        id: id.to_string(),
                    },
                ));
            }
        }
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, d)| d).collect()
}

/// The value of `name` in the start tag that `tag` begins.
fn attribute<'x>(tag: &'x str, name: &str) -> Option<&'x str> {
    let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
    let key = format!("{name}=\"");
    tag.match_indices(&key)
        .find(|(at, _)| *at == 0 || tag[..*at].ends_with(char::is_whitespace))
        .and_then(|(at, _)| tag[at + key.len()..].split('"').next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vml_shape_id_is_the_escaped_nul_a_letter_and_a_number() {
        for (id, vml) in [
            ("_x0000_s1026", true),
            ("_x0000_i1", true),
            ("_x0000_s", false),
            ("_x0000_", false),
            ("_x0000_s10a", false),
            ("x0000_s1", false),
            ("1026", false),
            ("", false),
            ("title", false),
        ] {
            assert_eq!(is_vml_shape_id(id), vml, "{id:?}");
        }
    }
}
