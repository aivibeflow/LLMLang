//! Hosted C strings and byte joins share the exact local append and imported trap.

use super::{
    bounded_byte_append, changes::{self, required_contract}, decimal_text, native,
    obligations::{ResolvedBinding, ResolvedCall},
    sequence_proof, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{byte_join, c_string, DirectCall, PackageCall},
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use serde_json::{json, Value};
use syn::parse_quote;

/// Bind ownership to the sole shared byte parameter of the selected synchronous conversion.
pub(super) fn conversion_contract(package: &Package, signature: &FunctionSignature) -> Result<String> {
    let [name] = required_contract::parameters(&signature.typed)?;
    if !c_string::is_signature(signature) {
        return Err(validation("expected an ordinary shared byte slice to owned C-string conversion"));
    }
    required_contract::ensures(package, &format!("{}{name})", super::c_string_proof::PREDICATE))
}

/// Recognize the hosted byte constructions that require the exact append helper.
pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == "checked_c_string" || is_join(row)
}

pub(super) fn is_join(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_join::KIND
}

fn providers(source: &str, join: bool) -> Result<(Option<String>, String)> {
    let block = syn::parse_str(source).map_err(validation)?;
    if join {
        let copy = byte_join::append_path(&block)
            .ok_or_else(|| validation("missing qualified byte join provider"))?;
        Ok((None, native::call_spelling(copy)))
    } else {
        let (scan, copy) = c_string::providers(&block)
            .ok_or_else(|| validation("missing qualified C-string providers"))?;
        Ok((Some(native::call_spelling(scan)), native::call_spelling(copy)))
    }
}

/// Direct operations must remain unbound both in the candidate namespace
/// and in the selected catalog. A retained interface belongs to its provider.
fn collection_operations(join: bool) -> &'static [&'static str] {
    match join {
        true => &[
            native::SLICE_LEN,
            "allocation::values",
            "allocation::push",
            "allocation::into_values",
        ],
        false => &[
            native::SLICE_LEN,
            "allocation::values",
            "c_string::nul_error",
            "c_string::from_terminated",
        ],
    }
}

