//! The JSON schemas of the language server's own answers (`slideglance/allowedChildren`,
//! `slideglance/render`) and its `slideglance/built` notification, committed under
//! `packages/components/catalog/responses/` beside the queries' schemas that
//! `slideglance_lang::response_schemas` generates.

use schemars::{JsonSchema, schema_for};

use crate::{BuiltParams, ChildrenAt, RenderResult};

fn schema<T: JsonSchema>() -> String {
    format!("{:#}\n", schema_for!(T).as_value())
}

/// The server's answer schemas, by their path in `packages/components`.
pub fn response_schemas() -> Vec<(String, String)> {
    let file = |name: &str| format!("catalog/responses/{name}.schema.json");
    vec![
        (file("children-at"), schema::<ChildrenAt>()),
        (file("render"), schema::<RenderResult>()),
        (file("built"), schema::<BuiltParams>()),
    ]
}
