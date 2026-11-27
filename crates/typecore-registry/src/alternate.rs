//! The namespaces an `mc:Choice` requires that the namespace table does not name.
//!
//! PowerPoint writes an extended chart's frame in a branch that requires `cx1`
//! (`http://schemas.microsoft.com/office/drawing/2015/9/8/chartex`), a namespace that
//! exists only to be required and is declared on the `mc:Choice` itself. A `Choice` keeps
//! such declarations in its `namespaces` prop, by prefix, and is written with them.

use std::collections::BTreeMap;

use crate::node::Prop;

/// The `namespaces` prop of a `Choice` read with `attrs` and requiring `requires`: each
/// required prefix the namespace table lacks, with the URI the branch declares for it.
pub fn undeclared_namespaces(requires: &str, attrs: &[(String, String)]) -> Option<Prop> {
    let found: BTreeMap<String, Prop> = requires
        .split_whitespace()
        .filter(|prefix| slideglance_ooxml::uri_of(prefix).is_none())
        .filter_map(|prefix| {
            let key = format!("xmlns:{prefix}");
            attrs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, uri)| (prefix.to_string(), Prop::String(uri.clone())))
        })
        .collect();
    (!found.is_empty()).then_some(Prop::Object(found))
}

/// The declarations an `mc:Choice` requiring `requires` writes on itself from its
/// `namespaces` prop, and the required prefixes left for the part's root to declare.
pub fn choice_declarations(requires: &str, namespaces: Option<&Prop>) -> (String, Vec<String>) {
    let own = match namespaces {
        Some(Prop::Object(map)) => Some(map),
        _ => None,
    };
    let mut declarations = String::new();
    let mut rest = Vec::new();
    for prefix in requires.split_whitespace() {
        match own.and_then(|m| m.get(prefix)) {
            Some(Prop::String(uri)) if slideglance_ooxml::uri_of(prefix).is_none() => {
                declarations.push_str(&format!(" xmlns:{prefix}=\"{}\"", escape(uri)));
            }
            _ => rest.push(prefix.to_string()),
        }
    }
    (declarations, rest)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CX1: &str = "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex";

    #[test]
    fn a_required_prefix_the_table_lacks_keeps_its_declaration() {
        let attrs = vec![
            ("xmlns:cx1".to_string(), CX1.to_string()),
            ("Requires".to_string(), "cx1".to_string()),
        ];
        let namespaces = undeclared_namespaces("cx1", &attrs);
        assert_eq!(
            namespaces,
            Some(Prop::Object(BTreeMap::from([(
                "cx1".to_string(),
                Prop::String(CX1.to_string())
            )])))
        );
        let (declarations, rest) = choice_declarations("cx1", namespaces.as_ref());
        assert_eq!(declarations, format!(" xmlns:cx1=\"{CX1}\""));
        assert!(rest.is_empty());
    }

    #[test]
    fn a_prefix_the_table_names_is_left_to_the_root() {
        let attrs = vec![(
            "xmlns:p14".to_string(),
            "http://schemas.microsoft.com/office/powerpoint/2010/main".to_string(),
        )];
        assert_eq!(undeclared_namespaces("p14", &attrs), None);
        let (declarations, rest) = choice_declarations("p14", None);
        assert_eq!(declarations, "");
        assert_eq!(rest, vec!["p14".to_string()]);
    }
}
