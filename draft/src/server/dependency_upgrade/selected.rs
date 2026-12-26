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
        }
        Ok(())
    }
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
