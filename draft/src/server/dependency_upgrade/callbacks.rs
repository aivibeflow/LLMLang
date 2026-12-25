//! Discharge the exact scalar forwarding fragment. Call-site validity,
//! binding refinement and provider conformance are independent judgments.
use super::*;
use llmlang_spg::checked_callback::{Application, Target};

// An identity leaf has a structural proof for every bit pattern of a
// nullable data pointer. No load, cast, retention, or cleanup is involved.
// Keep this check separate from the scalar theorem prover.
pub(crate) fn pointer_leaf(package: &Package, row: &Value) -> Result<()> {
    use llmlang_spg::checked_callback as checked;
    let typed = package.function_signature(row).map_err(validation)?.typed;
    if !unified_source::is_unified_row(package, row)
        || !checked::pointer_shape(&typed) || typed["parameters"].as_array().map(Vec::len) != Some(1)
        || row["canonical_body"] != checked::pointer_body(false)
        || row["provided_contract_hash"] != llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY
        || llmlang_spg::target_scope(row).map_err(validation)? != ("","")
    {
        return Err(validation("pointer callback target requires exact rule-free identity"));
    }
    changes::check_exact_function_contract(package, llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY)
}

/// Only explicit unsafe forwarding sites can introduce these direct edges.
/// A raw pointer in an unrelated scalar call remains inadmissible.
pub(crate) fn pointer_edge(package: &Package, caller: &str, edge: &obligations::ResolvedCall, callee: &Value) -> Result<bool> {
    use llmlang_spg::checked_callback as checked;
    let Some(row) = package.tables["functions"].get(caller) else { return Ok(false) };
    let empty = llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY;
    let id = &edge.callee_impl_hash;
    if !package.is_unified_profile() || edge.binding.is_some() || edge.required_contract_hash != empty
        || callee["provided_contract_hash"] != empty || row["provided_contract_hash"] != empty
        || !checked::pointer_shape(&package.function_signature(callee).map_err(validation)?.typed)
    { return Ok(false); }
    if foreign_tail::covers(row) {
        let tail = foreign_tail::checked(package, row)?;
        return Ok(tail.callbacks.values().any(|pin| &pin.impl_hash == id));
    }
    let Some(app) = Application::from_body(&row["canonical_body"]).map_err(validation)? else { return Ok(false) };
    if !checked::pointer_shape(&package.function_signature(row).map_err(validation)?.typed) {
        return Ok(false);
    }
    unified_source::proof_ir(package, row)?;
    if &app.consumer.impl_hash == id {
        return Ok(callee["canonical_body"] == checked::pointer_body(true));
    }
    if matches!(app.target, Target::DirectCall(pin) if &pin.impl_hash == id) {
        pointer_leaf(package, callee)?;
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
        if llmlang_spg::checked_callback::pointer_shape(&typed) {
            let empty = llmlang_spg::canonical_ast::bootstrap_stdio_forward::EMPTY;
            if requirement.required_contract_hash != empty || provided != empty
                || app.consumer.required_contract_hash != empty
            {
                return Err(validation("pointer forwarding cannot establish behavioral or ownership rules"));
            }
            unified_source::proof_ir(&package, row)?;
            if let Target::DirectCall(pin) = &app.target {
                let leaf = owner.tables["functions"].get(&pin.impl_hash)
                    .ok_or_else(|| validation("missing pointer target"))?;
                pointer_leaf(&package, leaf)?;
                if leaf["function_signature_hash"] != requirement.signature_hash {
                    return Err(validation("different pointer callback prototype"));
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
    if let Some(row) = owner.tables["functions"].get(root) {
        if llmlang_spg::checked_callback::pointer_identity(&row["canonical_body"]) {
            pointer_leaf(&owner.package(), row)?;
            return Ok(BTreeSet::new());
        }
    }
    Ok(super::effects::resolve(server, owner, root, target)?.features)
}
