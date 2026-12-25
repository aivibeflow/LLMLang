//! Rehearse exact Linux provider selection from canonical consumer rows.
//! The verification roots are not bindings. The in-memory version vector
//! is never saved or inserted into the server's catalog.
use super::*;
use crate::obligations::{CallsByCaller, ResolvedBinding, ResolvedCall};
use native::LINUX_X86_64 as TARGET;

fn consumer(
    source: &Program,
    mut facts: Package,
    functions: &BTreeMap<String, SemanticFunction>,
    converted: &Program,
    provider: &Provider,
) -> Result<Program> {
    facts.manifest.dependencies.clear();
    let mut local = facts.as_unified_profile().map_err(validation)?;
    retain_builtin(&mut local, converted, provider)?;
    for f in functions.values() {
        let signature = &f.function_signature_hash;
        let contract = &f.provided_contract_hash;
        local.tables.get_mut("function_signatures").unwrap().insert(
            signature.clone(),
            source.tables["function_signatures"][signature].clone(),
        );
        local.tables.get_mut("contracts").unwrap().insert(
            contract.clone(),
            source.tables["contracts"][contract].clone(),
        );
        let row = f.to_row().map_err(validation)?;
        let typed = local.function_signature(&row).map_err(validation)?.typed;
        if row["canonical_body"]["body"]["words"] != json!(words::project(&parameters(&typed)?)?) {
            return Err(validation(
                "adapter words differ from the retained signature",
            ));
        }
        if local
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(f.impl_hash.clone(), row)
            .is_some()
        {
            return Err(validation("duplicate candidate adapter"));
        }
    }
    selection::project(&mut local, source, functions)?;
    Ok(Program {
        name: source.name.clone(),
        manifest: local.manifest,
        tables: local.tables,
        selection: Selection::default(),
        unified: true,
    })
}

/// Retain the exact builtin import and prototype for a comparison consumer.
fn retain_builtin(local: &mut Package, converted: &Program, provider: &Provider) -> Result<()> {
    local.tables.insert(
        "imports".into(),
        llmlang_spg::unified_imports::to_rows(&provider.imports, true).map_err(validation)?,
    );
    // The local view retains only the public prototype, signature and
    // contract. The target walk must find the implementation in builtin.
    for reference in provider.references.values() {
        for (table, key) in [
            ("interfaces", &reference.required_interface_hash),
            ("function_signatures", &reference.function_signature_hash),
            ("contracts", &reference.required_contract_hash),
        ] {
            let row = converted.tables[table]
                .get(key)
                .ok_or_else(|| validation(format!("missing retained {table} row")))?;
            local
                .tables
                .get_mut(table)
                .unwrap()
                .insert(key.clone(), row.clone());
        }
    }
    for pin in provider
        .references
        .values()
        .map(|r| &r.required_contract_hash)
        .collect::<BTreeSet<_>>()
    {
        changes::check_exact_function_contract(local, pin)?;
    }
    Ok(())
}

