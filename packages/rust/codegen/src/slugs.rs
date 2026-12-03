//! Types every slug by the config collection it indexes, as `openapi/slugs.json` lists them, and writes a lookup on
//! `SiegeConfig` for each collection

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail};
use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use serde::Deserialize;
use serde_json::Value;
use syn::visit_mut::VisitMut;

use crate::enums::{is_string, serde_rename};
use crate::schema::query_struct_name;

/// `openapi/slugs.json`
#[derive(Deserialize)]
pub struct Mapping {
    kinds: Vec<Kind>,
}

/// One config collection and every field and parameter that carries its slug
#[derive(Deserialize)]
struct Kind {
    collection: String,
    entity: String,
    #[serde(rename = "type")]
    type_name: ByLanguage,
    lookup: ByLanguage,
    fields: Vec<Field>,
    #[serde(default)]
    parameters: Vec<Parameter>,
}

#[derive(Deserialize)]
struct ByLanguage {
    rust: String,
}

/// A schema property that carries a slug, or the schema itself when `property` is absent
#[derive(Deserialize)]
struct Field {
    schema: String,
    property: Option<String>,
    shape: Shape,
    #[serde(default)]
    also: Vec<String>,
}

/// Where in a property's type the slug sits
#[derive(Clone, Copy, Deserialize)]
enum Shape {
    #[serde(rename = "value")]
    Value,
    #[serde(rename = "items")]
    Items,
    #[serde(rename = "keys")]
    Keys,
    #[serde(rename = "values.keys")]
    ValuesKeys,
}

/// An operation parameter that carries a slug. A path parameter is typed by hand in its resource method
#[derive(Deserialize)]
struct Parameter {
    operation: String,
    name: String,
    #[serde(rename = "in")]
    location: String,
    #[serde(default)]
    also: Vec<String>,
}

/// Replaces a type wherever it appears, for a schema that is itself a map keyed by slug and so repeats its type in
/// every impl typify gives it
struct ReplaceType {
    from: String,
    to: syn::Type,
}

/// Retypes every field and query parameter `mapping` lists from `String` to its slug type, and adds the slug types. A
/// field listed on a schema is retyped on every schema that includes it through `allOf` too, since typify copies the
/// fields into each
pub fn type_slugs(file: &mut syn::File, document: &Value, mapping: &Mapping) -> Result<()> {
    let names = type_names(file);
    let derived = derived_schemas(document);
    let mut slug_types = BTreeMap::new();

    for kind in &mapping.kinds {
        let slug = format_ident!("{}", kind.type_name.rust);
        let mut also = BTreeSet::new();

        for field in &kind.fields {
            let schemas = match field.property {
                Some(_) => derived
                    .get(&field.schema)
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                None => &[],
            };

            for schema in std::iter::once(&field.schema).chain(schemas) {
                let name = names
                    .get(&normalized(schema))
                    .with_context(|| format!("slugs.json names the unknown schema {schema}"))?;

                retype(file, name, field.property.as_deref(), field.shape, &slug).with_context(
                    || {
                        format!(
                            "{schema}, which slugs.json reaches through {}",
                            field.schema
                        )
                    },
                )?;
            }

            also.extend(field.also.iter().cloned());
        }

        for parameter in kind
            .parameters
            .iter()
            .filter(|parameter| parameter.location == "query")
        {
            let name = query_struct_name(&parameter.operation);

            retype(file, &name, Some(&parameter.name), Shape::Value, &slug).with_context(|| {
                format!(
                    "the query parameter {} of {}",
                    parameter.name, parameter.operation
                )
            })?;

            also.extend(parameter.also.iter().cloned());
        }

        slug_types.insert(slug.to_string(), slug_type(kind, &slug, &also));
    }

    for tokens in slug_types.into_values() {
        let generated: syn::File = syn::parse2(tokens).context("a slug type is invalid Rust")?;
        file.items.extend(generated.items);
    }

    Ok(())
}

/// Every schema that includes each schema through `allOf`, directly or through another
fn derived_schemas(document: &Value) -> BTreeMap<String, Vec<String>> {
    let mut direct = BTreeMap::<String, Vec<String>>::new();

    for (name, schema) in document["components"]["schemas"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let parts = schema["allOf"].as_array().into_iter().flatten();

        for base in
            parts.filter_map(|part| part["$ref"].as_str()?.strip_prefix("#/components/schemas/"))
        {
            direct
                .entry(base.to_owned())
                .or_default()
                .push(name.clone());
        }
    }

    direct
        .keys()
        .map(|base| {
            let mut found = Vec::new();
            let mut pending = direct[base].clone();

            while let Some(name) = pending.pop() {
                pending.extend(direct.get(&name).into_iter().flatten().cloned());
                found.push(name);
            }

            found.sort();
            (base.clone(), found)
        })
        .collect()
}

