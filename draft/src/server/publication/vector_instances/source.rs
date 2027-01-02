//! A resolved source view for synchronous byte callers, their instantiated
//! vector operations and the nonreturning language primitive. Runtime helpers,
//! startup and lowering are outside this diagnostic. Never feed it to eligibility.
use super::*;
use crate::dependency_upgrade::{effects::vector_caller, source_abort};

type Features = BTreeSet<String>;

struct Node {
    owner: String,
    direct: Features,
    calls: BTreeSet<String>,
}

impl ClosureMembers {
    pub(in crate::publication) fn source_vector_features(
        &self,
        server: &Server,
        root: &Program,
        os: &str,
        graph: &Value,
        instances: &Value,
        pinned: bool,
    ) -> Result<Value> {
        let mut summary = match self.source_rows(server, root, os, instances, pinned) {
            Ok(rows) => rows,
            Err(error) => json!({"status":"incomplete","reachable_source_features":null,
                "diagnostics":[error.message]}),
        };
        summary["selected_graph_digest"] = graph["digest"].clone();
        summary["instances_digest"] = instances["digest"].clone();
        // Even an incomplete caller may select a known U8 instance. Preserve
        // this lower bound without changing the declaration-level inventory.
        let mut known: Features =
            serde_json::from_value(graph["inventory"]["known_features"].clone())?;
        for instance in instances["instances"]
            .as_object()
            .ok_or_else(unsupported)?
            .values()
        {
            if instance["status"] == "complete" {
                known.extend(serde_json::from_value::<Features>(
                    instance["direct_features"].clone(),
                )?);
            }
        }
        summary["known_features"] = json!(known);
        summary["execution"] = json!("Unsupported");
        summary["runtime_features"] = Value::Null;
        summary["digest"] = json!(hash(&("adr-076/selected-source-vectors/v1", &summary))?);
        Ok(summary)
    }

    fn source_rows(
        &self,
        server: &Server,
        root: &Program,
        os: &str,
        instances: &Value,
        pinned: bool,
    ) -> Result<Value> {
        let selected = self.closed_functions()?;
        if !pinned || !self.semantic.lifecycle_features.is_empty() {
            return Err(validation(
                "unresolved source imports or additional lifecycle effects",
            ));
        }
        let mut owners = vec![root];
        for slot in &self.providers {
            owners.push(server.state.snapshots.get(slot).ok_or_else(unsupported)?);
        }
        // Reject aliasing across import environments before keying by ImplHash.
        let mut nodes = BTreeMap::new();
        let mut premises = BTreeMap::new();
        let mut expected = BTreeSet::new();
        let mut traps = BTreeSet::new();
        let mut local_targets = BTreeSet::new();
        let mut helpers = BTreeSet::new();
        let package = root.package();
        for (name, id) in selected {
            let program = owner(&owners, name)?;
            let row = program.tables["functions"]
                .get(id)
                .ok_or_else(unsupported)?;
            let mut calls = BTreeSet::new();
            let direct = if name == &root.name {
                let mut flags = BTreeSet::new();
                let edges = vector_caller(&package, row, &mut flags)
                    .map_err(|error| validation(format!("{name}@{id}: {}", error.message)))?;
                if edges.packages.is_empty() {
                    helpers.insert(id.clone());
                }
                for (reference, signature) in edges.local {
                    let to = reference.impl_hash;
                    let target = program.tables["functions"]
                        .get(&to)
                        .ok_or_else(unsupported)?;
                    let function =
                        llmlang_spg::semantic_identity::SemanticFunction::from_row(&to, target)
                            .map_err(validation)?;
                    let body = unified_source::decode_row(&package, target)?.body;
                    let exact = ast::DirectCallSignature::borrowed(body.parameters, body.result)
                        .map_err(validation)?;
                    if signature != exact
                        || llmlang_spg::target_scope(row).map_err(validation)? != ("", os)
                        || (function.arch.as_str(), function.os.as_str()) != ("", os)
                        || function.provided_contract_hash != reference.required_contract_hash
                        || !selected.contains(&(name.clone(), to.clone()))
                    {
                        return Err(validation("incompatible local source dependency"));
                    }
                    crate::changes::check_exact_function_contract(
                        &package,
                        &reference.required_contract_hash,
                    )?;
                    local_targets.insert(to.clone());
                    calls.insert(to);
                }
                for call in edges.packages {
                    let pin = self
                        .links
                        .get(&(id.clone(), call.clone()))
                        .ok_or_else(unsupported)?;
                    if instances["instances"][pin]["status"] != "complete"
                        || !selected.contains(&(call.package_slot.clone(), pin.clone()))
                    {
                        return Err(unsupported());
                    }
                    calls.insert(pin.clone());
                    expected.insert((name.clone(), Some(id.clone()), call, pin.clone()));
                }
                flags.into_iter().map(str::to_owned).collect()
            } else if let Some(instance) = instances["instances"].get(id) {
                if instance["status"] != "complete" {
                    return Err(unsupported());
                }
                if unified_source::is_vector_clone(row) {
                    let call = unified_source::vector_clone_trap(row)?;
                    let builtin = owner(&owners, &call.package_slot)?;
                    let pin = instance["trap_impl_hash"]
                        .as_str()
                        .ok_or_else(unsupported)?;
                    let premise = source_abort(program, id, &call, builtin, pin, os)?;
                    if premise["primitive_contract"]["effects"] != json!(["terminate_process"])
                        || !self.bindings.contains(&(
                            builtin.name.clone(),
                            call.required_interface_hash.clone(),
                            pin.to_owned(),
                        ))
                    {
                        return Err(unsupported());
                    }
                    premises.insert(id.clone(), premise["source_requirement_hash"].clone());
                    traps.insert((builtin.name.clone(), pin.to_owned()));
                    calls.insert(pin.to_owned());
                    expected.insert((name.clone(), Some(id.clone()), call, pin.to_owned()));
                }
                serde_json::from_value(instance["direct_features"].clone()).map_err(validation)?
            } else {
                // Defer until every clone's exact abort selection has been checked.
                continue;
            };
            if nodes
                .insert(
                    id.clone(),
                    Node {
                        owner: name.clone(),
                        direct,
                        calls,
                    },
                )
                .is_some()
            {
                return Err(unsupported());
            }
        }
        // The exact () -> Never wrapper adds no optional *language* operation.
        // Its external execution requirement is kept separately above.
        for (name, id) in traps {
            if nodes
                .insert(
                    id,
                    Node {
                        owner: name,
                        direct: Features::new(),
                        calls: BTreeSet::new(),
                    },
                )
                .is_some()
            {
                return Err(unsupported());
            }
        }
        // A package-free root is covered only as an actual dependency of
        // the selected vector closure. Do not classify unrelated exports.
        if !helpers.is_subset(&local_targets)
            || expected != self.requirements
            || self.links.len() != expected.len()
            || nodes.len() != selected.len()
            || !selected
                .iter()
                .all(|(name, id)| nodes.get(id).is_some_and(|n| n.owner == *name))
        {
            return Err(validation(
                "source selection contains unclassified functions or edges",
            ));
        }
        summarize(&nodes, premises)
    }

