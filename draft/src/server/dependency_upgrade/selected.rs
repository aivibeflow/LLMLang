//! A retained requirement can outlive a provider's public revision.
//! Replay both obligations against the concrete build selection. Full
//! publication verification still checks every declared dependency.
use super::*;

pub(crate) struct BuildRefinements {
    pub(crate) contexts: BTreeSet<String>,
    foreign: Vec<(String, Value)>,
}

impl BuildRefinements {
    // Lowering merges declaration owners and caller-specific read and
    // trampoline plans. Compare each independently replayed edge against
    // its exact projection, retaining all declaration and ABI fields.
    pub(crate) fn check_native(&self, output: &native::Output) -> Result<()> {
        let mut checked = BTreeSet::new();
        for (caller, expected) in &self.foreign {
            let implementation = expected["impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing foreign proof implementation"))?;
            let mut actual = output
                .native_resolutions
                .get(implementation)
                .ok_or_else(|| validation("missing lowered foreign proof selection"))?
                .clone();
            actual
                .owners
                .retain(|name, _| expected["owners"].get(name).is_some());
            actual.record_reads.retain(|id, _| id == caller);
            actual.record_callbacks.retain(|id, _| id == caller);
            actual.pointer_callbacks.retain(|id, _| id == caller);
            if serde_json::to_value(actual)? != *expected {
                return Err(ServerError::new(
                    "MissingDependency",
                    "lowered native selection differs from the selected foreign proof",
                ));
            }
            checked.insert((implementation, caller.as_str()));
        }
        // Projection proves each expected edge. Check the reverse direction
        // too, since filtering above hides unexpected callers of a shared
        // declaration. A plan for another provider is not interchangeable.
        for (implementation, receipt) in &output.native_resolutions {
            for caller in receipt.record_reads.keys()
                .chain(receipt.record_callbacks.keys())
                .chain(receipt.pointer_callbacks.keys())
            {
                if !checked.contains(&(implementation.as_str(), caller.as_str())) {
                    return Err(ServerError::new(
                        "MissingDependency",
                        format!("unproved native caller plan for {caller} -> {implementation}"),
                    ));
                }
            }
        }
        Ok(())
    }
}

// Inspect the original caller table. A merged package can contain an
// obligation for the same ImplHash from a different import environment.
pub(super) fn record_obligation(
    owner: &Program,
    caller: &str,
    row: &Value,
    call: &PackageCall,
    selected: &publication::SelectedPackageBinding<'_>,
    target: native::Target<'_>,
    inputs: &Value,
) -> Result<(String, Value)> {
    let edge = obligations::ResolvedCall {
        callee_impl_hash: selected.implementation_hash.into(),
        required_contract_hash: call.required_contract_hash.clone(),
        binding: Some(selected.resolved_dependent_binding(target, inputs)?),
    };
    let contract = &call.required_contract_hash;
    let (id, expected) = if sum_call::covers(row) {
        obligations::sum_instance(&owner.manifest, row, caller, contract, contract, &edge)?
    } else {
        obligations::compatibility_row(&owner.manifest, caller, contract, contract, &edge)?
    };
    if owner.tables["verification_obligations"].get(&id) != Some(&expected) {
        return Err(validation("record call obligation differs from exact provider selection"));
    }
    Ok((id, expected))
}

// The forwarding declaration owns its binder-relative receipt. Resolve it
// in that publication alone, then bind the closed inner tuple to this build.
pub(super) fn forwarded_sum(
    provider: &Program,
    implementation: &str,
    outer: &Value,
) -> Result<(Value, Vec<String>)> {
    let row = &provider.tables["functions"][implementation];
    let package = provider.package();
    let plan = sum_call::replay(&package, row, None)?;
    let calls = plan.select(&package, &Server::native_catalog(provider)?)?;
    let [edge] = calls.as_slice() else {
        return Err(validation("expected one forwarding edge"));
    };
    // replay checks equality of the empty caller, required and leaf contracts.
    let contract = &edge.required_contract_hash;
    let (key, expected) = obligations::sum_instance(
        &provider.manifest, row, implementation, contract, contract, edge,
    )?;
    if provider.tables["verification_obligations"].get(&key) != Some(&expected) {
        return Err(validation("forwarding obligation differs from selected provider"));
    }
    let args: Vec<String> = serde_json::from_value(outer.clone()).map_err(validation)?;
    let inner = llmlang_spg::named_function_text::sum_call::instantiate(
        &row["canonical_body"], &args,
    ).map_err(validation)?;
    Ok((expected, inner))
}

