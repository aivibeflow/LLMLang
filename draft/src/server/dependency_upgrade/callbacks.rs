//! Discharge the exact scalar forwarding fragment. Call-site validity,
//! binding refinement and provider conformance are independent judgments.
use super::*;
pub(crate) mod records;
use llmlang_spg::checked_callback::{Application, Target};

// An identity leaf has a structural proof for every valid value of a
// nullable data pointer or plain record. There is no dereference, cast, retention or cleanup.
// Keep this check separate from the scalar theorem prover.
pub(crate) fn identity_leaf(package: &Package, row: &Value) -> Result<()> {
    use llmlang_spg::checked_callback as checked;
    let typed = package.function_signature(row).map_err(validation)?.typed;
    if !unified_source::is_unified_row(package, row)
        || !checked::identity_shape(&typed) || typed["parameters"].as_array().map(Vec::len) != Some(1)
        || row["canonical_body"] != checked::identity_body(checked::record_operand(&typed).is_some(), false)
        || row["provided_contract_hash"] != llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY
        || llmlang_spg::target_scope(row).map_err(validation)? != ("","")
    {
        return Err(validation("callback target requires exact rule-free identity"));
    }
    if checked::record_operand(&typed).is_some() {
        llmlang_spg::abi_contract::foreign_layouts(&package.tables, llmlang_spg::LINUX_X86_64_C_ABI,
            std::iter::once(&typed["result"])).map_err(validation)?;
    }
    changes::check_exact_function_contract(package, llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY)
}

/// Only explicit unsafe forwarding sites can introduce these direct edges.
/// A raw pointer in an unrelated scalar call remains inadmissible.
pub(crate) fn identity_edge(package: &Package, caller: &str, edge: &obligations::ResolvedCall, callee: &Value) -> Result<bool> {
    use llmlang_spg::checked_callback as checked;
    let Some(row) = package.tables["functions"].get(caller) else { return Ok(false) };
    let empty = llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY;
    let id = &edge.callee_impl_hash;
    if !package.is_unified_profile() || edge.binding.is_some() || edge.required_contract_hash != empty
        || callee["provided_contract_hash"] != empty || row["provided_contract_hash"] != empty
        || !checked::identity_shape(&package.function_signature(callee).map_err(validation)?.typed)
    { return Ok(false); }
    if foreign_tail::covers(row) {
        let tail = foreign_tail::checked(package, row)?;
        return Ok(tail.callbacks.values().any(|pin| &pin.impl_hash == id));
    }
    let Some(app) = Application::from_body(&row["canonical_body"]).map_err(validation)? else { return Ok(false) };
    if !checked::identity_shape(&package.function_signature(row).map_err(validation)?.typed) {
        return Ok(false);
    }
    unified_source::proof_ir(package, row)?;
    if &app.consumer.impl_hash == id {
        let signature = package.function_signature(callee).map_err(validation)?;
        return Ok(callee["canonical_body"] == checked::consumer_body(&signature.typed).map_err(validation)?);
    }
    if matches!(app.target, Target::DirectCall(pin) if &pin.impl_hash == id) {
        identity_leaf(package, callee)?;
        return Ok(true);
    }
    Ok(false)
}

