//! Reconstruct typed source effects for selected scalar and concrete implementations.
//! Resolve source facts independently of allowlists. The separate static
//! gate also replays lowering and compiles each restricted scalar closure.
mod byte_body;
pub(crate) mod vector;
pub(crate) use byte_body::{dispatch_projection, vector_caller};
#[cfg(test)]
pub(crate) mod selected_byte_tests;
mod concrete;
pub(super) use concrete::prove_sequence_leaf;
mod file_body;
mod literal_write;
pub(crate) mod cleanup;
pub(super) mod scheduling;
use super::*;
use llmlang_spg::named_function_text::record_call::Reference;
use llmlang_spg::scheduling::{
    check_scheduling_exclusions, SchedulingBoundary, SchedulingCall, SchedulingNode,
};
use llmlang_spg::SchedulingEffectEvidence;

/// Adapt the checked direct summary to the closure walker's static registry.
/// Mutate the caller's accumulator only after successful scoped derivation.
pub(crate) fn dispatch_edges(
    original: &Package,
    selected: &llmlang_spg::hosted_vector::SelectedDispatch,
    flags: &mut BTreeSet<&'static str>,
) -> Result<byte_body::SourceCalls> {
    let (summary, edges) = dispatch_projection(original, selected, &json!(selected.function()))?;
    let names = llmlang_spg::capabilities::NAMES;
    let features = summary.direct_features.ok_or_else(|| validation("missing selected features"))?;
    let direct = features.iter().map(|name| {
        names.binary_search(&name.as_str()).map(|i| names[i])
            .map_err(|_| validation("unregistered selected feature"))
    }).collect::<Result<Vec<_>>>()?;
    flags.extend(direct);
    Ok(edges)
}

#[derive(Serialize)]
pub(crate) struct SourceEffects {
    pub features: BTreeSet<&'static str>,
    registry_digest: String,
    #[serde(skip)]
    startup: Option<native_static::Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    startup_graph: Option<String>,
    analysis_contexts: BTreeMap<String, String>,
    // The publication index retains the abstract declaration. Instance
    // evidence belongs only to this selected, fully typed invocation.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    instances: BTreeMap<String, llmlang_spg::capabilities::Summary>,
    #[serde(skip)]
    links: BTreeMap<(String, PackageCall), String>,
    feature_paths: BTreeMap<&'static str, Vec<String>>,
    // Exact identities include the owner as identical ImplHashes may
    // resolve their package calls in different import environments.
    inline_calls: BTreeMap<String, BTreeSet<String>>,
    publication_inputs: BTreeMap<String, Value>,
    scheduling_scope: &'static str,
    excluded_source_effects: Vec<&'static str>,
}

fn identity(program: &Program, id: &str) -> String {
    format!("{}@{id}", program.name)
}

fn callback_occurrence(program: &Program, consumer: &str, caller: &str) -> String {
    format!("{}:{caller}", identity(program, consumer))
}

