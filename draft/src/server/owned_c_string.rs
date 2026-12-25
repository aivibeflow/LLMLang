//! Hosted owned C-string calls in the unified verification and native paths.

use super::{
    bounded_byte_append, changes, decimal_text, native,
    obligations::{ResolvedBinding, ResolvedCall},
    sequence_proof, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{DirectCall, PackageCall},
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use serde_json::{json, Value};
use syn::parse_quote;

const CONTRACT: &str = "39cf0682270133c09d7e3c11c2317291fe299581c404d75b242bf4fb2bd560f6";

/// Recognize the hosted owned C-string operation.
pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == "checked_c_string"
}

/// Select the exact local byte helpers and required abort interface during authoring.
pub(super) fn project(
    package: &Package,
    signature: &FunctionSignature,
    contract: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    changes::check_exact_function_contract(package, contract)?;
    if contract != CONTRACT || target != native::LINUX_X86_64 {
        return Err(validation(
            "checked C-string requires its exact rule and Linux x86-64 scope",
        ));
    }
    let first = scan_provider(package)?;
    let append = super::decimal_write::provider(
        package,
        "stdlib.append_bytes",
        decimal_text::APPEND_CONTRACT,
    )?;
    let append_signature = package
        .function_signature(append)
        .map_err(validation)?
        .typed;
    if !bounded_byte_append::covers(&append_signature)
        || bounded_byte_append::row_byte(package, append, &append_signature)?.is_some()
    {
        return Err(validation(
            "checked C-string requires the exact byte-copy append",
        ));
    }
    let direct = |row: &Value| -> Result<DirectCall> {
        Ok(DirectCall {
            impl_hash: row["impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing C-string helper identity"))?
                .into(),
            required_contract_hash: row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing C-string helper contract"))?
                .into(),
        })
    };
    let trap = changes::pinned_package_requirement(package, "builtin", "builtin.trap")?;
    NamedFunctionText::from_checked_c_string(
        source,
        signature,
        direct(first)?,
        direct(append)?,
        trap,
    )
    .map_err(validation)
}

