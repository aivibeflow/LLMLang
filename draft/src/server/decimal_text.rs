//! Verify the original unsigned decimal-to-Text body against its real providers.
use super::{
    bounded_byte_append, changes::{self, required_contract}, decimal_write, native, obligations::ResolvedCall, unified_source,
    validation, Package, Program, Result,
};
use llmlang_spg::{
    canonical_ast::{DirectCall, PackageCall},
    named_function_text::{NamedFunctionText, ScalarReference},
    FunctionSignature,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn append_provider<'a>(package: &'a Package, path: &str) -> Result<&'a Value> {
    required_contract::local(package, path, |typed| {
        let [output, input] = required_contract::parameters(typed)?;
        Ok(format!("appends_bytes_within_capacity({output}, {input})"))
    })
}

pub(super) fn applies(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == "decimal_text"
}

pub(super) fn project(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    if target != native::LINUX_X86_64 || !NamedFunctionText::decimal_text_signature(signature) {
        return Err(validation(
            "owned decimal Text requires its exact Linux U64 signature",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    if provided != required_contract::empty(package)? {
        return Err(validation(
            "owned decimal Text requires its original empty contract",
        ));
    }
    let [write, copy] = decimal_write::provider_paths(source, llmlang_spg::canonical_ast::decimal_text::text_paths)?;
    let writer = changes::named_local_provider(package, &write, provided)?;
    let append = append_provider(package, &copy)?;
    let append_type = package
        .function_signature(append)
        .map_err(validation)?
        .typed;
    if decimal_write::checked_calls(package, writer)?.is_none()
        || !bounded_byte_append::covers(&append_type)
        || bounded_byte_append::row_byte(package, append, &append_type)?.is_some()
    {
        return Err(validation(
            "owned decimal Text requires the checked decimal writer and exact byte-copy append",
        ));
    }
    // The writer fills the tail of the 20-byte buffer with initialized ASCII
    // digits. The view starts at its returned offset. The append proof copies
    // that sequence into an empty owner reserved for exactly its length.
    // The move consumes that owner once, after the exclusive borrow ends.
    let calls = [writer, append].map(|row| DirectCall {
        impl_hash: row["impl_hash"]
            .as_str()
            .expect("checked provider pin")
            .into(),
        required_contract_hash: row["provided_contract_hash"]
            .as_str()
            .expect("checked provider contract")
            .into(),
    });
    let trap = changes::abort_requirement(package, source)?;
    NamedFunctionText::from_decimal_text(source, signature, calls, trap).map_err(validation)
}

pub(super) fn checked_row(
    package: &Package,
    row: &Value,
) -> Result<([ResolvedCall; 2], PackageCall)> {
    let signature = package.function_signature(row).map_err(validation)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let (expected, body) = project(
        package,
        &signature,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing owned decimal Text contract"))?,
        &text.text,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if text != expected || row["canonical_body"] != body {
        return Err(validation(
            "stored decimal Text differs from its checked body or exact bindings",
        ));
    }
    let (
        [ScalarReference::RecordDirect {
            reference: writer, ..
        }, ScalarReference::RecordDirect {
            reference: append, ..
        }],
        [trap],
    ) = (
        text.scalar_references.as_slice(),
        text.package_references.as_slice(),
    )
    else {
        return Err(validation("missing owned decimal Text references"));
    };
    Ok((
        [writer, append].map(|call| ResolvedCall {
            callee_impl_hash: call.impl_hash.clone(),
            required_contract_hash: call.required_contract_hash.clone(),
            binding: None,
        }),
        trap.clone(),
    ))
}

pub(super) fn reference_ir(package: &Package, row: &Value) -> Result<Value> {
    let (calls, trap) = checked_row(package, row)?;
    Ok(json!([calls.map(|call| json!({
        "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
    })), {"package_call":trap}]))
}

pub(super) fn select(
    package: &Package,
    row: &Value,
    catalog: &native::Catalog,
    calls: [ResolvedCall; 2],
) -> Result<Vec<ResolvedCall>> {
    if !["slice::len", "allocation::values", "allocation::into_utf8"]
        .into_iter()
        .all(|operation| {
            native::collection_operation_is_intrinsic(
                operation,
                &package.manifest.language_version,
                catalog,
            )
        })
    {
        return Err(validation(
            "owned decimal Text requires unshadowed slice and allocation operations",
        ));
    }
    decimal_write::select_decimal_bindings(package, row, catalog, calls, llmlang_spg::canonical_ast::decimal_text::text_paths)
}

pub(super) fn verify_trap(
    trap: PackageCall,
    dependencies: &BTreeMap<String, &Program>,
) -> Result<ResolvedCall> {
    let provider = dependencies
        .values()
        .find(|provider| provider.name == trap.package_slot)
        .ok_or_else(|| validation("text ownership requires the pinned builtin package"))?;
    Ok(ResolvedCall {
        callee_impl_hash: unified_source::registered_builtin_selection(
            provider,
            &trap,
            "builtin__trap",
            ("", ""),
        )?,
        required_contract_hash: trap.required_contract_hash,
        binding: None,
    })
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<(syn::Block, Vec<ResolvedCall>)> {
    let (calls, trap) = checked_row(package, row)?;
    let caller = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing owned decimal Text identity"))?;
    let catalog = bindings
        .interfaces
        .get(caller)
        .ok_or_else(|| validation("missing owned decimal Text catalog"))?;
    let mut calls = select(package, row, catalog, calls)?;
    let trap = linked_trap(package, bindings, caller, &trap)?;
    let writer = native::source_symbol(&calls[0].callee_impl_hash);
    let append = native::source_symbol(&calls[1].callee_impl_hash);
    let trap_symbol = native::source_symbol(&trap.callee_impl_hash);
    calls.push(trap);
    let signature = package.function_signature(row).map_err(validation)?;
    let value: syn::Ident = syn::parse_str(
        signature.typed["parameters"][0]["name"]
            .as_str()
            .ok_or_else(|| validation("missing decimal Text argument"))?,
    )
    .map_err(validation)?;
    Ok((
        syn::parse_quote!({
            let __decimal_value = #value;
            let mut __buffer = [0u8; 20];
            let __start = #writer(&mut __buffer, __decimal_value)?;
            let __digits = &__buffer[__start as usize..];
            let mut __owner = llmlang_allocate_values_or_abort(__digits.len());
            if !#append(&mut __owner, __digits)? { #trap_symbol(); }
            match llmlang_allocation_into_utf8(__owner) {
                Ok(text) => Ok(text),
                Err(_) => #trap_symbol(),
            }
        }),
        calls,
    ))
}

pub(super) fn linked_trap(package: &Package, bindings: &native::CallBindings, caller: &str, trap: &PackageCall) -> Result<ResolvedCall> {
    let trap_pin = bindings
        .package_links
        .get(&(caller.to_owned(), trap.clone()))
        .ok_or_else(|| validation("missing selected text ownership trap"))?;
    let trap_row = package.tables["functions"]
        .get(trap_pin)
        .ok_or_else(|| validation("missing text ownership trap row"))?;
    if unified_source::primitive_name(trap_row)? != Some("builtin__trap")
        || trap_row["function_signature_hash"] != trap.function_signature_hash
        || trap_row["provided_contract_hash"] != trap.required_contract_hash
    {
        return Err(validation(
            "text ownership requires the exact registered trap",
        ));
    }
    Ok(ResolvedCall {
        callee_impl_hash: trap_pin.clone(),
        required_contract_hash: trap.required_contract_hash.clone(),
        binding: None,
    })
}
