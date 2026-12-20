//! Extract the framed validator and renderer calls with their original control flow.

use super::{initializer, local_name, path_is, validation, Package, Result};
use crate::{
    changes, dependency_upgrade, hash, native, obligations::ResolvedCall, publication,
    unified_resolution::RequiredPins, unified_source, Program, Server,
};
use llmlang_spg::{
    canonical_ast::{parse_body_type_annotation, DirectCall, PackageCallSignature},
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, ExprCall, Ident, Lit, Stmt};

const APPEND: &str = "stdlib.extend_from_slice";

/// Check both dispatch continuations and report the proposed exact local providers.
pub(super) fn check(
    package: &Package,
    paired: &[Stmt],
    single: &Expr,
    names: [&Ident; 5],
) -> Result<Value> {
    let [caller, helper, whole, arity, fallback] = names;
    let [Stmt::Expr(Expr::If(validated), _), rendered_module, rendered_caller, _, append, _] =
        paired
    else {
        return Err(validation("frame dispatch must validate before rendering"));
    };
    let Expr::Binary(first_guard) = validated.cond.as_ref() else {
        return Err(validation(
            "frame dispatch requires both ordered validator calls",
        ));
    };
    let Expr::Unary(first) = first_guard.left.as_ref() else {
        return Err(validation(
            "frame dispatch requires the first validator result",
        ));
    };
    let (validate_pin, validate_contract) = exact_call(&first.expr, 4)?;
    let (_, renderer) = initializer(rendered_module)
        .ok_or_else(|| validation("frame dispatch requires the rendered module"))?;
    let (render_pin, render_contract) = exact_call(renderer, 5)?;
    let module = local_name(rendered_module)?;
    let caller_output = local_name(rendered_caller)?;
    if [
        caller,
        helper,
        whole,
        arity,
        fallback,
        module,
        caller_output,
    ]
    .into_iter()
    .collect::<std::collections::BTreeSet<_>>()
    .len()
        != 7
    {
        return Err(validation(
            "frame dispatch requires distinct input and output bindings",
        ));
    }

    let expected_paired: Block = parse_quote!({
        if !call(#validate_pin, #validate_contract, #helper, #fallback)
            || !call(#validate_pin, #validate_contract, #caller, #arity) { return 1; }
        let mut #module = call(#render_pin, #render_contract, #helper, true, #fallback);
        let #caller_output = call(#render_pin, #render_contract, #caller, false, #arity);
        if slice::len(&#module[..]) == 0 || slice::len(&#caller_output[..]) == 0 { return 1; }
        stdlib::extend_from_slice(#module, &#caller_output[..]);
        #module
    });
    let expected_single: Expr = parse_quote!({
        if !call(#validate_pin, #validate_contract, #whole, #fallback) { return 1; }
        call(#render_pin, #render_contract, #whole, false, #fallback)
    });
    if expected_paired
        .stmts
        .iter()
        .map(ToTokens::to_token_stream)
        .map(|tokens| tokens.to_string())
        .ne(paired
            .iter()
            .map(ToTokens::to_token_stream)
            .map(|tokens| tokens.to_string()))
        || expected_single.to_token_stream().to_string() != single.to_token_stream().to_string()
    {
        return Err(validation(
            "frame dispatch must preserve both validation guards, render operands and the final append",
        ));
    }

    let validator = DirectCall {
        impl_hash: validate_pin.value(),
        required_contract_hash: validate_contract.value(),
    };
    let renderer = DirectCall {
        impl_hash: render_pin.value(),
        required_contract_hash: render_contract.value(),
    };
    Ok(json!({
        "validator": provider(package, &validator, &["ByteSlice", "U8"], "Bool")?,
        "renderer": provider(package, &renderer, &["ByteSlice", "Bool", "U8"], "ByteVec")?,
        "append": APPEND,
        "append_source_hash": hash(&append.to_token_stream().to_string())?,
    }))
}

/// Replay the append provider's implementation and refinement at the paired dispatch site.
pub(super) fn replay_append(
    server: &Server,
    owner: &Program,
    source_hash: &Value,
) -> Result<Value> {
    let source_hash = source_hash
        .as_str()
        .ok_or_else(|| validation("missing compiler frame append site"))?;
    llmlang_spg::check_hash(source_hash).map_err(validation)?;
    let reference = changes::pinned_package_requirement(&owner.package(), "stdlib", APPEND)?;
    PackageCallSignature::byte_vector(&reference).map_err(validation)?;
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved frame append stdlib pin"))?;
    if !provider.unified || provider.name != "stdlib" {
        return Err(validation(
            "compiler frame append requires the selected unified stdlib",
        ));
    }
    let target = native::LINUX_X86_64;
    let selected = publication::select_package_binding(provider, &reference, APPEND, target)?;
    if selected.interface_hash != reference.required_interface_hash {
        return Err(validation(
            "compiler frame append requires the exact selected interface",
        ));
    }
    let mut proof = json!({});
    dependency_upgrade::prove_bootstrap_vector_provider(
        server,
        owner,
        &reference,
        provider,
        selected.implementation_hash,
        &reference.required_contract_hash,
        &mut proof,
    )?;
    let inputs = provider.publication_inputs()?;
    let call = ResolvedCall {
        callee_impl_hash: selected.implementation_hash.into(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
    };
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL",
        "source_hash": source_hash,
        "requirement": reference,
        "target": target,
        "call": call,
        "proof": proof,
    });
    evidence["query_hash"] = json!(hash(&("llmlang-frame-append-provider/v1", &evidence))?);
    Ok(evidence)
}

/// Read the literal implementation and contract of an exact source call.
fn exact_call(expr: &Expr, arity: usize) -> Result<(syn::LitStr, syn::LitStr)> {
    let Expr::Call(ExprCall { func, args, .. }) = expr else {
        return Err(validation("frame dispatch requires an exact direct call"));
    };
    if !path_is(func, "call") || args.len() != arity {
        return Err(validation(
            "frame dispatch requires the exact call operands",
        ));
    }
    let mut keys = args.iter().take(2).map(|argument| {
        let Expr::Lit(syn::ExprLit {
            lit: Lit::Str(key), ..
        }) = argument
        else {
            return Err(validation(
                "frame dispatch requires literal provider references",
            ));
        };
        llmlang_spg::check_hash(&key.value()).map_err(validation)?;
        Ok(key.clone())
    });
    Ok((
        keys.next().expect("implementation operand")?,
        keys.next().expect("contract operand")?,
    ))
}

/// Check an available local provider's exact prototype without granting executable evidence.
fn provider(
    package: &Package,
    reference: &DirectCall,
    parameters: &[&str],
    result: &str,
) -> Result<Value> {
    let Some(row) = package.tables["functions"].get(&reference.impl_hash) else {
        return Ok(json!({"reference": reference, "status": "MISSING_UNIFIED_PROVIDER"}));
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
        || !matches_type(&signature.typed["result"], result)
    {
        return Err(validation(
            "frame dispatch provider has a different unified signature or contract",
        ));
    }
    native::check_direct_target(row)?;
    changes::check_exact_function_contract(package, &reference.required_contract_hash)?;
    Ok(
        json!({"reference": reference, "status": "CHECKED_PROTOTYPE",
        "function_signature_hash": candidate.function_signature_hash}),
    )
}
