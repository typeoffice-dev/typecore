//! The style sheet of an SVG document, matched as `usvg` matches it, within a number of steps.

use std::cell::Cell;

use roxmltree::{Document, Node};
use simplecss::{AttributeOperator, Element, PseudoClass, StyleSheet};

/// The style sheet of `doc`: the text of its `style` elements. Each selector of a rule keeps
/// the rule's declarations, so a sheet whose selectors and declarations would make more than an
/// eighth of `steps` is refused.
pub(super) fn sheet<'a>(doc: &'a Document<'_>, steps: u64) -> Result<StyleSheet<'a>, String> {
    let texts: Vec<&str> = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "style")
        .filter(|n| n.attribute("type").is_none_or(|kind| kind == "text/css"))
        .filter_map(|n| n.text())
        .collect();
    let all = |mark: char| {
        texts
            .iter()
            .map(|t| t.matches(mark).count() as u64)
            .sum::<u64>()
    };
    if all(',').saturating_mul(all(':')) > steps / 8 {
        return Err(super::past());
    }
    let mut sheet = StyleSheet::new();
    for text in texts {
        sheet.parse_more(text);
    }
    Ok(sheet)
}

/// An element as a style sheet's selectors see it. Each look at one takes steps; with none left
/// it stands alone and matches nothing.
pub(super) struct Styled<'a, 'input, 'c> {
    pub(super) node: Node<'a, 'input>,
    pub(super) left: &'c Cell<u64>,
}

impl Styled<'_, '_, '_> {
    /// Takes `steps`, false when none were left.
    pub(super) fn step(&self, steps: usize) -> bool {
        let left = self.left.get();
        self.left.set(left.saturating_sub(steps as u64));
        left > 0
    }
}

impl Element for Styled<'_, '_, '_> {
    fn parent_element(&self) -> Option<Self> {
        let node = self.node.parent_element().filter(|_| self.step(1))?;
        Some(Self { node, ..*self })
    }

    /// The texts and comments between two elements are gone through one by one.
    fn prev_sibling_element(&self) -> Option<Self> {
        let mut node = self.node;
        while self.step(1) {
            node = node.prev_sibling()?;
            if node.is_element() {
                return Some(Self { node, ..*self });
            }
        }
        None
    }

    fn has_local_name(&self, name: &str) -> bool {
        self.step(1) && self.node.tag_name().name() == name
    }

    /// The attribute is looked for among those of the element, and its value read whole.
    fn attribute_matches(&self, name: &str, operator: AttributeOperator<'_>) -> bool {
        let value = self.node.attribute(name);
        let read = self.node.attributes().len() + value.map_or(0, str::len);
        self.step(1 + read / 8) && value.is_some_and(|value| operator.matches(value))
    }

    fn pseudo_class_matches(&self, class: PseudoClass<'_>) -> bool {
        self.step(1)
            && match class {
                PseudoClass::FirstChild => self.prev_sibling_element().is_none(),
                _ => false,
            }
    }
}