/// One lookup per collection on `SiegeConfig`, each reading the collection's map by its slug type
pub fn lookups(file: &syn::File, mapping: &Mapping) -> Result<syn::File> {
    let names = type_names(file);
    let config = find_struct(file, "ConfigEntity")?;

    let methods = mapping
        .kinds
        .iter()
        .map(|kind| {
            let field = named_field(config, &kind.collection)?
                .ident
                .clone()
                .context("ConfigEntity has an unnamed field")?;

            let entity = names
                .get(&normalized(&kind.entity))
                .with_context(|| format!("slugs.json names the unknown entity {}", kind.entity))?;

            let entity = format_ident!("{entity}");
            let slug = format_ident!("{}", kind.type_name.rust);
            let lookup = format_ident!("{}", kind.lookup.rust);
            let doc = format!(
                " The entry of `{}` for `slug`, or `None` when the config has none",
                kind.collection
            );

            Ok(quote! {
                #[doc = #doc]
                #[must_use]
                pub fn #lookup(&self, slug: &crate::types::#slug) -> ::std::option::Option<&crate::types::#entity> {
                    self.data().#field.get(slug)
                }
            })
        })
        .collect::<Result<Vec<_>>>()?;

    syn::parse2(quote! {
        impl super::SiegeConfig {
            #(#methods)*
        }
    })
    .context("the lookups are invalid Rust")
}

/// Every struct and enum name in `file`, keyed by [`normalized`], since typify renames a schema such as `CTUEntity`
fn type_names(file: &syn::File) -> BTreeMap<String, String> {
    file.items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Struct(item) => Some(item.ident.to_string()),
            syn::Item::Enum(item) => Some(item.ident.to_string()),
            _ => None,
        })
        .map(|name| (normalized(&name), name))
        .collect()
}

/// A type name in lowercase without underscores, the same for a schema name and the name typify gives it
fn normalized(name: &str) -> String {
    name.chars()
        .filter(|char| *char != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Retypes `property` of the struct `name`, or the struct itself when it is a newtype over a map and `property` is
/// `None`
fn retype(
    file: &mut syn::File,
    name: &str,
    property: Option<&str>,
    shape: Shape,
    slug: &syn::Ident,
) -> Result<()> {
    let Some(property) = property else {
        let item = find_struct_mut(file, name)?;

        let field = match &mut item.fields {
            syn::Fields::Unnamed(fields) if fields.unnamed.len() == 1 => &mut fields.unnamed[0],
            _ => bail!("{name} is listed without a property but is not a newtype"),
        };

        let from = field.ty.to_token_stream().to_string();

        if !retype_slug(&mut field.ty, shape, slug) {
            bail!("{name} is not a map keyed by String");
        }

        let mut replace = ReplaceType {
            from,
            to: field.ty.clone(),
        };

        for item in &mut file.items {
            if let syn::Item::Impl(item) = item
                && mentions(item, name)
            {
                replace.visit_item_impl_mut(item);
            }
        }

        return Ok(());
    };

    let fields = property_fields_mut(file, name, property)?;

    for field in fields {
        if !retype_slug(&mut field.ty, shape, slug) {
            bail!(
                "{name}.{property} is `{}`, not a String in the place its shape names",
                field.ty.to_token_stream()
            );
        }
    }

    Ok(())
}

/// Replaces the `String` that `shape` points at inside `ty`, looking through an `Option`. Returns whether it found one
fn retype_slug(ty: &mut syn::Type, shape: Shape, slug: &syn::Ident) -> bool {
    if let Some(inner) = generic_arg_mut(ty, "Option", 0) {
        return retype_slug(inner, shape, slug);
    }

    let target = match shape {
        Shape::Value => Some(ty),
        Shape::Items => generic_arg_mut(ty, "Vec", 0),
        Shape::Keys => generic_arg_mut(ty, "HashMap", 0),
        Shape::ValuesKeys => generic_arg_mut(ty, "HashMap", 1)
            .and_then(|values| generic_arg_mut(values, "HashMap", 0)),
    };

    match target {
        Some(target) if is_string(target) => {
            *target = syn::parse_quote!(#slug);
            true
        }
        _ => false,
    }
}

/// The type argument at `index` of `ty` when `ty` is the generic type `name`
fn generic_arg_mut<'a>(
    ty: &'a mut syn::Type,
    name: &str,
    index: usize,
) -> Option<&'a mut syn::Type> {
    let syn::Type::Path(path) = ty else {
        return None;
    };

    let segment = path
        .path
        .segments
        .last_mut()
        .filter(|segment| segment.ident == name)?;

    let syn::PathArguments::AngleBracketed(arguments) = &mut segment.arguments else {
        return None;
    };

    arguments
        .args
        .iter_mut()
        .filter_map(|argument| match argument {
            syn::GenericArgument::Type(ty) => Some(ty),
            _ => None,
        })
        .nth(index)
}

/// Whether an impl block names the type `name` anywhere in its header
fn mentions(item: &syn::ItemImpl, name: &str) -> bool {
    let header = match &item.trait_ {
        Some((_, path, _)) => format!(
            "{} {}",
            path.to_token_stream(),
            item.self_ty.to_token_stream()
        ),
        None => item.self_ty.to_token_stream().to_string(),
    };

    header
        .split(|char: char| !char.is_alphanumeric() && char != '_')
        .any(|word| word == name)
}

fn find_struct<'a>(file: &'a syn::File, name: &str) -> Result<&'a syn::ItemStruct> {
    file.items
        .iter()
        .find_map(|item| match item {
            syn::Item::Struct(item) if item.ident == name => Some(item),
            _ => None,
        })
        .with_context(|| format!("no struct named {name}"))
}