/// Resolve only the approved active transfers against the real target walk.
fn replay_approved_transfers(
    source: &Program, facts: &Package, converted: &Program, provider: &Provider,
) -> Result<(Program, BTreeMap<String, syscall_contracts::ByteTransferPremise>)> {
    let mut local = facts.clone().as_unified_profile().map_err(validation)?;
    retain_builtin(&mut local, converted, provider)?;
    for row in facts.tables["functions"].values() {
        let contract = field(row, "provided_contract_hash")?;
        let retained = source.tables["contracts"].get(contract)
            .ok_or_else(|| validation("missing historical wrapper contract"))?;
        local.tables.get_mut("contracts").expect("contract table")
            .insert(contract.into(), retained.clone());
    }
    stamp_transfer_comparison(&mut local)?;
    let program = Program {
        name: source.name.clone(),
        manifest: local.manifest,
        tables: local.tables,
        selection: Selection::default(),
        unified: true,
    };
    let directory = tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    server.state.snapshots.insert(catalog_key(converted)?, converted.clone());
    let dependencies = server.resolve_unified_dependencies(&program)?;
    let mut linked = server.combine_selected(&program, &dependencies)?;
    server.authorize_call_membership(&program, &linked)?;
    let roots = program.tables["functions"].keys().map(String::as_str).collect::<BTreeSet<_>>();
    let members = publication::comparison_requirements(&server, &program, TARGET, &roots)?;
    let mut calls = CallsByCaller::new();
    for (caller, row) in &program.tables["functions"] {
        let call = crate::dependent_syscall::Call::from_comparison(&linked, row)?;
        let edge = crate::dependent_syscall::resolve_builtin(converted, &call.requirement)?;
        if members.links.get(&(caller.clone(), call.requirement)) != Some(&edge.callee_impl_hash) {
            return Err(validation("approved transfer lowering differs from the target walk"));
        }
        calls.insert(caller.clone(), BTreeSet::from([edge]));
    }
    let rows = obligations::rows(&linked, &calls)?;
    if calls.len() != 2 || rows.len() != 2 {
        return Err(validation("expected one exact primitive call per approved transfer"));
    }
    obligations::replace(&mut linked, rows);
    let primitive = provider.selected["builtin.syscall"].as_str();
    let reachable = roots.iter().copied().chain([primitive]).collect();
    let edges = roots.iter().map(|&wrapper| (wrapper, vec![primitive])).collect();
    let primitives = primitive_contracts::resolve(&linked, &reachable, &edges, TARGET)?;
    let premises = syscall_contracts::projection::check_approved_transfer_models(
        &linked, &roots, &reachable, &primitives, &calls,
    )?;
    replay_ordinary_transfer_obligations(&server, &program, &linked, &calls).map_err(|e|validation(format!("ordinary wrapper replay: {e}")))?;
    Ok((program, premises))
}

