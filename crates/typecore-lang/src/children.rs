//! `allowed_children`: what a component of a product's registry takes as its children.

use schemars::JsonSchema;
use serde::Serialize;
use typecore_registry::catalog::ComponentCatalog;

use crate::QueryError;

/// The children one component takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AllowedChildren {
    pub component: String,
    /// Every component it takes as a child, by name, sorted.
    pub children: Vec<String>,
    /// Whether it takes text.
    pub text: bool,
}

/// The children `component` takes, every child rule resolved
/// ([`ComponentCatalog::children`]).
pub fn allowed_children(
    catalog: &dyn ComponentCatalog,
    component: &str,
) -> Result<AllowedChildren, QueryError> {
    let accepted = catalog.children(component).ok_or_else(|| {
        let names = catalog.components();
        QueryError::unknown_component(names.iter().map(|m| m.name.as_str()), component)
    })?;
    Ok(AllowedChildren {
        component: component.to_string(),
        children: accepted.components.into_iter().collect(),
        text: accepted.text,
    })
}