pub(crate) fn check(server: &Server, owner: &Program) -> Result<()> {
    if !owner.unified {
        return Ok(());
    }
    let mut targets = None;
    for (id, row) in &owner.tables["functions"] {
        if llmlang_spg::checked_record_transform::covers(&row["canonical_body"]) {
            // Validate the logical model here. Normal record-result jobs
            // decide conformance and retain field-level counterexamples.
            records::job(&owner.package(),id,&json!({"contract_hash":row["provided_contract_hash"]}))?
                .ok_or_else(||validation("missing record callback model"))?;
            continue;
        }
        let Some(app) = Application::from_body(&row["canonical_body"]).map_err(validation)? else {
            continue;
        };
        let consumer = owner.tables["functions"]
            .get(&app.consumer.impl_hash)
            .ok_or_else(|| validation("missing checked callback consumer"))?;
        let package = owner.package();
        let typed = package
            .function_signature(consumer)
            .map_err(validation)?
            .typed;
        let requirement =
            llmlang_spg::checked_callback::requirement(&typed["parameters"][1]["type"])
                .map_err(validation)?
                .ok_or_else(|| validation("missing checked callback contract"))?;
        let provided = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing wrapper contract"))?;
        if llmlang_spg::checked_callback::identity_shape(&typed) {
            let empty = llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY;
            let imported_record = llmlang_spg::checked_callback::record_operand(&typed).is_some()
                && matches!(&app.target, Target::PackageCall(_));
            if (requirement.required_contract_hash != empty && !imported_record) || provided != empty
                || app.consumer.required_contract_hash != empty
            {
                return Err(validation("identity forwarding cannot establish behavioral or ownership rules"));
            }
            unified_source::proof_ir(&package, row)?;
            if let Target::DirectCall(pin) = &app.target {
                let leaf = owner.tables["functions"].get(&pin.impl_hash)
                    .ok_or_else(|| validation("missing identity target"))?;
                identity_leaf(&package, leaf)?;
                if leaf["function_signature_hash"] != requirement.signature_hash {
                    return Err(validation("different identity callback prototype"));
                }
            }
            if let Target::PackageCall(call) = &app.target {
                if imported_record {
                    let slot = &call.package_slot;
                    let (_,provider) = server.active_unified(slot)?
                        .ok_or_else(|| validation("missing record callback provider"))?;
                    if native_pins(owner)?.get(slot).and_then(Option::as_deref)
                        != Some(Server::unified_version_hash(provider)?) {
                        return Err(validation("record callback requires its exact provider version"));
                    }
                    let selected = publication::select_package_binding(provider,call,
                        &call.qualified_interface,native::LINUX_X86_64)?;
                    let public = provider.tables["interfaces"][&selected.interface_hash]["public_contract_hash"]
                        .as_str().ok_or_else(|| validation("missing record callback public contract"))?;
                    records::selection(&package,&provider.package(),call,
                        &provider.tables["functions"][selected.implementation_hash],public)?;
                }
            }
            // Imported leaves are rechecked at the selected binding in check_owner.
            continue;
        }
        let wrapper_signature = scalar_source::proof_signature(&package, row)
            .map_err(validation)?
            .typed;
        scalar_contract(&owner.tables, provided, &wrapper_signature)?;
        if let Target::DirectCall(reference) = app.target {
            if targets.is_none() {
                targets = Some(caller_targets(owner)?);
            }
            let selected = targets.as_ref().unwrap().get(id);
            let scope = llmlang_spg::target_scope(row).map_err(validation)?;
            let mut matched = false;
            for &target in llmlang_spg::BUILD_TARGETS {
                if llmlang_spg::target_matches(scope, target)
                    && selected.is_none_or(|supported| supported.contains(&target))
                {
                    provider_closure(server, owner, &reference.impl_hash, target)?;
                    matched = true;
                }
            }
            if !matched {
                return Err(validation("no compatible callback build target"));
            }
            let target = owner.tables["functions"]
                .get(&reference.impl_hash)
                .ok_or_else(|| validation("missing checked callback implementation"))?;
            let signature = scalar_source::proof_signature(&package, target)
                .map_err(validation)?
                .typed;
            let implementation = target["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing callback implementation contract"))?;
            let required = scalar_contract(
                &owner.tables,
                &requirement.required_contract_hash,
                &signature,
            )?;
            let candidate = scalar_contract(&owner.tables, implementation, &signature)?;
            implication(&signature, &required, &candidate)?;
            prove_provider(server, owner, &reference.impl_hash, implementation)?;
        }
        // The proof projection uses the required contract at the invocation,
        // even when the provider is known to guarantee more. Package targets
        // have separate selected-provider VCs in Gate::check_owner.
        prove_provider(server, owner, id, provided)?;
    }
    Ok(())
}