// Check every call boundary before claiming scheduling exclusions. The
// concrete walk also supplies generated local release edges. The closed
// leaf projections admit no task, foreign, pointer or primitive operations.
fn check_inline(root: &str, edges: &BTreeMap<String, BTreeSet<String>>) -> Result<()> {
    let boundaries: BTreeMap<_, Vec<_>> = edges
        .iter()
        .map(|(id, children)| {
            (
                id.as_str(),
                children
                    .iter()
                    .map(|c| {
                        SchedulingBoundary::ordinary(
                            llmlang_spg::CallableKind::Synchronous,
                            SchedulingCall::Exact(c),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let local_evidence = SchedulingEffectEvidence::from_masks(0, 0).map_err(validation)?;
    let nodes = boundaries
        .iter()
        .map(|(&id, children)| {
            (
                id,
                SchedulingNode {
                    local_evidence,
                    boundaries: children.as_slice(),
                },
            )
        })
        .collect();
    // ADR-070's five levels, unrelated to ADR-076 textual feature names.
    if let Some(violation) =
        check_scheduling_exclusions(root, &nodes, 0b11111).map_err(validation)?
    {
        return Err(validation(format!(
            "unproved inline scheduling boundary {violation:?}"
        )));
    }
    Ok(())
}

pub(crate) fn resolve<'a>(
    server: &'a Server,
    owner: &'a Program,
    root: &str,
    target: native::Target<'_>,
) -> Result<SourceEffects> {
    resolve_in(server, owner, root, target, None)
}

// A stable direct pin may lead to a different transitive version. Resolve
// every edge, including hosted startup, against the same tentative graph.
pub(super) fn resolve_in<'a>(
    server: &'a Server,
    owner: &'a Program,
    root: &str,
    target: native::Target<'_>,
    replacement: Option<&'a Program>,
) -> Result<SourceEffects> {
    resolve_subject(server, owner, root, target, replacement, None, None)
}

fn resolve_subject<'a>(
    server: &'a Server,
    owner: &'a Program,
    root: &str,
    target: native::Target<'_>,
    replacement: Option<&'a Program>,
    concrete: Option<(&concrete::Subject, &BTreeSet<&'static str>)>,
    preview: Option<&BTreeMap<&str, &Program>>,
) -> Result<SourceEffects> {
    let mut analysis_contexts = BTreeMap::new();
    let mut instances = BTreeMap::new();
    let mut inline_calls = BTreeMap::<String, BTreeSet<String>>::new();
    let mut publication_inputs = BTreeMap::new();
    let mut links = BTreeMap::new();
    let mut direct = BTreeMap::<String, BTreeSet<&'static str>>::new();
    let mut pending = vec![(owner, root.to_owned(), false)];
    let mut active = BTreeSet::new();
    let mut visited = BTreeSet::new();
    while let Some((program, id, leaving)) = pending.pop() {
        let key = (program.name.as_str(), id.clone());
        let subject = identity(program, &id);
        if leaving {
            active.remove(&key);
            continue;
        }
        if active.contains(&key) {
            direct
                .entry(subject.clone())
                .or_default()
                .insert("lang.recursion");
        }
        if !visited.insert(key.clone()) {
            continue;
        }
        active.insert(key);
        if !publication_inputs.contains_key(&program.name) {
            publication_inputs.insert(program.name.clone(), program.publication_inputs()?);
        }
        let children = inline_calls.entry(subject.clone()).or_default();
        let features = direct.entry(subject).or_default();
        pending.push((program, id.clone(), true));
        let row = program.tables["functions"]
            .get(&id)
            .ok_or_else(|| validation(format!("missing callback helper {id}")))?;
        analysis_contexts.insert(identity(program, &id), analysis_context(program, &id, row)?);
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        if !llmlang_spg::target_matches(scope, target) {
            return Err(validation(format!(
                "incompatible callback helper {id} for {target:?}"
            )));
        }
        let package = program.package();
        let application = llmlang_spg::checked_callback::Application::from_body(&row["canonical_body"])
            .map_err(validation)?;
        // Cases on ordinary synchronous scalars introduce value-level
        // goals. Check their types on each use without treating a private
        // case as a public guarantee or granting any feature or effect.
        let cases = concrete.is_none() && application.is_none()
            && package.function_signature(row).map_err(validation)?.callable_kind()
                == llmlang_spg::CallableKind::Synchronous;
        let body = if let Some((subject, direct)) =
            concrete.filter(|_| program.name == owner.name && id == root)
        {
            features.extend(direct);
            match subject {
                concrete::Subject::ByteSearch
                | concrete::Subject::CheckedInteger
                | concrete::Subject::Record
                | concrete::Subject::Constructor
                | concrete::Subject::Word(_) => continue,
                concrete::Subject::Release => {
                    return Err(ServerError::new(
                        "UnsupportedProfile",
                        "implicit cleanup is not a callable discovery root",
                    ))
                }
                concrete::Subject::Owned { sequence, .. } => {
                    for op in sequence
                        .as_array()
                        .ok_or_else(|| validation("missing owned cleanup sequence"))?
                    {
                        let pin = op["callee_impl_hash"]
                            .as_str()
                            .ok_or_else(|| validation("missing cleanup implementation"))?;
                        children.insert(identity(owner, pin));
                        pending.push((owner, pin.to_owned(), false));
                    }
                    continue;
                }
                concrete::Subject::Forward(reference)
                | concrete::Subject::SharedForward(reference)
                | concrete::Subject::NominalPackage(reference)
                | concrete::Subject::Observer(reference) => {
                    let (provider, pin) = concrete::forward_target(
                        server, owner, root, reference, target, &mut links,
                    )?;
                    children.insert(identity(provider, &pin));
                    pending.push((provider, pin, false));
                    continue;
                }
                concrete::Subject::NominalForward(pin) => {
                    children.insert(identity(owner, pin));
                    pending.push((owner, pin.clone(), false));
                    continue;
                }
                concrete::Subject::Sum(ir) => ir.clone(),
            }
        } else if matches!(concrete, Some((concrete::Subject::NominalForward(_) | concrete::Subject::NominalPackage(_), _))) {
            let Some(concrete::Subject::Sum(ir)) = concrete::direct(&program.name, &package, row, features)? else {
                return Err(validation("missing closed nominal match provider"));
            };
            ir
        } else if let Some((concrete::Subject::Observer(reference), direct)) = concrete {
            let instance = concrete::observer_instance(
                server, owner, root, reference, program, &id, target, direct, features,
            )?;
            instances.insert(identity(program, &id), instance);
            continue;
        } else if matches!(concrete, Some((concrete::Subject::Owned { .. }, _))) {
            if !matches!(
                concrete::direct(&program.name, &package, row, features)?,
                Some(concrete::Subject::Release)
            ) {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    "missing checked local cleanup",
                ));
            }
            continue;
        } else if matches!(concrete, Some((concrete::Subject::SharedForward(_), _))) {
            if !matches!(
                concrete::direct(&program.name, &package, row, features)?,
                Some(concrete::Subject::ByteSearch)
            ) {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    "shared forwarding requires a closed checked sequence operation",
                ));
            }
            continue;
        } else if matches!(concrete, Some((concrete::Subject::Forward(_), _))) {
            if !matches!(
                concrete::direct(&program.name, &package, row, features)?,
                Some(concrete::Subject::Record)
            ) {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    "record forwarding requires a closed mutation",
                ));
            }
            continue;
        } else {
            let signature = if program.name == owner.name && id == root
                && package.function_signature(row).map_err(validation)?.callable_kind()
                    == llmlang_spg::CallableKind::Suspending
            {
                let typed = crate::scalar_source::proof_signature(&package, row).map_err(validation)?.typed;
                if native::requires_unsafe_call(&package.manifest.language_version, &typed, row)
                    || unified_source::is_foreign_row(&package, row)
                {
                    return Err(validation("unsafe stackful package tail"));
                }
                scalar_types(&typed, features)?;
                typed
            } else {
                direct_types(&package, row, &id, features)?
            };
            let provided = row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing callback helper contract"))?;
            scalar_ir(&program.tables, provided, &signature, cases)?;
            // The checked application projection proves exact forwarding. Retain
            // a separate consumer occurrence per wrapper: sharing one consumer
            // must not create a Cartesian product of unrelated target choices.
            unified_source::proof_ir(&package, row)?
        };
        intermediates(&body, features)?;
        let draft = preview.filter(|_| program.name == owner.name && application.is_none());
        let children = if let Some(app) = application {
            let consumer = program.tables["functions"]
                .get(&app.consumer.impl_hash)
                .ok_or_else(|| validation("missing scalar callback consumer"))?;
            if !llmlang_spg::target_matches(
                llmlang_spg::target_scope(consumer).map_err(validation)?,
                target,
            ) {
                return Err(validation("incompatible callback consumer scope"));
            }
            let occurrence = callback_occurrence(program, &app.consumer.impl_hash, &id);
            analysis_contexts.insert(
                occurrence.clone(),
                analysis_context(program, &app.consumer.impl_hash, consumer)?,
            );
            children.insert(occurrence.clone());
            direct
                .entry(occurrence.clone())
                .or_default()
                .insert("lang.indirect_call");
            inline_calls.entry(occurrence).or_default()
        } else {
            children
        };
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
            scalar_ir(&program.tables, &edge.required_contract_hash, &sig, cases)?;
            children.insert(identity(program, &edge.callee_impl_hash));
            pending.push((program, edge.callee_impl_hash, false));
        }
        let mut packages = BTreeSet::new();
        obligations::collect_package_calls(&body, &mut packages)?;
        for edge in packages {
            let slot = &edge.package_slot;
            let (_, provider) = server
                .active_unified(slot)?
                .ok_or_else(|| validation(format!("missing callback provider {slot}")))?;
            let provider = replacement.filter(|p| p.name == *slot).unwrap_or(provider);
            // Only an ordinary call in the candidate workspace may preview
            // a declared slot without a pin. Use the exact object selected
            // by the upgrade gate, never a new selection by package name.
            let matches = match native_pins(program)?.get(slot) {
                Some(Some(pin)) => pin == Server::unified_version_hash(provider)?,
                Some(None) => draft.and_then(|providers| providers.get(slot.as_str()))
                    .is_some_and(|chosen| std::ptr::eq(*chosen, provider)),
                None => false,
            };
            if !matches {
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
            scalar_ir(&program.tables, &edge.required_contract_hash, &sig, cases)?;
            scalar_ir(
                &provider.tables,
                provider.tables["interfaces"][&selected.interface_hash]["public_contract_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing callback public contract"))?,
                &sig,
                cases,
            )?;
            if links
                .insert((id.clone(), edge), selected.implementation_hash.to_owned())
                .is_some_and(|old| old != selected.implementation_hash)
            {
                return Err(validation("ambiguous selected scalar package call"));
            }
            children.insert(identity(provider, selected.implementation_hash));
            pending.push((provider, selected.implementation_hash.to_owned(), false));
        }
    }
    let start = identity(owner, root);
    check_inline(&start, &inline_calls)?;
    // Sorted BFS produces deterministic shortest witnesses without copying
    // all intermediate paths on a long chain.
    let mut feature_paths = BTreeMap::new();
    let mut parent = BTreeMap::from([(&start, None::<&String>)]);
    let mut queue = std::collections::VecDeque::from([&start]);
    while let Some(node) = queue.pop_front() {
        for &feature in &direct[node] {
            feature_paths.entry(feature).or_insert_with(|| {
                let mut path = Vec::new();
                let mut next = Some(node);
                while let Some(id) = next {
                    path.push(id.clone());
                    next = parent[id];
                }
                path.reverse();
                path
            });
        }
        for child in &inline_calls[node] {
            if !parent.contains_key(child) {
                parent.insert(child, Some(node));
                queue.push_back(child);
            }
        }
    }
    let mut startup = None;
    let mut startup_graph = None;
    let signature = owner
        .package()
        .function_signature(&owner.tables["functions"][root])
        .map_err(validation)?;
    // A selected manifest root may itself be an ordinary library export.
    // Only an ExitStatus entry invokes the hosted startup model.
    if signature.typed["result"] == "ExitStatus" {
        let catalog = Server::native_catalog(owner)?;
        let main = catalog
            .get(&format!("{}.main", owner.name))
            .ok_or_else(|| validation("missing selected hosted main"))?;
        if owner.selection.entry_point.as_deref() != Some(root)
            || signature.typed["parameters"] != json!([])
            || main.select(target, &owner.tables["functions"])?.1 != root
        {
            return Err(validation(
                "only_features requires exact zero-argument hosted main binding",
            ));
        }
        let members = publication::target_members_in(server, owner, target, false, replacement)?;
        let plan = members.static_plan_for(target)?;
        let graph = members.capability_graph_in(server, owner, target, false, replacement)?;
        startup_graph = Some(
            graph["digest"]
                .as_str()
                .ok_or_else(|| validation("missing selected startup graph"))?
                .to_owned(),
        );
        for (slot, parts) in &plan.0 {
            for feature in static_features(parts)? {
                feature_paths
                    .entry(feature)
                    .or_insert_with(|| vec![start.clone(), format!("static@{slot}")]);
            }
        }
        startup = Some(plan);
    }
    Ok(SourceEffects {
        startup,
        startup_graph,
        analysis_contexts,
        instances,
        registry_digest: hash(&("adr-076/v1", llmlang_spg::capabilities::NAMES))?,
        links,
        features: feature_paths.keys().copied().collect(),
        feature_paths,
        inline_calls,
        publication_inputs,
        scheduling_scope: if concrete.is_some() {
            "typed_concrete_source"
        } else if signature.callable_kind() == llmlang_spg::CallableKind::Suspending {
            "typed_stackful_tail"
        } else {
            "typed_scalar_source"
        },
        excluded_source_effects: vec![
            "kernel_entry",
            "coroutine_switch",
            "coroutine_wait",
            "thread_switch",
            "thread_block",
        ],
    })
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
        if let Some(kind @ ("i64" | "u64" | "usize")) = kind {
            concrete::scalar(&scalar_backend::contract_type(kind)?, features)?;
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
    intermediates(
        &json!([[
            "return",
            ["integer_conversion", "usize", "checked", 1, 1, ["u32", 2]]
        ]]),
        &mut features,
    )
    .unwrap();
    assert_eq!(features, BTreeSet::from(["lang.type.i64", "lang.type.u64"]));
}