fn find_struct_mut<'a>(file: &'a mut syn::File, name: &str) -> Result<&'a mut syn::ItemStruct> {
    file.items
        .iter_mut()
        .find_map(|item| match item {
            syn::Item::Struct(item) if item.ident == name => Some(item),
            _ => None,
        })
        .with_context(|| format!("no struct named {name}"))
}

/// The field that holds `property` on the wire, by its serde rename or its name
fn named_field<'a>(item: &'a syn::ItemStruct, property: &str) -> Result<&'a syn::Field> {
    item.fields
        .iter()
        .find(|field| is_property(field, property))
        .with_context(|| format!("{} has no property {property}", item.ident))
}

/// The fields that hold `property` on the wire in the struct `name`, or in every variant of the enum `name` that has it
fn property_fields_mut<'a>(
    file: &'a mut syn::File,
    name: &str,
    property: &str,
) -> Result<Vec<&'a mut syn::Field>> {
    let fields: Vec<_> = file
        .items
        .iter_mut()
        .flat_map(|item| match item {
            syn::Item::Struct(item) if item.ident == name => item.fields.iter_mut().collect(),
            syn::Item::Enum(item) if item.ident == name => item
                .variants
                .iter_mut()
                .flat_map(|variant| variant.fields.iter_mut())
                .collect(),
            _ => Vec::new(),
        })
        .filter(|field| is_property(field, property))
        .collect();

    if fields.is_empty() {
        bail!("{name} has no property {property}");
    }

    Ok(fields)
}

fn is_property(field: &syn::Field, property: &str) -> bool {
    match serde_rename(&field.attrs) {
        Some(rename) => rename == property,
        None => field.ident.as_ref().is_some_and(|ident| ident == property),
    }
}

/// A slug type: a newtype over `String` with the conversions a caller needs and no `Borrow<str>`, so a map keyed by it
/// cannot be read with a bare `&str`, and a constructor per value in `also`
fn slug_type(kind: &Kind, slug: &syn::Ident, also: &BTreeSet<String>) -> TokenStream {
    let lookup = &kind.lookup.rust;
    let doc = format!(
        " A key of `{}` in `GET /v2/config`, which [`SiegeConfig::{lookup}`](crate::SiegeConfig::{lookup}) looks up",
        kind.collection
    );

    let constructors = also.iter().map(|value| {
        let name = format_ident!("{value}");
        let doc = format!(
            " `{value}`, which the API takes besides the collection's slugs where it says so. It names no entry"
        );

        quote! {
            #[doc = #doc]
            #[must_use]
            pub fn #name() -> Self {
                Self(#value.to_owned())
            }
        }
    });

    let constructors = if also.is_empty() {
        quote! {}
    } else {
        quote! {
            impl #slug {
                #(#constructors)*
            }
        }
    };

    quote! {
        #[doc = #doc]
        #[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        #[serde(transparent)]
        pub struct #slug(pub ::std::string::String);

        impl ::std::convert::From<&str> for #slug {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }

        impl ::std::convert::From<::std::string::String> for #slug {
            fn from(value: ::std::string::String) -> Self {
                Self(value)
            }
        }

        impl ::std::convert::From<&#slug> for #slug {
            fn from(value: &#slug) -> Self {
                value.clone()
            }
        }

        impl ::std::convert::AsRef<str> for #slug {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl ::std::fmt::Display for #slug {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        #constructors
    }
}

