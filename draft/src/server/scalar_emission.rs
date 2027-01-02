//! Correlate ordinary scalar slot forwarding with the assembled Rust unit.
//! The graph records a set of pins. It cannot represent argument order or multiplicity.
use super::{
    native, obligations::ResolvedCall, publication, scoped_emission::unique, unified_source,
    validation, Package, Program, Result,
};
use llmlang_spg::{
    canonical_ast::{
        BodyType, DirectCallSignature, Expression, PackageCallSignature, ScalarCallableForm,
        ScalarCallableKind, ScalarType, Statement,
    },
    semantic_identity::{interface_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Ident, ItemFn};

fn fixed(kind: &ScalarType) -> bool {
    use ScalarType::*;
    matches!(kind, I8 | I16 | I32 | I64 | U8 | U16 | U32 | U64)
}

fn declaration(package: &Package, id: &str, item: &ItemFn) -> Result<Vec<Ident>> {
    let row = &package.tables["functions"][id];
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let typed = &signature.typed;
    let ty = |value: &serde_json::Value| -> Result<Ident> {
        let name = match value.as_str() {
            Some("I32") => "I32",
            Some(name) => llmlang_spg::scalar_integer_kind(name)
                .ok_or_else(|| validation("expected fixed scalar slot"))?,
            None => return Err(validation("missing scalar slot type")),
        };
        syn::parse_str(name).map_err(validation)
    };
    let mut names = Vec::new();
    let mut params = Vec::new();
    for p in typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing scalar parameters"))?
    {
        let name: Ident = syn::parse_str(p["name"].as_str().unwrap_or("")).map_err(validation)?;
        let kind = ty(&p["type"])?;
        params.push(quote!(#name:#kind));
        names.push(name);
    }
    let result = ty(&typed["result"])?;
    let symbol = native::source_symbol(&function.impl_hash);
    let expected: syn::Signature =
        parse_quote!(fn #symbol(#(#params),*)->core::result::Result<#result,LlmlangError>);
    if !item.attrs.is_empty()
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation("changed ordinary scalar declaration"));
    }
    Ok(names)
}

pub(super) fn check_output(
    package: &Package,
    bindings: &native::CallBindings,
    dependencies: Option<&BTreeMap<String, &Program>>,
    target: native::Target<'_>,
    output: &native::Output,
) -> Result<()> {
    let mut parsed = None;
    for (id, calls) in &output.calls {
        let Some(row) = package.tables["functions"].get(id) else {
            continue;
        };
        let body = &row["canonical_body"]["body"];
        if !unified_source::is_unified_row(package, row)
            || !matches!(
                body["statements"][0]["value"]["kind"].as_str(),
                Some("direct_call" | "package_call" | "binding")
            )
            || body["statements"].as_array().map(Vec::len) != Some(1)
            || !body["parameters"].as_array().is_some_and(|p| p.len() >= 2)
        {
            continue;
        }
        let ast = unified_source::decode_row(package, row)?.body;
        if ast.callable_kind != ScalarCallableKind::Synchronous
            || ast.callable_form != ScalarCallableForm::Ordinary
            || !ast
                .parameters
                .iter()
                .chain([&ast.result])
                .all(|t| matches!(t,BodyType::Scalar(k) if fixed(k)))
        {
            continue;
        }
        let [Statement::Return { value }] = ast.statements.as_slice() else {
            continue;
        };
        if let Expression::DirectCall { arguments, .. }
        | Expression::PackageCall { arguments, .. } = value
        {
            if !arguments
                .iter()
                .all(|v| matches!(v, Expression::Binding { .. }))
            {
                continue;
            }
        }
        let (edge, signature, args) = match value {
            Expression::DirectCall {
                reference,
                signature: DirectCallSignature::Scalar(sig),
                arguments,
            } => {
                native::check_direct_target(
                    package.tables["functions"]
                        .get(&reference.impl_hash)
                        .ok_or_else(|| validation("missing direct scalar target"))?,
                )?;
                (
                    Some(ResolvedCall {
                        callee_impl_hash: reference.impl_hash.clone(),
                        required_contract_hash: reference.required_contract_hash.clone(),
                        binding: None,
                    }),
                    Some(sig),
                    arguments.as_slice(),
                )
            }
            Expression::PackageCall {
                reference,
                signature: PackageCallSignature::Scalar(sig),
                arguments,
            } => {
                let pin = bindings
                    .package_links
                    .get(&(id.clone(), reference.clone()))
                    .ok_or_else(|| validation("missing scalar selection"))?;
                let provider = dependencies
                    .and_then(|deps| {
                        deps.values()
                            .copied()
                            .find(|p| p.name == reference.package_slot)
                    })
                    .ok_or_else(|| validation("missing selected scalar provider"))?;
                let selected = publication::select_package_binding(
                    provider,
                    reference,
                    &reference.qualified_interface,
                    target,
                )?;
                // A compatible public revision may differ from the retained requirement.
                let identity = |contract: &str| {
                    interface_hash(
                        &reference.qualified_interface,
                        contract,
                        &reference.function_signature_hash,
                    )
                    .map_err(validation)
                };
                if selected.implementation_hash != pin
                    || identity(&reference.required_contract_hash)?
                        != reference.required_interface_hash
                    || identity(&selected.pin.required_contract_hash)? != selected.interface_hash
                {
                    return Err(validation("changed scalar provider or required interface"));
                }
                (
                    Some(ResolvedCall {
                        callee_impl_hash: pin.clone(),
                        required_contract_hash: reference.required_contract_hash.clone(),
                        binding: None,
                    }),
                    Some(sig),
                    arguments.as_slice(),
                )
            }
            Expression::Binding { .. } => (None, None, std::slice::from_ref(value)),
            _ => continue,
        };
        if calls != &edge.iter().cloned().collect::<BTreeSet<_>>() {
            return Err(validation("changed scalar call edge"));
        }
        let file = match &parsed {
            Some(file) => file,
            None => parsed.insert(syn::parse_file(&output.source).map_err(validation)?),
        };
        let caller = unique(file, id)?;
        let names = declaration(package, id, caller)?;
        let mut operands = Vec::new();
        for arg in args {
            let Expression::Binding { id: slot } = arg else {
                return Err(validation("expected scalar binding"));
            };
            operands.push(
                names
                    .get(*slot as usize)
                    .ok_or_else(|| validation("invalid scalar argument slot"))?,
            );
        }
        let expression = if let Some(edge) = edge {
            let callee = &edge.callee_impl_hash;
            let provider = package.tables["functions"]
                .get(callee)
                .ok_or_else(|| validation("missing scalar callee"))?;
            native::require_function_target(provider, target)?;
            let actual = llmlang_spg::canonical_ast::scalar_signature_from_row(
                &package.manifest,
                provider["function_signature_hash"].as_str().unwrap_or(""),
                &package.tables["function_signatures"],
            )
            .map_err(validation)?;
            if Some(&actual) != signature {
                return Err(validation("changed selected scalar call prototype"));
            }
            declaration(package, callee, unique(file, callee)?)?;
            let symbol = native::source_symbol(callee);
            quote!(#symbol(#(#operands),*)?)
        } else {
            let slot = operands[0];
            quote!(#slot)
        };
        let expected: syn::Block = parse_quote!({return Ok(#expression);});
        if caller.block.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(validation("changed emitted scalar argument or result slot"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
