//! Lower reachable package literals and nominal enum constants.

use super::{native, validation, Package, Result};
use llmlang_spg::{
    constant::{source_constant_pin, Declaration, Variant},
    structure::{variant_layout, CopyPolicy},
};
use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use serde_json::Value;
use syn::{Ident, Path};

pub(super) fn symbol(hash: &str) -> Ident {
    format_ident!("Constant_{hash}")
}

pub(super) fn declaration(package: &Package, hash: &str) -> Result<Declaration> {
    let row = package.tables.get("constants").and_then(|rows| rows.get(hash))
        .ok_or_else(|| validation(format!("missing constant pin {hash}")))?;
    serde_json::from_value(row["canonical_declaration"].clone()).map_err(validation)
}

pub(super) fn variant_arity(package: &Package, path: &Path) -> Option<usize> {
    if path.leading_colon.is_some() || path.segments.len() != 2
        || path.segments.iter().any(|part| !part.arguments.is_empty())
    {
        return None;
    }
    let name = path.segments.first()?.ident.to_string();
    let hash = source_constant_pin(&name)?;
    let Declaration::Enum { variants, .. } = declaration(package, hash).ok()? else {
        return None;
    };
    let variant_name = &path.segments.last()?.ident;
    variants.into_iter().find(|variant| variant_name == &variant.name)
        .map(|variant| variant.payload.len())
}

pub(super) fn emit(package: &Package, hash: &str) -> Result<TokenStream> {
    let version = &package.manifest.language_version;
    let name = symbol(hash);
    match declaration(package, hash)? {
        Declaration::Enum { variants, copy_policy } => {
            enum_definition(&name, &variants, copy_policy, version)
        }
        Declaration::Literal { kind, value } => {
            llmlang_spg::constant::validate_literal(&kind, &value).map_err(validation)?;
            let ty = native::library_type(version, &Value::String(kind), false)?;
            let value: TokenStream = if let Some(value) = value.as_str() {
                value.parse().map_err(validation)?
            } else {
                let value = value.as_bool().expect("validated Boolean constant");
                quote!(#value)
            };
            Ok(quote! {
                #[allow(non_upper_case_globals)]
                pub const #name: #ty = #value;
            })
        }
    }
}

pub(super) fn enum_definition(
    name: &Ident, variants: &[Variant], copy_policy: CopyPolicy, version: &str,
) -> Result<TokenStream> {
    let mut cases = Vec::new();
    for variant in variants {
        let identifier: Ident = syn::parse_str(&variant.name).map_err(validation)?;
        let payload = variant.payload.iter().map(|kind| {
            native::library_type(version, &Value::String(kind.clone()), true)
        }).collect::<Result<Vec<_>>>()?;
        cases.push(if payload.is_empty() {
            quote!(#identifier)
        } else {
            quote!(#identifier(#(#payload),*))
        });
    }
    let repr = if variants.iter().any(|variant| !variant.payload.is_empty()) {
        quote!(#[repr(C, u32)])
    } else {
        quote!(#[repr(u32)])
    };
    let copy = (copy_policy == CopyPolicy::Copyable).then(|| quote!(#[derive(Clone, Copy)]));
    let layout = variant_layout(variants).map_err(validation)?;
    let size = Literal::u64_unsuffixed(layout.size);
    let alignment = Literal::u64_unsuffixed(layout.alignment);
    Ok(quote! {
        #repr #copy #[derive(Debug, PartialEq, Eq)]
        pub enum #name { #(#cases,)* }
        const _: () = {
            assert!(core::mem::size_of::<#name>() == #size);
            assert!(core::mem::align_of::<#name>() == #alignment);
        };
    })
}
