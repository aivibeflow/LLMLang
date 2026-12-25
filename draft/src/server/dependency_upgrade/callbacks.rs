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
    Ok(super::effects::resolve(server, owner, root, target)?.features)
}
