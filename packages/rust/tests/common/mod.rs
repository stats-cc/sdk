//! Shared helpers of the integration tests: responses from the pinned OpenAPI document's examples, responses captured
//! from the API under `tests/fixtures`, and a client pointed at a local server

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "each test binary uses some of these helpers, and a test may panic"
)]

use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use statscc::StatsCC;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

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
    let schema =
        operation(operation_id).pointer("/responses/200/content/application~1json/schema")?;
    Some(example(schema, 0))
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
    let captured = read_fixture(&format!("responses/{name}.json"));
    let status = u16::try_from(captured["status"].as_u64().unwrap()).unwrap();
    let mut response = ResponseTemplate::new(status).set_body_json(&captured["body"]);

    for (name, value) in captured["headers"].as_object().unwrap() {
        response = response.insert_header(name.as_str(), value.as_str().unwrap());
    }

    response
}

/// A webhook request body, from `tests/fixtures/webhooks/<name>.json`, as the bytes stats.cc sends
pub fn webhook_body(name: &str) -> Vec<u8> {
    serde_json::to_vec(&read_fixture(&format!("webhooks/{name}.json"))).unwrap()
}

/// A request the webhooks service delivered, captured from `tests/fixtures/webhooks/delivery-<event>.json`
pub struct Delivery {
    /// The signing secret of the endpoint it went to
    pub secret: String,
    pub headers: Vec<(String, String)>,
    /// The raw body, byte for byte as it was signed
    pub body: Vec<u8>,
    /// When it was signed, from `webhook-timestamp`
    pub signed_at: SystemTime,
}

/// A delivery captured from the webhooks service
pub fn delivery(event: &str) -> Delivery {
    let captured = read_fixture(&format!("webhooks/delivery-{event}.json"));
    let headers: Vec<(String, String)> = captured["headers"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_owned()))
        .collect();

    let timestamp = headers
        .iter()
        .find(|(name, _)| name == "webhook-timestamp")
        .map(|(_, value)| value.parse::<u64>().unwrap())
        .unwrap();

    Delivery {
        secret: captured["secret"].as_str().unwrap().to_owned(),
        headers,
        body: captured["body"].as_str().unwrap().as_bytes().to_vec(),
        signed_at: UNIX_EPOCH + Duration::from_secs(timestamp),
    }
}

/// A local server and a client pointed at it with the key `scc_test`
pub async fn server() -> (MockServer, StatsCC) {
    let server = MockServer::start().await;
    let client = StatsCC::builder()
        .api_key("scc_test")
        .base_url(server.uri())
        .build()
        .unwrap();

    (server, client)
}

/// Answers every request with `response`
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

fn read_fixture(relative: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(relative);

    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap()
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
