//! Extract the framed validator and renderer calls with their original control flow.

use super::{validation, Package, Result};
use crate::{changes, native, unified_source};
use llmlang_spg::{
    canonical_ast::{byte_renderer_source::reserved, parse_body_type_annotation, DirectCall},
    semantic_identity::SemanticFunction,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Ident, Stmt};

/// Resolve the explicitly qualified validator in this candidate's local Linux bindings.
fn validator_binding<'a>(package: &'a Package, validator: &str) -> Result<(DirectCall, &'a str)> {
    let mut matches = package.tables["bindings"].values().filter_map(|row| {
        let interface = package.tables["interfaces"].get(row["interface_hash"].as_str()?)?;
        (interface["name"] == validator
            && llmlang_spg::target_scope(row).ok()? == native::LINUX_X86_64)
            .then_some((row, interface))
    });
    let (row, interface) = matches.next().ok_or_else(|| {
        validation("frame dispatch requires the exact selected Linux validator binding")
    })?;
    if matches.next().is_some() {
        return Err(validation("ambiguous exact Linux validator binding"));
    }
    let implementation = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing bound validator implementation"))?;
    let contract = interface["public_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing bound validator contract"))?;
    let interface_hash = row["interface_hash"]
        .as_str()
        .ok_or_else(|| validation("missing bound validator interface"))?;
    Ok((
        DirectCall {
            impl_hash: implementation.into(),
            required_contract_hash: contract.into(),
        },
        interface_hash,
    ))
}

/// Require a local validator and a reserved renderer on both dispatch paths.
pub(super) fn check(
    package: &Package,
    paired: &[Stmt],
    single: &Expr,
    names: [&Ident; 5],
) -> Result<Value> {
    let [caller, helper, whole, arity, fallback] = names;
    let bound = |bytes: u64| syn::LitInt::new(&bytes.to_string(), proc_macro2::Span::call_site());
    let single_size = bound(reserved::MAX_ADDITIONAL);
    let paired_bytes = reserved::MAX_ADDITIONAL
        .checked_mul(2)
        .filter(|size| *size <= i64::MAX as u64)
        .ok_or_else(|| validation("paired reserve exceeds the Linux byte allocation limit"))?;
    let paired_size = bound(paired_bytes);
    let block: Block = parse_quote!({ #(#paired)* });
    use llmlang_spg::canonical_ast::ordinary_run_frame as frame;
    let [validator_name, renderer_name] = frame::dispatch_paths(&block)
        .map_err(|error| validation(format!("reserved frame dispatch requires local guard and result operands - {error}")))?;
    let guard = frame::slot_path(&validator_name).map_err(validation)?;
    let render = frame::slot_path(&renderer_name).map_err(validation)?;
    let expected_paired: Block = parse_quote!({
        if !#guard(#helper, #fallback)
            || !#guard(#caller, #arity) { return 1; }
        let reservation: Option<Allocation<U8>> = allocation::try_values(#paired_size);
        let destination = match reservation { Some(owner) => owner, None => return 2 };
        let destination = match #render(#helper, true, #fallback, destination) {
            Ok(owner) => owner, Err(error) => return error,
        };
        let destination = match #render(#caller, false, #arity, destination) {
            Ok(owner) => owner, Err(error) => return error,
        };
        allocation::into_values(destination)
    });
    let expected_single: Expr = parse_quote!({
        if !#guard(#whole, #fallback) { return 1; }
        let reservation: Option<Allocation<U8>> = allocation::try_values(#single_size);
        let destination = match reservation { Some(owner) => owner, None => return 2 };
        let destination = match #render(#whole, false, #fallback, destination) {
            Ok(owner) => owner, Err(error) => return error,
        };
        allocation::into_values(destination)
    });
    if expected_paired
        .stmts
        .iter()
        .map(|stmt| stmt.to_token_stream().to_string())
        .ne(paired.iter().map(|stmt| stmt.to_token_stream().to_string()))
        || expected_single.to_token_stream().to_string() != single.to_token_stream().to_string()
    {
        return Err(validation("reserved frame must preserve capacities, ordered owner moves and both failure outcomes"));
    }
    let (reference, interface) = validator_binding(package, &validator_name)?;
    let mut validator = validator_prototype(package, &reference)?;
    validator["interface_hash"] = json!(interface);
    Ok(json!({
        "validator": validator,
        "reserved_storage": {
            "status": "CHECKED_CALLER_SOURCE",
            "single_reservation_bytes": reserved::MAX_ADDITIONAL,
            "paired_reservation_bytes": paired_bytes,
            "reservation_failure_status": 2,
            "renderer": renderer_name,
            "renderer_error": "forwarded before conversion or output",
            "remaining": "exact Linux renderer binding and ordinary caller verification and emission",
        },
    }))
}

fn validator_prototype(package: &Package, reference: &DirectCall) -> Result<Value> {
    let parameters = ["ByteSlice", "U8"];
    let Some(row) = package.tables["functions"].get(&reference.impl_hash) else {
        return Err(validation("missing bound frame validator body"));
    };
    let candidate = SemanticFunction::from_row(&reference.impl_hash, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let matches_type = |value: &Value, expected: &str| {
        let expected = parse_body_type_annotation(expected);
        value
            .as_str()
            .and_then(|name| parse_body_type_annotation(name).ok())
            .is_some_and(|actual| expected.is_ok_and(|expected| actual == expected))
    };
    if !unified_source::is_unified_row(package, row)
        || candidate.named_text.is_none()
        || candidate.provided_contract_hash != reference.required_contract_hash
        || signature.typed.get("safety").is_some()
        || signature.typed.get("type_parameters").is_some()
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || !signature.typed["parameters"]
            .as_array()
            .is_some_and(|actual| {
                actual.len() == parameters.len()
                    && actual
                        .iter()
                        .zip(parameters)
                        .all(|(field, expected)| matches_type(&field["type"], expected))
            })
        || !matches_type(&signature.typed["result"], "Bool")
    {
        return Err(validation(
            "frame dispatch provider has a different unified signature or contract",
        ));
    }
    if !crate::frame_validator::ordinary_covers(row)
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(validation(
            "frame dispatch requires the exact ordinary Linux validator",
        ));
    }
    changes::check_exact_function_contract(package, &reference.required_contract_hash)?;
    Ok(
        json!({"reference": reference, "status": "CHECKED_BOUND_PROTOTYPE",
        "function_signature_hash": candidate.function_signature_hash}),
    )
}

#[test]
fn rejects_unreserved_renderer_even_with_a_qualified_validator() {
    let package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let implementation = "1".repeat(64);
    let contract = "2".repeat(64);
    let paired: Block = parse_quote!({
        if !local::validator(helper, fallback) || !local::validator(caller, arity) { return 1; }
        let mut module = call(#implementation, #contract, helper, true, fallback);
        let output = call(#implementation, #contract, caller, false, arity);
        if slice::len(&module[..]) == 0 || slice::len(&output[..]) == 0 { return 1; }
        buffer::extend(module, &output[..]);
        module
    });
    let single: Expr = parse_quote!({
        if !local::validator(whole, fallback) { return 1; }
        call(#implementation, #contract, whole, false, fallback)
    });
    let names: [Ident; 5] = ["caller", "helper", "whole", "arity", "fallback"]
        .map(|name| syn::parse_str(name).unwrap());
    let error = check(&package, &paired.stmts, &single, names.each_ref()).unwrap_err();
    assert!(error.message.contains("reserved frame"));
}
