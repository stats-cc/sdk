//! Opens every enum typify generates and adds the conversions the crate's newtypes need
//!
//! A string enum gets an `Unknown(String)` variant holding a value the API added after this version, and a tagged union
//! an `Unknown` variant, so a response never fails to decode over a new value while a `match` on the known ones stays
//! exhaustive

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use proc_macro2::TokenStream;
use quote::quote;

/// A string enum typify generated: its name, its doc attributes, and each variant
struct StringEnum {
    name: syn::Ident,
    docs: Vec<syn::Attribute>,
    variants: Vec<StringVariant>,
}

struct StringVariant {
    ident: syn::Ident,
    docs: Vec<syn::Attribute>,
    /// The value the API sends
    value: String,
}

/// Replaces each string enum, impls included, by one with an `Unknown(String)` variant and string-based serde,
/// conversion and display impls, and gives each tagged union a `#[serde(other)] Unknown` unit variant
pub fn open_enums(file: &mut syn::File) -> Result<()> {
    let mut string_enums = Vec::new();

    for item in &mut file.items {
        let syn::Item::Enum(item) = item else {
            continue;
        };

        if item
            .variants
            .iter()
            .any(|variant| variant.ident == "Unknown")
        {
            bail!("{} already has a variant named Unknown", item.ident);
        }

        if let Some(string_enum) = string_enum(item) {
            string_enums.push(string_enum);
        } else if has_serde_arg(&item.attrs, "tag") {
            item.variants.push(syn::parse_quote! {
                /// A variant this version of the SDK does not know
                #[serde(other)]
                Unknown
            });
        }
    }

    let mut open: BTreeMap<String, Vec<syn::Item>> = BTreeMap::new();

    for string_enum in &string_enums {
        let generated: syn::File =
            syn::parse2(open_string_enum(string_enum)).context("an open enum is invalid Rust")?;

        open.insert(string_enum.name.to_string(), generated.items);
    }

    for item in std::mem::take(&mut file.items) {
        match &item {
            syn::Item::Enum(item) if open.contains_key(&item.ident.to_string()) => {
                file.items
                    .extend(open.remove(&item.ident.to_string()).unwrap_or_default());
            }
            syn::Item::Impl(item) if implements_one_of(item, &string_enums) => {}
            _ => file.items.push(item),
        }
    }

    Ok(())
}

/// Gives every newtype over `String`, such as `WebhookId`, a `From<&str>` placed after it, so a caller builds one from
/// a literal or a stored id with `WebhookId::from(id)` as well as from a `String`
pub fn add_str_conversions(file: &mut syn::File) {
    for item in std::mem::take(&mut file.items) {
        let newtype = match &item {
            syn::Item::Struct(item) if is_string_newtype(item) => Some(item.ident.clone()),
            _ => None,
        };

        file.items.push(item);

        if let Some(name) = newtype {
            file.items.push(syn::parse_quote! {
                impl ::std::convert::From<&str> for #name {
                    fn from(value: &str) -> Self {
                        Self(value.to_owned())
                    }
                }
            });
        }
    }
}

/// The value of a `#[serde(rename = "...")]` attribute
pub fn serde_rename(attrs: &[syn::Attribute]) -> Option<String> {
    let mut rename = None;

    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        let _ = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                rename = Some(meta.value()?.parse::<syn::LitStr>()?.value());
            } else if meta.input.peek(syn::Token![=]) {
                meta.value()?.parse::<syn::Expr>()?;
            }

            Ok(())
        });
    }

    rename
}

/// Whether `ty` is `String`, by any path
pub fn is_string(ty: &syn::Type) -> bool {
    matches!(ty, syn::Type::Path(path)
        if path.path.segments.last().is_some_and(|segment| segment.ident == "String"))
}

/// The enum as a [`StringEnum`] when every variant is a unit variant renamed to its wire value
fn string_enum(item: &syn::ItemEnum) -> Option<StringEnum> {
    if has_serde_arg(&item.attrs, "tag") || has_serde_arg(&item.attrs, "untagged") {
        return None;
    }

    let variants = item
        .variants
        .iter()
        .map(|variant| {
            if !matches!(variant.fields, syn::Fields::Unit) {
                return None;
            }

            Some(StringVariant {
                ident: variant.ident.clone(),
                docs: doc_attrs(&variant.attrs),
                value: serde_rename(&variant.attrs)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;

    Some(StringEnum {
        name: item.ident.clone(),
        docs: doc_attrs(&item.attrs),
        variants,
    })
}

fn doc_attrs(attrs: &[syn::Attribute]) -> Vec<syn::Attribute> {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("doc"))
        .cloned()
        .collect()
}

fn open_string_enum(string_enum: &StringEnum) -> TokenStream {
    let StringEnum {
        name,
        docs,
        variants,
    } = string_enum;

    let idents: Vec<_> = variants.iter().map(|variant| &variant.ident).collect();
    let variant_docs: Vec<_> = variants.iter().map(|variant| &variant.docs).collect();
    let values: Vec<_> = variants.iter().map(|variant| &variant.value).collect();

    quote! {
        #(#docs)*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub enum #name {
            #( #(#variant_docs)* #idents, )*
            /// A value this version of the SDK does not know, as the API sent it
            Unknown(::std::string::String),
        }

        impl #name {
            /// The value as the API sends it
            pub fn as_str(&self) -> &str {
                match self {
                    #( Self::#idents => #values, )*
                    Self::Unknown(value) => value,
                }
            }
        }

        impl ::std::fmt::Display for #name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl ::std::convert::From<&str> for #name {
            fn from(value: &str) -> Self {
                match value {
                    #( #values => Self::#idents, )*
                    other => Self::Unknown(other.to_owned()),
                }
            }
        }

        impl ::std::convert::From<::std::string::String> for #name {
            fn from(value: ::std::string::String) -> Self {
                match value.as_str() {
                    #( #values => Self::#idents, )*
                    _ => Self::Unknown(value),
                }
            }
        }

        impl ::std::str::FromStr for #name {
            type Err = ::std::convert::Infallible;
            fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                Ok(value.into())
            }
        }

        impl ::serde::Serialize for #name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> ::serde::Deserialize<'de> for #name {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> ::std::result::Result<Self, D::Error> {
                <::std::string::String as ::serde::Deserialize>::deserialize(deserializer).map(Self::from)
            }
        }
    }
}

/// Whether `item` is an impl block for one of the string enums [`open_string_enum`] replaces
fn implements_one_of(item: &syn::ItemImpl, string_enums: &[StringEnum]) -> bool {
    let syn::Type::Path(path) = &*item.self_ty else {
        return false;
    };

    path.path.get_ident().is_some_and(|ident| {
        string_enums
            .iter()
            .any(|string_enum| string_enum.name == *ident)
    })
}

/// Whether a `#[serde(...)]` attribute among `attrs` sets `arg`, as in `tag = "provider"` or `untagged`
fn has_serde_arg(attrs: &[syn::Attribute], arg: &str) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("serde"))
        .any(|attr| {
            let mut found = false;

            let _ = attr.parse_nested_meta(|meta| {
                found |= meta.path.is_ident(arg);

                if meta.input.peek(syn::Token![=]) {
                    meta.value()?.parse::<syn::Expr>()?;
                }

                Ok(())
            });

            found
        })
}

fn is_string_newtype(item: &syn::ItemStruct) -> bool {
    let syn::Fields::Unnamed(fields) = &item.fields else {
        return false;
    };

    let mut fields = fields.unnamed.iter();

    match (fields.next(), fields.next()) {
        (Some(field), None) => is_string(&field.ty),
        _ => false,
    }
}
