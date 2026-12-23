//! The JSON schemas of the language server's own answers (`allowedChildren`, `render`) and its
//! `built` notification, under the product's method prefix, by their path in the product's
//! component package (`catalog/responses/`), beside the queries' schemas.

use schemars::{JsonSchema, schema_for};

use crate::{BuiltParams, ChildrenAt, RenderResult};

fn schema<T: JsonSchema>() -> String {
    format!("{:#}\n", schema_for!(T).as_value())
}

/// The server's answer schemas, by their path in the product's component package.
pub fn response_schemas() -> Vec<(String, String)> {
    let file = |name: &str| format!("catalog/responses/{name}.schema.json");
    vec![
        (file("children-at"), schema::<ChildrenAt>()),
        (file("render"), schema::<RenderResult>()),
        (file("built"), schema::<BuiltParams>()),
    ]
}
