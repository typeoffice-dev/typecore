//! Property names, escaping and the shape reference table.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::*;

/// The node that writes `mc:AlternateContent`, and its branches.
pub const ALTERNATE_CONTENT: &str = "AlternateContent";
pub const CHOICE: &str = "Choice";
pub const FALLBACK: &str = "Fallback";
/// The text body a shape's or a cell's paragraphs gather into.
pub const TEXT_BODY: &str = "a:CT_TextBody";
/// The node that writes XML kept as written, from a file of the deck.
pub const PRESERVED: &str = "Preserved";

/// Attributes of DrawingML elements that name a shape of the same part: a connector's ends and
/// a camera tool. A deck writes the shape's key there. A product's registration adds the rows
/// of its own elements ([`crate::ProductComponents::shape_references`]); a row is in one table
/// only, and [`crate::Registry::shape_references`] reads both. Every other schema field typed as
/// a shape id either declares one (`a:CT_NonVisualDrawingProps@id`) or names a VML shape of the
/// legacy drawing (`a14:CT_CompatExt`, `com14:CT_CompatShape`, `comp:CT_Compat`); the schema
/// walk test in `shape_references.rs` holds that list.
pub const SHAPE_REFERENCES: &[(&str, &str)] =
    &[("a:CT_Connection", "id"), ("a14:CT_CameraTool", "spid")];

/// What stands for a `)` of a key inside a shape reference's placeholder, which a `)` ends: a
/// character no XML document holds.
pub(super) const CLOSING: char = '\u{1}';

/// The placeholder a shape reference takes until the part is written. The attribute it is the
/// value of is escaped as every attribute is, once, so the key is taken as it is here.
pub(super) fn shape_token(key: &str) -> String {
    format!("@shape({})", key.replace(')', &CLOSING.to_string()))
}

/// `key` as the placeholder of a reference to it stands in the written part.
pub(super) fn shape_key(key: &str) -> String {
    escape(&key.replace(')', &CLOSING.to_string()))
}

/// Escapes text and attribute values.
pub(super) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    escape_into(&mut out, s);
    out
}

/// Writes `s` escaped ([`escape`]) at the end of `out`.
pub(super) fn escape_into(out: &mut String, s: &str) {
    let mut rest = s;
    while let Some(at) = rest.find(['&', '<', '>', '"']) {
        let (plain, marked) = rest.split_at(at);
        out.push_str(plain);
        out.push_str(match marked.as_bytes()[0] {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            _ => "&quot;",
        });
        rest = &marked[1..];
    }
    out.push_str(rest);
}

/// `sld_sz` → `sldSz`, `type_` → `type`.
pub fn prop_name(field: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in field.trim_end_matches('_').chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// `SolidFill` → `solidFill`.
pub fn variant_prop_name(variant: &str) -> String {
    let mut chars = variant.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `a:hue` → `aHue`.
fn qualified_prop_name(xml: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in xml.chars() {
        if c == ':' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Every prop a type takes and what it fills: a field by its name in camel case, a choice
/// variant by its name in camel case, or by its qualified XML name (`aHue`) when a field
/// or an earlier variant already has that name. A repeated choice also takes its field's
/// name, with its variants in order (`choice: [{ set: … }, { animEffect: … }]`), for a
/// list whose variants are mixed.
fn computed_prop_names(ty: &TypeBinding) -> Vec<(String, Target)> {
    let mut out: Vec<(String, Target)> = ty
        .fields
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            matches!(f.kind, FieldKind::Attribute | FieldKind::Child)
                || (f.kind == FieldKind::Choice && f.many)
        })
        .map(|(i, f)| (prop_name(f.field), Target::Field(i)))
        .collect();
    for (i, f) in ty.fields.iter().enumerate() {
        if let (FieldKind::Choice, Some(choice)) = (f.kind, f.choice) {
            for (j, v) in choice().variants.iter().enumerate() {
                let plain = variant_prop_name(v.variant);
                let name = if out.iter().any(|(n, _)| *n == plain) {
                    qualified_prop_name(v.xml)
                } else {
                    plain
                };
                if !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, Target::Variant(i, j)));
                }
            }
        }
    }
    out
}

/// [`computed_prop_names`] of `ty`, worked out once per type for the process: the names of a
/// type are the same on every read and write of an element of it, which a deck's build does
/// for each element.
pub fn prop_names(ty: &TypeBinding) -> Arc<[(String, Target)]> {
    type Names = Arc<[(String, Target)]>;
    static NAMES: OnceLock<Mutex<HashMap<usize, Names>>> = OnceLock::new();
    // A type is identified by where its static field list stands.
    let key = ty.fields.as_ptr() as usize;
    let cache = NAMES.get_or_init(Default::default);
    if let Some(names) = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
    {
        return Arc::clone(names);
    }
    let names: Names = computed_prop_names(ty).into();
    cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, Arc::clone(&names));
    names
}

/// The variants of the repeated choice field `i`, in the order a list of single-entry
/// objects gives them.
pub(super) fn ordered_variants<'p>(
    ty: &TypeBinding,
    i: usize,
    value: &'p Prop,
) -> Result<Vec<(usize, &'p Prop)>, String> {
    let Prop::List(items) = value else {
        return Err("is a list of { variant: value }".into());
    };
    let names = prop_names(ty);
    items
        .iter()
        .map(|item| {
            let Prop::Object(o) = item else {
                return Err("each entry is { variant: value }".into());
            };
            let mut entries = o.iter();
            let (Some((name, v)), None) = (entries.next(), entries.next()) else {
                return Err("each entry names one variant".into());
            };
            names
                .iter()
                .find_map(|(n, t)| match t {
                    Target::Variant(f, j) if *f == i && n == name => Some((*j, v)),
                    _ => None,
                })
                .ok_or_else(|| format!("{name:?} is not one of its variants"))
        })
        .collect()
}

/// The prop that writes the choice variant whose element is `xml`.
pub fn variant_prop(ty: &TypeBinding, xml: &str) -> Option<String> {
    prop_names(ty)
        .iter()
        .find_map(|(name, target)| match *target {
            Target::Variant(i, j) => ty.fields[i]
                .choice
                .and_then(|c| (c().variants[j].xml == xml).then(|| name.clone())),
            Target::Field(_) => None,
        })
}

/// The prop or child a field is written from, for a message.
pub(super) fn field_label(f: &FieldBinding) -> String {
    match f.kind {
        FieldKind::Choice => "choice".to_string(),
        _ => prop_name(f.field),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_model::schema::a;
    use typecore_ooxml::Bound;

    #[test]
    fn the_names_of_a_type_are_worked_out_once() {
        let ty = <a::ShapeProperties as Bound>::binding();
        let first = prop_names(&ty);
        assert!(first.iter().any(|(_, t)| matches!(t, Target::Variant(..))));
        // The same worked-out list answers every later read and write of the type.
        assert!(Arc::ptr_eq(&first, &prop_names(&ty)));
        let other = <a::Transform2D as Bound>::binding();
        assert!(!Arc::ptr_eq(&first, &prop_names(&other)));
        assert_eq!(
            first.as_ref(),
            computed_prop_names(&ty).as_slice(),
            "the names are those the type has"
        );
    }
}
