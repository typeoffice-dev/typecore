//! Preserved parts and typed targets.

use slideglance_ooxml::ExtensionSet;

use super::*;

/// A node read with what no type declares kept as written.
#[derive(Debug, Clone, PartialEq)]
pub struct PreservingRead {
    pub node: Node,
    /// What could not be expressed, by element path.
    pub problems: Vec<String>,
    /// The preserved files.
    pub preserved: Vec<PreservedFile>,
}

/// XML no type declares, kept as written in a file of the deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservedFile {
    /// The file's deck path, under `preserved/`.
    pub path: String,
    pub xml: String,
    /// The complex type of the element the XML sits in.
    pub parent: String,
}

/// The field, and the variant of a choice field, that an element named `qname` fills.
/// The field and variant an element `e` inside a `ty` fills, or `None` when it is kept as
/// written: `ty` declares no such element, or `e` is a simple-content element carrying an
/// attribute its value would drop (any but the field's value attribute), which the model
/// keeps whole as well.
pub(super) fn typed_target(
    extensions: Option<&ExtensionSet>,
    ty: &TypeBinding,
    e: &Element,
) -> Option<(usize, Option<usize>)> {
    let (i, variant) = target(ty, &e.name)?;
    let f = &ty.fields[i];
    let variant = match (variant, f.choice) {
        (Some(j), Some(choice)) => Some(by_content(extensions, choice(), j, e)),
        _ => variant,
    };
    let (element, value_attr) = match (variant, f.choice) {
        (Some(j), Some(choice)) => {
            let v = choice().variants[j];
            (v.element(extensions), v.value_attr)
        }
        _ => (f.element, f.value_attr),
    };
    (element.is_some() || e.simple_value(value_attr).is_some()).then_some((i, variant))
}

/// Of the variants named like variant `first`, the first whose type declares every child
/// element of `e`, as the model's reader picks one (`c16:filteredLitCache` is three types);
/// `first` when none does or it is the only one.
fn by_content(
    extensions: Option<&ExtensionSet>,
    choice: ChoiceBinding,
    first: usize,
    e: &Element,
) -> usize {
    let name = choice.variants[first].xml;
    let children: Vec<&str> = e
        .content
        .iter()
        .filter_map(|c| match c {
            Content::Element(x) => Some(x.name.as_str()),
            Content::Text(_) => None,
        })
        .collect();
    choice
        .variants
        .iter()
        .enumerate()
        .filter(|(_, v)| v.xml == name)
        .find(|(_, v)| {
            v.element(extensions)
                .is_some_and(|b| children.iter().all(|c| b().declares_qname(c)))
        })
        .map_or(first, |(j, _)| j)
}

/// Whether `xml`, kept as written inside a `ty` and rooted at `root`, is an element `ty`
/// writes as a prop or a child instead, the variants read through `extensions`.
pub fn writes_typed(
    extensions: Option<&ExtensionSet>,
    ty: &TypeBinding,
    root: &str,
    xml: &str,
) -> bool {
    match parse(xml) {
        Ok(e) => typed_target(extensions, ty, &e).is_some(),
        Err(_) => target(ty, root).is_some(),
    }
}

pub(super) fn target(ty: &TypeBinding, qname: &str) -> Option<(usize, Option<usize>)> {
    ty.fields
        .iter()
        .enumerate()
        .find_map(|(i, f)| match f.kind {
            FieldKind::Child if f.xml == qname => Some((i, None)),
            FieldKind::Choice => f.choice.and_then(|c| {
                c().variants
                    .iter()
                    .position(|v| v.xml == qname)
                    .map(|j| (i, Some(j)))
            }),
            _ => None,
        })
}
