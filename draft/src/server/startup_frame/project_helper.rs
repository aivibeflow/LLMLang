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
        ordinary_run_frame as frame, empty_length_contract,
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

fn admits_shape(signature: &Value) -> bool {
    signature["result"] == "U8"
        && signature["parameters"].as_array().is_some_and(|params| {
            matches!(params.as_slice(), [frame, implementation, contract, output]
            if frame["name"] == "frame" && implementation["name"] == "implementation"
            && contract["name"] == "contract" && output["name"] == "output"
            && frame["type"] == "ByteSlice" && implementation["type"] == "ByteSlice"
            && contract["type"] == "ByteSlice" && output["type"] == "&mut Allocation<U8>")
        })
}

// A candidate has two distinct local dispatch sites and a qualified
// bounded append guard. Resolution and full source replay remain mandatory.
fn candidate(source: &str) -> Option<(Block, String)> {
    let block: Block = syn::parse_str(source).ok()?;
    frame::dispatch_paths(&block).ok()?;
    let Stmt::Expr(syn::Expr::If(branch), _) = block.stmts.iter().rev().nth(1)? else { return None };
    let syn::Expr::Unary(condition) = &*branch.cond else { return None };
    let syn::Expr::Call(call) = &*condition.expr else { return None };
    let syn::Expr::Path(callee) = &*call.func else { return None };
    if !matches!(condition.op, syn::UnOp::Not(_)) || call.args.len() != 2
        || callee.qself.is_some() || callee.path.leading_colon.is_some()
        || callee.path.segments.len() < 2 || callee.path.segments.iter().any(|s| !s.arguments.is_none())
    {
        return None;
    }
    let path = callee.path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join(".");
    Some((block, path))
}

pub(crate) fn try_author(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<Option<(NamedFunctionText, Value)>> {
    if !admits_shape(&signature.typed) { return Ok(None); }
    let Some((block, path)) = candidate(source) else { return Ok(None) };
    if target != native::LINUX_X86_64 || provided != empty_length_contract() {
        return Err(validation(
            "project_helper requires the exact Linux scope and contract",
        ));
    }
    let missing = || validation("missing project_helper bounded append prototype");
    let (append, _) = changes::qualified_package_requirement(package, &path, missing)?
        .ok_or_else(missing)?;
    let owner = frame::source_owner(&block).map_err(validation)?;
    let calls = super::dispatch_providers(package, &owner, &block)?;
    NamedFunctionText::from_ordinary_project_helper(source, signature, append, &calls).map(Some).map_err(validation)
}

pub(crate) fn reference_ir(row: &Value) -> Result<Value> {
    let append = helper::requirement(&row["canonical_body"]).map_err(validation)?;
    let mut refs = vec![json!({"package_call": append})];
    refs.extend(frame::dispatch(&row["canonical_body"]).map_err(validation)?.map(|call| json!({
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
    if target != native::LINUX_X86_64 || row["provided_contract_hash"] != empty_length_contract()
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
    let [validator, renderer] = ordinary_output::selected_dispatch(package, row, catalog, target)?;
    let reference = helper::requirement(&row["canonical_body"]).map_err(validation)?;
    let site = (id.into(), reference.clone());
    let binding = bindings
        .dependent_bindings
        .get(&site)
        .ok_or_else(|| validation("missing project_helper bounded append binding"))?;
    let implementation = bindings.package_links.get(&site)
        .ok_or_else(|| validation("missing selected project_helper append implementation"))?;
    let provider = package.tables["functions"]
        .get(implementation)
        .ok_or_else(|| validation("missing selected project_helper append row"))?;
    let signature = package.function_signature(provider).map_err(validation)?.typed;
    frame::Catalog::selected(&package.tables["imports"], &reference.package_slot).map_err(validation)?
        .require(&binding.interface.version_hash, binding.provider_inputs_hash.as_deref())
        .map_err(validation)?;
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
    }) || binding.interface.name != reference.qualified_interface
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        || provider["impl_hash"] != *implementation
        || !crate::bounded_byte_append::covers(&signature)
        || crate::bounded_byte_append::row_byte(package, provider, &signature)?.is_some()
        || binding.interface.interface_hash != reference.required_interface_hash
        || binding.interface.required_contract_hash != reference.required_contract_hash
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
            callee_impl_hash: implementation.clone(),
            required_contract_hash: reference.required_contract_hash,
            binding: Some(binding.clone()),
        },
    ])
}

