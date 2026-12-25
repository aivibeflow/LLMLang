//! Discharge the exact scalar forwarding fragment. Call-site validity,
//! binding refinement and provider conformance are independent judgments.
use super::*;
use llmlang_spg::checked_callback::{Application, Target};

pub(crate) fn check(server: &Server, owner: &Program) -> Result<()> {
    if !owner.unified {
        return Ok(());
    }
    let mut targets = None;
    for (id, row) in &owner.tables["functions"] {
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
