//! Whether an element of the markup is laid out in display style.
//!
//! The passes that correct the layout engine's boxes act on a construct
//! only in the style PowerPoint was measured in, and the style of a
//! construct is not the equation's: a fraction or a script sets what it
//! holds in text style however the equation is set. This is the MathML
//! Core rule the engine itself follows, read off the markup so a pass and
//! the engine agree about every element.

use roxmltree::Node;

/// Whether `node` is laid out in display style.
///
/// The root starts in display style when it is `display="block"` or says
/// `displaystyle="true"`. Below it the innermost element that decides
/// wins: the parts of a fraction, every script or limit (any child of a
/// script element but its base), the degree of a root and a table cell
/// are in text style, and an element carrying `displaystyle` sets it for
/// what it holds.
pub(super) fn display_style(node: Node) -> bool {
    let mut child = node;
    while let Some(parent) = child.parent_element() {
        if sets_text_style(parent, child) {
            return false;
        }
        if let Some(value) = parent.attribute("displaystyle") {
            return value.trim() == "true";
        }
        if parent.parent_element().is_none() {
            return parent.attribute("display") == Some("block");
        }
        child = parent;
    }
    // `node` is the root itself.
    node.attribute("displaystyle")
        .map_or(node.attribute("display") == Some("block"), |value| {
            value.trim() == "true"
        })
}

/// Whether `parent` sets its child `child` in text style whatever its own
/// style is.
fn sets_text_style(parent: Node, child: Node) -> bool {
    let is_base = parent.first_element_child() == Some(child);
    match parent.tag_name().name() {
        "mfrac" | "mtd" | "mtr" | "mtable" => true,
        "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mmultiscripts"
        | "mroot" => !is_base,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use roxmltree::Document;

    use super::display_style;

    /// The style of the first element named `name` in `markup`.
    fn style_of(markup: &str, name: &str) -> bool {
        let doc = Document::parse(markup).expect("the markup parses");
        let node = doc
            .descendants()
            .find(|n| n.has_tag_name(name))
            .expect("the element is there");
        display_style(node)
    }

    #[test]
    fn a_block_equation_is_in_display_style_and_an_inline_one_is_not() {
        assert!(style_of("<math display=\"block\"><mo>x</mo></math>", "mo"));
        assert!(!style_of("<math><mo>x</mo></math>", "mo"));
        assert!(!style_of(
            "<math display=\"inline\"><mo>x</mo></math>",
            "mo"
        ));
    }

    #[test]
    fn a_base_keeps_the_style_and_a_script_or_a_fraction_part_does_not() {
        let markup = "<math display=\"block\"><mrow><munderover><mo>a</mo><mi>b</mi>\
                      <mi>c</mi></munderover><mfrac><mn>d</mn><mn>e</mn></mfrac>\
                      <mroot><ms>f</ms><mtext>g</mtext></mroot></mrow></math>";
        assert!(style_of(markup, "mo"));
        assert!(!style_of(markup, "mi"));
        assert!(!style_of(markup, "mn"));
        assert!(style_of(markup, "ms"));
        assert!(!style_of(markup, "mtext"));
    }

    #[test]
    fn the_innermost_displaystyle_wins() {
        let markup = "<math><mfrac><mstyle displaystyle=\"true\"><mo>a</mo></mstyle>\
                      <mi>b</mi></mfrac></math>";
        assert!(style_of(markup, "mo"));
        assert!(!style_of(markup, "mi"));
        let markup = "<math display=\"block\"><mstyle displaystyle=\"false\"><mo>a</mo>\
                      </mstyle></math>";
        assert!(!style_of(markup, "mo"));
    }
}
