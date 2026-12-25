//! Reconstruct typed source effects for a selected scalar implementation.
//! Resolve source facts independently of allowlists. The separate static
//! gate also replays lowering and compiles each restricted scalar closure.
use super::*;
use llmlang_spg::scheduling::{
    check_scheduling_exclusions, SchedulingBoundary, SchedulingCall, SchedulingNode,
};
use llmlang_spg::SchedulingEffectEvidence;

#[derive(Serialize)]
pub(crate) struct SourceEffects {
    pub features: BTreeSet<&'static str>,
    registry_digest: String,
    analysis_contexts: BTreeMap<String, String>,
    #[serde(skip)]
    links: BTreeMap<(String, PackageCall), String>,
    feature_paths: BTreeMap<&'static str, Vec<String>>,
    // Exact identities include the owner as identical ImplHashes may
    // resolve their package calls in different import environments.
    inline_calls: BTreeMap<String, BTreeSet<String>>,
    publication_inputs: BTreeMap<String, Value>,
    scheduling_scope: &'static str,
    excluded_source_effects: [&'static str; 5],
}

fn identity(program: &Program, id: &str) -> String {
    format!("{}@{id}", program.name)
}

// The admitted IR contains scalar values, arithmetic, conditionals, local
// bindings, outcomes and linked calls. It contains no task, foreign, loan,
// cleanup, pointer or primitive operation. Check every call boundary before
// claiming absence, including an implementation with no contract clauses.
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
    let mut analysis_contexts = BTreeMap::new();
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
        let signature = direct_types(&package, row, &id, features)?;
        let provided = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing callback helper contract"))?;
        scalar_contract(&program.tables, provided, &signature)?;
        // The checked application projection proves exact forwarding. Retain
        // a separate consumer occurrence per wrapper: sharing one consumer
        // must not create a Cartesian product of unrelated target choices.
        let body = unified_source::proof_ir(&package, row)?;
        intermediates(&body, features)?;
        let children = if let Some(app) =
            llmlang_spg::checked_callback::Application::from_body(&row["canonical_body"])
                .map_err(validation)?
        {
            let consumer = program.tables["functions"]
                .get(&app.consumer.impl_hash)
                .ok_or_else(|| validation("missing scalar callback consumer"))?;
            if !llmlang_spg::target_matches(
                llmlang_spg::target_scope(consumer).map_err(validation)?,
                target,
            ) {
                return Err(validation("incompatible callback consumer scope"));
            }
            let occurrence = format!("{}:{}", identity(program, &app.consumer.impl_hash), id);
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
            scalar_contract(&program.tables, &edge.required_contract_hash, &sig)?;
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
    Ok(SourceEffects {
        analysis_contexts,
        registry_digest: hash(&("adr-076/v1", llmlang_spg::capabilities::NAMES))?,
        links,
        features: feature_paths.keys().copied().collect(),
        feature_paths,
        inline_calls,
        publication_inputs,
        scheduling_scope: "typed_scalar_source",
        excluded_source_effects: [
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

#[test]
fn unresolved_inline_effects_are_not_empty() {
    let mut graph = BTreeMap::from([("root".to_owned(), BTreeSet::from(["missing".to_owned()]))]);
    let error = check_inline("root", &graph).unwrap_err();
    assert!(error.message.contains("missing") && error.message.contains("Unresolved"));
    graph.insert("missing".into(), BTreeSet::from(["root".to_owned()]));
    check_inline("root", &graph).unwrap();
}

pub(super) fn limit<'a>(owner: &'a Program, pin: &str) -> Option<&'a Value> {
    owner.tables["contract_rules"]
        .values()
        .find(|r| r["contract_hash"] == pin && r["kind"] == "only_features")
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
        let Some(rule) = limit(owner, pin) else {
            return Ok(None);
        };
        let names: Vec<String> =
            serde_json::from_value(rule["allowed_features"].clone()).map_err(validation)?;
        llmlang_spg::capabilities::validate(&names).map_err(validation)?;
        for (feature, path) in &self.feature_paths {
            if !names.iter().any(|n| n == feature) {
                return Err(validation(format!(
                    "only_features {pin} excludes {feature} for {target:?} via {}",
                    path.join(" -> ")
                )));
            }
        }
        // No general hardware or runtime availability follows from a target
        // pair. Admit only the existing synchronous native scalar slice and
        // replay its real lowering without a main wrapper or lifecycle.
        if program.selection.entry_point.as_deref() == Some(root) {
            return Err(ServerError::new(
                "UnsupportedProfile",
                "only_features needs an admitted startup and runtime closure",
            ));
        }
        let profile = scalar_profile(target, &self.features)?;
        let mut deps = BTreeMap::new();
        for (name, inputs) in &self.publication_inputs {
            if name == &program.name {
                continue;
            }
            let (snapshot, p) = server
                .active_unified(name)?
                .ok_or_else(|| validation("missing selected feature provider"))?;
            if &p.publication_inputs()? != inputs {
                return Err(validation("changed selected feature provider"));
            }
            deps.insert(snapshot.to_owned(), p);
        }
        let package = server.combine_selected(program, &deps)?;
        let mut bindings = server.selected_catalogs(program, &deps)?;
        bindings.package_links = self.links.clone();
        bindings.foreign = Some(BTreeMap::new());
        let owners = Server::selected_owners(program, &package, &deps)?;
        let exports =
            BTreeMap::from([(format!("{}.feature_subject", program.name), root.to_owned())]);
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
        if !output.scalar_runtime_free
            || output.executable
            || !output.imports.is_empty()
            || !output.native_resolutions.is_empty()
            || output.requires_state_verification
        {
            return Err(validation("only_features requires a closed scalar runtime"));
        }
        let mut expected = BTreeMap::new();
        for (parent, children) in &self.inline_calls {
            let id = parent.rsplit_once('@').unwrap().1;
            let calls = children
                .iter()
                .map(|c| c.rsplit_once('@').unwrap().1)
                .collect::<BTreeSet<_>>();
            if expected.insert(id, calls).is_some() {
                return Err(validation("ambiguous feature subject ownership"));
            }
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
        if expected.values().any(|calls| !calls.is_empty()) {
            return Err(validation("only_features lowering omitted selected calls"));
        }
        // Use the same compiler and target flags as build_package. Neither a
        // successful source proof nor a registry entry proves availability.
        let dir = tempfile::tempdir()?;
        let artifact = dir.path().join("subject.rlib");
        if native::compile(&output, &artifact, target, false, false, Some(&server.root))?.is_some()
            || !artifact.is_file()
        {
            return Err(validation(
                "only_features requires standalone scalar compilation",
            ));
        }
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let compiler = std::process::Command::new(rustc).arg("-vV").output()?;
        if !compiler.status.success() || compiler.stdout.is_empty() {
            return Err(validation("missing only_features compiler identity"));
        }
        Ok(Some(hash(&(
            "adr-076/native-scalar/v2",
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
        ))?))
    }
}

// Check each contract at its own executable boundary. In particular a
// local call's required contract restricts its callee, not its siblings.
pub(crate) fn check_limits(
    server: &Server,
    owner: &Program,
    build: Option<(native::Target<'_>, &publication::ClosureMembers)>,
) -> Result<BTreeSet<String>> {
    let mut contexts = BTreeSet::new();
    if !owner.tables["contract_rules"]
        .values()
        .any(|r| r["kind"] == "only_features")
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
        for &target in llmlang_spg::BUILD_TARGETS {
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
        if limit(owner, pin).is_some() {
            contexts.extend(
                resolve(server, owner, root, target)?
                    .enforce(server, owner, root, target, owner, pin)?,
            );
        }
    }
    if let Some((target, members)) = build {
        for (name, _, call, id) in &members.requirements {
            if name != &owner.name || limit(owner, &call.required_contract_hash).is_none() {
                continue;
            }
            let (_, provider) = server
                .active_unified(&call.package_slot)?
                .ok_or_else(|| validation("missing only_features build provider"))?;
            let selected = publication::select_package_binding(
                provider,
                call,
                &call.qualified_interface,
                target,
            )?;
            if selected.implementation_hash != id {
                return Err(validation("only_features build binding changed"));
            }
            contexts.extend(resolve(server, provider, id, target)?.enforce(
                server,
                provider,
                id,
                target,
                owner,
                &call.required_contract_hash,
            )?);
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
                    "unsupported callback helper type {kind}"
                )))
            }
        }
    }
    Ok(signature)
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
        let context = analysis_context(owner, id, row)?;
        let mut features = BTreeSet::new();
        let analysis = (|| -> Result<()> {
            use llmlang_spg::checked_callback as checked;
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
                    match ty.as_str() {
                        Some("I64") => {
                            features.insert("lang.type.i64");
                        }
                        Some("U64") => {
                            features.insert("lang.type.u64");
                        }
                        _ => {}
                    }
                }
                return Ok(());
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

// Only the existing native scalar lowering can supply this evidence. No
// registered userspace profile has approved raw hardware grants. Never infer
// one from a machine family, a contract allowlist or a caller's receipt.
fn scalar_profile(target: native::Target<'_>, features: &BTreeSet<&str>) -> Result<Value> {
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
    let available = ["lang.type.i64", "lang.type.u64"];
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
    if !response.status.success()
        || !cfg.contains("target_pointer_width=\"64\"")
        || !cfg.contains("target_endian=\"little\"")
        || !cfg.contains(format!("target_arch={:?}", target.0).as_str())
        || !cfg.contains(format!("target_os={:?}", target.1).as_str())
        || (target == native::LINUX_X86_64 && !cfg.contains("target_env=\"gnu\""))
    {
        return Err(unavailable());
    }
    Ok(
        json!({"target":target,"triple":triple,"cpu":cpu,"configuration_digest":hash(&cfg)?,
        "available_features":available,"required_features":names,"hardware_grants":[],"runtime":"scalar_library"}),
    )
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
        "adr-076/direct-scalar/v2",
        env!("CARGO_PKG_VERSION"),
        &owner.manifest.language_version,
        &owner.manifest.language_component_registry_digest,
        llmlang_spg::capabilities::NAMES,
        id,
        &row["function_signature_hash"],
        &row["provided_contract_hash"],
    ))
}