    /// No generic instantiations for a complete local typed predicate.
    /// Reuse the publication's direct feature index and closure traversal.
    #[cfg(any())]
    pub(crate) fn local_predicate_features(
        &self,
        root: &Program,
        os: &str,
        graph: &Value,
        jobs: &[Value],
        entry: &str,
    ) -> Result<(Value, Value)> {
        if !self.providers.is_empty()
            || !self.links.is_empty()
            || !self.requirements.is_empty()
            || !self.semantic.lifecycle_features.is_empty()
        {
            return Err(validation("predicate requires a local source closure"));
        }
        let selected = self.closed_functions()?;
        let mut nodes = BTreeMap::new();
        let inventory = &graph["inventory"];
        let rows = &inventory["owners"][format!("{}[candidate]", root.name)]["functions"];
        for (owner, id) in selected {
            let row = &rows[id];
            let mut matched = jobs.iter().filter(|job| job["implementation_hash"] == *id);
            let proof = matched.next().ok_or_else(unsupported)?;
            if owner != &root.name
                || matched.next().is_some()
                || proof["status"] != "VERIFIED"
                || proof["source_member"] != os
                || row["status"] != "complete"
                || row["diagnostics"] != json!([])
            {
                return Err(validation("incomplete predicate feature or proof row"));
            }
            let mut calls = BTreeSet::new();
            if let Some(edges) = proof["providers"].as_array() {
                for edge in edges {
                    calls.insert(
                        edge["callee_impl_hash"]
                            .as_str()
                            .ok_or_else(unsupported)?
                            .to_owned(),
                    );
                }
            }
            nodes.insert(
                id.clone(),
                Node {
                    owner: owner.clone(),
                    direct: serde_json::from_value(row["direct_features"].clone())?,
                    calls,
                },
            );
        }
        let mut summary = summarize(&nodes, BTreeMap::new())?;
        if summary["functions"][entry]["reachable_implementations"]
            != json!(nodes.keys().collect::<Vec<_>>())
            || summary["reachable_source_features"] != inventory["known_features"]
        {
            return Err(validation("incomplete source predicate closure"));
        }
        let digest = hash(&(
            "adr-076/selected-vector-instances/v1",
            &graph["digest"],
            json!({}),
        ))?;
        let instances =
            json!({"digest":digest,"selected_graph_digest":graph["digest"],"instances":{}});
        summary["selected_graph_digest"] = graph["digest"].clone();
        summary["instances_digest"] = json!(digest);
        summary["known_features"] = inventory["known_features"].clone();
        summary["execution"] = json!("Unsupported");
        summary["runtime_features"] = Value::Null;
        summary["digest"] = json!(hash(&("adr-076/selected-source-vectors/v1", &summary))?);
        Ok((summary, instances))
    }
}

fn summarize(nodes: &BTreeMap<String, Node>, premises: BTreeMap<String, Value>) -> Result<Value> {
    let mut rows = BTreeMap::new();
    let mut union = Features::new();
    for (id, node) in nodes {
        // Each selected function is examined as a root. A path back to
        // that root requires separate recursion evidence.
        let mut reached = BTreeSet::new();
        let mut pending = vec![id];
        let mut features = Features::new();
        while let Some(pin) = pending.pop() {
            if reached.insert(pin) {
                let member = nodes.get(pin).ok_or_else(unsupported)?;
                if member.calls.contains(id) {
                    return Err(validation("recursive source dependency lacks evidence"));
                }
                features.extend(member.direct.iter().cloned());
                pending.extend(member.calls.iter());
            }
        }
        union.extend(features.iter().cloned());
        rows.insert(
            id,
            json!({"owner":node.owner,"direct_features":node.direct,
                "callees":node.calls,"reachable_implementations":reached,
                "reachable_source_features":features}),
        );
    }
    Ok(
        json!({"status":"complete","functions":rows,"source_requirements":premises,
            "reachable_source_features":union}),
    )
}