/// Check every selected scalar helper of a callback, even a helper not
/// mentioned by its public contract. Neither the ABI family nor a successful
/// solver run authorizes a foreign effect, suspension or an unchecked import.
pub(crate) fn provider_closure<'a>(
    server: &'a Server,
    owner: &'a Program,
    root: &str,
    target: native::Target<'_>,
) -> Result<BTreeSet<&'static str>> {
    let mut pending = vec![(owner, root.to_owned(), false)];
    let mut active = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut features = BTreeSet::new();
    while let Some((program, id, leaving)) = pending.pop() {
        let key = (program.name.as_str(), id.clone());
        if leaving {
            active.remove(&key);
            continue;
        }
        if active.contains(&key) {
            features.insert("lang.recursion");
        }
        if !visited.insert(key.clone()) {
            continue;
        }
        active.insert(key);
        pending.push((program, id.clone(), true));
        let row = program.tables["functions"]
            .get(&id)
            .ok_or_else(|| validation(format!("missing callback helper {id}")))?;
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        if !llmlang_spg::target_matches(scope, target) {
            return Err(validation(format!(
                "incompatible callback helper {id} for {target:?}"
            )));
        }
        let package = program.package();
        let typed = package.function_signature(row).map_err(validation)?;
        if id == root && llmlang_spg::checked_record_transform::covers(&row["canonical_body"]) {
            // A checked reconstruction has no calls, arithmetic, references or mutable state.
            continue;
        }
        if id == root && llmlang_spg::checked_callback::identity_leaf(&row["canonical_body"]) {
            identity_leaf(&package, row)?;
            continue;
        }
        if typed.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || native::requires_unsafe_call(&program.manifest.language_version, &typed.typed, row)
            || !unified_source::is_unified_row(&package, row)
            || unified_source::is_foreign_row(&package, row)
        {
            return Err(validation(format!(
                "unsupported callback helper effect or ABI {id}"
            )));
        }
        let signature = typed.into_unified_scalar().map_err(validation)?.typed;
        let (params, result) = scalar_backend::signature(&signature)?;
        for kind in params.iter().map(|(_, ty)| *ty).chain([result]) {
            match kind {
                "i64" => {
                    features.insert("lang.type.i64");
                }
                "u64" => {
                    features.insert("lang.type.u64");
                }
                "bool" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" => {}
                _ => {
                    return Err(validation(format!(
                        "unsupported callback helper type {kind} on {target:?}"
                    )))
                }
            }
        }
        let provided = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing callback helper contract"))?;
        scalar_contract(&program.tables, provided, &signature)?;
        let body = unified_source::scalar_ir(&package, row)?;
        intermediates(&body, &mut features)?;
        let mut local = BTreeSet::new();
        obligations::collect_pins(&body, &mut local);
        for edge in local {
            let child = program.tables["functions"]
                .get(&edge.callee_impl_hash)
                .ok_or_else(|| validation("missing exact callback helper"))?;
            let sig = package
                .function_signature(child)
                .map_err(validation)?
                .into_unified_scalar()
                .map_err(validation)?
                .typed;
            scalar_contract(&program.tables, &edge.required_contract_hash, &sig)?;
            pending.push((program, edge.callee_impl_hash, false));
        }
        let mut packages = BTreeSet::new();
        obligations::collect_package_calls(&body, &mut packages)?;
        for edge in packages {
            let slot = &edge.package_slot;
            let (_, provider) = server
                .active_unified(slot)?
                .ok_or_else(|| validation(format!("missing callback provider {slot}")))?;
            if native_pins(program)?.get(slot).and_then(Option::as_deref)
                != Some(Server::unified_version_hash(provider)?)
            {
                return Err(validation(format!(
                    "stale or missing callback package pin {slot}"
                )));
            }
            let selected = publication::select_package_binding(
                provider,
                &edge,
                &edge.qualified_interface,
                target,
            )?;
            let sig = provider
                .package()
                .function_signature(&provider.tables["functions"][selected.implementation_hash])
                .map_err(validation)?
                .into_unified_scalar()
                .map_err(validation)?
                .typed;
            scalar_contract(&program.tables, &edge.required_contract_hash, &sig)?;
            scalar_contract(
                &provider.tables,
                provider.tables["interfaces"][&selected.interface_hash]["public_contract_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing callback public contract"))?,
                &sig,
            )?;
            pending.push((provider, selected.implementation_hash.to_owned(), false));
        }
    }
    Ok(features)
}

/// Signature types cover parameters and call results. In the scalar IR,
/// literals and explicit conversions can also introduce an intermediate
/// type even when neither endpoint exposes it. Only inspect typed slots.
fn intermediates(ir: &Value, features: &mut BTreeSet<&'static str>) -> Result<()> {
    if let Some(items) = ir.as_array() {
        let tag = items.first().and_then(Value::as_str);
        let kind = if tag == Some("integer_conversion") {
            items.get(1).and_then(Value::as_str)
        } else {
            tag
        };
        match kind {
            Some("i64") => {
                features.insert("lang.type.i64");
            }
            Some("u64") => {
                features.insert("lang.type.u64");
            }
            Some("usize") => {
                return Err(validation(
                    "callback intermediate requires a target word profile",
                ))
            }
            _ => {}
        }
        for item in items {
            intermediates(item, features)?;
        }
    } else if let Some(arguments) = ir.get("arguments") {
        intermediates(arguments, features)?;
    }
    Ok(())
}

#[test]
fn checked_callback_intermediate_features() {
    let mut features = BTreeSet::new();
    intermediates(
        &json!([["return",{"arguments":[["bin","<",["i64",1],["i64",2]],["var","u64"]]}]]),
        &mut features,
    )
    .unwrap();
    assert_eq!(features, BTreeSet::from(["lang.type.i64"]));
    assert!(intermediates(
        &json!([[
            "return",
            ["integer_conversion", "usize", "checked", 1, 1, ["u32", 2]]
        ]]),
        &mut features
    )
    .is_err());
}