// The single mutation tail is closed over the caller and its exact
// provider. In particular, during incoming-edge verification the candidate
// is not yet installed. Resolving the owner's live imports would replay
// against the displaced version or fail to restore a withdrawn layout.
pub(super) fn record_plan(
    server: &Server,
    owner: &Program,
    provider: &Program,
    row: &Value,
    implementation: &str,
) -> Result<record_call::Checked> {
    let linked = server.combine_selected(
        owner,
        &BTreeMap::from([(provider.name.clone(), provider)]),
    )?;
    let plan = record_call::checked(&linked, row)?;
    if plan.call.callee_impl_hash != implementation {
        return Err(validation("record mutation differs from selected provider"));
    }
    Ok(plan)
}

pub(crate) fn build_refinements(
    server: &Server,
    root: &Program,
    dependencies: &BTreeMap<String, &Program>,
    target: native::Target<'_>,
    members: &publication::ClosureMembers,
    graph_digest: &Value,
) -> Result<BuildRefinements> {
    let mut contexts = BTreeSet::new();
    let mut foreign = Vec::new();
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
        if let Some(row) = owner.tables["functions"]
            .get(body)
            .filter(|row| record_call::covers(row))
        {
            let function = &provider.tables["functions"][implementation];
            if record_call::external(row)?.as_ref() != Some(call)
                || selected.interface_hash != call.required_interface_hash
                || selected.pin.required_contract_hash != call.required_contract_hash
                || function["provided_contract_hash"] != call.required_contract_hash
                || row["provided_contract_hash"] != call.required_contract_hash
            {
                return Err(validation("changed record provider or application contract"));
            }
            let inputs = provider.publication_inputs()?;
            let obligation = record_obligation(owner, body, row, call, &selected, target, &inputs)?;
            let plan = record_plan(server, owner, provider, row, implementation)?;
            contexts.insert(hash(&(
                "llmlang-selected-record-mutation/v1",
                target,
                graph_digest,
                caller,
                Server::unified_version_hash(owner)?,
                body,
                call,
                obligation,
                plan.jobs,
            ))?);
            continue;
        }
        // Equal empty contracts do not discharge a typed native edge.
        // Replay in the original owner tables before combining packages.
        if let Some(row) = owner.tables["functions"]
            .get(body)
            .filter(|row| foreign_tail::covers(row))
        {
            let proof =
                foreign_tail::replay_build(server, &owner.package(), row, provider, target, call)?;
            contexts.insert(hash(&(
                "llmlang-selected-foreign-tail/v1",
                target,
                graph_digest,
                caller,
                Server::unified_version_hash(owner)?,
                body,
                call,
                implementation,
                &proof,
            ))?);
            foreign.push((body.clone(), proof["native_resolution"].clone()));
            continue;
        }
        let public = &selected.pin.required_contract_hash;
        // Even identical contracts do not establish that the selected
        // callback body conforms or that a previous binding still applies.
        use llmlang_spg::checked_callback::{Application, Target};
        let callback = owner.tables["functions"]
            .get(body)
            .map(|row| Application::from_body(&row["canonical_body"]))
            .transpose()
            .map_err(validation)?
            .flatten();
        let mut callback_context = None;
        if matches!(callback, Some(Application {target:Target::PackageCall(edge),..}) if &edge == call)
        {
            let retained = callbacks::retained::premises(owner, body, call, target)?;
            let binding =
                selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
            if !members
                .callbacks
                .admits(&(body.clone(), call.clone()), implementation, &binding)
            {
                return Err(validation(
                    "callback build differs from selected application",
                ));
            }
            let function = &provider.tables["functions"][implementation];
            let inputs = hash(&(
                "llmlang-selected-callback/v1",
                target,
                graph_digest,
                caller,
                Server::unified_version_hash(owner)?,
                &retained,
                &binding,
                implementation,
                &function["provided_contract_hash"],
            ))?;
            match retained["inputs"]["kind"].as_str() {
                Some("owned_record") => {
                    let proof = callbacks::records::selection(
                        &owner.package(),
                        &provider.package(),
                        call,
                        function,
                        public,
                    )?;
                    contexts.insert(hash(&(&inputs, proof))?);
                    continue;
                }
                Some("unsafe_pointer_identity") => {
                    let proof = callbacks::retained::pointer_proof(
                        provider,
                        implementation,
                        call,
                        &selected.interface_hash,
                        public,
                    )?;
                    contexts.insert(hash(&(&inputs, proof))?);
                    continue;
                }
                Some("scalar") => {
                    let effects = effects::resolve(server, provider, implementation, target)?;
                    callback_context = Some(hash(&(&inputs, effects))?);
                }
                _ => return Err(validation("unsupported callback premises")),
            }
        } else if public == &call.required_contract_hash {
            continue;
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
        let context = hash(&(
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
        ))?;
        contexts.insert(match callback_context {
            Some(callback) => hash(&(callback, context))?,
            None => context,
        });
    }
    Ok(BuildRefinements { contexts, foreign })
}
