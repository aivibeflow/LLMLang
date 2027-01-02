//! Admit and lower the standalone affine UTF-8 conversion.
use super::{changes, native, unified_source, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{utf8_transfer, Expression, Pattern, ScalarBody, Statement},
    named_function_text::NamedFunctionText,
};
use quote::{format_ident, quote};
use serde_json::Value;

pub(super) fn check_contract(
    package: &Package,
    contract: &str,
    target: native::Target<'_>,
) -> Result<()> {
    changes::check_exact_function_contract(package, contract)?;
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "standalone UTF-8 transfer requires Linux x86-64 scope",
        ));
    }
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if contract != empty {
        return Err(validation(
            "standalone UTF-8 transfer requires its empty provided contract",
        ));
    }
    Ok(())
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<ScalarBody> {
    let signature = package.function_signature(row).map_err(validation)?;
    if !utf8_transfer::signature(&signature) {
        return Err(validation(
            "standalone UTF-8 transfer requires the owned allocation prototype",
        ));
    }
    check_contract(
        package,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing standalone UTF-8 contract"))?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    let envelope = unified_source::decode_row(package, row)?;
    utf8_transfer::check(&envelope.body).map_err(validation)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let (printed, reparsed) =
        NamedFunctionText::from_utf8_transfer(&text.text, &signature).map_err(validation)?;
    if text != printed || reparsed != envelope {
        return Err(validation(
            "named UTF-8 transfer changes its checked canonical body",
        ));
    }
    Ok(envelope.body)
}

pub(super) fn check_intrinsic(package: &Package, catalog: &native::Catalog) -> Result<()> {
    if !native::collection_operation_is_intrinsic(
        "allocation::into_utf8",
        &package.manifest.language_version,
        catalog,
    ) {
        return Err(validation(
            "standalone UTF-8 requires the unshadowed allocation conversion",
        ));
    }
    Ok(())
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<syn::Block> {
    let body = checked_row(package, row)?;
    let caller = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing standalone UTF-8 identity"))?;
    let catalog = bindings
        .interfaces
        .get(caller)
        .ok_or_else(|| validation("missing standalone UTF-8 binding catalog"))?;
    check_intrinsic(package, catalog)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let input: syn::Ident = syn::parse_str(
        signature.typed["parameters"][0]["name"]
            .as_str()
            .ok_or_else(|| validation("missing UTF-8 allocation input"))?,
    )
    .map_err(validation)?;
    let first = slot(0);
    let mut statements = Vec::with_capacity(body.statements.len());
    for statement in body.statements {
        let tokens = match statement {
            Statement::Let {
                id, initializer, ..
            } => {
                let local = slot(id);
                let value = expression(&initializer)?;
                quote!(let #local = #value;)
            }
            Statement::Return { value } => {
                let value = expression(&value)?;
                quote!(#value)
            }
            Statement::Match {
                scrutinee, arms, ..
            } => {
                let scrutinee = expression(&scrutinee)?;
                let arms = arms
                    .into_iter()
                    .map(|arm| {
                        let constructor = match &arm.pattern {
                            Pattern::Ok { payload } => {
                                (quote!(core::result::Result::Ok), payload.as_ref())
                            }
                            Pattern::Err { payload } => {
                                (quote!(core::result::Result::Err), payload.as_ref())
                            }
                            _ => return Err(validation("missing checked UTF-8 outcome")),
                        };
                        let (constructor, Pattern::Binding { id }) = constructor else {
                            return Err(validation("missing UTF-8 outcome owner"));
                        };
                        let binding = slot(*id);
                        Ok(quote!(#constructor(#binding) => #constructor(#binding)))
                    })
                    .collect::<Result<Vec<_>>>()?;
                quote!(match #scrutinee { #(#arms),* })
            }
            _ => return Err(validation("unsupported standalone UTF-8 statement")),
        };
        statements.push(tokens);
    }
    Ok(syn::parse_quote!({ let #first = #input; #(#statements)* }))
}

fn slot(id: u32) -> syn::Ident {
    format_ident!("__llmlang_utf8_{id}")
}

fn expression(expr: &Expression) -> Result<proc_macro2::TokenStream> {
    match expr {
        Expression::Binding { id } => {
            let binding = slot(*id);
            Ok(quote!(#binding))
        }
        Expression::IntoUtf8 { owner } if matches!(owner.as_ref(), Expression::Binding { .. }) => {
            let owner = expression(owner)?;
            Ok(quote!(llmlang_allocation_into_utf8(#owner)))
        }
        _ => Err(validation(
            "missing checked standalone UTF-8 transfer expression",
        )),
    }
}