/// Recheck ordinary wrapper obligations through graph membership and the normal source validator.
fn replay_ordinary_transfer_obligations(
    server: &Server, comparison: &Program, linked: &Package, calls: &CallsByCaller,
) -> Result<()> {
    let mut ordinary = comparison.package();
    for table in ["functions", "versions", "bindings"] {
        ordinary.tables.get_mut(table).expect("comparison table").clear();
    }
    let mut expected = BTreeMap::new();
    for (implementation, row) in &comparison.tables["functions"] {
        let edge = calls[implementation].first().ok_or_else(|| validation("missing comparison call edge"))?;
        let call = crate::dependent_syscall::Call::from_comparison(linked, row)?;
        let diagnostic = call.diagnostic(linked, row, edge)?;
        let candidate = &diagnostic["ordinary_candidate"];
        let function = SemanticFunction::new(
            field(row, "function_signature_hash")?, candidate["body"].clone(),
            field(row, "provided_contract_hash")?, TARGET.0, TARGET.1,
        ).map_err(validation)?;
        let obligation = &candidate["call_compatibility"];
        expected.insert(field(obligation, "obligation_hash")?.into(), obligation.clone());
        ordinary.tables.get_mut("functions").expect("function table")
            .insert(function.impl_hash.clone(), serde_json::to_value(function)?);
    }
    // The old registry entries remain bound to the comparison rows and do
    // not become package-supplied assumptions for the ordinary identities.
    let boundary_contracts: BTreeSet<_> = ordinary.tables["contract_rules"].values()
        .filter(|row| row["kind"] == "syscall_boundary")
        .map(|row| field(row, "contract_hash").map(str::to_owned)).collect::<Result<_>>()?;
    ordinary.tables.get_mut("contract_rules").expect("rule table")
        .retain(|_, row| !row["contract_hash"].as_str().is_some_and(|hash| boundary_contracts.contains(hash)));
    ordinary.tables.get_mut("contracts").expect("contract table")
        .retain(|key, _| !boundary_contracts.contains(key));
    // A real ordinary wrapper must have exactly the reachable manifest.
    // In particular the comparison vector also retained an unused trap.
    stamp_transfer_comparison(&mut ordinary)?;
    let bindings = ordinary.tables["bindings"]
        .values()
        .map(|row| {
            Ok(llmlang_spg::graph_membership::FunctionBindingRoot {
                interface_hash: field(row, "interface_hash")?.into(),
                impl_hash: field(row, "impl_hash")?.into(),
                arch: field(row, "arch")?.into(),
                os: field(row, "os")?.into(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    for table in ["versions", "bindings"] {
        ordinary.tables.get_mut(table).unwrap().clear();
    }
    let graph = llmlang_spg::Graph::from_named_package(&ordinary, Some(&comparison.name))
        .map_err(validation)?;
    let manifest = llmlang_spg::graph_membership::selected_manifest_from_graph(
        &graph,
        &llmlang_spg::graph_membership::PublicationSelection {
            bindings,
            ..Default::default()
        },
    )
    .map_err(validation)?;
    selection::stamp(&mut ordinary, manifest)?;
    let mut program = Program { tables: ordinary.tables, manifest: ordinary.manifest, ..comparison.clone() };
    let dependencies = server.resolve_unified_dependencies(&program)?;
    let linked_ordinary = server.combine_selected(&program, &dependencies)?;
    server.authorize_call_membership(&program, &linked_ordinary)?;
    assert_eq!(server.call_rows(&program, &linked_ordinary)?, expected);
    assert!(server.validate_sources(&program, &linked_ordinary).is_err());
    program.tables.insert("verification_obligations".into(), expected);
    server.validate_sources(&program, &linked_ordinary)?;
    program.tables.get_mut("verification_obligations").expect("obligation table").pop_first();
    assert!(server.validate_sources(&program, &linked_ordinary).is_err());
    Ok(())
}

/// Derive a comparison-only publication with the two approved active
/// wrapper bindings and their retained primitive requirements.
fn stamp_transfer_comparison(package: &mut Package) -> Result<()> {
    use llmlang_spg::selected_manifest::{ContractRequest, FunctionBinding, SelectedManifest};
    let mut bindings = Vec::new();
    let mut interfaces = BTreeMap::new();
    for (implementation, row) in &package.tables["functions"] {
        let body = &row["canonical_body"]["body"];
        let number = body["number_operand"].as_u64().or_else(|| {
            body["statements"][0]["value"]["arguments"][0]["value"].as_str()?.parse().ok()
        });
        let name = match number {
            Some(0) => "syscalls.read",
            Some(1) => "syscalls.write",
            _ => return Err(validation("unexpected transfer in the comparison provider")),
        };
        let contract = field(row, "provided_contract_hash")?;
        let signature = field(row, "function_signature_hash")?;
        let interface_hash = interface_hash(name, contract, signature).map_err(validation)?;
        interfaces.insert(interface_hash.clone(),
            json!({"interface_hash":interface_hash, "name":name, "public_contract_hash":contract,
                "function_signature_hash":signature}));
        bindings.push(FunctionBinding {
            interface_hash, impl_hash: implementation.clone(), arch: TARGET.0.into(), os: TARGET.1.into(),
        });
    }
    package.tables.get_mut("interfaces").expect("interface table").extend(interfaces);
    let manifest = SelectedManifest {
        profile: package.manifest.language_version.clone(),
        implementations: package.tables["functions"].keys().cloned().collect(),
        interfaces: package.tables["interfaces"].keys().cloned().collect(),
        imports: llmlang_spg::unified_imports::from_rows(&package.tables["imports"], true).map_err(validation)?,
        bindings,
        contract_requests: package.tables["contracts"].iter().map(|(contract, row)| {
            Ok(ContractRequest { contract_hash: contract.clone(),
                user_request_texts: serde_json::from_value(row["user_request_texts"].clone())? })
        }).collect::<Result<Vec<_>>>()?,
        roots: vec![], structure_bindings: vec![], exports: vec![], constants: vec![],
        structures: vec![], static_variables: vec![],
    };
    selection::stamp(package, manifest)
}

fn resolve_sites(
    program: &Program,
    members: &publication::ClosureMembers,
    converted: &Program,
    provider: &Provider,
) -> Result<CallsByCaller> {
    let catalog = Server::native_catalog(converted)?;
    let owner = converted.package();
    let mut result = CallsByCaller::new();
    for (caller, row) in &program.tables["functions"] {
        let mut sites = vec![];
        dependency_upgrade::sites(&row["canonical_body"], "/canonical_body", &mut sites)?;
        let mut expected = vec![("/canonical_body/body/call", "builtin.syscall")];
        if row["canonical_body"]["body"]["number_operand"] == 15 {
            expected.push(("/canonical_body/body/transfer/on_return", "builtin.trap"));
        }
        if sites.len() != expected.len() {
            return Err(validation("incomplete adapter call sites"));
        }
        for ((path, call), (location, name)) in sites.into_iter().zip(expected) {
            let binding = catalog
                .get(name)
                .ok_or_else(|| validation("missing primitive binding"))?;
            let ((arch, os), pin) = binding.select(TARGET, &converted.tables["functions"])?;
            if path != location
                || provider.references.get(name) != Some(&call)
                || members
                    .links
                    .get(&(caller.clone(), call.clone()))
                    .map(String::as_str)
                    != Some(pin)
                || provider.selected[name] != pin
                || binding.pin.interface_hash != call.required_interface_hash
                || binding.pin.required_contract_hash != call.required_contract_hash
                || binding.pin.version_hash != Server::unified_version_hash(converted)?
            {
                return Err(validation(
                    "adapter site disagrees with the selected provider",
                ));
            }
            changes::check_exact_function_contract(&owner, &call.required_contract_hash)?;
            let resolved = ResolvedCall {
                callee_impl_hash: pin.into(),
                required_contract_hash: call.required_contract_hash,
                binding: Some(ResolvedBinding {
                    target_arch: TARGET.0.into(),
                    target_os: TARGET.1.into(),
                    binding_arch: arch.into(),
                    binding_os: os.into(),
                    provider_inputs_hash: None,
                    interface: binding.pin.clone(),
                }),
            };
            if !result.entry(caller.clone()).or_default().insert(resolved) {
                return Err(validation("duplicate resolved adapter call"));
            }
        }
    }
    if result.values().map(BTreeSet::len).sum::<usize>() != members.links.len() {
        return Err(validation("extra provider links outside the adapter sites"));
    }
    Ok(result)
}

// Check the selected provider in isolation. Its primitive assumptions must
// survive linking unchanged, apart from the incoming consumer obligations.
fn provider_evidence(
    server: &Server,
    converted: &Program,
    provider: &Provider,
) -> Result<Vec<Value>> {
    let roots = provider.selected.values().map(String::as_str).collect();
    let package = server.validate(converted)?;
    let result = server.backend("verify", converted, &package, Some(&roots))?;
    let report = &result["report"];
    let rows = report["primitive_boundaries"]
        .as_array()
        .ok_or_else(|| validation("missing primitive provider evidence"))?;
    if result["ok"] != true
        || report["status"] != "ASSUMPTIONS_RECORDED"
        || report["checks"] != json!([])
        || rows.len() != 2
        || rows.iter().any(|row| row["calls"] != json!([]))
    {
        return Err(validation("unexpected builtin verification report"));
    }
    Ok(rows.clone())
}

fn check_primitives(
    linked: &Package,
    roots: &BTreeSet<&str>,
    calls: &CallsByCaller,
    provider: &Provider,
    evidence: &[Value],
) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let mut reachable = roots.clone();
    let mut edges = BTreeMap::new();
    for (caller, outgoing) in calls {
        let targets: Vec<_> = outgoing
            .iter()
            .map(|c| c.callee_impl_hash.as_str())
            .collect();
        reachable.extend(targets.iter().copied());
        edges.insert(caller.as_str(), targets);
    }
    // Both selected callees must terminate at registered primitive bodies.
    // Unused errno wrappers in the same snapshot are not reachable.
    let primitives = primitive_contracts::resolve(linked, &reachable, &edges, TARGET)?;
    if !primitives.missing.is_empty()
        || primitives.rows.len() != 2
        || reachable.len() != roots.len() + 2
    {
        return Err(validation("incomplete builtin primitive closure"));
    }
    let mut callers = BTreeMap::new();
    for (name, operation) in [
        ("builtin.syscall", "builtin__syscall"),
        ("builtin.trap", "builtin__trap"),
    ] {
        let pin = &provider.selected[name];
        let row = exactly_one(
            primitives
                .rows
                .iter()
                .filter(|r| r["implementation_hash"] == *pin),
            operation,
        )?;
        let mut isolated = row.clone();
        isolated["calls"] = json!([]);
        if !evidence.contains(&isolated)
            || row["status"] != "ASSUMED"
            || row["primitive"] != operation
            || row["contract_hash"] != provider.references[name].required_contract_hash
            || row["target"] != json!({"arch":TARGET.0,"os":TARGET.1})
        {
            return Err(validation("unexpected builtin primitive assumption"));
        }
        let incoming = row["calls"]
            .as_array()
            .ok_or_else(|| validation("missing primitive callers"))?;
        let ids = incoming
            .iter()
            .map(|call| Ok(field(call, "caller_impl_hash")?.to_owned()))
            .collect::<Result<BTreeSet<_>>>()?;
        let expected: BTreeSet<_> = roots
            .iter()
            .filter(|&&id| {
                name == "builtin.syscall"
                    || linked.tables["functions"][id]["canonical_body"]["body"]["number_operand"]
                        == 15
            })
            .map(|&id| id.to_owned())
            .collect();
        if ids.len() != incoming.len() || ids != expected {
            return Err(validation("wrong primitive callers"));
        }
        callers.insert(pin.clone(), ids);
    }
    for (caller, outgoing) in &edges {
        let expected = outgoing.iter().copied().collect::<BTreeSet<_>>();
        if primitives.dependencies.get(caller) != Some(&expected) {
            return Err(validation(
                "primitive dependency propagation disagrees with reachable calls",
            ));
        }
    }
    syscall_contracts::projection::replay_boundaries(linked, roots, &reachable, &primitives)?;
    Ok(callers)
}

pub(super) fn replay(
    source: &Program,
    facts: Package,
    transfer_facts: &Package,
    functions: &BTreeMap<String, SemanticFunction>,
    conversion: &ConvertedProvider,
    provider: &Provider,
    controls: bool,
) -> Result<(String, Value)> {
    let converted = &conversion.program;
    let directory = tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    let id = catalog_key(converted)?;
    let inputs = converted.publication_inputs()?;
    server.state.snapshots.insert(id.clone(), converted.clone());
    let program = consumer(source, facts, functions, converted, provider)?;
    let version = Server::unified_version_hash(&program)?.to_owned();
    let dependencies = server.resolve_unified_dependencies(&program)?;
    if dependencies.len() != 1 || !dependencies.contains_key(&id) {
        return Err(validation("unexpected selected provider closure"));
    }
    let mut linked = server.combine_selected(&program, &dependencies)?;
    server.authorize_call_membership(&program, &linked)?;
    let roots = program.tables["functions"]
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let members = publication::comparison_requirements(&server, &program, TARGET, &roots)?;
    let (direct, packages) = obligations::from_ir(&program.package())?;
    let classified: BTreeSet<_> = packages
        .into_iter()
        .flat_map(|(id, calls)| calls.into_iter().map(move |call| (id.clone(), call)))
        .collect();
    if !direct.is_empty() || !classified.iter().eq(members.links.keys()) {
        return Err(validation("call membership and target walk disagree"));
    }
    if members.providers != BTreeSet::from([id.clone()])
        || members.receipt()
            != json!([{"importer":program.name, "library":BUILTIN,
                "version_hash": inputs["version_hash"], "imports": inputs["imports"]}])
    {
        return Err(validation(
            "adapter walk and dependency resolution disagree",
        ));
    }
    let calls = resolve_sites(&program, &members, converted, provider)?;
    let obligations = obligations::rows(&linked, &calls)?;
    if calls.len() != 358 || obligations.len() != 359 {
        return Err(validation("incomplete syscall obligations"));
    }
    obligations::replace(&mut linked, obligations.clone());
    let evidence = provider_evidence(&server, converted, provider)?;
    let callers = check_primitives(&linked, &roots, &calls, provider, &evidence)?;
    if controls {
        let (_transfer_provider, _premises) = replay_approved_transfers(source, transfer_facts, converted, provider)?;
        let bound = source.tables["bindings"]
            .values()
            .map(|row| {
                let key = field(row, "impl_hash")?;
                Ok(functions[key].impl_hash.as_str())
            })
            .collect::<Result<BTreeSet<_>>>()?;
        // The historical comparison has invalid unified length types. It
        // cannot be admitted as an executable to inspect its provider edges.
        let rejected = publication::target_members(&server, &program, TARGET, false).err().unwrap();
        assert!(rejected.message.contains("dependent byte buffer length requires one USize parameter"),"{rejected}");
        let ordinary = publication::comparison_requirements(&server, &program, TARGET, &bound)?;
        assert_eq!(bound.len(), 355);
        assert_eq!(ordinary.links.len(), bound.len());
        assert!(ordinary
            .links
            .iter()
            .all(|((caller, call), pin)| bound.contains(caller.as_str())
                && call.qualified_interface == "builtin.syscall"
                && pin == &provider.selected["builtin.syscall"]));
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        native::adapter_probe::compile_bound(
            source, functions, converted, &ordinary.links, &conversion.archive, &_transfer_provider, &_premises,
        )?;
        // All sites reach the scalar gate, which cannot prove either
        // primitive. The separate assumption replay does not grant a proof.
        let rejected = dependency_upgrade::check(&server, &program, "").unwrap_err();
        assert!(rejected.message.contains("dependent byte buffer length requires one USize parameter"),"{rejected}");
        let failures = dependency_upgrade::comparison_failures(&server, &program)?;
        assert_eq!(failures.len(), 359);
        let mut pending = members.links.clone();
        for failure in &failures {
            let caller = field(failure, "caller_impl_hash")?;
            let name = field(failure, "qualified_interface")?;
            let reference = &provider.references[name];
            let selected = pending
                .remove(&(caller.to_owned(), reference.clone()))
                .expect("duplicate or unexpected dependency failure");
            let site = match name {
                "builtin.syscall" => "/canonical_body/body/call",
                "builtin.trap" => "/canonical_body/body/transfer/on_return",
                _ => unreachable!(),
            };
            assert_eq!(failure["call_site"], site);
            assert_eq!(failure["target"], json!({"arch":TARGET.0,"os":TARGET.1}));
            assert_eq!(failure["candidate_version"], inputs["version_hash"]);
            assert_eq!(failure["candidate_imports"], inputs["imports"]);
            assert_eq!(failure["impl_hash"], selected);
            assert_eq!(
                failure["function_signature_hash"],
                reference.function_signature_hash
            );
            for key in [
                "required_contract_hash",
                "candidate_contract_hash",
                "provided_contract_hash",
            ] {
                assert_eq!(failure[key], reference.required_contract_hash);
            }
            assert_eq!(failure["status"], "REJECTED");
            assert_eq!(failure["obligation"], "supported_contract_properties");
            assert_eq!(failure["message"], "unsupported scalar signature type");
            assert_eq!(failure["assumptions"], json!([]));
        }
        assert!(pending.is_empty());
        // The comparison retains historical prototypes. Unified record
        // admission rejects those dependent extents before it checks the
        // bodies. Restamping the prototypes cannot remove the catalog gate.
        let error = publication::check_import(&server, &program).unwrap_err();
        assert!(
            error.message.contains("dependent byte buffer length requires one USize parameter"),
            "{error}"
        );
        for function in functions.values() {
            let error = llmlang_spg::canonical_ast::syscall_adapter::check_admission(&function.canonical_body)
                .unwrap_err();
            assert!(error.to_string().contains("dedicated syscall adapter is comparison-only"), "{error}");
        }
        assert!(publication::verification_members(
            &server,
            &program,
            native::MACOS_AARCH64,
            &roots
        )
        .is_err());
        let mut stale = program.clone();
        let import = stale
            .tables
            .get_mut("imports")
            .unwrap()
            .values_mut()
            .next()
            .unwrap();
        import["version"] = json!("00".repeat(32));
        assert!(server.resolve_unified_dependencies(&stale).is_err());
        assert!(publication::verification_members(&server, &stale, TARGET, &roots).is_err());
        let mut lost = members;
        lost.links
            .retain(|(_, call), _| call.qualified_interface != "builtin.trap");
        assert!(resolve_sites(&program, &lost, converted, provider).is_err());
        let vfork = functions
            .values()
            .find(|f| f.canonical_body["body"]["number_operand"] == 58)
            .unwrap();
        let mut bound_child = linked.clone();
        bound_child
            .tables
            .get_mut("bindings")
            .unwrap()
            .values_mut()
            .next()
            .unwrap()["impl_hash"] = json!(vfork.impl_hash);
        assert_eq!(
            check_primitives(&bound_child, &roots, &calls, provider, &evidence)
                .unwrap_err()
                .message,
            "incomplete candidate syscall boundary resolution"
        );
        linked
            .tables
            .get_mut("verification_obligations")
            .unwrap()
            .retain(|_, row| row["callee_impl_hash"] != provider.selected["builtin.trap"]);
        assert!(check_primitives(&linked, &roots, &calls, provider, &evidence).is_err());
    }
    Ok((
        version,
        json!({"obligations":obligations, "primitive_callers":callers}),
    ))
}
