//! Shared helpers of the integration tests

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::OnceLock;

use serde_json::{Map, Value, json};
use statscc::StatsCC;
use statscc::types::RequestId;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// The `request_id` every [`api_error`] body carries
pub const REQUEST_ID: &str = "req_01jcq7w8zk5m3n4p6r8t0v2x4z";

/// [`REQUEST_ID`] as the type a response carries it in
pub fn request_id() -> RequestId {
    RequestId(REQUEST_ID.to_owned())
}

/// The pinned OpenAPI document
pub fn document() -> &'static Value {
    static DOCUMENT: OnceLock<Value> = OnceLock::new();
    DOCUMENT.get_or_init(|| {
        let text = include_str!("../../../../openapi/siege.json");
        serde_json::from_str(text).unwrap()
    })
}

/// Every operation in the document as `(method, path, operation id)`
pub fn operations() -> Vec<(String, String, String)> {
    let mut out = Vec::new();

    for (path, item) in document()["paths"].as_object().unwrap() {
        for (method, operation) in item.as_object().unwrap() {
            if let Some(id) = operation.get("operationId").and_then(Value::as_str) {
                out.push((method.to_uppercase(), path.clone(), id.to_owned()));
            }
        }
    }

    out
}

/// A JSON value shaped like the operation's 200 response, built from the document's examples, or `None` when the
/// operation answers no body
pub fn example_response(operation_id: &str) -> Option<Value> {
    for item in document()["paths"].as_object().unwrap().values() {
        for operation in item.as_object().unwrap().values() {
            if operation.get("operationId").and_then(Value::as_str) == Some(operation_id) {
                let schema =
                    operation.pointer("/responses/200/content/application~1json/schema")?;
                return Some(example(schema, 0));
            }
        }
    }

    panic!("no operation {operation_id}");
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

/// A mock server and a client pointed at it with the key `scc_test` and no retry delays worth waiting for
pub async fn server() -> (MockServer, StatsCC) {
    let server = MockServer::start().await;
    let client = StatsCC::builder()
        .api_key("scc_test")
        .base_url(server.uri())
        .build()
        .unwrap();

    (server, client)
}

/// Answers every request with `body`
pub async fn respond_with(server: &MockServer, response: ResponseTemplate) {
    Mock::given(any())
        .respond_with(response)
        .mount(server)
        .await;
}

/// A JSON response
pub fn json_response(status: u16, body: Value) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_json(body)
}

/// An error response in the API's shape
pub fn api_error(status: u16, kind: &str) -> ResponseTemplate {
    json_response(
        status,
        json!({ "kind": kind, "message": format!("{kind} message"), "request_id": REQUEST_ID }),
    )
}
