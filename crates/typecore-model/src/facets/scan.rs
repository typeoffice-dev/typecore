//! The facet check of a part's XML: every attribute and simple child element whose binding
//! has a row, checked as [`FacetTables::check`] and [`FacetTables::check_child`] check an
//! authored value. A deck read from a package goes through no registry, so this is where its
//! values meet the tables.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::{ExtensionSet, FieldKind, TypeBinding, attribute_value, reference_text};

use super::{FacetTables, FacetViolation};

/// A value outside its simple type, with the path of the element that holds it
/// (`p:sld/p:cSld/p:spTree/p:sp/p:txBody/a:p/a:r/a:rPr`).
#[derive(Debug, Clone, PartialEq)]
pub struct Scanned {
    pub path: String,
    pub violation: FacetViolation,
}

/// What an open element is: one of a bound type, a simple element of a bound type collecting
/// its text, or one the bindings do not describe, whose content is not checked.
enum Frame {
    Typed(TypeBinding),
    Simple {
        owner: &'static str,
        name: String,
        text: String,
    },
    Unbound,
}

/// The values of the part `xml` outside their simple types, in document order, at most the
/// first `most` elements' that hold one. The root
/// element is of `root`'s type; an element no binding describes is passed over with its
/// content, and the branches of `mc:AlternateContent` hold children of the type that holds
/// it. A product's element at a shared position is bound through `extensions`, and values
/// are checked against `facets`. XML that does not parse ends the scan at that point.
pub fn scan(
    xml: &str,
    root: TypeBinding,
    extensions: Option<&ExtensionSet>,
    facets: &FacetTables,
    most: usize,
) -> Vec<Scanned> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<(String, Frame)> = Vec::new();
    let mut out = Vec::new();
    while let Ok(event) = reader.read_event() {
        if out.len() >= most {
            break;
        }
        match event {
            Event::Start(e) => {
                let frame = open(&e, &stack, root, extensions, facets, &mut out);
                stack.push((name_of(&e), frame));
            }
            Event::Empty(e) => {
                let frame = open(&e, &stack, root, extensions, facets, &mut out);
                stack.push((name_of(&e), frame));
                close(&mut stack, facets, &mut out);
            }
            Event::Text(t) => {
                if let Some((_, Frame::Simple { text, .. })) = stack.last_mut() {
                    text.push_str(&t);
                }
            }
            // A reference is its own event; one that does not resolve is kept as written.
            Event::GeneralRef(r) => {
                if let Some((_, Frame::Simple { text, .. })) = stack.last_mut() {
                    match reference_text(&r) {
                        Ok(Some(s)) => text.push_str(&s),
                        _ => text.push_str(&format!("&{};", &*r)),
                    }
                }
            }
            Event::CData(t) => {
                if let Some((_, Frame::Simple { text, .. })) = stack.last_mut() {
                    text.push_str(&t);
                }
            }
            Event::End(_) => close(&mut stack, facets, &mut out),
            Event::Eof => break,
            _ => {}
        }
    }
    out
}

fn name_of(e: &BytesStart) -> String {
    e.name().as_ref().to_owned()
}

fn path(stack: &[(String, Frame)]) -> String {
    stack
        .iter()
        .map(|(n, _)| n.as_str())
        .collect::<Vec<_>>()
        .join("/")
}

/// The frame of the element `e` opens under `stack`, checking its attributes when its type
/// is bound, and its value attribute when it is a simple element that holds one.
fn open(
    e: &BytesStart,
    stack: &[(String, Frame)],
    root: TypeBinding,
    extensions: Option<&ExtensionSet>,
    facets: &FacetTables,
    out: &mut Vec<Scanned>,
) -> Frame {
    let name = name_of(e);
    let parent = match stack.last() {
        None => {
            check_attributes(e, root, stack, &name, facets, out);
            return Frame::Typed(root);
        }
        Some((_, Frame::Typed(t))) => *t,
        Some(_) => return Frame::Unbound,
    };
    if matches!(
        name.as_str(),
        "mc:AlternateContent" | "mc:Choice" | "mc:Fallback"
    ) {
        return Frame::Typed(parent);
    }
    let Some((element, value_attr)) = child(parent, &name, extensions) else {
        return Frame::Unbound;
    };
    if let Some(element) = element {
        let ty = element();
        check_attributes(e, ty, stack, &name, facets, out);
        return Frame::Typed(ty);
    }
    // A simple element holds its value in its value attribute where it has one, as producers
    // write it (`<cx:axisId val="0"/>`), and as text otherwise.
    match value_attr.and_then(|attr| attribute(e, attr)) {
        Some(value) => {
            if let Err(violation) = facets.check_child(parent.ct, &name, &value) {
                out.push(Scanned {
                    path: format!("{}/{name}", path(stack)),
                    violation,
                });
            }
            Frame::Unbound
        }
        None => Frame::Simple {
            owner: parent.ct,
            name,
            text: String::new(),
        },
    }
}

/// Ends the innermost element: a simple element's text is checked.
fn close(stack: &mut Vec<(String, Frame)>, facets: &FacetTables, out: &mut Vec<Scanned>) {
    let Some((_, frame)) = stack.pop() else {
        return;
    };
    if let Frame::Simple { owner, name, text } = frame
        && let Err(violation) = facets.check_child(owner, &name, &text)
    {
        out.push(Scanned {
            path: format!("{}/{name}", path(stack)),
            violation,
        });
    }
}

/// The element type and value attribute of the child element `name` of `ty`, as a field or
/// as a variant of one of its choices, a product's element bound through `extensions`;
/// `None` when `ty` declares no such child.
#[allow(clippy::type_complexity)]
fn child(
    ty: TypeBinding,
    name: &str,
    extensions: Option<&ExtensionSet>,
) -> Option<(Option<fn() -> TypeBinding>, Option<&'static str>)> {
    ty.fields.iter().find_map(|f| match f.kind {
        FieldKind::Child if f.xml == name => Some((f.element, f.value_attr)),
        FieldKind::Choice => f.choice.and_then(|c| {
            c().variants
                .iter()
                .find(|v| v.xml == name)
                .map(|v| (v.element(extensions), v.value_attr))
        }),
        _ => None,
    })
}

/// Checks every attribute of `e` that `ty` binds.
fn check_attributes(
    e: &BytesStart,
    ty: TypeBinding,
    stack: &[(String, Frame)],
    name: &str,
    facets: &FacetTables,
    out: &mut Vec<Scanned>,
) {
    for a in e.attributes().with_checks(false).flatten() {
        let key = a.key.as_ref().to_owned();
        let bound = ty
            .fields
            .iter()
            .any(|f| f.kind == FieldKind::Attribute && f.xml == key);
        if !bound {
            continue;
        }
        let value = match attribute_value(&a) {
            Ok(v) => v.into_owned(),
            Err(_) => a.value.clone().into_owned(),
        };
        if let Err(violation) = facets.check(ty.ct, &key, &value) {
            let prefix = path(stack);
            let path = if prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{prefix}/{name}")
            };
            out.push(Scanned { path, violation });
        }
    }
}

/// The unescaped value of the attribute `key` of `e`.
fn attribute(e: &BytesStart, key: &str) -> Option<String> {
    e.attributes()
        .with_checks(false)
        .flatten()
        .find(|a| a.key.as_ref() == key)
        .map(|a| match attribute_value(&a) {
            Ok(v) => v.into_owned(),
            Err(_) => a.value.clone().into_owned(),
        })
}