#[test]
fn unresolved_inline_effects_are_not_empty() {
    let mut graph = BTreeMap::from([("root".to_owned(), BTreeSet::from(["missing".to_owned()]))]);
    let error = check_inline("root", &graph).unwrap_err();
    assert!(error.message.contains("missing") && error.message.contains("Unresolved"));
    graph.insert("missing".into(), BTreeSet::from(["root".to_owned()]));
    check_inline("root", &graph).unwrap();
}

pub(crate) fn restricted(owner: &Program, pin: &str) -> bool {
    owner.tables["contract_rules"].values().any(|row| {
        row["contract_hash"] == pin
            && matches!(row["kind"].as_str(), Some("only_features" | "scheduling_effects"))
    })
}

pub(super) fn limit<'a>(owner: &'a Program, pin: &str) -> Option<&'a Value> {
    owner.tables["contract_rules"]
        .values()
        .find(|r| r["contract_hash"] == pin && r["kind"] == "only_features")
}

// Check the emitted artifact as well as the subject compiled in isolation.
// Additional exports can introduce runtime dependencies into a shared unit.
pub(crate) fn check_runtime(program: &Program, output: &native::Output, target: native::Target<'_>, executable: bool) -> Result<()> {
    if output.requires_state_verification && !executable {
        return cleanup::artifact(program, output, target);
    }
    closed_runtime(output, executable, false)
}

fn closed_runtime(output: &native::Output, executable: bool, verified_record: bool) -> Result<()> {
    if !output.scalar_runtime_free
        || output.executable != executable
        || !output.imports.is_empty()
        || !output.native_resolutions.is_empty()
        || (output.requires_state_verification && !verified_record)
    {
        return Err(validation("only_features requires a closed scalar runtime"));
    }
    Ok(())
}

impl SourceEffects {
    pub(super) fn enforce(
        &self,
        server: &Server,
        program: &Program,
        root: &str,
        target: native::Target<'_>,
        owner: &Program,
        pin: &str,
    ) -> Result<Option<String>> {
        self.enforce_in(server, program, root, target, owner, pin, None)
    }

    fn enforce_in(
        &self,
        server: &Server,
        program: &Program,
        root: &str,
        target: native::Target<'_>,
        owner: &Program,
        pin: &str,
        replacement: Option<&Program>,
    ) -> Result<Option<String>> {
        if !restricted(owner, pin) {
            return Ok(None);
        }
        scheduling::enforce(self, server, program, root, target, owner, pin, replacement)?;
        if let Some(rule) = limit(owner, pin) {
            let names: Vec<String> =
                serde_json::from_value(rule["allowed_features"].clone()).map_err(validation)?;
            llmlang_spg::capabilities::validate(&names).map_err(validation)?;
            for (feature, path) in &self.feature_paths {
                if !names.iter().any(|n| n == feature) {
                    let error = validation(format!(
                        "only_features {pin} excludes {feature} for {target:?} via {}",
                        path.join(" -> ")
                    ));
                    return Err(self.exclusion(server, program, target, replacement, path, error));
                }
            }
        }
        self.compile_context(server, program, root, target, owner, pin, replacement, None)
            .map(Some)
    }

    // Only a selected package edge on the failing witness can explain a
    // dependency change. Local features and unrelated imports carry no site.
    fn exclusion(
        &self, server: &Server, program: &Program, target: native::Target<'_>,
        replacement: Option<&Program>, path: &[String], error: ServerError,
    ) -> ServerError {
        let Ok(deps) = self.selected_dependencies(server, program, replacement) else {
            return error;
        };
        for ((caller, call), child) in &self.links {
            let Some(row) = program.tables["functions"].get(caller) else { continue };
            let Some(&provider) = deps.values().find(|p| p.name == call.package_slot) else { continue };
            let from = match llmlang_spg::checked_callback::Application::from_body(&row["canonical_body"]) {
                Ok(Some(app)) => callback_occurrence(program, &app.consumer.impl_hash, caller),
                Ok(None) => identity(program, caller),
                Err(_) => continue,
            };
            let to = identity(provider, child);
            if !path.windows(2).any(|edge| edge[0] == from && edge[1] == to) {
                continue;
            }
            if let Ok(binding) = publication::select_package_binding(
                provider, call, &call.qualified_interface, target,
            ) {
                if binding.implementation_hash == child {
                    return rejected_effect(server, program, caller, target, call, provider, &binding, error);
                }
            }
        }
        error
    }

