//! Reading the OMML tree: qualified names, children, settings and their values.

use super::*;

/// Whether a node is an OMML element: one in the Office Math namespace, or
/// one in no namespace at all, which is what a fragment written without a
/// prefix looks like.
pub(super) fn is_math(node: Node<'_, '_>) -> bool {
    node.is_element() && matches!(node.tag_name().namespace(), None | Some(MATH_NS))
}

/// The first OMML element with that name anywhere under `node`, `node`
/// itself included.
pub(super) fn find_first<'a, 'i>(node: Node<'a, 'i>, qualified: &str) -> Option<Node<'a, 'i>> {
    let local = local_part(qualified);
    node.descendants()
        .find(|found| is_math(*found) && found.tag_name().name() == local)
}

/// The first OMML child with that name.
pub(super) fn child<'a, 'i>(parent: Node<'a, 'i>, qualified: &str) -> Option<Node<'a, 'i>> {
    let local = local_part(qualified);
    parent
        .children()
        .find(|found| is_math(*found) && found.tag_name().name() == local)
}

/// Every OMML child with that name, in document order.
pub(super) fn named<'a, 'i>(parent: Node<'a, 'i>, qualified: &str) -> Vec<Node<'a, 'i>> {
    let local = local_part(qualified);
    parent
        .children()
        .filter(|found| is_math(*found) && found.tag_name().name() == local)
        .collect()
}

/// The named setting inside a properties block that may be absent.
pub(super) fn setting<'a, 'i>(pr: Option<Node<'a, 'i>>, qualified: &str) -> Option<Node<'a, 'i>> {
    pr.and_then(|pr| child(pr, qualified))
}

/// An attribute read by local name, so an unprefixed document works too.
pub(super) fn attr<'a>(node: Node<'a, '_>, qualified: &str) -> Option<&'a str> {
    let local = local_part(qualified);
    node.attributes()
        .find(|found| found.name() == local)
        .map(|found| found.value())
}

/// The `m:val` of a named setting inside a properties block.
pub(super) fn val<'a>(pr: Option<Node<'a, '_>>, qualified: &str) -> Option<&'a str> {
    setting(pr, qualified).and_then(|node| attr(node, "m:val"))
}

/// A `CT_OnOff` setting: absent is `None`, present without a value is on,
/// and `m:val` decides it otherwise.
pub(super) fn flag(pr: Option<Node<'_, '_>>, qualified: &str) -> Option<bool> {
    let node = setting(pr, qualified)?;
    Some(!matches!(attr(node, "m:val"), Some("0" | "false" | "off")))
}
