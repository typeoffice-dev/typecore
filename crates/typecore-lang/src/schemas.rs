//! The JSON schemas of the shared queries' answers, by the name a product records each under
//! (`<name>.schema.json`), and the query error's schema with a product's own reasons.

use schemars::{JsonSchema, schema_for};
use serde_json::Value;

use crate::batch::BatchReport;
use crate::{
    AllowedChildren, CardPage, CheckReport, ComponentHit, DataGrid, DataSources, DataValue,
    FixOutcome, QueryError, ValueSource,
};

fn schema<T: JsonSchema>() -> Value {
    schema_for!(T).to_value()
}

/// The schema of every shared answer, by name.
pub fn answer_schemas() -> Vec<(&'static str, Value)> {
    vec![
        ("check", schema::<CheckReport>()),
        ("children", schema::<AllowedChildren>()),
        ("search-components", schema::<Vec<ComponentHit>>()),
        ("get-component", schema::<CardPage>()),
        ("apply-fix", schema::<FixOutcome>()),
        ("value-source", schema::<ValueSource>()),
        ("data-sources", schema::<DataSources>()),
        ("data-value", schema::<DataValue>()),
        ("data-read", schema::<DataGrid>()),
        ("batch", schema::<BatchReport>()),
    ]
}

/// The query error's schema: the shared reasons, then `product`'s (the schema of the
/// product's reasons, each a variant tagged `kind`). A variant's `kind` tells it from every
/// other, so exactly one matches (`oneOf`), though the shared enum, holding the product's
/// reasons untagged, derives `anyOf`.
pub fn error_schema(product: &Value) -> Value {
    let mut schema = schema::<QueryError>();
    if let Some(map) = schema.as_object_mut() {
        let mut variants = map
            .remove("anyOf")
            .or_else(|| map.remove("oneOf"))
            .unwrap_or_else(|| Value::Array(Vec::new()));
        if let (Some(shared), Some(own)) = (
            variants.as_array_mut(),
            product.get("oneOf").and_then(Value::as_array),
        ) {
            shared.extend(own.iter().cloned());
        }
        map.insert("oneOf".to_string(), variants);
    }
    schema
}
