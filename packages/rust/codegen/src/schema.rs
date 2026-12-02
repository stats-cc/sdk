//! Turns the OpenAPI document into the Rust types typify generates: one per schema, plus one `<Operation>Query` struct
//! per operation that takes query parameters

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use typify::{TypeSpace, TypeSpaceSettings};

const SCHEMA_REF: &str = "#/components/schemas/";

/// Every schema in the document and every operation's query struct, as typify writes them
pub fn generate(document: &Value) -> Result<syn::File> {
    let mut definitions: BTreeMap<String, Value> = document
        .pointer("/components/schemas")
        .and_then(Value::as_object)
        .context("openapi/siege.json has no components.schemas")?
        .iter()
        .map(|(name, schema)| (name.clone(), schema.clone()))
        .collect();

    for (name, schema) in query_schemas(document)? {
        if definitions.insert(name.clone(), schema).is_some() {
            bail!("the query struct {name} collides with a schema of the same name");
        }
    }

    fill_dangling(&mut definitions);

    for schema in definitions.values_mut() {
        normalize(schema);
    }

    let schemas = definitions
        .into_iter()
        .map(|(name, schema)| Ok((name, serde_json::from_value(schema)?)))
        .collect::<Result<Vec<(String, schemars::schema::Schema)>>>()?;

    let mut settings = TypeSpaceSettings::default();
    settings.with_derive("PartialEq".to_owned());

    let mut space = TypeSpace::new(&settings);
    space
        .add_ref_types(schemas)
        .context("typify rejected a schema")?;

    syn::parse2(space.to_stream()).context("typify produced invalid Rust")
}

/// The name of an operation's query struct: its id in PascalCase plus `Query`
pub fn query_struct_name(operation_id: &str) -> String {
    let pascal: String = operation_id
        .split('_')
        .map(|word| {
            let mut chars = word.chars();

            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect();

    format!("{pascal}Query")
}

/// A schema per operation for its query parameters
fn query_schemas(document: &Value) -> Result<Vec<(String, Value)>> {
    let paths = document
        .get("paths")
        .and_then(Value::as_object)
        .context("openapi/siege.json has no paths")?;

    let mut schemas = Vec::new();

    for (path, item) in paths {
        let Some(item) = item.as_object() else {
            continue;
        };

        for (method, operation) in item {
            let Some(id) = operation.get("operationId").and_then(Value::as_str) else {
                continue;
            };

            let (properties, required) = query_properties(operation)?;

            if properties.is_empty() {
                continue;
            }

            let description = format!(
                "Query parameters of `{} {path}` (`{id}`)",
                method.to_uppercase()
            );

            let schema = json!({
                "type": "object",
                "description": description,
                "properties": properties,
                "required": required,
            });

            schemas.push((query_struct_name(id), schema));
        }
    }

    Ok(schemas)
}

/// An operation's query parameters as JSON Schema properties, and the names of the required ones
fn query_properties(operation: &Value) -> Result<(Map<String, Value>, Vec<Value>)> {
    let mut properties = Map::new();
    let mut required = Vec::new();

    let parameters = operation
        .get("parameters")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|parameter| parameter.get("in").and_then(Value::as_str) == Some("query"));

    for parameter in parameters {
        let name = parameter
            .get("name")
            .and_then(Value::as_str)
            .context("a parameter has no name")?;

        let mut schema = parameter
            .get("schema")
            .cloned()
            .unwrap_or_else(|| json!({}));

        if let (Some(description), Some(object)) =
            (parameter.get("description"), schema.as_object_mut())
        {
            object
                .entry("description")
                .or_insert_with(|| description.clone());
        }

        if parameter.get("required").and_then(Value::as_bool) == Some(true) {
            required.push(Value::String(name.to_owned()));
        }

        properties.insert(name.to_owned(), schema);
    }

    Ok((properties, required))
}

/// Adds an empty schema for each `#/components/schemas/*` reference the document makes but does not define, so one
/// missing schema upstream degrades a single type to `serde_json::Value` instead of failing generation
fn fill_dangling(definitions: &mut BTreeMap<String, Value>) {
    fn visit(node: &Value, found: &mut Vec<String>) {
        match node {
            Value::Array(items) => items.iter().for_each(|item| visit(item, found)),
            Value::Object(object) => {
                if let Some(name) = object
                    .get("$ref")
                    .and_then(Value::as_str)
                    .and_then(|reference| reference.strip_prefix(SCHEMA_REF))
                {
                    found.push(name.to_owned());
                }

                object.values().for_each(|value| visit(value, found));
            }
            _ => {}
        }
    }

    let mut found = Vec::new();
    definitions
        .values()
        .for_each(|schema| visit(schema, &mut found));

    for name in found {
        if let Entry::Vacant(entry) = definitions.entry(name) {
            eprintln!(
                "warning: openapi/siege.json references the undefined schema {}, typed as serde_json::Value",
                entry.key()
            );

            entry.insert(
                json!({ "description": "Referenced but not defined by openapi/siege.json" }),
            );
        }
    }
}

/// Rewrites OpenAPI references to the JSON Schema `definitions` typify resolves, drops the string formats typify maps
/// to `uuid` and `chrono` types, so ids and timestamps stay the `String`s the API sends, and lowers a minimum of 1 to 0
/// so counts such as `page` are plain integers rather than `NonZeroU32`s. The API still validates the bound
///
/// Drops string patterns too. typify would compile each into a regular expression that refuses a value on decoding,
/// and an id's pattern lists only the lowercase form while the API reads either case. Without it a named id schema,
/// such as `WebhookId`, is a newtype over `String` and an inline one a plain `String`
fn normalize(node: &mut Value) {
    match node {
        Value::Array(items) => items.iter_mut().for_each(normalize),
        Value::Object(object) => {
            if let Some(Value::String(reference)) = object.get_mut("$ref")
                && let Some(name) = reference.strip_prefix(SCHEMA_REF)
            {
                *reference = format!("#/definitions/{name}");
            }

            if matches!(
                object.get("format").and_then(Value::as_str),
                Some("uuid" | "date" | "date-time")
            ) {
                object.remove("format");
            }

            if object.get("type").and_then(Value::as_str) == Some("string") {
                object.remove("pattern");
            }

            if object.get("minimum").and_then(Value::as_u64) == Some(1) {
                object.insert("minimum".to_owned(), json!(0));
            }

            object.values_mut().for_each(normalize);
        }
        _ => {}
    }
}
