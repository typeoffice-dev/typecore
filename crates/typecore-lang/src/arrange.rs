//! Changing the kind of a layout box (`docs/design/component-model.md`, 「배치」): a `Box` takes
//! any element tree, and its kind (across, down or a grid) is its props. Leaving a grid takes
//! the grid placements (`gridRow`, `gridColumn`) off its items, which no other kind reads.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_registry::layout::BOX;
use typecore_registry::{Child, Node, Prop};

use crate::QueryError;
use crate::ast::{AstEdit, Target, node_at};

/// The kind of a layout box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum BoxKind {
    /// Items side by side: a flex row, the default.
    Row,
    /// Items one under another: a flex column.
    Column,
    Grid,
}

/// The props of an item a grid alone reads.
const GRID_PLACEMENTS: &[&str] = &["gridRow", "gridColumn"];

/// The keyword a layout prop is written as, where it is a string.
fn keyword<'n>(node: &'n Node, prop: &str) -> Option<&'n str> {
    match node.props.get(prop) {
        Some(Prop::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// The kind the box `node` lays out as.
fn kind_of(node: &Node) -> BoxKind {
    match (keyword(node, "display"), keyword(node, "flexDirection")) {
        (Some("grid"), _) => BoxKind::Grid,
        (_, Some("column" | "column-reverse")) => BoxKind::Column,
        _ => BoxKind::Row,
    }
}

/// The edits that make the `Box` at `element` lay out as `kind`: its `display` and
/// `flexDirection`, and, leaving a grid, its items' grid placements taken out.
pub fn box_kind_edits(
    tree: &Node,
    element: &str,
    kind: BoxKind,
) -> Result<Vec<AstEdit>, QueryError> {
    let node = node_at(tree, element).ok_or_else(|| QueryError::NoElement {
        element: element.to_string(),
    })?;
    if node.component != BOX {
        return Err(QueryError::edit(format!(
            "{element} is a <{}>, not a <{BOX}>",
            node.component
        )));
    }
    let at = Target::Path {
        element: element.to_string(),
    };
    let set = |prop: &str, value: &str| AstEdit::SetProp {
        target: at.clone(),
        prop: prop.to_string(),
        value: format!("{value:?}"),
    };
    let remove = |prop: &str| AstEdit::RemoveProp {
        target: at.clone(),
        prop: prop.to_string(),
    };
    let from = kind_of(node);
    let mut edits = Vec::new();
    match kind {
        BoxKind::Grid => edits.push(set("display", "grid")),
        BoxKind::Row | BoxKind::Column => {
            if node.props.contains_key("display") && keyword(node, "display") != Some("flex") {
                edits.push(remove("display"));
            }
            match (kind, node.props.contains_key("flexDirection")) {
                (BoxKind::Column, _) => edits.push(set("flexDirection", "column")),
                (_, true) => edits.push(remove("flexDirection")),
                _ => {}
            }
        }
    }
    if from == BoxKind::Grid && kind != BoxKind::Grid {
        for item in node.children.iter().filter_map(|c| match c {
            Child::Node(n) => Some(n),
            Child::Text(_) => None,
        }) {
            for prop in GRID_PLACEMENTS {
                if item.props.contains_key(*prop) {
                    edits.push(AstEdit::RemoveProp {
                        target: Target::Path {
                            element: item.path.to_string(),
                        },
                        prop: (*prop).to_string(),
                    });
                }
            }
        }
    }
    Ok(edits)
}