impl VisitMut for ReplaceType {
    fn visit_type_mut(&mut self, ty: &mut syn::Type) {
        if ty.to_token_stream().to_string() == self.from {
            *ty = self.to.clone();
        } else {
            syn::visit_mut::visit_type_mut(self, ty);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads the committed `src/generated.rs` rather than generating, so it checks what the crate ships
    #[test]
    fn every_listed_field_holds_its_slug_type_on_every_schema_that_carries_it() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
        let document: Value = serde_json::from_str(&read("openapi/siege.json")).unwrap();
        let mapping: Mapping = serde_json::from_str(&read("openapi/slugs.json")).unwrap();
        let file = syn::parse_file(&read("packages/rust/src/generated.rs")).unwrap();
        let schemas = document["components"]["schemas"].as_object().unwrap();
        let names = type_names(&file);
        let mut wrong = Vec::new();

        for kind in &mapping.kinds {
            for field in &kind.fields {
                let carriers = schemas.keys().filter(|name| {
                    **name == field.schema
                        || field.property.is_some() && includes(schemas, name, &field.schema)
                });

                for schema in carriers {
                    let types = held_types(
                        &file,
                        &names[&normalized(schema)],
                        field.property.as_deref(),
                    );

                    let property = field.property.as_deref().unwrap_or_default();

                    for ty in types {
                        let held = slot(ty, field.shape).map(|ty| ty.to_token_stream().to_string());

                        if held.as_deref() != Some(kind.type_name.rust.as_str()) {
                            wrong.push(format!(
                                "{schema}.{property} holds {held:?}, want {}",
                                kind.type_name.rust
                            ));
                        }
                    }
                }
            }
        }

        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Whether the schema `name` includes `base` through `allOf`, directly or through another schema
    fn includes(schemas: &serde_json::Map<String, Value>, name: &str, base: &str) -> bool {
        schemas[name]["allOf"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|part| part["$ref"].as_str()?.strip_prefix("#/components/schemas/"))
            .any(|parent| parent == base || includes(schemas, parent, base))
    }

    /// The types of the fields that hold `property` in the struct or enum `name`, or the newtype's own field
    fn held_types<'a>(
        file: &'a syn::File,
        name: &str,
        property: Option<&str>,
    ) -> Vec<&'a syn::Type> {
        let fields = file.items.iter().flat_map(|item| match item {
            syn::Item::Struct(item) if item.ident == name => item.fields.iter().collect(),
            syn::Item::Enum(item) if item.ident == name => item
                .variants
                .iter()
                .flat_map(|variant| variant.fields.iter())
                .collect(),
            _ => Vec::new(),
        });

        let types: Vec<_> = fields
            .filter(|field| property.is_none_or(|property| is_property(field, property)))
            .map(|field| &field.ty)
            .collect();

        assert!(!types.is_empty(), "{name} has no property {property:?}");
        types
    }

    /// The type in the place of `ty` that `shape` points at, looking through an `Option`
    fn slot(ty: &syn::Type, shape: Shape) -> Option<&syn::Type> {
        if let Some(inner) = generic_arg(ty, "Option", 0) {
            return slot(inner, shape);
        }

        match shape {
            Shape::Value => Some(ty),
            Shape::Items => generic_arg(ty, "Vec", 0),
            Shape::Keys => generic_arg(ty, "HashMap", 0),
            Shape::ValuesKeys => generic_arg(generic_arg(ty, "HashMap", 1)?, "HashMap", 0),
        }
    }

    fn generic_arg<'a>(ty: &'a syn::Type, name: &str, index: usize) -> Option<&'a syn::Type> {
        let syn::Type::Path(path) = ty else {
            return None;
        };

        let segment = path
            .path
            .segments
            .last()
            .filter(|segment| segment.ident == name)?;

        let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
            return None;
        };

        arguments
            .args
            .iter()
            .filter_map(|argument| match argument {
                syn::GenericArgument::Type(ty) => Some(ty),
                _ => None,
            })
            .nth(index)
    }
}
