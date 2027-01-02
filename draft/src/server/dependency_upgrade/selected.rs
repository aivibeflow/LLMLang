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
            for caller in receipt
                .record_reads
                .keys()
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
    provider: &Program,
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
    let provided = provider.tables["functions"][selected.implementation_hash]["provided_contract_hash"]
        .as_str().ok_or_else(|| validation("missing record provider contract"))?;
    if selected.interface_hash != call.required_interface_hash
        || selected.pin.required_contract_hash != *contract || provided != contract
    {
        sum_call::observer_update(
            &owner.package(), row, call, &provider.package(), selected.implementation_hash, &selected.pin,
        )?;
    }
    let (id, expected) = if sum_call::covers(row) {
        obligations::sum_instance(&owner.manifest, row, caller, contract, provided, &edge)?
    } else {
        obligations::compatibility_row(&owner.manifest, caller, contract, contract, &edge)?
    };
    if owner.tables["verification_obligations"].get(&id) != Some(&expected) {
        return Err(validation(
            "record call obligation differs from exact provider selection",
        ));
    }
    Ok((id, expected))
}

// Follow the exact retained application in each owner. A merged table
// cannot establish who supplied a receipt or which version was imported.
pub(super) fn forwarded_sum<'a>(
    server: &Server,
    dependencies: &BTreeMap<String, &'a Program>,
    mut provider: &'a Program,
    implementation: &str,
    outer: &Value,
    target: native::Target<'_>,
) -> Result<Value> {
    let mut pin = implementation.to_owned();
    let mut args: Vec<String> = serde_json::from_value(outer.clone()).map_err(validation)?;
    let mut visited = BTreeSet::new();
    let mut path = Vec::new();
    loop {
        if !visited.insert((provider.name.clone(), pin.clone())) {
            return Err(validation("cyclic selected generic forwarding"));
        }
        let row = provider.tables["functions"]
            .get(&pin)
            .ok_or_else(|| validation("missing forwarding implementation"))?;
        if !sum_call::covers(row) {
            break;
        }
        native::require_function_target(row, target)?;
        let (next, edge) = if let Some(reference) = record_call::external(row)? {
            let slot = &reference.package_slot;
            let next = *dependencies
                .get(&unified_key(slot))
                .ok_or_else(|| validation("missing forwarding package"))?;
            if !next.unified
                || next.name != *slot
                || native_pins(provider)?.get(slot).and_then(|v| v.as_deref())
                    != Some(Server::unified_version_hash(next)?)
            {
                return Err(validation("wrong forwarding package or pin"));
            }
            let selected = publication::select_package_binding(
                next,
                &reference,
                &reference.qualified_interface,
                target,
            )?;
            if selected.interface_hash != reference.required_interface_hash
                || selected.pin.required_contract_hash != reference.required_contract_hash
            {
                return Err(validation("changed forwarding interface or contract"));
            }
            let linked =
                server.combine_selected(provider, &BTreeMap::from([(next.name.clone(), next)]))?;
            let mut plan = sum_call::replay(
                &linked,
                row,
                Some((reference, selected.implementation_hash)),
            )?;
            plan.call.binding =
                Some(selected.resolved_dependent_binding(target, &next.publication_inputs()?)?);
            (next, plan.call)
        } else {
            let package = provider.package();
            let plan = sum_call::replay(&package, row, None)?;
            let [edge]: [_; 1] = plan
                .select(&package, &Server::native_catalog(provider)?, target)?
                .try_into()
                .map_err(|_| validation("expected one forwarding edge"))?;
            (provider, edge)
        };
        let contract = &edge.required_contract_hash;
        let (key, expected) =
            obligations::sum_instance(&provider.manifest, row, &pin, contract, contract, &edge)?;
        if provider.tables["verification_obligations"].get(&key) != Some(&expected) {
            return Err(validation(
                "forwarding obligation differs from selected provider",
            ));
        }
        args = llmlang_spg::named_function_text::sum_call::compose(&row["canonical_body"], &args)
            .map_err(validation)?;
        path.push(json!([expected, args]));
        pin = edge.callee_impl_hash;
        provider = next;
    }
    match path.len() {
        0 => Err(validation("missing forwarding evidence")),
        1 => Ok(path.pop().unwrap()),
        _ => Ok(json!({"ordered_forwarding":path})),
    }
}

