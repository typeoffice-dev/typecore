//! The markup compatibility attributes of an element (`mc:Ignorable` and the others whose
//! values list prefixes, ECMA-376 Part 3) as the prop `markupCompatibility` every component
//! takes: `{ ignorable: "mv", preserveAttributes: "mv:*", namespaces: { mv: "urn:..." } }`.
//! `namespaces` declares the prefixes the lists name that the namespace table does not bind
//! to the same namespace, which the element declares even when nothing in it uses them.

use std::collections::{BTreeMap, BTreeSet};

use typecore_ooxml::{MC, MC_PREFIX_LISTS, uri_of};

use crate::node::Prop;

/// The prop every component takes for its element's markup compatibility attributes.
pub const MARKUP_COMPATIBILITY: &str = "markupCompatibility";

/// The prop that declares the prefixes the lists name.
const NAMESPACES: &str = "namespaces";

/// The prop of a markup compatibility attribute: its local name with a lower-case initial.
fn prop_of(local: &str) -> String {
    let mut chars = local.chars();
    chars
        .next()
        .map(|c| c.to_ascii_lowercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

/// The prefixes a list names: element and attribute names (`mv:*`) give their prefix.
fn named(list: &str) -> impl Iterator<Item = &str> {
    list.split_whitespace()
        .map(|t| t.split(':').next().unwrap_or(t))
}

/// The prefix the attributes `attrs` (qualified name and value, declarations included) bind
/// to the markup compatibility namespace.
pub fn prefix(attrs: &[(String, String)]) -> Option<String> {
    attrs
        .iter()
        .find_map(|(q, v)| {
            q.strip_prefix("xmlns:")
                .filter(|_| v == MC)
                .map(str::to_string)
        })
        .or_else(|| (uri_of("mc") == Some(MC)).then(|| "mc".to_string()))
}

/// Whether `qname`, on an element that binds `mc` to the markup compatibility namespace
/// ([`prefix`]), is an attribute this prop takes.
pub fn is_attribute(mc: Option<&str>, qname: &str) -> bool {
    qname
        .split_once(':')
        .is_some_and(|(prefix, local)| mc == Some(prefix) && MC_PREFIX_LISTS.contains(&local))
}

/// The prop an element with the attributes `attrs` takes, or `None` when it carries no
/// markup compatibility attribute.
pub fn read(attrs: &[(String, String)]) -> Option<Prop> {
    let mut out: BTreeMap<String, Prop> = BTreeMap::new();
    let mut prefixes: BTreeSet<&str> = BTreeSet::new();
    let mc = prefix(attrs);
    for (qname, value) in attrs {
        if !is_attribute(mc.as_deref(), qname) {
            continue;
        }
        let local = qname.split_once(':').map_or(qname.as_str(), |(_, l)| l);
        prefixes.extend(named(value));
        out.insert(prop_of(local), Prop::String(value.clone()));
    }
    if out.is_empty() {
        return None;
    }
    let declared: BTreeMap<String, Prop> = attrs
        .iter()
        .filter_map(|(q, v)| {
            let p = q.strip_prefix("xmlns:")?;
            (prefixes.contains(p) && uri_of(p) != Some(v.as_str()))
                .then(|| (p.to_string(), Prop::String(v.clone())))
        })
        .collect();
    if !declared.is_empty() {
        out.insert(NAMESPACES.into(), Prop::Object(declared));
    }
    Some(Prop::Object(out))
}

/// The attributes `value` writes, each as a qualified name and value, declarations last; or
/// why it does not have the form the prop takes.
pub fn write(value: &Prop) -> Result<Vec<(String, String)>, String> {
    let form = "markupCompatibility is { ignorable, processContent, mustUnderstand, \
                preserveElements, preserveAttributes: string, namespaces: { prefix: uri } }";
    let Prop::Object(props) = value else {
        return Err(form.into());
    };
    let mut attrs = Vec::new();
    let mut prefixes: BTreeSet<String> = BTreeSet::new();
    for local in MC_PREFIX_LISTS {
        match props.get(&prop_of(local)) {
            None => {}
            Some(Prop::String(list)) => {
                prefixes.extend(named(list).map(str::to_string));
                attrs.push((format!("mc:{local}"), list.clone()));
            }
            Some(_) => return Err(form.into()),
        }
    }
    let declared = match props.get(NAMESPACES) {
        None => BTreeMap::new(),
        Some(Prop::Object(n)) => n.clone(),
        Some(_) => return Err(form.into()),
    };
    for name in props.keys() {
        if name != NAMESPACES && !MC_PREFIX_LISTS.iter().any(|l| prop_of(l) == *name) {
            return Err(format!("markupCompatibility has no prop {name:?}"));
        }
    }
    for p in &prefixes {
        if !declared.contains_key(p) && uri_of(p).is_none() {
            return Err(format!(
                "markupCompatibility names the prefix {p}, which namespaces does not declare"
            ));
        }
    }
    for (p, uri) in declared {
        let Prop::String(uri) = uri else {
            return Err(form.into());
        };
        if !prefixes.contains(&p) {
            return Err(format!(
                "markupCompatibility declares the prefix {p}, which no list names"
            ));
        }
        attrs.push((format!("xmlns:{p}"), uri));
    }
    Ok(attrs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(q, v)| (q.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_attributes_and_the_declarations_they_need_read_and_write_back() {
        let read_from = attrs(&[
            ("xmlns:mc", MC),
            ("xmlns:mv", "urn:schemas-microsoft-com:mac:vml"),
            ("mc:Ignorable", "mv"),
            ("mc:PreserveAttributes", "mv:*"),
            ("saveSubsetFonts", "1"),
        ]);
        let prop = read(&read_from).expect("the prop");
        let Prop::Object(o) = &prop else {
            panic!("an object")
        };
        assert_eq!(o.get("ignorable"), Some(&Prop::String("mv".into())));
        assert_eq!(
            o.get("preserveAttributes"),
            Some(&Prop::String("mv:*".into()))
        );
        let mc = prefix(&read_from);
        assert!(is_attribute(mc.as_deref(), "mc:Ignorable"));
        assert!(!is_attribute(mc.as_deref(), "saveSubsetFonts"));
        assert_eq!(
            write(&prop).unwrap(),
            attrs(&[
                ("mc:Ignorable", "mv"),
                ("mc:PreserveAttributes", "mv:*"),
                ("xmlns:mv", "urn:schemas-microsoft-com:mac:vml"),
            ])
        );
    }

    #[test]
    fn a_prefix_the_table_binds_needs_no_declaration_and_an_unbound_one_is_refused() {
        let prop = read(&attrs(&[("mc:Ignorable", "p14")])).expect("the prop");
        assert_eq!(write(&prop).unwrap(), attrs(&[("mc:Ignorable", "p14")]));
        let mut o = BTreeMap::new();
        o.insert("ignorable".to_string(), Prop::String("zz".into()));
        assert!(write(&Prop::Object(o)).is_err());
        assert_eq!(read(&attrs(&[("saveSubsetFonts", "1")])), None);
    }
}
