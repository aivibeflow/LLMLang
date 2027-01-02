//! Discharge the exact scalar forwarding fragment. Call-site validity,
//! binding refinement and provider conformance are independent judgments.
use super::*;
pub(crate) mod records;
pub(crate) mod retained;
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
        || row["provided_contract_hash"] != llmlang_spg::canonical_ast::bootstrap_stdio_forward::stdio_contract()
        || llmlang_spg::target_scope(row).map_err(validation)? != ("","")
    {
        return Err(validation("callback target requires exact rule-free identity"));
    }
    if checked::record_operand(&typed).is_some() {
        package.foreign_layouts(llmlang_spg::LINUX_X86_64_C_ABI,
            std::iter::once(&typed["result"])).map_err(validation)?;
    }
    changes::check_exact_function_contract(package, llmlang_spg::canonical_ast::bootstrap_stdio_forward::stdio_contract())
}

/// Only explicit unsafe forwarding sites can introduce these direct edges.
/// A raw pointer in an unrelated scalar call remains inadmissible.
pub(crate) fn identity_edge(package: &Package, caller: &str, edge: &obligations::ResolvedCall, callee: &Value) -> Result<bool> {
    use llmlang_spg::checked_callback as checked;
    let Some(row) = package.tables["functions"].get(caller) else { return Ok(false) };
    let empty = llmlang_spg::canonical_ast::bootstrap_stdio_forward::stdio_contract();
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
            records::job(&server.record_queries, &owner.package(), id, &json!({"contract_hash":row["provided_contract_hash"]}))?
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
            let empty = llmlang_spg::canonical_ast::bootstrap_stdio_forward::stdio_contract();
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
    provider_closure_in(server, owner, root, target, None, None)
}

pub(crate) fn provider_closure_in<'a>(
    server: &'a Server,
    owner: &'a Program,
    root: &str,
    target: native::Target<'_>,
    replacement: Option<&'a Program>,
    refinement: Option<(&Program, &PackageCall, &str)>,
) -> Result<BTreeSet<&'static str>> {
    // Refinement applies only to scalar revisions. Structural identities
    // and record transforms have their own exact admission rules.
    if let Some((caller, call, public)) = refinement {
        super::prove_requirement(caller, call, owner, root, public, &mut json!({}))?;
    } else if let Some(row) = owner.tables["functions"].get(root) {
        if llmlang_spg::checked_record_transform::covers(&row["canonical_body"]) {
            return records::closed_leaf(&owner.package(), row);
        }
        if llmlang_spg::checked_callback::identity_leaf(&row["canonical_body"]) {
            identity_leaf(&owner.package(), row)?;
            return Ok(BTreeSet::new());
        }
    }
    let selected = super::effects::resolve_in(server, owner, root, target, replacement)?;
    if let Some((_, _, public)) = refinement {
        // Match the binding walk, including a staged replacement. Opening
        // every import here would require unrelated targets during a build.
        let deps = selected.selected_dependencies(server, owner, replacement)?;
        super::prove_provider_in(server, owner, root, public, &deps)?;
    }
    Ok(selected.features)
}
