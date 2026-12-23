//! What an editor calls a `Box` and shows it as. A `Box` that is not written as a group is
//! part of the layout alone: no drawn element stands for it, so it takes a key of its own
//! ([`box_key`]) to be selected and edited by, and its form names it on the screen.

use typecore_layout::taffy::{Direction, Display, FlexDirection, Style};

use crate::layout::{PartPlan, PlanNode};

/// What stands before the path in the last step of a [`box_key`]. A drawn element's last step
/// starts with a digit, so neither kind of key reads as the other.
const BOX_STEP: &str = "box:";

/// The key a `Box` of the page keyed `page` is named by on the screen and in an edit, from its
/// `path` in the page's layout tree ([`PlanKey::path`](crate::layout::PlanKey)):
/// `<page>/box:<index>[.<index>...]`, and `<page>/box:` for the page's root.
#[must_use]
pub fn box_key(page: &str, path: &[usize]) -> String {
    format!("{page}/{BOX_STEP}{}", steps(path))
}

/// The key an element drawn at `location` of the shape tree of the page keyed `page` is named
/// by: `<page>/<index>[.<index>...]`.
#[must_use]
pub fn drawn_key(page: &str, location: &[usize]) -> String {
    format!("{page}/{}", steps(location))
}

/// The key the node `node` of the page's layout tree `plan` is named by: that of the element
/// drawn for it, and [`box_key`] for a `Box` nothing is drawn for.
#[must_use]
pub fn node_key(page: &str, plan: &PartPlan, node: &PlanNode) -> String {
    match plan.drawn_at(node) {
        Some(location) => drawn_key(page, location),
        None => box_key(page, &node.key.path),
    }
}

fn steps(path: &[usize]) -> String {
    let path: Vec<String> = path.iter().map(usize::to_string).collect();
    path.join(".")
}

/// The page and the path [`box_key`] made `key` from; `None` for any other key.
#[must_use]
pub fn box_at(key: &str) -> Option<(&str, Vec<usize>)> {
    let (page, step) = key.rsplit_once('/')?;
    let path = step.strip_prefix(BOX_STEP)?;
    if path.is_empty() {
        return Some((page, Vec::new()));
    }
    let path = path
        .split('.')
        .map(|index| index.parse().ok())
        .collect::<Option<_>>()?;
    Some((page, path))
}

/// The form an editor shows a layout container in: the three it edits, and every other one,
/// which only the source changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoxForm {
    /// Items side by side, left to right.
    Row,
    /// Items one under the next.
    Column,
    /// Items in cells.
    Grid,
    /// Block flow, a flow against reading order, or right-to-left text.
    Source,
}

impl BoxForm {
    /// The form of a container laid out by `style`.
    #[must_use]
    pub fn of(style: &Style) -> Self {
        if style.direction != Direction::Ltr {
            return BoxForm::Source;
        }
        match (style.display, style.flex_direction) {
            (Display::Flex, FlexDirection::Row) => BoxForm::Row,
            (Display::Flex, FlexDirection::Column) => BoxForm::Column,
            (Display::Grid, _) => BoxForm::Grid,
            _ => BoxForm::Source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::PlanStyle;
    use crate::node::Prop;

    #[test]
    fn a_boxs_key_names_its_page_and_its_path_and_no_drawn_elements_key_reads_as_one() {
        for (page, path) in [
            ("cover", vec![0]),
            ("2025/q3", vec![0, 12, 3]),
            ("cover", vec![]),
        ] {
            let key = box_key(page, &path);
            assert_eq!(box_at(&key), Some((page, path)), "{key}");
        }
        for key in [
            "cover/0.1",
            "cover",
            "cover/box:0.x",
            "cover/box:-1",
            "box:0",
        ] {
            assert_eq!(box_at(key), None, "{key}");
        }
    }

    #[test]
    fn a_box_is_a_row_a_column_or_a_grid_and_every_other_form_is_the_sources() {
        for (props, form) in [
            (&[][..], BoxForm::Row),
            (&[("flexDirection", "row")], BoxForm::Row),
            (&[("flexDirection", "column")], BoxForm::Column),
            (&[("display", "grid")], BoxForm::Grid),
            (&[("display", "block")], BoxForm::Source),
            (&[("display", "flow-root")], BoxForm::Source),
            (&[("flexDirection", "row-reverse")], BoxForm::Source),
            (&[("flexDirection", "column-reverse")], BoxForm::Source),
            (
                &[("flexDirection", "row"), ("direction", "rtl")],
                BoxForm::Source,
            ),
        ] {
            let mut style = PlanStyle::default();
            for (name, value) in props {
                style.set(name, Prop::from(*value)).unwrap();
            }
            assert_eq!(BoxForm::of(&style.style()), form, "{props:?}");
        }
    }
}