    pub(super) fn selected_dependencies<'a>(
        &self,
        server: &'a Server,
        program: &Program,
        replacement: Option<&'a Program>,
    ) -> Result<BTreeMap<String, &'a Program>> {
        let mut deps = BTreeMap::new();
        for (name, inputs) in &self.publication_inputs {
            if name == &program.name {
                continue;
            }
            let (snapshot, p) = server
                .active_unified(name)?
                .ok_or_else(|| validation("missing selected feature provider"))?;
            let p = replacement.filter(|candidate| candidate.name == *name).unwrap_or(p);
            if &p.publication_inputs()? != inputs {
                return Err(validation("changed selected feature provider"));
            }
            deps.insert(snapshot.to_owned(), p);
        }
        Ok(deps)
    }

    fn compile_context(
        &self,
        server: &Server,
        program: &Program,
        root: &str,
        target: native::Target<'_>,
        owner: &Program,
        pin: &str,
        replacement: Option<&Program>,
        selected: Option<(&concrete::Subject, &publication::ClosureMembers)>,
    ) -> Result<String> {
        let executable = self.startup.is_some();
        if !executable && program.selection.entry_point.as_deref() == Some(root) {
            return Err(ServerError::new(
                "UnsupportedProfile",
                "only_features entry requires the checked hosted startup model",
            ));
        }
        let owned = matches!(selected, Some((concrete::Subject::Owned { .. }, _)));
        let integral = matches!(selected, Some((concrete::Subject::CheckedInteger, _)));
        let bound = scheduling::bound(owner, pin)?;
        // The resolved application supplies the closed callback edges even
        // when only_features is the sole restriction on the wrapper.
        let callback = self.features.contains("lang.indirect_call");
        let mut profile = native_profile(target, &self.features, executable, owned, integral, callback)?;
        if let Some(bound) = bound {
            // Bind the checker revision and normalized premise to the
            // existing selected-closure receipt. Never cache a verdict.
            let checker = if self.scheduling_scope == "typed_scalar_computation" {
                "adr-070/closed-poll/v2"
            } else if self.scheduling_scope == "typed_stackful_tail" {
                "adr-070/stackful-tail/v1"
            } else if callback {
                "adr-070/checked-application/v1"
            } else {
                "adr-070/closed-scalar/v1"
            };
            profile["scheduling_effects"] = json!({
                "checker": checker,
                "allowed_mask": bound.allowed_mask(),
            });
        }
        let deps = self.selected_dependencies(server, program, replacement)?;
        let package = server.combine_selected(program, &deps)?;
        let mut bindings = server.selected_catalogs(program, &deps)?;
        bindings.package_links = self.links.clone();
        if let Some((concrete::Subject::Forward(_) | concrete::Subject::SharedForward(_)
            | concrete::Subject::NominalPackage(_) | concrete::Subject::Observer(_), members)) = selected
        {
            bindings.dependent_bindings = members.dependent_bindings.clone();
        }
        if callback {
            // A library wrapper can target a platform outside the entry point's scope.
            let members = publication::lifecycle_members(server, program, target, replacement)?;
            bindings.dependent_bindings = members.dependent_bindings;
            bindings.callbacks = members.callbacks;
        }
        bindings.foreign = Some(BTreeMap::new());
        let owners = Server::selected_owners(program, &package, &deps)?;
        let export = if let Some(plan) = &self.startup {
            bindings.statics = plan.clone();
            format!("{}.main", program.name)
        } else {
            format!("{}.feature_subject", program.name)
        };
        let exports = BTreeMap::from([(export, root.to_owned())]);
        let output = native::lower(
            &program.name,
            &package,
            &exports,
            &bindings,
            &owners,
            target,
            None,
            Some(&server.root),
            #[cfg(test)]
            None,
        )?;
        let state = matches!(
            selected,
            Some((
                concrete::Subject::Record
                    | concrete::Subject::Owned { .. }
                    | concrete::Subject::Constructor
                    | concrete::Subject::Forward(_),
                _
            ))
        );
        closed_runtime(&output, executable, state)?;
        if state {
            concrete::verify_layouts(&package, &output, target)?;
        }
        if let Some((concrete::Subject::Word(receipt), _)) = selected {
            if output.words.len() != 1 || output.words.get(root) != Some(receipt) {
                return Err(validation("emitted word evidence differs from proof"));
            }
        }
        if let Some((concrete::Subject::NominalForward(_) | concrete::Subject::NominalPackage(_), _)) = selected {
            let row = &package.tables["functions"][root];
            let expected = crate::structural_result::nominal::select(&package, row, &bindings)?;
            if output.calls.get(root) != Some(&expected.into_iter().collect()) {
                return Err(validation("emitted nominal call differs from proof"));
            }
        }
        if let Some((concrete::Subject::SharedForward(_) | concrete::Subject::Observer(_), _)) = selected {
            let row = &package.tables["functions"][root];
            let expected = if sum_call::covers(row) {
                if record_call::external(row)?.is_some() {
                    record_call::lower(&package, row, &bindings, target)?.call
                } else {
                    concrete::local_observer(program, &package, row, target)?
                }
            } else {
                crate::shared_forward::select(&package, row, &bindings, target)?
            };
            if !output.calls.get(&expected.callee_impl_hash).is_some_and(BTreeSet::is_empty)
                || output.calls.get(root) != Some(&BTreeSet::from([expected]))
            {
                return Err(validation("emitted call or selected leaf differs from proof"));
            }
        }
        if let Some((concrete::Subject::Forward(_), _)) = selected {
            let row = &package.tables["functions"][root];
            let expected = if record_call::external(row)?.is_some() {
                vec![record_call::lower(&package, row, &bindings, target)?.call]
            } else {
                record_call::checked(&package, row)?
                    .select(&package, &Server::native_catalog(program)?, target)?
            };
            if output.calls.get(root) != Some(&expected.into_iter().collect()) {
                return Err(validation("emitted record call differs from proof"));
            }
        }
        let mut expected = BTreeMap::new();
        for (parent, children) in &self.inline_calls {
            let id = parent.rsplit_once('@').unwrap().1;
            // Source occurrences separate each invocation of a shared
            // consumer. Lowering passes the target at the wrapper, and
            // emits one forwarding consumer with no direct call edges.
            if callback && id.contains(':') {
                continue;
            }
            let mut calls = BTreeSet::new();
            for child in children {
                let key = child.rsplit_once('@').unwrap().1;
                if let Some((consumer, wrapper)) = key.split_once(':') {
                    if !callback || wrapper != id {
                        return Err(validation("unexpected callback occurrence"));
                    }
                    calls.insert(consumer);
                    expected.entry(consumer).or_insert_with(BTreeSet::new);
                    calls.extend(self.inline_calls[child].iter().map(|c| c.rsplit_once('@').unwrap().1));
                } else {
                    calls.insert(key);
                }
            }
            if expected.insert(id, calls).is_some() {
                return Err(validation("ambiguous feature subject ownership"));
            }
        }
        if let Some((concrete::Subject::Owned { sequence, .. }, _)) = selected {
            // Drop calls are generated from the selected layout. They are
            // accounted for in scheduling but absent from explicit call IR.
            let mut emitted = BTreeMap::new();
            for op in sequence
                .as_array()
                .ok_or_else(|| validation("missing cleanup plan"))?
            {
                let record = op["struct_impl_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing cleanup record"))?;
                let pin = op["callee_impl_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing cleanup pin"))?;
                if emitted
                    .insert(record.to_owned(), pin.to_owned())
                    .is_some_and(|prev| prev != pin)
                {
                    return Err(validation("ambiguous cleanup implementation"));
                }
            }
            if output.record_cleanups != emitted
                || output.calls.len() != expected.len()
                || emitted.values().any(|pin| !output.calls.contains_key(pin))
            {
                return Err(validation(
                    "emitted cleanup providers differ from selected proof",
                ));
            }
            expected
                .get_mut(root)
                .ok_or_else(|| validation("missing owned root"))?
                .clear();
        }
        for (id, edges) in &output.calls {
            let actual = edges
                .iter()
                .map(|edge| edge.callee_impl_hash.as_str())
                .collect::<BTreeSet<_>>();
            if expected.remove(id.as_str()) != Some(actual) {
                return Err(validation("only_features lowering changed selected calls"));
            }
        }
        if (state && !expected.is_empty()) || expected.values().any(|calls| !calls.is_empty()) {
            return Err(validation("only_features lowering omitted selected calls"));
        }
        // Use the same compiler and target flags as build_package. Neither a
        // successful source proof nor a registry entry proves availability.
        let dir = tempfile::tempdir()?;
        let artifact = dir.path().join(if executable {
            "subject"
        } else {
            "subject.rlib"
        });
        if native::compile(&output, &artifact, target, false, false, Some(&server.root))?.is_some()
            || !artifact.is_file()
        {
            return Err(validation(
                "only_features requires standalone scalar compilation",
            ));
        }
        // The startup plan covers package statics, not Rust/GNU startup
        // or shutdown. ELF identity cannot discharge an effect obligation.
        if executable {
            let link = unified_native::inventory::hosted::digest(&artifact, target, false)?;
            return Err(ServerError::new("UnsupportedProfile", format!(
                "only_features {root} -> hosted startup/shutdown -> GNU runtime lacks checked helper effects (link {link})"
            )));
        }
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let compiler = std::process::Command::new(rustc).arg("-vV").output()?;
        if !compiler.status.success() || compiler.stdout.is_empty() {
            return Err(validation("missing only_features compiler identity"));
        }
        hash(&(
            if self.scheduling_scope == "typed_concrete_source" {
                "adr-076/native-concrete/v1"
            } else {
                "adr-076/native-scalar/v3"
            },
            profile,
            &owner.name,
            owner.publication_inputs()?,
            pin,
            &program.name,
            root,
            self,
            self.links.iter().collect::<Vec<_>>(),
            &program.manifest.language_version,
            &program.manifest.language_component_registry_digest,
            hash(&output.source)?,
            compiler.stdout,
        ))
    }
}