pub(super) fn literal_spans(row: &Value) -> Result<helper::LiteralSpans> {
    helper::LiteralSpans::checked(&row["canonical_body"]).map_err(validation)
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
    let spans = literal_spans(row)?;
    let fixed = proc_macro2::Literal::u64_unsuffixed(spans.fixed);
    let separator = proc_macro2::Literal::byte_string(&spans.separator);
    let prefix = proc_macro2::Literal::byte_string(&spans.prefix);
    let replacement = proc_macro2::Literal::byte_string(&spans.replacement);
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
        if !#append(output, #separator)? { return Ok(2); }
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
    let bindings = ordinary_output::inverse::bound_calls(calls)?;
    let path = &calls[2].binding.as_ref()
        .ok_or_else(|| validation("missing selected append interface"))?.interface.name;
    let (_, original) = helper::checked_source(named, path).map_err(validation)?;
    let mut restored = ordinary_output::inverse::restore(
        &item.block,
        &bindings,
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
    if restored.to_token_stream().to_string() != original.to_token_stream().to_string() {
        return Err(invalid());
    }
    Ok(())
}

fn check_capacity(row: &Value) -> Result<Value> {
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
    {
        return Err(validation(
            "invalid project_helper remaining-capacity certificate",
        ));
    }
    Ok(json!({
        "step": guard, "fixed": literal_spans(row)?.fixed,
        "dynamic_inputs": ["implementation", "contract", "suffix"],
        "failure_before_output_loan": ["validator_declines", "scratch_reservation", "renderer", "prefix", "capacity"],
        "success": "preserved old prefix then replacement, implementation, separator, contract and scalar suffix"
    }))
}

pub(crate) fn check_program(
    program: &Program,
    package: &Package,
    bindings: &native::CallBindings,
    exports: &std::collections::BTreeMap<String, String>,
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
        if output.calls[id] != calls.iter().cloned().collect()
            || !ordinary_output::exports_match(exports, &output.exports, id)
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
            "capacity": check_capacity(row)?,
        });
        checked.subjects.insert(id.clone(), json!({
            "status": "CHECKED_LINKED_RUST", "digest": hash(&("llmlang-ordinary-project-helper/v1", &subject))?,
            "subject": subject,
        }));
        checked.source_sha256 = Some(sha);
    }
    Ok(checked)
}

#[test]
fn projector_candidates_require_distinct_dispatch_sites_and_an_append_guard() {
    let source = "{
        if !module_a::inspect(input, mode) { return 1; }
        let value = match module_a::encode(input, false, mode, memory) { Ok(v) => v, _ => return 2 };
        if !wire::bytes::extend(output, value) { return 2; }
        0
    }";
    assert_eq!(candidate(source).unwrap().1, "wire.bytes.extend");
    for changed in [
        source.replace("module_a::encode", "other::encode"),
        source.replace("::encode", "::inspect"),
        source.replace("wire::bytes::extend", "extend"),
        source.replace("!wire::", "wire::"),
        source.replace("input, false,", "input,"),
    ] {
        assert!(candidate(&changed).is_none());
    }
}

#[test]
#[ignore = "requires LLMLANG_COMPILER_CATALOG from current_compiler_catalog_e2e.py"]
fn project_helper_checks_every_selected_interface_during_inverse_lowering() -> Result<()> {
    let (subject, row, rust) = super::compiler_input("project_helper", "ordinary_project_helper");
    let id = subject["implementation_hash"].as_str().unwrap();
    let file = syn::parse_file(rust).map_err(validation)?;
    let symbol = native::source_symbol(id);
    let item = reserved_output::linked_item(&file, &symbol)?;
    let source = row["named_text"]["text"].as_str().unwrap();
    let (block, append) = candidate(source).expect("published projector dispatch");
    let [_, render] = frame::dispatch_paths(&block).map_err(validation)?;
    let (_, member) = render.rsplit_once('.').unwrap();
    let revised = source.replace(member, "compose_bytes");
    assert_ne!(source, revised);
    assert_eq!(candidate(&revised).unwrap().1, append);
    helper::checked_source(&revised, &append).map_err(validation)?;
    let calls: [ResolvedCall; 3] = serde_json::from_value(subject["calls"].clone())?;
    check_rust(source, item, &calls, &symbol)?;
    for index in 0..calls.len() {
        let mut changed = calls.clone();
        changed[index].binding.as_mut().unwrap().interface.name = "other.channel.operation".into();
        assert!(check_rust(source, item, &changed, &symbol).is_err());
        changed[index].binding = None;
        assert!(check_rust(source, item, &changed, &symbol).is_err());
    }
    Ok(())
}
