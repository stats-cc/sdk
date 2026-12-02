//! Shared helpers of the end-to-end tests: responses from the pinned OpenAPI document's examples and responses
//! captured from the API under `tests/fixtures`

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "each test binary uses some of these helpers, and a test may panic"
)]

use std::path::Path;
use std::sync::OnceLock;

use serde_json::{Map, Value, json};
use wiremock::ResponseTemplate;

/// The pinned OpenAPI document
pub fn document() -> &'static Value {
    static DOCUMENT: OnceLock<Value> = OnceLock::new();

    DOCUMENT.get_or_init(|| {
        let text = include_str!("../../../openapi/siege.json");
        serde_json::from_str(text).unwrap()
    })
}

/// A JSON value shaped like the operation's 200 response, built from the document's examples
pub fn example_response(operation_id: &str) -> Value {
    let schema = operation(operation_id)
        .pointer("/responses/200/content/application~1json/schema")
        .unwrap_or_else(|| panic!("{operation_id} documents no 200 body"));

    example(schema, 0)
}

/// The operation's documented error response for `status`, as the document's example has it
pub fn example_error(operation_id: &str, status: u16) -> ResponseTemplate {
    let pointer = format!("/responses/{status}/content/application~1json/example");
    let body = operation(operation_id)
        .pointer(&pointer)
        .unwrap_or_else(|| panic!("{operation_id} documents no example for {status}"));

    ResponseTemplate::new(status).set_body_json(body)
}

/// A response captured from the API, from `tests/fixtures/responses/<name>.json`
pub fn fixture(name: &str) -> ResponseTemplate {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/responses")
        .join(format!("{name}.json"));

    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let captured: Value = serde_json::from_str(&text).unwrap();
    let status = u16::try_from(captured["status"].as_u64().unwrap()).unwrap();
    let mut response = ResponseTemplate::new(status).set_body_json(&captured["body"]);

    for (name, value) in captured["headers"].as_object().unwrap() {
        response = response.insert_header(name.as_str(), value.as_str().unwrap());
    }

    response
}

fn operation(operation_id: &str) -> &'static Value {
    document()["paths"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|item| item.as_object().unwrap().values())
        .find(|operation| {
            operation.get("operationId").and_then(Value::as_str) == Some(operation_id)
        })
        .unwrap_or_else(|| panic!("no operation {operation_id}"))
}

/// An instance of `schema`, from its `example` where it has one and synthesized otherwise
pub fn example(schema: &Value, depth: usize) -> Value {
    assert!(depth < 40, "schema recursion too deep");
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let name = reference.trim_start_matches("#/components/schemas/");
        return match document()["components"]["schemas"].get(name) {
            Some(target) => example(target, depth + 1),
            None => Value::Null,
        };
    }

    if let Some(example) = schema.get("example") {
        return example.clone();
    }

    if let Some(parts) = schema.get("allOf").and_then(Value::as_array) {
        let mut merged = Map::new();

        for part in parts {
            if let Value::Object(fields) = example(part, depth + 1) {
                merged.extend(fields);
            }
        }

        return Value::Object(merged);
    }

    for key in ["oneOf", "anyOf"] {
        if let Some(variants) = schema.get(key).and_then(Value::as_array) {
            let variant = variants
                .iter()
                .find(|variant| variant.get("type") != Some(&json!("null")));

            return variant
                .map(|variant| example(variant, depth + 1))
                .unwrap_or(Value::Null);
        }
    }

    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        return values[0].clone();
    }

    let kind = match schema.get("type") {
        Some(Value::String(kind)) => kind.as_str(),
        Some(Value::Array(kinds)) => kinds
            .iter()
            .filter_map(Value::as_str)
            .find(|kind| *kind != "null")
            .unwrap_or("null"),
        _ if schema.get("properties").is_some() => "object",
        _ => return Value::Null,
    };

    match kind {
        "object" => {
            let mut fields = Map::new();

            for (name, property) in schema
                .get("properties")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                fields.insert(name.clone(), example(property, depth + 1));
            }

            if let Some(additional) = schema
                .get("additionalProperties")
                .filter(|value| value.is_object())
            {
                fields.insert("key".into(), example(additional, depth + 1));
            }

            Value::Object(fields)
        }
        "array" => json!([example(
            schema.get("items").unwrap_or(&json!({})),
            depth + 1
        )]),
        "string" => json!("string"),
        "integer" => json!(1),
        "number" => json!(1.5),
        "boolean" => json!(true),
        _ => Value::Null,
    }
}