// The single application tail is closed over the caller and its exact
// provider. In particular, during incoming-edge verification the candidate
// is not yet installed. Resolving the owner's live imports would replay
// against the displaced version or fail to restore a withdrawn layout.
pub(super) fn record_plan(
    server: &Server,
    owner: &Program,
    provider: &Program,
    row: &Value,
    call: &PackageCall,
    implementation: &str,
    target: native::Target<'_>,
) -> Result<(record_call::Checked, BTreeMap<String, String>)> {
    let types = if sum_call::covers(row) {
        BTreeMap::new()
    } else {
        record_call::boundary_types(
            &owner.package(), &provider.package(), Server::unified_version_hash(provider)?, call, target,
        )?
    };
    let linked =
        server.combine_selected(owner, &BTreeMap::from([(provider.name.clone(), provider)]))?;
    let plan = if sum_call::covers(row) {
        sum_call::replay(&linked, row, Some((call.clone(), implementation)))?
    } else {
        record_call::checked(&linked, row)?
    };
    if plan.call.callee_impl_hash != implementation {
        return Err(validation("record mutation differs from selected provider"));
    }
    for (pin, ty) in &types {
        let selected = plan.outcome.layouts.get(pin)
            .ok_or_else(|| validation(format!("missing lowered record layout for {pin}")))?;
        if selected.type_hash().map_err(validation)? != *ty {
            return Err(validation(format!("lowered record layout differs for {pin}")));
        }
    }
    Ok((plan, types))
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
    // Share only the parametric/provider VC in this immutable closure.
    // Application contexts below still bind each ordered explicit tuple.
    let mut proofs = BTreeMap::new();
    let mut provider_proof = |provider: &Program, implementation: &str, public: &str| -> Result<Value> {
        let key = (provider.name.clone(), implementation.to_owned(), public.to_owned());
        if !proofs.contains_key(&key) {
            // Re-resolving the provider's entire manifest here would also
            // require the providers of its unselected platform exports.
            let roots = BTreeSet::from([implementation]);
            let proof = publication::verification_members(server, provider, target, &roots)?;
            let selected_deps = server.selected_providers(&proof)?;
            if !selected_deps.iter().all(|(k,p)| dependencies.get(k) == Some(p)) {
                return Err(validation(
                    "provider proof escaped selected build dependencies",
                ));
            }
            let result =
                prove_provider_in(server, provider, implementation, public, &selected_deps)?;
            proofs.insert(key.clone(), result);
        }
        Ok(proofs[&key].clone())
    };
    let owners = std::iter::once(root)
        .chain(dependencies.values().copied())
        .map(|owner| (owner.name.as_str(), owner))
        .collect::<BTreeMap<_, _>>();
    for (caller, origin, call, implementation) in &members.requirements {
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
        // A semantic requirement selects and refines the same provider,
        // but has no executable operands or caller-specific ABI to replay.
        let runtime = origin.as_ref().map(|body| {
            owner.tables["functions"].get(body).map(|row| (body, row))
                .ok_or_else(|| validation("missing selected package caller"))
        }).transpose()?;
        if let Some((body, row)) = runtime {
            if structural_result::record_sum::present(row) {
                let (types, _) = mixed_cases::boundary(
                    &owner.package(), &provider.package(), call, implementation, &selected.pin, target,
                )?;
                let proof = provider_proof(provider, implementation, &selected.pin.required_contract_hash)?;
                contexts.insert(hash(&(
                    "llmlang-selected-mixed-cases/v1", target, graph_digest, caller,
                    body, call, implementation, &selected.pin, types, proof,
                ))?);
                continue;
            }
            if structural_result::nominal::external(row)?.is_some() {
                let mut check = json!({});
                prove_nominal(owner, body, call, provider, implementation, target, &mut check,
                    |public| provider_proof(provider, implementation, public))?;
                contexts.insert(hash(&(
                    "llmlang-selected-nominal/v1", target, graph_digest, caller,
                    Server::unified_version_hash(owner)?, body, call, check,
                ))?);
                continue;
            }
        }
        if let Some((body, _)) = runtime.filter(|(_, row)| crate::unified_float::has_imports(row)) {
            let (_, proof) = crate::unified_float::prove_call(
                server, owner, body, call, provider, implementation, target,
            )?;
            contexts.insert(hash(&(
                "llmlang-selected-floating/v1", target, graph_digest, caller,
                Server::unified_version_hash(owner)?, body, call, &proof["context_hash"],
            ))?);
            continue;
        }
        if let Some((body, _)) = runtime.filter(|(_, row)| shared_forward::covers(row)) {
            let mut check = json!({});
            prove_shared_forward(server, owner, body, call, provider, implementation, target, &mut check)?;
            contexts.insert(hash(&(
                "llmlang-selected-shared-sequence/v1", target, graph_digest, caller,
                Server::unified_version_hash(owner)?, body, call, check,
            ))?);
            continue;
        }
        if let Some((body, row)) = runtime.filter(|(_, row)| record_call::tail(row)) {
            let function = &provider.tables["functions"][implementation];
            if record_call::external(row)?.as_ref() != Some(call)
                || row["provided_contract_hash"] != call.required_contract_hash
            {
                return Err(validation(
                    "changed record provider or application contract",
                ));
            }
            let inputs = provider.publication_inputs()?;
            let obligation = record_obligation(owner, provider, body, row, call, &selected, target, &inputs)?;
            let (plan, types) = record_plan(server, owner, provider, row, call, implementation, target)?;
            if plan.generic_sum {
                let args = &row["canonical_body"]["body"]["call"]["type_arguments"];
                let path = if sum_call::covers(function) {
                    Some(forwarded_sum(
                        server,
                        dependencies,
                        provider,
                        implementation,
                        args,
                        target,
                    )?)
                } else {
                    None
                };
                if llmlang_spg::named_function_text::sum_call::observer_call(&row["canonical_body"]) {
                    let public = &selected.pin.required_contract_hash;
                    let proof = provider_proof(provider, implementation, public)?;
                    let context = hash(&(
                        "llmlang-selected-observer/v1", target, graph_digest, caller,
                        Server::unified_version_hash(owner)?, body, call, obligation, args, path, proof,
                    ))?;
                    contexts.insert(if public == &call.required_contract_hash {
                        context
                    } else {
                        let refinement = visible_refinement(&owner.package(), call, &provider.package(), public)?;
                        hash(&("llmlang-selected-observer-refinement/v1", context, refinement))?
                    });
                    continue;
                }
                contexts.insert(hash(&(
                    "llmlang-selected-sum/v1",
                    target,
                    graph_digest,
                    caller,
                    Server::unified_version_hash(owner)?,
                    body,
                    call,
                    obligation,
                    args,
                    path,
                ))?);
                continue;
            }
            contexts.insert(hash(&(
                "llmlang-selected-record-mutation/v2",
                target,
                graph_digest,
                caller,
                Server::unified_version_hash(owner)?,
                body,
                call,
                obligation,
                types,
                plan.jobs,
            ))?);
            continue;
        }
        // Equal empty contracts do not discharge a typed native edge.
        // Replay in the original owner tables before combining packages.
        if let Some((body, row)) = runtime.filter(|(_, row)| foreign_tail::covers(row)) {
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
        if let Some((body, row)) = runtime {
            if let Some(proof) = errno_adapter::forward::proof(&owner.package(), row)? {
                if proof["required"] != json!(call) {
                    return Err(validation("changed selected errno requirement"));
                }
                let evidence = errno_adapter::forward::selected(server, provider, implementation,
                    call, &selected.interface_hash, public, target)?;
                contexts.insert(hash(&("llmlang-selected-errno-forward/v1", target, graph_digest,
                    caller, body, call, implementation, &selected.pin, proof, evidence))?);
                continue;
            }
        }
        // Even identical contracts do not establish that the selected
        // callback body conforms or that a previous binding still applies.
        use llmlang_spg::checked_callback::{Application, Target};
        let callback = runtime
            .map(|(_, row)| Application::from_body(&row["canonical_body"]))
            .transpose()
            .map_err(validation)?
            .flatten();
        let mut callback_context = None;
        if let Some((body, _)) = runtime.filter(|_| {
            matches!(callback.as_ref(), Some(Application {target:Target::PackageCall(edge),..}) if edge == call)
        }) {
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
        } else if public == &call.required_contract_hash
            && !provider.tables["contract_rules"].values().any(|rule|
                rule["kind"] == "function_case" && (rule["contract_hash"] == public.as_str()
                    || rule["contract_hash"] == provider.tables["functions"][implementation]["provided_contract_hash"]))
        {
            continue;
        }
        let mut evidence = json!({});
        prove_requirement(owner, call, provider, implementation, public, &mut evidence)?;
        let context = hash(&(
            "llmlang-selected-public-refinement/v1",
            target,
            graph_digest,
            caller,
            origin,
            call,
            implementation,
            &selected.pin,
            &evidence["refinement_proof"],
            provider_proof(provider, implementation, public)?,
        ))?;
        contexts.insert(match callback_context {
            Some(callback) => hash(&(callback, context))?,
            None => context,
        });
    }
    Ok(BuildRefinements { contexts, foreign })
}