// Check each contract at its own executable boundary. In particular a
// local call's required contract restricts its callee, not its siblings.
pub(crate) fn check_limits(
    server: &Server,
    owner: &Program,
    build: Option<(native::Target<'_>, &publication::ClosureMembers)>,
) -> Result<BTreeSet<String>> {
    check_limits_in(server, owner, build, None, None)
}

pub(super) fn check_limits_in(
    server: &Server,
    owner: &Program,
    build: Option<(native::Target<'_>, &publication::ClosureMembers)>,
    replacement: Option<&Program>,
    preview: Option<&BTreeMap<&str, &Program>>,
) -> Result<BTreeSet<String>> {
    let mut contexts = BTreeSet::new();
    if !owner.tables["contract_rules"]
        .values()
        .any(|r| matches!(r["kind"].as_str(), Some("only_features" | "scheduling_effects")))
    {
        return Ok(contexts);
    }
    let targets = caller_targets(owner)?;
    let mut view = owner.package();
    publication::prune_external_verification(&mut view);
    let graph =
        llmlang_spg::Graph::from_named_package(&view, Some(&owner.name)).map_err(validation)?;
    let mut jobs = BTreeSet::new();
    for caller in graph.objects().filter(|n| n.object().table == "functions") {
        let id = &caller.object().storage_key;
        if build.is_some_and(|(_, members)| !members.selects_function(&owner.name, id)) {
            continue;
        }
        let row = &owner.tables["functions"][id];
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        let application = llmlang_spg::checked_callback::Application::from_body(&row["canonical_body"])
            .map_err(validation)?;
        let source_targets = [scope];
        let candidates = if llmlang_spg::source_member(scope.0, scope.1) {
            &source_targets[..]
        } else {
            llmlang_spg::BUILD_TARGETS
        };
        for &target in candidates {
            if build.is_some_and(|(t, _)| t != target)
                || !llmlang_spg::target_matches(scope, target)
                || targets.get(id).is_some_and(|ts| !ts.contains(&target))
            {
                continue;
            }
            jobs.insert((
                id.as_str(),
                target,
                row["provided_contract_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing feature subject contract"))?,
            ));
            // A callable type can require a bound even when the wrapper
            // itself is unbounded. Check the target at that exact premise.
            if let Some(llmlang_spg::checked_callback::Target::DirectCall(edge)) =
                application.as_ref().map(|a| &a.target)
            {
                if scheduling::bound(owner, &edge.required_contract_hash)?.is_some() {
                    let child = owner.tables["functions"].get_key_value(&edge.impl_hash)
                        .ok_or_else(|| validation("missing local callback target"))?;
                    let contract = owner.tables["contracts"].get_key_value(&edge.required_contract_hash)
                        .ok_or_else(|| validation("missing local callback requirement"))?;
                    jobs.insert((child.0.as_str(), target, contract.0.as_str()));
                }
            }
            for (callee, contract) in caller.call_references() {
                jobs.insert((
                    callee.object().storage_key.as_str(),
                    target,
                    contract.object().storage_key.as_str(),
                ));
            }
        }
    }
    let catalog = Server::native_catalog(owner)?;
    for binding in catalog.values() {
        for &target in llmlang_spg::BUILD_TARGETS {
            if build.is_some_and(|(t, _)| t != target) {
                continue;
            }
            match binding.select(target, &owner.tables["functions"]) {
                Ok((_, id)) => {
                    if build.is_none_or(|(_, m)| {
                        m.selects_binding(&owner.name, &binding.pin.interface_hash, id)
                    }) {
                        jobs.insert((id, target, &binding.pin.required_contract_hash));
                    }
                }
                Err(e) if e.code == "MissingImplementation" => {}
                Err(e) => return Err(e),
            }
        }
    }
    for (root, target, pin) in jobs {
        if restricted(owner, pin) {
            if cleanup::covers(&owner.tables["functions"][root]) {
                contexts.insert(cleanup::check(server, owner, root, target, pin)?);
                continue;
            }
            match view.function_signature(&owner.tables["functions"][root]).map_err(validation)?.callable_kind() {
                llmlang_spg::CallableKind::Async => {
                    contexts.insert(scheduling::computation(server, owner, root, target, pin, &graph, replacement)?);
                    continue;
                }
                llmlang_spg::CallableKind::Suspending => {
                    if scheduling::bound(owner, pin)?.is_none() {
                        return Err(validation(format!("missing stackful caller scheduling bound at {root}")));
                    }
                }
                llmlang_spg::CallableKind::Synchronous => {}
            }
            contexts.extend(
                resolve_subject(server, owner, root, target, replacement, None, preview)?.enforce_in(
                    server,
                    owner,
                    root,
                    target,
                    owner,
                    pin,
                    replacement,
                )?,
            );
        }
    }
    if let Some((target, members)) = build {
        for (name, _, call, id) in &members.requirements {
            if name != &owner.name || !restricted(owner, &call.required_contract_hash) {
                continue;
            }
            let (_, provider) = server
                .active_unified(&call.package_slot)?
                .ok_or_else(|| validation("missing only_features build provider"))?;
            let provider = replacement
                .filter(|p| p.name == provider.name)
                .unwrap_or(provider);
            let selected = publication::select_package_binding(
                provider,
                call,
                &call.qualified_interface,
                target,
            )?;
            scheduling::check_public(owner, call, provider, &selected.pin.required_contract_hash)?;
            if selected.implementation_hash != id {
                return Err(validation("only_features build binding changed"));
            }
            contexts.extend(
                resolve_in(server, provider, id, target, replacement)?.enforce_in(
                    server,
                    provider,
                    id,
                    target,
                    owner,
                    &call.required_contract_hash,
                    replacement,
                )?,
            );
        }
    }
    Ok(contexts)
}

fn direct_types(
    package: &Package,
    row: &Value,
    id: &str,
    features: &mut BTreeSet<&'static str>,
) -> Result<Value> {
    let typed = package.function_signature(row).map_err(validation)?;
    if typed.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || native::requires_unsafe_call(&package.manifest.language_version, &typed.typed, row)
        || !unified_source::is_unified_row(package, row)
        || unified_source::is_foreign_row(package, row)
    {
        return Err(validation(format!(
            "unsupported callback helper effect or ABI {id}"
        )));
    }
    let signature = crate::scalar_source::scalar_body_signature(typed)
        .map_err(validation)?
        .typed;
    scalar_types(&signature, features)?;
    Ok(signature)
}

fn scalar_types(signature: &Value, features: &mut BTreeSet<&'static str>) -> Result<()> {
    let (params, result) = scalar_backend::signature(signature)?;
    for kind in params.iter().map(|(_, ty)| *ty).chain([result]) {
        concrete::scalar(&scalar_backend::contract_type(kind)?, features)?;
    }
    Ok(())
}

/// A scoped adapter consumes the retained register prototype as well as
/// its own declared types. Reconstruct all adaptations, including addresses
/// and their loan roles. This direct summary grants no primitive access and
/// cannot substitute for the selected provider or transfer proof.
fn scoped_types(
    package: &Package,
    row: &Value,
    call: &dependent_syscall::Call,
    features: &mut BTreeSet<&'static str>,
) -> Result<()> {
    use llmlang_spg::canonical_ast::BodyType;

    let signature = package.function_signature(row).map_err(validation)?;
    let body = call.ordinary_body(&signature)?;
    if !unified_source::is_unified_row(package, row)
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || json!(body) != row["canonical_body"]
    {
        return Err(validation("unsupported scoped ABI body or target"));
    }
    changes::exact_package_requirement_admission(package)(&call.requirement).map_err(validation)?;
    let interface = &package.tables["interfaces"][&call.requirement.required_interface_hash];
    let registers = package.function_signature(interface)
        .and_then(|signature| signature.into_unified_scalar())
        .map_err(validation)?.typed;
    let (parameters, result) = scalar_backend::signature(&registers)?;
    if parameters.len() != call.arguments.len()
        || parameters.iter().any(|(_, ty)| *ty != "usize")
        || result != "i64"
        || body.body.result.unified_annotation().map_err(validation)? != scalar_backend::contract_type(result)?
    {
        return Err(validation("incompatible scoped ABI register prototype"));
    }
    scalar_types(&registers, features)?;
    for ty in &body.body.parameters {
        match ty {
            BodyType::Scalar(_) => concrete::scalar(&ty.unified_annotation().map_err(validation)?, features)?,
            BodyType::DependentBytes { .. } | BodyType::ScopedCString | BodyType::ScopedStatOutput => (),
            _ => return Err(validation("unsupported scoped ABI parameter")),
        }
    }
    Ok(())
}

// Reconstructible projection in the workspace revision receipt. A draft
// outside the classified fragment has no feature set, even an empty one.
// Admission always recomputes from the selected canonical program.
pub(crate) fn projection(
    owner: &Program,
    ids: &[String],
) -> Result<Vec<llmlang_spg::capabilities::Summary>> {
    if ids.is_empty() || !owner.unified {
        return Ok(vec![]);
    }
    let package = owner.package();
    let mut rows = Vec::new();
    for id in ids.iter().collect::<BTreeSet<_>>() {
        let Some(row) = package.tables["functions"].get(id) else {
            continue;
        };
        if vector::source_declaration(owner, id, row) {
            rows.push(vector::summary(owner, id, row)?);
            continue;
        }
        let context = analysis_context(owner, id, row)?;
        let mut features = BTreeSet::new();
        let analysis = (|| -> Result<()> {
            use llmlang_spg::checked_callback as checked;
            if let Some(call) = dependent_syscall::scoped_call(&row["canonical_body"])? {
                return scoped_types(&package, row, &call, &mut features);
            }
            if checked::invokes_callback(&row["canonical_body"]) {
                let signature = package.function_signature(row).map_err(validation)?.typed;
                if checked::requirement(&signature["parameters"][1]["type"])
                    .map_err(validation)?
                    .is_none()
                    || checked::consumer_body(&signature).map_err(validation)?
                        != row["canonical_body"]
                {
                    return Err(validation("unclassified callback consumer"));
                }
                features.insert("lang.indirect_call");
                for ty in [&signature["parameters"][0]["type"], &signature["result"]] {
                    concrete::scalar(ty.as_str().ok_or_else(|| validation("unsupported callback type"))?, &mut features)?;
                }
                return Ok(());
            }
            if concrete::direct(&owner.name, &package, row, &mut features)?.is_some() {
                return Ok(());
            }
            if literal_write::covers(row) {
                return literal_write::direct(owner, &package, id, row, &mut features);
            }
            if file_body::covers(row) {
                return file_body::direct(&package, id, row, &mut features);
            }
            if byte_body::covers(row) {
                return byte_body::direct(&package, row, &mut features);
            }
            direct_types(&package, row, id, &mut features)?;
            let ir = unified_source::proof_ir(&package, row)?;
            intermediates(&ir, &mut features)?;
            Ok(())
        })();
        let (status, direct, diagnostics) = match analysis {
            Ok(()) => (
                "complete",
                Some(features.into_iter().map(String::from).collect()),
                vec![],
            ),
            Err(e) => (
                "incomplete",
                None,
                vec![format!("{}: {}", e.code, e.message)],
            ),
        };
        rows.push(llmlang_spg::capabilities::Summary {
            impl_hash: id.clone(),
            analysis_context_digest: context,
            status: status.into(),
            direct_features: direct,
            diagnostics,
        });
    }
    Ok(rows)
}

// Only the existing native lowering can supply this evidence. No
// registered userspace profile has approved raw hardware grants. Never infer
// one from a machine family, a contract allowlist or a caller's receipt.
pub(crate) fn scalar_profile(
    target: native::Target<'_>,
    features: &BTreeSet<&str>,
) -> Result<Value> {
    native_profile(target, features, false, false, false, false)
}

fn native_profile(
    target: native::Target<'_>,
    features: &BTreeSet<&str>,
    hosted: bool,
    owned: bool,
    integral: bool,
    closed_callback: bool,
) -> Result<Value> {
    let names = features.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    llmlang_spg::capabilities::validate(&names).map_err(validation)?;
    if let Some(feature) = features.iter().find(|f| f.starts_with("hw.")) {
        return Err(ServerError::new(
            "UnsupportedProfile",
            format!("{feature} requires an approved hardware grant on {target:?}"),
        ));
    }
    let unavailable = || {
        ServerError::new(
            "UnsupportedProfile",
            format!("only_features has no admitted runtime on {target:?} for {names:?}"),
        )
    };
    let (triple, cpu) = match target {
        native::LINUX_X86_64
            if cfg!(all(
                target_arch = "x86_64",
                target_os = "linux",
                target_env = "gnu"
            )) =>
        {
            ("x86_64-unknown-linux-gnu", Some("x86-64"))
        }
        native::MACOS_AARCH64 if cfg!(all(target_arch = "aarch64", target_os = "macos")) => {
            ("aarch64-apple-darwin", None)
        }
        _ => return Err(unavailable()),
    };
    let mut available = vec!["lang.type.i64", "lang.type.u64"];
    if closed_callback {
        if target != native::LINUX_X86_64 || hosted || owned || integral {
            return Err(unavailable());
        }
        available.insert(0, "lang.indirect_call");
    }
    if integral {
        if target != native::LINUX_X86_64 || hosted || owned {
            return Err(unavailable());
        }
        available.insert(0, "lang.type.f80");
    }
    if owned {
        if target != native::LINUX_X86_64 || hosted {
            return Err(unavailable());
        }
        available.insert(0, "lang.cleanup");
    }
    if hosted {
        if target != native::LINUX_X86_64 {
            return Err(unavailable());
        }
        available.insert(0, "lang.static.package");
    }
    if features.iter().any(|name| !available.contains(name)) {
        return Err(unavailable());
    }
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut probe = std::process::Command::new(rustc);
    probe.args(["--target", triple, "--print", "cfg"]);
    if let Some(cpu) = cpu {
        probe.args(["-C", &format!("target-cpu={cpu}")]);
    }
    let response = probe.output()?;
    let cfg = std::str::from_utf8(&response.stdout)
        .map_err(validation)?
        .lines()
        .collect::<BTreeSet<_>>();
    if !response.status.success() || !matches_cfg(&cfg, target) {
        return Err(unavailable());
    }
    Ok(
        json!({"target":target,"triple":triple,"cpu":cpu,"configuration_digest":hash(&cfg)?,
        "available_features":available,"required_features":names,"hardware_grants":[],"runtime":if hosted {"hosted_main"}else{"scalar_library"}}),
    )
}

fn matches_cfg(cfg: &BTreeSet<&str>, target: native::Target<'_>) -> bool {
    let exact = |key: &str, value: &str| {
        cfg.iter().filter_map(|line| line.strip_prefix(key))
            .eq([format!("{value:?}")])
    };
    exact("target_pointer_width=", "64")
        && exact("target_endian=", "little")
        && exact("target_arch=", target.0)
        && exact("target_os=", target.1)
        && (target != native::LINUX_X86_64 || exact("target_env=", "gnu"))
}

#[test]
fn hosted_helper_target_pins() {
    let cfg = BTreeSet::from([r#"target_pointer_width="64""#, r#"target_endian="little""#,
        r#"target_arch="x86_64""#, r#"target_os="linux""#, r#"target_env="gnu""#]);
    assert!(matches_cfg(&cfg, native::LINUX_X86_64));
    assert!(!matches_cfg(&cfg, native::LINUX_I686));
    for wrong in [r#"target_pointer_width="32""#, r#"target_arch="aarch64""#,
        r#"target_os="other""#, r#"target_env="musl""#, r#"target_endian="big""#] {
        let mut mixed = cfg.clone();
        mixed.insert(wrong);
        assert!(!matches_cfg(&mixed, native::LINUX_X86_64));
    }
    assert!(native_profile(native::LINUX_I686, &BTreeSet::new(), true, false, false, false).is_err());
}

#[test]
fn function_features_availability_is_separate_from_grants() {
    for flag in ["hw.port_io", "hw.mmio", "hw.interrupts"] {
        let error = scalar_profile(native::LINUX_X86_64, &BTreeSet::from([flag])).unwrap_err();
        assert!(error.message.contains("approved hardware grant"));
    }
    assert!(scalar_profile(native::LINUX_X86_64, &BTreeSet::from(["lang.recursion"])).is_err());
    assert!(scalar_profile(native::LINUX_X86_64, &BTreeSet::from(["lang.type.I64"])).is_err());
}

fn analysis_context(owner: &Program, id: &str, row: &Value) -> Result<String> {
    hash(&(
        if let Some(context) = concrete::leaf_context(row) {
            context
        } else if literal_write::covers(row) {
            "adr-076/direct-literal-write/v1"
        } else if file_body::covers(row) {
            "adr-076/direct-file-body/v1"
        } else if byte_body::covers(row) {
            byte_body::context(row)
        } else if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::nominal::KIND {
            "adr-076/direct-nominal/v2"
        } else if record_call::covers(row)
            || row["named_text"]["record_constructor_type_hash"].is_string()
            || llmlang_spg::target_word::uses_words(&row["canonical_body"])
        {
            "adr-076/direct-layout/v2"
        } else if row["canonical_body"]["body"]["kind"]
            == llmlang_spg::named_function_text::record_mutation::KIND
            || row["canonical_body"]["body"]["parameters"]
                .as_array()
                .is_some_and(|params| {
                    params
                        .iter()
                        .filter_map(Value::as_str)
                        .any(|s| llmlang_spg::named_function_text::parametric_sum::scalar_sum(s).is_some())
                })
        {
            "adr-076/direct-concrete/v2"
        } else {
            "adr-076/direct-scalar/v4"
        },
        env!("CARGO_PKG_VERSION"),
        &owner.manifest.language_version,
        &owner.manifest.language_component_registry_digest,
        llmlang_spg::capabilities::NAMES,
        id,
        &row["function_signature_hash"],
        &row["provided_contract_hash"],
    ))
}

pub(crate) fn static_features(
    parts: &[llmlang_spg::structure_layout::StaticPart],
) -> Result<BTreeSet<&'static str>> {
    use llmlang_spg::structure_layout::StaticPart;
    let mut features = BTreeSet::from(["lang.static.package"]);
    for part in parts {
        if let StaticPart::Scalar { kind, .. } = part {
            match kind.as_str() {
                "I64" => {
                    features.insert("lang.type.i64");
                }
                "U64" => {
                    features.insert("lang.type.u64");
                }
                "Bool" | "I8" | "U8" | "I16" | "U16" | "I32" | "U32" => {}
                _ => return Err(validation(format!("unmapped startup scalar {kind}"))),
            }
        }
    }
    Ok(features)
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Eligibility {
    required_features: BTreeSet<&'static str>,
    capability_graph_digest: String,
    verification_context_hash: String,
}

/// Discovery uses the same exact root, selected package links, static
/// contracts, body verification and native compilation as admission. It
/// cannot certify unbounded callbacks or use a private function as an API.
pub(crate) fn eligible(
    server: &Server,
    owner: &Program,
    root: &str,
    pin: &native::InterfacePin,
    target: native::Target<'_>,
    filter: Option<&[String]>,
    published: bool,
) -> Result<Option<Eligibility>> {
    if !owner.unified || owner.selection.entry_point.as_deref() == Some(root) {
        return Ok(None);
    }
    let catalog = Server::native_catalog(owner)?;
    let binding = catalog
        .get(&pin.name)
        .ok_or_else(|| validation("missing eligible binding"))?;
    let (scope, selected) = binding.select(target, &owner.tables["functions"])?;
    if selected != root
        || binding.pin.interface_hash != pin.interface_hash
        || binding.pin.required_contract_hash != pin.required_contract_hash
        || pin.version_hash != Server::unified_version_hash(owner)?
    {
        return Err(validation("changed eligible root binding"));
    }
    let index = publication::owner_features(server, owner)?;
    if published {
        index
            .check_stored(&server.package_path(owner)?)
            .map_err(validation)?;
    }
    let row = &owner.tables["functions"][root];
    let context = analysis_context(owner, root, row)?;
    let summary = index
        .rows()
        .get(&format!("{root}:{context}"))
        .ok_or_else(|| validation("missing provider feature context"))?;
    // A direct summary alone supplies no verifier or lowering eligibility.
    if literal_write::covers(row)
        || file_body::covers(row)
        || (byte_body::covers(row) && concrete::leaf_context(row).is_none())
        || summary.direct_features.is_none()
        || llmlang_spg::checked_callback::invokes_callback(&row["canonical_body"])
    {
        return Ok(None);
    }
    let members =
        publication::verification_members(server, owner, target, &BTreeSet::from([root]))?;
    let dependencies = server.selected_providers(&members)?;
    for provider in dependencies.values().filter(|p| p.unified) {
        publication::owner_features(server, provider)?
            .check_stored(&server.package_path(provider)?)
            .map_err(validation)?;
    }
    let graph = members.capability_graph(server, owner, target, false)?;
    let capability_graph_digest = graph["digest"]
        .as_str()
        .ok_or_else(|| validation("missing selected graph digest"))?
        .to_owned();
    let mut direct = BTreeSet::new();
    let subject = concrete::direct(&owner.name, &owner.package(), row, &mut direct)?;
    if subject.is_some() {
        if published {
            server.check_live_snapshot(owner)?;
        }
        for provider in dependencies.values() {
            server.check_live_snapshot(provider)?;
        }
    }
    let owned = matches!(subject, Some(concrete::Subject::Owned { .. }));
    if owned
        && (!dependencies.is_empty()
            || !members.static_plan()?.0.is_empty()
            || !members.has_lifecycle())
    {
        return Ok(None);
    }
    if subject.is_some()
        && (target != native::LINUX_X86_64
            || (members.has_lifecycle() && !owned)
            || !members.foreign.is_empty()
            || dependencies.values().any(|p| !p.unified))
    {
        return Ok(None);
    }
    let facts = resolve_subject(
        server,
        owner,
        root,
        target,
        None,
        subject.as_ref().map(|s| (s, &direct)),
        None,
    )?;
    if subject.is_some()
        && (facts.links != members.links
            || !concrete::complete(owner, &dependencies, &graph, &facts)?)
    {
        return Ok(None);
    }
    // A selected package can add entry-independent storage, cleanup or
    // suspension obligations outside the scalar expression traversal.
    let inventory: BTreeSet<String> =
        serde_json::from_value(graph["inventory"]["known_features"].clone()).map_err(validation)?;
    if inventory
        .iter()
        .any(|name| !facts.features.contains(name.as_str()))
    {
        return Ok(None);
    }
    if filter.is_some_and(|allowed| {
        facts
            .features
            .iter()
            .any(|f| !allowed.iter().any(|a| a == f))
    }) {
        return Ok(None);
    }
    if let Some(rule) = limit(owner, &pin.required_contract_hash) {
        let bound: Vec<String> =
            serde_json::from_value(rule["allowed_features"].clone()).map_err(validation)?;
        if facts.features.iter().any(|f| !bound.iter().any(|a| a == f)) {
            return Ok(None);
        }
    }
    let integral = matches!(subject, Some(concrete::Subject::CheckedInteger));
    if let Err(error) = native_profile(target, &facts.features, false, owned, integral, false) {
        if error.code == "UnsupportedProfile" {
            return Ok(None);
        }
        return Err(error);
    }
    if matches!(subject, Some(concrete::Subject::Forward(_) | concrete::Subject::SharedForward(_)
        | concrete::Subject::NominalPackage(_) | concrete::Subject::Observer(_)))
        && (members.requirements.len() != facts.links.len()
            || members
                .requirements
                .iter()
                .any(|(caller, id, call, implementation)| {
                    caller != &owner.name
                        || id.as_deref() != Some(root)
                        || facts.links.get(&(root.to_owned(), call.clone())) != Some(implementation)
                }))
    {
        return Ok(None);
    }
    let mut checks = BTreeSet::new();
    let mut proofs = Vec::new();
    let observer = matches!(subject, Some(concrete::Subject::Observer(_)));
    if let Some(concrete::Subject::Observer(Reference::Direct(call))) = &subject {
        // Local calls have no import requirement in build_refinements.
        proofs.push(super::prove_provider_in(
            server, owner, &call.impl_hash, &call.required_contract_hash, &dependencies,
        )?);
    } else if observer {
        // Reuse the build gate for ordered type arguments, owner-specific
        // obligations, public implication and selected provider conformance.
        let selected = super::build_refinements(
            server, owner, &dependencies, target, &members, &graph["digest"],
        )?;
        if selected.contexts.len() != 1 {
            return Ok(None);
        }
        checks.extend(selected.contexts);
    }
    for candidate in std::iter::once(owner).chain(dependencies.values().copied()) {
        checks.extend(check_limits(server, candidate, Some((target, &members)))?);
        // The forward proofs below check their exact edges and replay
        // the selected operations. Scalar implication cannot model loans.
        if observer || matches!(subject, Some(concrete::Subject::Forward(_) | concrete::Subject::SharedForward(_))) {
            continue;
        }
        for (caller, caller_id, call, implementation) in &members.requirements {
            if caller != &candidate.name {
                continue;
            }
            let (_, provider) = server
                .active_unified(&call.package_slot)?
                .ok_or_else(|| validation("missing eligible provider"))?;
            let selected = publication::select_package_binding(
                provider,
                call,
                &call.qualified_interface,
                target,
            )?;
            if selected.implementation_hash != implementation {
                return Err(validation("changed eligible provider"));
            }
            let mut proof = json!({});
            if matches!(subject, Some(concrete::Subject::NominalPackage(_))) {
                let Some(caller_id) = caller_id else { return Ok(None) };
                super::prove_nominal(candidate, caller_id, call, provider, implementation, target,
                    &mut proof, |public| super::prove_provider(server, provider, implementation, public))?;
                proofs.push(proof);
                continue;
            }
            super::prove(
                server,
                candidate,
                call,
                provider,
                implementation,
                &selected.pin.required_contract_hash,
                &mut proof,
            )?;
            proofs.push(proof);
        }
    }
    let proof = match &subject {
        Some(s @ (concrete::Subject::CheckedInteger | concrete::Subject::ByteSearch)) =>
            concrete::prove_leaf(server, owner, root, &pin.required_contract_hash,
                &pin.interface_hash, &dependencies, s)?,
        Some(s) => concrete::prove(
            server,
            owner,
            root,
            &pin.required_contract_hash,
            &dependencies,
            s,
        )?,
        None => super::prove_provider(server, owner, root, &pin.required_contract_hash)?,
    };
    let native = facts.compile_context(
        server,
        owner,
        root,
        target,
        owner,
        &pin.required_contract_hash,
        None,
        subject.as_ref().map(|s| (s, &members)),
    )?;
    let verification_context_hash = hash(&(
        "adr-076/eligible/v1",
        target,
        (&pin.version_hash, &pin.interface_hash, scope, root),
        &capability_graph_digest,
        filter,
        native,
        checks,
        proof,
        proofs,
    ))?;
    Ok(Some(Eligibility {
        required_features: facts.features,
        capability_graph_digest,
        verification_context_hash,
    }))
}
