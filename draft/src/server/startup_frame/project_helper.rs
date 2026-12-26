//! Checked Linux helper with a caller-owned destination and scalar status.

use super::{ordinary_output, reserved_output};
use crate::{
    changes,
    frame_validator::ordinary_output::CheckedOutput,
    hash,
    linear_certificate::{implies, Inequality},
    native,
    obligations::ResolvedCall,
    validation, Package, Program, Result,
};
use llmlang_spg::{
    canonical_ast::{
        byte_renderer_source::reserved::MAX_ADDITIONAL, ordinary_project_helper as helper,
        ordinary_run_frame as frame, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use syn::{parse_quote, Block, Stmt};

pub(crate) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == helper::KIND
}

pub(crate) fn admits_shape(signature: &Value) -> bool {
    signature["result"] == "U8"
        && signature["parameters"].as_array().is_some_and(|params| {
            matches!(params.as_slice(), [frame, implementation, contract, output]
            if frame["name"] == "frame" && implementation["name"] == "implementation"
            && contract["name"] == "contract" && output["name"] == "output"
            && frame["type"] == "ByteSlice" && implementation["type"] == "ByteSlice"
            && contract["type"] == "ByteSlice" && output["type"] == "&mut Allocation<U8>")
        })
}

pub(crate) fn author(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    if target != native::LINUX_X86_64 || provided != BOOTSTRAP_LENGTH_CONTRACT {
        return Err(validation(
            "project_helper requires the exact Linux scope and contract",
        ));
    }
    let append = changes::pinned_package_requirement(package, "stdlib", helper::APPEND)?;
    NamedFunctionText::from_ordinary_project_helper(source, signature, append).map_err(validation)
}

pub(crate) fn reference_ir(row: &Value) -> Result<Value> {
    let append = helper::requirement(&row["canonical_body"]).map_err(validation)?;
    let mut refs = vec![json!({"package_call": append})];
    refs.extend(frame::Frame::direct_calls().map(|call| json!({
        "callee_impl_hash": call.impl_hash, "required_contract_hash": call.required_contract_hash,
    })));
    Ok(json!(refs))
}

pub(crate) fn selected_calls(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<[ResolvedCall; 3]> {
    if target != native::LINUX_X86_64 || row["provided_contract_hash"] != BOOTSTRAP_LENGTH_CONTRACT
    {
        return Err(validation("changed project_helper scope"));
    }
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing project_helper identity"))?;
    let catalog = bindings
        .interfaces
        .get(id)
        .ok_or_else(|| validation("missing project_helper catalog"))?;
    let [validator, renderer] = ordinary_output::selected_dispatch(package, catalog, target)?;
    let reference = helper::requirement(&row["canonical_body"]).map_err(validation)?;
    let site = (id.into(), reference.clone());
    let binding = bindings
        .dependent_bindings
        .get(&site)
        .ok_or_else(|| validation("missing project_helper bounded append binding"))?;
    let provider = package.tables["functions"]
        .get(helper::APPEND_PIN)
        .ok_or_else(|| validation("missing exact project_helper append row"))?;
    let (version, inputs) = frame::Catalog::for_inputs(
        &binding.interface.version_hash, binding.provider_inputs_hash.as_deref().unwrap_or_default(),
    ).map_err(validation)?.provider();
    if ![
        "slice::len",
        "allocation::try_values",
        "allocation::into_values",
        "allocation::capacity",
        "allocation::len",
    ]
    .into_iter()
    .all(|name| {
        native::collection_operation_is_intrinsic(name, &package.manifest.language_version, catalog)
    }) || bindings.package_links.get(&site).map(String::as_str) != Some(helper::APPEND_PIN)
        || binding.interface.name != helper::APPEND
        || binding.interface.interface_hash != reference.required_interface_hash
        || binding.interface.required_contract_hash != reference.required_contract_hash
        || binding.interface.version_hash != version
        || binding.provider_inputs_hash.as_deref() != Some(inputs)
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != target
        || provider["function_signature_hash"] != reference.function_signature_hash
        || provider["provided_contract_hash"] != reference.required_contract_hash
    {
        return Err(validation(
            "project_helper requires the exact intrinsics and checked bounded append",
        ));
    }
    Ok([
        validator,
        renderer,
        ResolvedCall {
            callee_impl_hash: helper::APPEND_PIN.into(),
            required_contract_hash: reference.required_contract_hash,
            binding: Some(binding.clone()),
        },
    ])
}

pub(crate) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    let calls = selected_calls(package, row, bindings, target)?;
    let [validator, renderer, append] = calls
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let size = proc_macro2::Literal::u64_unsuffixed(MAX_ADDITIONAL);
    let fixed = proc_macro2::Literal::u64_unsuffixed(helper::FIXED_BYTES);
    let prefix = proc_macro2::Literal::byte_string(helper::PREFIX);
    let replacement = proc_macro2::Literal::byte_string(helper::REPLACEMENT);
    let body = parse_quote!({
        let no_callee = 255_u8;
        if !#validator(frame, no_callee)? { return Ok(1); }
        let reservation: Option<Allocation<u8>> = llmlang_allocate_values(#size);
        let destination = match reservation { Some(owner) => owner, None => return Ok(2) };
        let rendered = match #renderer(frame, false, no_callee, destination)? {
            Ok(owner) => owner, Err(status) => return Ok(status),
        };
        let source = llmlang_allocation_into_values(rendered);
        let prefix = #prefix;
        let width = <[_]>::len(prefix);
        if <[_]>::len(&source[..]) <= width || &source[..width] != prefix { return Ok(1); }
        let suffix = &source[width..];
        let mut remaining = llmlang_allocation_capacity(output) - llmlang_allocation_len(output);
        if remaining < #fixed { return Ok(2); }
        remaining -= #fixed;
        if <[_]>::len(implementation) > remaining { return Ok(2); }
        remaining -= <[_]>::len(implementation);
        if <[_]>::len(contract) > remaining { return Ok(2); }
        remaining -= <[_]>::len(contract);
        if <[_]>::len(suffix) > remaining { return Ok(2); }
        if !#append(output, #replacement)? { return Ok(2); }
        if !#append(output, implementation)? { return Ok(2); }
        if !#append(output, b"_")? { return Ok(2); }
        if !#append(output, contract)? { return Ok(2); }
        if !#append(output, suffix)? { return Ok(2); }
        Ok(0)
    });
    Ok((body, calls.into_iter().collect()))
}

fn check_rust(
    named: &str,
    item: &syn::ItemFn,
    calls: &[ResolvedCall; 3],
    symbol: &syn::Ident,
) -> Result<()> {
    let expected: syn::Signature = parse_quote! {
        fn #symbol(frame: &[u8], implementation: &[u8], contract: &[u8], output: &mut Allocation<u8>)
            -> core::result::Result<u8, LlmlangError>
    };
    let invalid =
        || validation("project_helper emitted Rust changed its exact borrow, guards or byte order");
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || !matches!(item.vis, syn::Visibility::Public(_))
    {
        return Err(invalid());
    }
    let [validator, renderer, append] = calls.clone();
    let mut restored = ordinary_output::inverse::restore(
        &item.block,
        &[
            (validator, parse_quote!(bootstrap_rust_compiller::validator)),
            (
                renderer,
                parse_quote!(bootstrap_rust_compiller::render_reserved),
            ),
            (append, parse_quote!(stdlib::append_bytes)),
        ],
        [1, 1, 5],
        None,
        [
            (
                "llmlang_allocate_values".into(),
                parse_quote!(allocation::try_values),
            ),
            (
                "llmlang_allocation_into_values".into(),
                parse_quote!(allocation::into_values),
            ),
            (
                "llmlang_allocation_capacity".into(),
                parse_quote!(allocation::capacity),
            ),
            (
                "llmlang_allocation_len".into(),
                parse_quote!(allocation::len),
            ),
            (quote!(<[_]>::len).to_string(), parse_quote!(slice::len)),
        ],
        [1, 1, 1, 1, 7],
    )?;
    let Some(Stmt::Expr(tail, None)) = restored.stmts.last_mut() else {
        return Err(invalid());
    };
    *tail = ordinary_output::inverse::status_value(tail).ok_or_else(invalid)?;
    let original: Block = syn::parse_str(named).map_err(validation)?;
    if restored.to_token_stream().to_string() != original.to_token_stream().to_string() {
        return Err(invalid());
    }
    Ok(())
}

fn check_capacity() -> Result<Value> {
    // Remaining, requested length, remaining after subtraction. The
    // comparison that dominates each subtraction establishes requested <= remaining.
    let le = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let guard = [
        le([-1, 1, 0], 0),
        le([1, -1, -1], 0),
        le([0, -1, 0], 0),
        le([-1, 1, 1], 0),
    ];
    if !implies(&guard, &[0, 1], le([0, 0, -1], 0))
        || !implies(&guard, &[2, 3], le([-1, 0, 1], 0))
        || helper::FIXED_BYTES != helper::REPLACEMENT.len() as u64 + b"_".len() as u64
    {
        return Err(validation(
            "invalid project_helper remaining-capacity certificate",
        ));
    }
    Ok(json!({
        "step": guard, "fixed": helper::FIXED_BYTES,
        "dynamic_inputs": ["implementation", "contract", "suffix"],
        "failure_before_output_loan": ["validator_declines", "scratch_reservation", "renderer", "prefix", "capacity"],
        "success": "preserved old prefix then replacement, implementation, separator, contract and scalar suffix"
    }))
}

pub(crate) fn check_program(
    program: &Program,
    package: &Package,
    bindings: &native::CallBindings,
    output: &native::Output,
    target: native::Target<'_>,
) -> Result<CheckedOutput> {
    let mut checked = CheckedOutput::default();
    let helpers = output
        .calls
        .keys()
        .filter(|id| covers(&package.tables["functions"][*id]));
    for id in helpers {
        let row = program.tables["functions"]
            .get(id)
            .ok_or_else(|| validation("missing owning project_helper row"))?;
        let function = NamedFunctionText::reopen_ordinary_run_frame(id, row).map_err(validation)?;
        let named = function
            .named_text
            .ok_or_else(|| validation("missing project_helper named source"))?;
        let calls = selected_calls(package, row, bindings, target)?;
        let [validator, renderer, append] = &calls;
        let symbol = native::source_symbol(id);
        if program.name != frame::OWNER
            || output.calls[id] != calls.iter().cloned().collect()
            || output.exports[helper::NAME] != symbol.to_string()
        {
            return Err(validation(
                "project_helper lost its exact linked calls or export",
            ));
        }
        let file = syn::parse_file(&output.source).map_err(validation)?;
        crate::frame_validator::ordinary_output::check_error_context(&file)?;
        let item = reserved_output::linked_item(&file, &symbol)?;
        check_rust(&named.text, item, &calls, &symbol)?;
        let append_rust = reserved_output::check_provider(package, &file, append)?;
        let validator_output = output
            .ordinary_validator
            .subjects
            .get(&validator.callee_impl_hash)
            .ok_or_else(|| validation("project_helper requires checked validator output"))?;
        let renderer_output = output
            .reserved_renderers
            .subjects
            .get(&renderer.callee_impl_hash)
            .ok_or_else(|| {
                validation("project_helper requires checked reserved renderer output")
            })?;
        let sha = format!("{:x}", Sha256::digest(output.source.as_bytes()));
        if validator_output["status"] != "CHECKED_LINKED_RUST"
            || renderer_output["status"] != "CHECKED_LINKED_RUST"
            || renderer_output["subject"]["source_capacity"]["reference_lengths"]
                ["one_output_maximum_bytes"]
                != MAX_ADDITIONAL
        {
            return Err(validation(
                "project_helper lacks the linked validator or renderer byte bound",
            ));
        }
        let subject = json!({
            "implementation_hash": id, "body_hash": function.body_hash, "named_record_digest": hash(&named)?,
            "rust_sha256": sha, "calls": calls, "validator_receipt": validator_output["digest"],
            "renderer_receipt": renderer_output["digest"], "append_item_digest": append_rust,
            "capacity": check_capacity()?,
        });
        checked.subjects.insert(id.clone(), json!({
            "status": "CHECKED_LINKED_RUST", "digest": hash(&("llmlang-ordinary-project-helper/v1", &subject))?,
            "subject": subject,
        }));
        checked.source_sha256 = Some(sha);
    }
    Ok(checked)
}