/// Resolve the Linux scan using the same target precedence as native bindings.
fn scan_provider(package: &Package) -> Result<&Value> {
    const NAME: &str = "stdlib.first_byte";
    const RULE: &str = "10a6eabe43e1b8cc1291e5987598ac41bb8dd2f5ebeb7d4215e283b490d9f352";
    let tables = &package.tables;
    let selected = llmlang_spg::structure::select_target(native::LINUX_X86_64, |arch, os| {
        let mut matches = tables["bindings"].values().filter_map(|row| {
            let api = tables["interfaces"].get(row["interface_hash"].as_str()?)?;
            (api["name"] == NAME && row["arch"] == arch && row["os"] == os).then_some((row, api))
        });
        let selected = matches.next();
        if matches.next().is_some() {
            return Err(llmlang_spg::Error::Invalid(
                "ambiguous C-string byte search".into(),
            ));
        }
        Ok(selected)
    })
    .map_err(validation)?
    .ok_or_else(|| validation("missing exact stdlib.first_byte binding"))?;
    let (binding, interface) = selected;
    let pin = binding["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte search implementation identity"))?;
    let row = tables["functions"]
        .get(pin)
        .ok_or_else(|| validation("missing bound byte search"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    if interface["public_contract_hash"] != RULE
        || row["provided_contract_hash"] != RULE
        || row["function_signature_hash"] != interface["function_signature_hash"]
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != "(bytes: ByteSlice, needle: U8) -> Option<USize>"
    {
        return Err(validation(
            "checked C-string requires the exact byte search prototype and contract",
        ));
    }
    Ok(row)
}

/// Recompute the source and exact local calls of a persisted conversion.
pub(super) fn checked_row(
    package: &Package,
    row: &Value,
) -> Result<([ResolvedCall; 2], PackageCall)> {
    let signature = package.function_signature(row).map_err(validation)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing C-string body contract"))?;
    let (expected, body) = project(
        package,
        &signature,
        contract,
        &text.text,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if expected != text || body != row["canonical_body"] {
        return Err(validation(
            "stored C-string conversion differs from its retained calls",
        ));
    }
    let operand = |key: &str| -> Result<ResolvedCall> {
        let edge: DirectCall = serde_json::from_value(body["body"][key]["reference"].clone())?;
        Ok(ResolvedCall {
            callee_impl_hash: edge.impl_hash,
            required_contract_hash: edge.required_contract_hash,
            binding: None,
        })
    };
    let trap = serde_json::from_value(body["body"]["on_append_failure"]["reference"].clone())?;
    Ok(([operand("scan")?, operand("copy")?], trap))
}

/// Expose local and package edges through the ordinary verification reference projection.
pub(super) fn reference_ir(package: &Package, row: &Value) -> Result<Value> {
    let ([scan, copy], trap) = checked_row(package, row)?;
    Ok(json!([scan, copy, {"package_call": trap}]))
}

/// Replay both providers against the same catalog used by ordinary call selection.
pub(super) fn select(
    package: &Package,
    catalog: &native::Catalog,
    mut calls: [ResolvedCall; 2],
) -> Result<[ResolvedCall; 2]> {
    for (call, name) in calls
        .iter_mut()
        .zip(["stdlib::first_byte", "stdlib::append_bytes"])
    {
        let (implementation, _, rule) = sequence_proof::proof_provider(package, catalog, name)?;
        if implementation != call.callee_impl_hash
            || rule["contract_hash"] != call.required_contract_hash
        {
            return Err(validation(
                "checked C-string provider differs from the retained implementation or contract",
            ));
        }
        let binding = native::interface_call(name, catalog)?;
        let (scope, _) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
        call.binding = Some(ResolvedBinding {
            target_arch: "x86_64".into(),
            target_os: "linux".into(),
            binding_arch: scope.0.into(),
            binding_os: scope.1.into(),
            interface: binding.pin.clone(),
            provider_inputs_hash: None,
        });
    }
    let version = &package.manifest.language_version;
    if [
        "slice::len",
        "allocation::values",
        "c_string::nul_error",
        "c_string::from_terminated",
    ]
    .iter()
    .any(|op| !native::collection_operation_is_intrinsic(op, version, catalog))
    {
        return Err(validation(
            "checked C-string requires its exact native intrinsics",
        ));
    }
    Ok(calls)
}

/// Lower the hosted checked call while preserving the independent runtime and domain errors.
pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<(syn::Block, Vec<ResolvedCall>)> {
    let caller = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing C-string implementation"))?;
    let catalog = bindings
        .interfaces
        .get(caller)
        .ok_or_else(|| validation("missing C-string provider catalog"))?;
    let (calls, trap) = match bindings.imported_c_strings.get(caller) {
        Some(checked) => checked.clone(),
        None => checked_row(package, row)?,
    };
    let [scan, copy] = select(package, catalog, calls)?;
    let abort = decimal_text::linked_trap(package, bindings, caller, &trap)?;
    let scan_symbol = native::source_symbol(&scan.callee_impl_hash);
    let copy_symbol = native::source_symbol(&copy.callee_impl_hash);
    let abort_symbol = native::source_symbol(&abort.callee_impl_hash);
    let body = parse_quote!({
        let mut buffer = llmlang_allocate_values_or_abort(input.len() + 1);
        let nul_position = #scan_symbol(input, 0u8)?;
        if !#copy_symbol(&mut buffer, input)? { #abort_symbol(); }
        let result = match nul_position {
            Some(position) => llmlang_c_string_nul_error(buffer, position as usize),
            None => {
                if !#copy_symbol(&mut buffer, &[0u8])? { #abort_symbol(); }
                llmlang_c_string_from_terminated(buffer)
            }
        };
        Ok(result)
    });
    Ok((body, vec![scan, copy, abort]))
}

/// Linked tables omit the local helper bindings used to replay this source.
pub(super) fn source_owner(
    program: &super::Program,
    dependencies: &std::collections::BTreeMap<String, &super::Program>,
    hash: &str,
    row: &Value,
) -> Result<Option<Package>> {
    if !covers(row) { return Ok(None); }
    let mut owners = std::iter::once(program).chain(dependencies.values().copied())
        .filter(|owner| owner.tables["functions"].contains_key(hash));
    let owner = owners.next().ok_or_else(|| validation("missing C-string source owner"))?;
    if owners.next().is_some() || owner.tables["functions"][hash] != *row {
        return Err(validation("ambiguous or mismatched C-string source owner"));
    }
    Ok(Some(owner.package()))
}