fn check_collection_paths(package: &Package, join: bool) -> Result<()> {
    for operation in collection_operations(join) {
        changes::check_intrinsic_path(package, operation)?;
    }
    Ok(())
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
    let operands = byte_join::parameters(&signature.typed);
    let join = operands.is_some();
    let required = if let Some([segments, delimiter]) = operands {
        required_contract::ensures(package, &format!("joins_byte_sequences({segments}, {delimiter})"))?
    } else {
        conversion_contract(package, signature)?
    };
    if contract != required || target != native::LINUX_X86_64 {
        return Err(validation(if join {
            "byte join requires its exact rule and Linux x86-64 scope"
        } else {
            "checked C-string requires its exact rule and Linux x86-64 scope"
        }));
    }

    check_collection_paths(package, join)?;
    let (scan, copy) = providers(source, join)?;
    let append = decimal_text::append_provider(package, &copy)?;
    let append_signature = package
        .function_signature(append)
        .map_err(validation)?
        .typed;
    if !bounded_byte_append::covers(&append_signature)
        || bounded_byte_append::row_byte(package, append, &append_signature)?.is_some()
    {
        return Err(validation(
            "byte construction requires the exact byte-copy append",
        ));
    }
    let direct = |row: &Value| -> Result<DirectCall> {
        Ok(DirectCall {
            impl_hash: row["impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing byte construction helper identity"))?
                .into(),
            required_contract_hash: row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing byte construction helper contract"))?
                .into(),
        })
    };
    let trap = changes::abort_requirement(package, source)?;
    if join {
        return llmlang_spg::canonical_ast::byte_join::project(source, signature, direct(append)?, trap)
            .map_err(validation);
    }
    let first = scan_provider(package, scan.as_deref().ok_or_else(|| validation("missing scan"))?)?;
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
fn scan_provider<'a>(package: &'a Package, name: &str) -> Result<&'a Value> {
    let (key, interface) = changes::local_interface(package, name)?
        .ok_or_else(|| validation(format!("missing exact {name} binding")))?;
    let tables = &package.tables;
    let selected = llmlang_spg::structure::select_target(native::LINUX_X86_64, |arch, os| {
        let mut matches = tables["bindings"].values().filter_map(|row| {
            (row["interface_hash"] == key.as_str() && row["arch"] == arch && row["os"] == os)
                .then_some(row)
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
    .ok_or_else(|| validation(format!("missing exact {name} binding")))?;
    let binding = selected;
    let pin = binding["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte search implementation identity"))?;
    let row = tables["functions"]
        .get(pin)
        .ok_or_else(|| validation("missing bound byte search"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    let [bytes, needle] = required_contract::parameters(&signature.typed)?;
    let required = required_contract::ensures(package, &format!("first_byte({bytes}, {needle})"))?;
    // Only ordinary, non-generic, safe scans have this call ABI.
    if !signature.typed.as_object().is_some_and(|fields| fields.len() == 2)
        || !super::byte_search::covers(&signature.typed)
        || llmlang_spg::function_signature_text(&signature.typed).is_err()
        || interface["public_contract_hash"] != required
        || row["provided_contract_hash"] != required
        || row["function_signature_hash"] != interface["function_signature_hash"]
    {
        return Err(validation(
            "checked C-string requires the exact byte search prototype and contract",
        ));
    }
    changes::check_exact_function_contract(package, &required)?;
    Ok(row)
}

/// Recompute the source and exact local calls of a persisted conversion.
pub(super) fn checked_row(
    package: &Package,
    row: &Value,
) -> Result<(Vec<ResolvedCall>, PackageCall)> {
    let signature = package.function_signature(row).map_err(validation)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte construction body contract"))?;
    let (expected, body) = project(
        package,
        &signature,
        contract,
        &text.text,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if expected != text || body != row["canonical_body"] {
        return Err(validation(
            "stored byte construction conversion differs from its retained calls",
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
    let (calls, site) = if is_join(row) {
        (vec![operand("copy")?], "on_failure")
    } else {
        (
            vec![operand("scan")?, operand("copy")?],
            "on_append_failure",
        )
    };
    let trap = serde_json::from_value(body["body"][site]["reference"].clone())?;
    Ok((calls, trap))
}

/// Expose local and package edges through the ordinary verification reference projection.
pub(super) fn reference_ir(package: &Package, row: &Value) -> Result<Value> {
    let (calls, trap) = checked_row(package, row)?;
    let mut refs = calls
        .into_iter()
        .map(|call| json!(call))
        .collect::<Vec<_>>();
    refs.push(json!({"package_call":trap}));
    Ok(Value::Array(refs))
}

/// Replay retained providers against the same catalog used by ordinary call selection.
pub(super) fn select(
    package: &Package,
    row: &Value,
    catalog: &native::Catalog,
    mut calls: Vec<ResolvedCall>,
) -> Result<Vec<ResolvedCall>> {
    let source = row["named_text"]["text"].as_str()
        .ok_or_else(|| validation("missing byte construction source"))?;
    let (scan, copy) = providers(source, is_join(row))?;
    if calls.len() != 1 + usize::from(scan.is_some()) {
        return Err(validation("invalid byte construction dependencies"));
    }
    let operations = collection_operations(is_join(row));
    let names = scan.as_deref().into_iter().chain([copy.as_str()]);
    for (call, name) in calls.iter_mut().zip(names) {
        let (implementation, _, rule) = sequence_proof::proof_provider(package, catalog, name)?;
        if implementation != call.callee_impl_hash
            || rule["contract_hash"] != call.required_contract_hash
        {
            return Err(validation(
                "checked byte construction provider differs from the retained implementation or contract",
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
    if operations
        .iter()
        .any(|op| !native::collection_operation_is_intrinsic(op, version, catalog))
    {
        return Err(validation(
            "byte construction requires its exact native intrinsics",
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
        .ok_or_else(|| validation("missing byte construction implementation"))?;
    let catalog = bindings
        .interfaces
        .get(caller)
        .ok_or_else(|| validation("missing byte construction provider catalog"))?;
    let (calls, trap) = match bindings.imported_byte_constructions.get(caller) {
        Some(checked) => checked.clone(),
        None => checked_row(package, row)?,
    };
    let calls = select(package, row, catalog, calls)?;
    let abort = decimal_text::linked_trap(package, bindings, caller, &trap)?;
    if is_join(row) {
        let [copy] = calls.as_slice() else {
            return Err(validation("missing join copy provider"));
        };
        let copy_symbol = native::source_symbol(&copy.callee_impl_hash);
        let abort_symbol = native::source_symbol(&abort.callee_impl_hash);
        let signature = package.function_signature(row).map_err(validation)?;
        let [segments, delimiter] = byte_join::parameters(&signature.typed)
            .ok_or_else(|| validation("missing join parameters"))?;
        let segments: syn::Ident = syn::parse_str(segments).map_err(validation)?;
        let delimiter: syn::Ident = syn::parse_str(delimiter).map_err(validation)?;
        let length = super::primitive_contracts::sequence_length(parse_quote!(value));
        let body = parse_quote!({
            let (values, separator) = (#segments, #delimiter);
            let mut capacity = 0u64;
            let mut previous = false;
            for value in values {
                if previous {
                    if capacity == u64::MAX { #abort_symbol(); }
                    capacity += 1;
                }
                let count = #length as u64;
                if count > u64::MAX - capacity { #abort_symbol(); }
                capacity += count;
                previous = true;
            }
            let mut output = llmlang_allocate_values_or_abort::<u8>(capacity as usize);
            previous = false;
            for value in values {
                if previous && llmlang_allocation_push(&mut output, separator).is_err() { #abort_symbol(); }
                if !#copy_symbol(&mut output, value)? { #abort_symbol(); }
                previous = true;
            }
            Ok(llmlang_allocation_into_values(output))
        });
        return Ok((body, vec![copy.clone(), abort]));
    }
    let [scan, copy] = calls.as_slice() else {
        return Err(validation("missing C-string providers"));
    };
    let scan_symbol = native::source_symbol(&scan.callee_impl_hash);
    let copy_symbol = native::source_symbol(&copy.callee_impl_hash);
    let abort_symbol = native::source_symbol(&abort.callee_impl_hash);
    let signature = package.function_signature(row).map_err(validation)?;
    let [name] = required_contract::parameters(&signature.typed)?;
    let parameter: syn::Ident = syn::parse_str(name).map_err(validation)?;
    let length = super::primitive_contracts::sequence_length(parse_quote!(input));
    let body = parse_quote!({
        let input = #parameter;
        let mut buffer = llmlang_allocate_values_or_abort(#length + 1);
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
    Ok((body, vec![scan.clone(), copy.clone(), abort]))
}

#[test]
fn byte_construction_rejects_retained_operations_before_catalog_selection() -> Result<()> {
    let package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    }).as_unified_profile().map_err(validation)?;
    for (path, join, conversion) in [
        ("slice.len", true, true),
        ("allocation::values", true, true),
        ("allocation.push", true, false),
        ("allocation::into_values", true, false),
        ("c_string.nul_error", false, true),
        ("c_string::from_terminated", false, true),
        ("unrelated.len", false, false),
    ] {
        let mut candidate = package.clone();
        candidate.tables.get_mut("interfaces").unwrap().insert("local".into(), json!({"name":path}));
        assert_eq!(check_collection_paths(&candidate, true).is_err(), join, "{path}");
        assert_eq!(check_collection_paths(&candidate, false).is_err(), conversion, "{path}");
    }
    let mut imported = package;
    imported.tables.get_mut("imports").unwrap().insert("slice:native_package".into(), json!({
        "library":"slice", "type":"native_package", "version":"ab".repeat(32),
    }));
    for join in [true, false] {
        assert!(check_collection_paths(&imported, join).is_err());
    }
    Ok(())
}
