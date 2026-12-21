//! Extract the framed validator and renderer calls with their original control flow.

use super::{initializer, local_name, path_is, validation, Package, Result};
use crate::{
    changes, dependency_upgrade, hash, native, obligations::ResolvedCall, publication,
    unified_resolution::RequiredPins, unified_source, Program, Server,
};
use llmlang_spg::{
    canonical_ast::{
        byte_renderer_source::reserved,
        parse_body_type_annotation, DirectCall, PackageCallSignature,
        BOOTSTRAP_LENGTH_CONTRACT, BOOTSTRAP_SCALAR_FRAME_RENDERER,
    },
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, ExprCall, Ident, Lit, Stmt};

const APPEND: &str = "stdlib.extend_from_slice";
const VALIDATOR: &str = "bootstrap_rust_compiller.validator";

/// Resolve the explicitly qualified validator in this candidate's local Linux bindings.
fn validator_binding(package: &Package) -> Result<(DirectCall, &str)> {
    let mut matches = package.tables["bindings"].values().filter_map(|row| {
        let interface = package.tables["interfaces"].get(row["interface_hash"].as_str()?)?;
        (interface["name"] == VALIDATOR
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

/// Check both dispatch continuations and report the proposed exact local providers.
pub(super) fn check(
    package: &Package,
    paired: &[Stmt],
    single: &Expr,
    names: [&Ident; 5],
) -> Result<Value> {
    if paired.iter().any(|statement| {
        initializer(statement).is_some_and(|(_, value)| matches!(value,
            Expr::Call(call) if path_is(&call.func, "allocation::try_values")))
    }) {
        return check_reserved(package, paired, single, names);
    }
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
    let bound = matches!(first.expr.as_ref(), Expr::Call(call)
        if path_is(&call.func, "bootstrap_rust_compiller::validator"));
    let (validator, interface_hash) = if bound {
        let (reference, interface_hash) = validator_binding(package)?;
        (reference, Some(interface_hash))
    } else {
        let (implementation, contract) = exact_call(&first.expr, 4)?;
        (
            DirectCall {
                impl_hash: implementation.value(),
                required_contract_hash: contract.value(),
            },
            None,
        )
    };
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

    let validate = |input: &Ident, arity: &Ident| -> Expr {
        if bound {
            parse_quote!(bootstrap_rust_compiller::validator(#input, #arity))
        } else {
            let DirectCall {
                impl_hash,
                required_contract_hash,
            } = &validator;
            parse_quote!(call(#impl_hash, #required_contract_hash, #input, #arity))
        }
    };
    let validate_helper = validate(helper, fallback);
    let validate_caller = validate(caller, arity);
    let validate_whole = validate(whole, fallback);
    let expected_paired: Block = parse_quote!({
        if !#validate_helper || !#validate_caller { return 1; }
        let mut #module = call(#render_pin, #render_contract, #helper, true, #fallback);
        let #caller_output = call(#render_pin, #render_contract, #caller, false, #arity);
        if slice::len(&#module[..]) == 0 || slice::len(&#caller_output[..]) == 0 { return 1; }
        stdlib::extend_from_slice(#module, &#caller_output[..]);
        #module
    });
    let expected_single: Expr = parse_quote!({
        if !#validate_whole { return 1; }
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

    let renderer = DirectCall {
        impl_hash: render_pin.value(),
        required_contract_hash: render_contract.value(),
    };
    let mut validator = provider(package, &validator, &["ByteSlice", "U8"], "Bool", bound)?;
    if let Some(interface_hash) = interface_hash {
        validator["interface_hash"] = json!(interface_hash);
    }
    Ok(json!({
        "validator": validator,
        "renderer": provider(package, &renderer, &["ByteSlice", "Bool", "U8"], "ByteVec", false)?,
        "append": APPEND,
        "append_source_hash": hash(&append.to_token_stream().to_string())?,
    }))
}

/// Check the ordered source of the future ordinary caller. Publication stays
/// closed until these source edges have checked target bindings and lowering.
fn check_reserved(
    package: &Package, paired: &[Stmt], single: &Expr, names: [&Ident; 5],
) -> Result<Value> {
    let [caller, helper, whole, arity, fallback] = names;
    let bound = |bytes: u64| syn::LitInt::new(&bytes.to_string(), proc_macro2::Span::call_site());
    let single_size = bound(reserved::MAX_ADDITIONAL);
    let paired_bytes = reserved::MAX_ADDITIONAL.checked_mul(2)
        .filter(|size| *size <= i64::MAX as u64)
        .ok_or_else(|| validation("paired reserve exceeds the Linux byte allocation limit"))?;
    let paired_size = bound(paired_bytes);
    let expected_paired: Block = parse_quote!({
        if !bootstrap_rust_compiller::validator(#helper, #fallback)
            || !bootstrap_rust_compiller::validator(#caller, #arity) { return 1; }
        let reservation: Option<Allocation<U8>> = allocation::try_values(#paired_size);
        let destination = match reservation { Some(owner) => owner, None => return 2 };
        let destination = match bootstrap_rust_compiller::render_reserved(#helper, true, #fallback, destination) {
            Ok(owner) => owner, Err(error) => return error,
        };
        let destination = match bootstrap_rust_compiller::render_reserved(#caller, false, #arity, destination) {
            Ok(owner) => owner, Err(error) => return error,
        };
        allocation::into_values(destination)
    });
    let expected_single: Expr = parse_quote!({
        if !bootstrap_rust_compiller::validator(#whole, #fallback) { return 1; }
        let reservation: Option<Allocation<U8>> = allocation::try_values(#single_size);
        let destination = match reservation { Some(owner) => owner, None => return 2 };
        let destination = match bootstrap_rust_compiller::render_reserved(#whole, false, #fallback, destination) {
            Ok(owner) => owner, Err(error) => return error,
        };
        allocation::into_values(destination)
    });
    if expected_paired.stmts.iter().map(|stmt| stmt.to_token_stream().to_string())
        .ne(paired.iter().map(|stmt| stmt.to_token_stream().to_string()))
        || expected_single.to_token_stream().to_string() != single.to_token_stream().to_string()
    {
        return Err(validation("reserved frame must preserve capacities, ordered owner moves and both failure outcomes"));
    }
    let validator = match validator_binding(package) {
        Ok((reference, interface)) => {
            let mut value = provider(package, &reference, &["ByteSlice", "U8"], "Bool", true)?;
            value["interface_hash"] = json!(interface);
            value
        }
        Err(error) if error.message == "frame dispatch requires the exact selected Linux validator binding" =>
            json!({"status": "MISSING_UNIFIED_PROVIDER", "name": VALIDATOR}),
        Err(error) => return Err(error),
    };
    Ok(json!({
        "validator": validator,
        "reserved_storage": {
            "status": "CHECKED_CALLER_SOURCE",
            "single_reservation_bytes": reserved::MAX_ADDITIONAL,
            "paired_reservation_bytes": paired_bytes,
            "reservation_failure_status": 2,
            "renderer": "bootstrap_rust_compiller.render_reserved",
            "renderer_error": "forwarded before conversion or output",
            "remaining": "exact Linux renderer binding and ordinary caller verification and emission",
        },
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
    bound: bool,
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
    let status = if bound {
        if !crate::frame_validator::ordinary_covers(row)
            || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        {
            return Err(validation(
                "frame dispatch requires the exact ordinary Linux validator",
            ));
        }
        "CHECKED_BOUND_PROTOTYPE"
    } else {
        native::check_direct_target(row)?;
        "CHECKED_PROTOTYPE"
    };
    changes::check_exact_function_contract(package, &reference.required_contract_hash)?;
    Ok(json!({"reference": reference, "status": status,
        "function_signature_hash": candidate.function_signature_hash}))
}

/// Reuse the checked Linux validator from the exact current owner publication
/// without admitting the frame or changing any renderer requirement.
pub(super) fn attach_validator_publication(server: &Server, owner: &Program, dispatch: &mut Value) {
    if owner.name != llmlang_spg::named_function_text::ordinary_validator::OWNER
        || dispatch["validator"]["status"] != "CHECKED_BOUND_PROTOTYPE"
    {
        return;
    }
    let pin = match dispatch["validator"]["reference"]["impl_hash"].as_str() {
        Some(pin) => pin,
        None => return,
    };
    let Some(row) = owner.tables["functions"].get(pin) else {
        return;
    };
    if !crate::frame_validator::ordinary_covers(row) {
        return;
    }
    dispatch["validator_publication"] = match (|| -> Result<Value> {
        let (_, published) = server
            .active_unified(&owner.name)?
            .ok_or_else(|| validation("frame validator requires a published compiler owner"))?;
        if published.tables["functions"].get(pin) != Some(row)
            || published.tables["imports"] != owner.tables["imports"]
        {
            return Err(validation(
                "frame validator differs from the published owner row or imports",
            ));
        }
        let catalog = Server::native_catalog(published)?;
        let binding = catalog
            .get(VALIDATOR)
            .ok_or_else(|| validation("published frame validator lacks its qualified binding"))?;
        let (target, implementation) =
            binding.select(native::LINUX_X86_64, &published.tables["functions"])?;
        if target != native::LINUX_X86_64
            || implementation != pin
            || dispatch["validator"]["interface_hash"] != binding.pin.interface_hash
            || dispatch["validator"]["reference"]["required_contract_hash"]
                != binding.pin.required_contract_hash
        {
            return Err(validation(
                "frame validator differs from the exact published Linux binding",
            ));
        }
        let checked = server.check_ordinary_validator_output(published)?;
        let output = checked
            .get(pin)
            .ok_or_else(|| validation("published frame validator lacks checked Linux output"))?;
        if !output["subject"]["selected_exports"]
            .as_array()
            .is_some_and(|exports| exports.iter().any(|name| name == VALIDATOR))
        {
            return Err(validation(
                "frame validator publication lacks the checked qualified export",
            ));
        }
        Ok(json!({
            "status": "CHECKED_LINKED_RUST",
            "owner": published.name,
            "publication_inputs": published.publication_inputs()?,
            "binding": binding.pin,
            "output": output,
        }))
    })() {
        Ok(value) => value,
        Err(error) => json!({"status": "REJECTED", "message": error.message}),
    };
    if dispatch["validator_publication"]["status"] == "CHECKED_LINKED_RUST"
        && dispatch["renderer"]["status"] == "MISSING_UNIFIED_PROVIDER"
    {
        dispatch["first_unresolved_dispatch_provider"] = json!({
            "provider": "renderer",
            "reference": dispatch["renderer"]["reference"],
            "obligation": "checked ordinary renderer including append reservation failure",
        });
        if dispatch["renderer"]["reference"]["impl_hash"] == BOOTSTRAP_SCALAR_FRAME_RENDERER
            && dispatch["renderer"]["reference"]["required_contract_hash"] == BOOTSTRAP_LENGTH_CONTRACT
        {
            dispatch["first_unresolved_dispatch_provider"]["caller_preallocation"] = json!({
                "status": "NOT_ESTABLISHED",
                "renderer_output": "the exact call returns an owned vector and accepts no writable output",
                "paired_append": "the destination is the helper's returned vector with no checked spare capacity",
            });
        }
    }
}
