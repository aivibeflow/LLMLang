//! A retained scalar requirement can outlive a provider's public revision.
//! Replay both obligations against the concrete build selection. Full
//! publication verification still checks every declared dependency.
use super::*;

pub(crate) fn build_refinements(
    server: &Server,
    root: &Program,
    dependencies: &BTreeMap<String, &Program>,
    target: native::Target<'_>,
    members: &publication::ClosureMembers,
    graph_digest: &Value,
) -> Result<BTreeSet<String>> {
    let mut contexts = BTreeSet::new();
    let mut proofs = BTreeMap::new();
    let owners = std::iter::once(root)
        .chain(dependencies.values().copied())
        .map(|owner| (owner.name.as_str(), owner))
        .collect::<BTreeMap<_, _>>();
    for (caller, body, call, implementation) in &members.requirements {
        let owner = owners
            .get(caller.as_str())
            .ok_or_else(|| validation("missing selected requirement owner"))?;
        let provider = owners
            .get(call.package_slot.as_str())
            .ok_or_else(|| validation("missing selected requirement provider"))?;
        if !provider.unified {
            continue;
        }
        let selected =
            publication::select_package_binding(provider, call, &call.qualified_interface, target)?;
        if selected.implementation_hash != implementation {
            return Err(validation("selected refinement implementation changed"));
        }
        let public = &selected.pin.required_contract_hash;
        if public == &call.required_contract_hash {
            continue;
        }

        // A checked aggregate callback has a field model, not a scalar
        // signature. Replay both proofs on the exact edge matched in
        // publication::visit_requirements and bind them to this build.
        use llmlang_spg::checked_callback::{record_operand, Application, Target};
        if let Some(row) = owner.tables["functions"].get(body) {
            if matches!(
                Application::from_body(&row["canonical_body"]).map_err(validation)?,
                Some(Application { target: Target::PackageCall(edge), .. }) if &edge == call
            ) && record_operand(&owner.package().function_signature(row).map_err(validation)?.typed).is_some() {
                let function = provider.tables["functions"].get(implementation)
                    .ok_or_else(|| validation("missing selected record callback"))?;
                let proof = callbacks::records::selection(
                    &owner.package(), &provider.package(), call, function, public,
                )?;
                contexts.insert(hash(&(
                    "llmlang-selected-record-callback/v1",
                    target,
                    graph_digest,
                    caller,
                    body,
                    call,
                    implementation,
                    &selected.pin,
                    &proof["refinement_proof"],
                    &proof["implementation_proof"],
                ))?);
                continue;
            }
        }
        let mut evidence = json!({});
        prove_requirement(owner, call, provider, implementation, public, &mut evidence)?;
        let key = (&provider.name, implementation, public.clone());
        if !proofs.contains_key(&key) {
            // Re-resolving the provider's entire manifest here would also
            // require the providers of its unselected platform exports.
            let roots = BTreeSet::from([implementation.as_str()]);
            let proof = publication::verification_members(server, provider, target, &roots)?;
            let selected_deps = server.selected_providers(&proof)?;
            if !selected_deps.keys().all(|k| dependencies.contains_key(k)) {
                return Err(validation(
                    "provider proof escaped selected build dependencies",
                ));
            }
            let result =
                prove_provider_in(server, provider, implementation, public, &selected_deps)?;
            proofs.insert(key.clone(), result);
        }
        contexts.insert(hash(&(
            "llmlang-selected-public-refinement/v1",
            target,
            graph_digest,
            caller,
            body,
            call,
            implementation,
            &selected.pin,
            &evidence["refinement_proof"],
            &proofs[&key],
        ))?);
    }
    Ok(contexts)
}
