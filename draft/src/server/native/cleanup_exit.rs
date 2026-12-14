//! Bind the bounded cleanup exit before it becomes a verifier input.

use crate::native::{self, cleanup_edge::bind_exit, cleanup_lowering, CallBindings, Target, LINUX_X86_64};
use crate::{
    native_record, native_resource::direct_acquisition_exit, obligations::{self, ResolvedCall},
    native_resource::affine::cleanup_exit::{check_exit, CheckedExit, CleanupExit, CleanupJob, Disposal, ExitArm},
    validation, Package, Program, Result, RuntimeProfile, Server, VerificationPlan,
};
use quote::ToTokens;

use std::collections::{BTreeMap, BTreeSet};

struct LoweredCleanup {
    witness: cleanup_lowering::Witness,
    fact: CleanupExit,
    emitted_release: ResolvedCall,
    incoming: Option<(String, ResolvedCall)>,
}

impl LoweredCleanup {
    fn check(&self, expected: &CleanupExit, arm: ExitArm) -> Result<Option<CheckedExit>> {
        let key = expected.key(arm)?;
        let disposal = Disposal {
            owner: &self.witness.success_owner,
            // The witness checked the emitted Drop dispatch against this exact pin.
            call: &self.fact.disposal,
            release: &self.emitted_release,
            release_contract: &self.fact.release_syscall_contract,
        };
        let disposals = match arm {
            ExitArm::Success => std::slice::from_ref(&disposal),
            ExitArm::Failure => &[],
        };
        check_exit(Some(&self.fact), arm, Some(&key), disposals)
    }
}

// Only the test harness invokes this pass over shared native lowering output.
fn lower_checked_exit(
    package: &Package,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    plan: &CleanupExit,
) -> Result<Option<LoweredCleanup>> {
    let Some(fact) = bind_exit(
        package, bindings, owners, &plan.caller, &plan.record, plan.target, Some(plan),
    )? else { return Ok(None) };
    let exports = BTreeMap::from([(
        format!("{}.cleanup_witness", fact.owner_package), fact.caller.clone(),
    )]);
    let output = native::lower(&fact.owner_package, package, &exports, bindings, owners,
        fact.target, None, None, None)?;
    witness_cleanup_exit(package, &output, fact)
}

fn witness_cleanup_exit(
    package: &Package,
    output: &native::Output,
    fact: CleanupExit,
) -> Result<Option<LoweredCleanup>> {
    let Some(emitted_release) = output.calls.get(&fact.disposal.callee_impl_hash)
        .filter(|calls| calls.len() == 1)
        .and_then(|calls| calls.first())
    else { return Ok(None) };
    if output.calls.get(&fact.caller) != Some(&BTreeSet::from([fact.acquisition.clone()]))
        || emitted_release != &fact.release
    {
        return Ok(None);
    }
    let source = package.tables["functions"][&fact.caller]["canonical_body"]
        .as_str().expect("bound cleanup source");
    let source = syn::parse_str(source).map_err(validation)?;
    let Some(exit) = direct_acquisition_exit(&source, 0, &fact.record) else { return Ok(None) };
    let emitted = syn::parse_file(&output.source).map_err(validation)?;
    let witness = cleanup_lowering::witness(
        &emitted, &native::source_symbol(&fact.caller), &native_record::symbol(&fact.record),
        &native::source_symbol(&fact.disposal.callee_impl_hash), &exit,
    );
    Ok(witness.filter(|witness| witness.was_emitted).map(|witness| LoweredCleanup {
        witness, fact, emitted_release: emitted_release.clone(), incoming: None,
    }))
}

// The production planner still emits the unsupported cleanup entry. This private
// adapter replaces one exact entry in a disposable plan with an affine job.
#[cfg(test)]
impl Server {
    fn prepare_backend_with_cleanup(
        &self,
        program: &Program,
        package: &Package,
        caller: &str,
        target: Target<'_>,
        candidate: Option<(&LoweredCleanup, &CleanupExit, ExitArm)>,
    ) -> Result<(VerificationPlan, Option<CleanupJob>)> {
        let roots = BTreeSet::from([caller]);
        let mut plan = self.prepare_backend("verify", program, package, Some(&roots))?;
        let Some((lowered, expected, arm)) = candidate else { return Ok((plan, None)) };
        if target != lowered.fact.target {
            return Ok((plan, None));
        }
        if let Some((incoming_caller, call)) = &lowered.incoming {
            if incoming_caller != caller {
                return Ok((plan, None));
            }
            let rows = obligations::rows(package, &BTreeMap::from([(
                caller.to_owned(), BTreeSet::from([call.clone()]),
            )]))?;
            if rows.iter().any(|(id, row)| package.tables["verification_obligations"].get(id) != Some(row)) {
                return Ok((plan, None));
            }
        } else if caller != lowered.fact.caller {
            return Ok((plan, None));
        }
        let Some(slot) = plan.unsupported.iter().position(|row| {
            row["kind"] == "structure_cleanup" && row["implementation_hash"] == lowered.fact.caller
                && row["struct_impl_hash"] == lowered.fact.record
        }) else { return Ok((plan, None)) };

        let projection = self.generator_inputs("llmlang-backend-obligation-input/v1",
            program, Some(&roots), Some(&package.tables["verification_obligations"]))?;
        let verifier = crate::verification_runs::server_digest()?;
        let disposal = Disposal {
            owner: &lowered.witness.success_owner,
            call: &lowered.fact.disposal,
            release: &lowered.emitted_release,
            release_contract: &lowered.fact.release_syscall_contract,
        };
        let disposals = match arm {
            ExitArm::Success => std::slice::from_ref(&disposal),
            ExitArm::Failure => &[],
        };
        let job = CleanupJob::prepare(&lowered.fact, expected, arm, disposals, verifier, &projection)?;
        if job.is_some() {
            plan.unsupported.remove(slot);
        }
        Ok((plan, job))
    }
}

#[cfg(test)]
fn pinned_cleanup_candidate(
    fixture: &TestPackage,
    package: &Package,
    output: &native::Output,
    selected: &ResolvedCall,
    fact: &CleanupExit,
    target: Target<'_>,
) -> Result<Option<LoweredCleanup>> {
    let caller = fixture.entry();
    let Some(binding) = &selected.binding else { return Ok(None) };
    let Some(implementation) = package.tables["functions"].get(&selected.callee_impl_hash)
        else { return Ok(None) };
    let Some(interface) = package.tables["interfaces"].get(&binding.interface.interface_hash)
        else { return Ok(None) };
    // An incoming app call carries only the interface pin. The implementation's
    // own target declaration and witness are separate, private premises.
    if caller == fact.caller || target != LINUX_X86_64 || target != fact.target
        || llmlang_spg::target_scope(implementation).map_err(validation)? != target
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        || selected.callee_impl_hash != fact.caller
        || interface["public_contract_hash"] != selected.required_contract_hash.as_str()
        || output.calls.get(caller) != Some(&BTreeSet::from([selected.clone()]))
    {
        return Ok(None);
    }
    let Some(bound) = bind_exit(package, &fixture.bindings, &fixture.owners, &fact.caller,
        &fact.record, target, Some(fact))? else { return Ok(None) };
    Ok(witness_cleanup_exit(package, output, bound)?.map(|mut lowered| {
        lowered.incoming = Some((caller.to_owned(), selected.clone()));
        lowered
    }))
}


struct TestPackage {
    server: Server,
    program: Program,
    _directory: tempfile::TempDir,
    package: Package,
    bindings: CallBindings,
    owners: BTreeMap<String, Option<String>>,
    caller: String,
    entry: Option<String>,
    public_contract: String,
    record: String,
    revision: serde_json::Value,
}

impl TestPackage {
    fn entry(&self) -> &str {
        self.entry.as_deref().expect("test package with an ordinary caller")
    }

    fn bind(&self, prior: Option<&CleanupExit>) -> Result<Option<CleanupExit>> {
        bind_exit(&self.package, &self.bindings, &self.owners, &self.caller,
            &self.record, LINUX_X86_64, prior)
    }
}

fn test_package() -> TestPackage {
    test_package_with_returns(-37, -9, Some("result < 0"), Some("public"), None)
}

fn test_package_with_returns(
    success: i32, failure: i32, guarantee: Option<&str>, local_caller_contract: Option<&str>,
    version_suffix: Option<&str>,
) -> TestPackage {
    use crate::tests::private_state_directory;
    use serde_json::json;
    use std::path::Path;

    let directory = private_state_directory();
    let mut server = Server::open(directory.path()).unwrap();
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    server.import(&packages.join("builtin")).unwrap();
    server.import(&packages.join("syscalls")).unwrap();
    server.import(&packages.join("darwin_io")).unwrap();
    let stdlib = server.import(&packages.join("stdlib")).unwrap();
    let workspace = server.call("open_workspace", json!({
        "snapshot_id": stdlib["snapshot_id"],
    })).unwrap();
    let id = workspace["workspace_id"].as_str().unwrap();
    let program = &server.workspace(id).unwrap().program;
    let version = program.selection.binding_version.as_deref().unwrap().to_owned();
    let record = program.tables["structure_bindings"].values()
        .find(|row| row["name"] == "stdlib.File"
            && row["arch"] == "x86_64" && row["os"] == "linux")
        .and_then(|row| row["struct_impl_hash"].as_str()).unwrap().to_owned();
    let (access, _) = program.tables["constants"].iter()
        .find(|(_, row)| row["name"] == "stdlib.FileAccess").unwrap();
    let source = format!(r#"{{
        match resource::acquire(
            Record_{record} {{ access: Constant_{access}::ReadOnly }},
            unsafe {{ syscalls::fcntl(0u32, 1030u32, 3u64) }},
        ) {{
            Ok(file) => return {success}i32,
            Err(_) => return {failure}i32,
        }}
    }}"#);
    let rules: Vec<_> = guarantee.into_iter().map(|predicate| {
        json!({"kind": "ensures", "predicate": predicate})
    }).collect();
    let mut operations = vec![
        json!({"op": "put_contract", "id": "exit_contract", "rules": rules}),
        json!({"op": "put_function", "id": "exit", "signature": "safe () -> I32",
         "arch": "x86_64", "os": "linux", "canonical_body": source,
         "provided_contract": {"local": "exit_contract"}}),
        json!({"op": "put_contract", "id": "public", "rules": []}),
        json!({"op": "put_interface", "id": "cleanup_api", "name": "stdlib.cleanup_edge_probe",
         "public_contract": {"local": "public"}}),
        json!({"op": "bind", "interface": {"local": "cleanup_api"},
         "implementation": {"local": "exit"}, "expected_implementation": null,
         "arch": "x86_64", "os": "linux"}),
    ];
    if let Some(contract) = local_caller_contract {
        operations.extend([
            json!({"op": "put_function", "id": "entry", "signature": "() -> I32",
             "canonical_body": "{ stdlib::cleanup_edge_probe() }",
             "provided_contract": {"local": contract}, "arch": "x86_64", "os": "linux"}),
            json!({"op": "put_interface", "id": "entry_api", "name": "stdlib.cleanup_edge_caller",
             "public_contract": {"local": "public"}}),
            json!({"op": "bind", "interface": {"local": "entry_api"},
             "implementation": {"local": "entry"}, "expected_implementation": null,
             "arch": "x86_64", "os": "linux"}),
            json!({"op": "put_export", "interface": {"local": "entry_api"},
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_cleanup_edge_caller"}}),
        ]);
    }
    if let Some(suffix) = version_suffix {
        operations.insert(0, json!({"op": "set_version",
            "version": format!("{version}-{suffix}"), "expected_version": version}));
    }
    let edited = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": workspace["revision"], "idempotency_key": "cleanup-exit",
        "operations": operations,
    })).unwrap();
    let caller = edited["identities"]["exit"].as_str().unwrap().to_owned();
    let entry = edited["identities"]["entry"].as_str().map(str::to_owned);
    let public_contract = edited["identities"]["public"].as_str().unwrap().to_owned();
    let program = &server.workspace(id).unwrap().program;
    let owners = program.tables["functions"].keys()
        .map(|id| (id.clone(), Some(program.name.clone()))).collect();
    let package = server.combined_package(program).unwrap();
    let bindings = server.native_catalogs(program).unwrap();
    let program = program.clone();
    let revision = json!({"workspace_id": id, "expected_revision": edited["revision"]});
    TestPackage { server, program, _directory: directory, package, bindings, owners,
        caller, entry, public_contract, record, revision }
}

fn verify_provider_exit(
    fixture: &TestPackage, package: &Package, output: &native::Output,
) -> Result<Option<native::provider_cleanup::ProviderProof>> {
    let catalog = Server::native_catalog(&fixture.program)?;
    native::provider_cleanup::prove_emitted_provider(
        package, output, &fixture.bindings, &fixture.owners,
        &catalog["stdlib.cleanup_edge_probe"], &fixture.record, "test-verifier", "test-projection",
    )
}

fn lower_bound_provider(fixture: &TestPackage, package: &Package) -> native::Output {
    let name = "stdlib.cleanup_edge_probe";
    let catalog = Server::native_catalog(&fixture.program).unwrap();
    let (scope, implementation) = catalog[name].select(LINUX_X86_64, &package.tables["functions"]).unwrap();
    assert_eq!(scope, LINUX_X86_64);
    // This is the existing LLMLang binding, selected alone as a library root.
    native::lower(&fixture.program.name, package,
        &BTreeMap::from([(name.to_owned(), implementation.to_owned())]),
        &fixture.bindings, &fixture.owners, LINUX_X86_64, None, None, None).unwrap()
}

#[test]
fn own_linux_cleanup_provider_checks_both_returns_before_publication() {
    use crate::{boogie_lower, contract_frontend, scalar_backend};
    use serde_json::{json, Map};

    let fixture = test_package_with_returns(37, 36, Some("result >= 0"), Some("exit_contract"), None);
    assert!(fixture.program.selection.entry_point.is_none());
    let package = fixture.server.validate(&fixture.program).unwrap();
    let mut output = lower_bound_provider(&fixture, &package);
    assert!(!output.executable);
    assert!(!output.calls.contains_key(fixture.entry()));
    let proof = verify_provider_exit(&fixture, &package, &output).unwrap().unwrap();
    assert_eq!(proof.returns, [37, 36]);
    assert_eq!(proof.cleanup.caller, fixture.caller);
    assert_eq!(proof.cleanup.record, fixture.record);
    assert_eq!(proof.public_contract, fixture.public_contract);
    assert_ne!(proof.provided_contract, proof.public_contract);

    let disposal = &proof.cleanup.disposal.callee_impl_hash;
    let release = output.calls.get_mut(disposal).unwrap().pop_first().unwrap();
    let mut stale = release.clone();
    stale.binding.as_mut().unwrap().interface.version_hash.push_str("-stale");
    output.calls.get_mut(disposal).unwrap().insert(stale);
    assert!(verify_provider_exit(&fixture, &package, &output).unwrap().is_none());

    let wrong = test_package_with_returns(37, -1, Some("result >= 0"), Some("exit_contract"), None);
    let package_for_wrong = wrong.server.validate(&wrong.program).unwrap();
    let output_for_wrong = lower_bound_provider(&wrong, &package_for_wrong);
    let wrong_fact = wrong.bind(None).unwrap().unwrap();
    let wrong_lowered = witness_cleanup_exit(&package_for_wrong, &output_for_wrong, wrong_fact).unwrap().unwrap();
    assert!(wrong_lowered.check(&wrong_lowered.fact, ExitArm::Failure).unwrap().is_some());
    assert!(verify_provider_exit(&wrong, &package_for_wrong, &output_for_wrong).unwrap().is_none());

    // The caller sees the public contract through its real resolved edge.
    // A negative integer is permitted there even while the provider proved
    // its own stronger contract for both emitted returns.
    let caller = &package.tables["functions"][fixture.entry()];
    let calls = native::resolved_calls(&fixture.program.name, &package, caller, &fixture.bindings).unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls.first().unwrap().required_contract_hash, proof.public_contract);
    let contracts = |hash: &str| {
        let rules = package.tables["contract_rules"].values()
            .filter(|row| row["contract_hash"] == hash).collect::<Vec<_>>();
        contract_frontend::compile(&scalar_backend::clauses(&rules, &[], "i32").unwrap()).unwrap()
    };
    let negative = Map::from_iter([("result".into(), json!(-1))]);
    assert!(boogie_lower::holds(&contracts(&proof.public_contract).ir["ensures"], &negative).unwrap());
    assert!(!boogie_lower::holds(&contracts(&proof.provided_contract).ir["ensures"], &negative).unwrap());
    let caller_roots = BTreeSet::from([fixture.entry()]);
    let ordinary = fixture.server.prepare_backend("verify", &fixture.program, &package, Some(&caller_roots)).unwrap();
    assert!(ordinary.unsupported.iter().any(|row| {
        row["kind"] == "body_conformance" && row["implementation_hash"] == fixture.entry()
    }));
}

#[test]
#[ignore = "requires the pinned Boogie and Z3 toolchain"]
fn own_cleanup_provider_commits_and_imported_caller_still_uses_public_contract() {
    use crate::tests::private_state_directory;
    use serde_json::json;
    use std::path::Path;

    let mut fixture = test_package_with_returns(37, 36, Some("result >= 0"), None, Some("cleanup-checked"));
    let reviewed = fixture.server.call("verify_workspace", fixture.revision.clone()).unwrap();
    assert_eq!(reviewed["report"]["ok"], true, "{reviewed}");
    assert!(reviewed["cache_stats"].get("native_cleanup_proofs").is_none());
    let checks = reviewed["report"]["report"]["native_cleanup_checks"].as_array().unwrap();
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[0]["returns"], json!([37, 36]));
    let evidence = &checks[0]["provider_cleanup_proof_hash"];
    assert!(evidence.is_string() && *evidence == checks[1]["provider_cleanup_proof_hash"]);
    let published = fixture.server.call("commit_workspace", fixture.revision.clone()).unwrap();
    let snapshot = published["snapshot_id"].as_str().unwrap();
    let provider = &fixture.server.state.snapshots[snapshot];
    let ran = provider.tables["verification_obligations"].iter().filter(|(_, row)| {
        row["caller_impl_hash"] == fixture.caller
            && matches!(row["kind"].as_str(), Some("body_conformance" | "public_refinement"))
    }).filter(|(key, _)| provider.tables["verification_runs"].values().any(|run| {
        run["obligation_hash"] == key.as_str() && run["status"] == "VERIFIED"
    })).count();
    assert_eq!(ran, 2);

    let reopened = fixture.server.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
    let revised = fixture.server.call("apply_change_set", json!({
        "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        "idempotency_key": "cleanup-provider-version-control",
        "operations": [{
            "op": "set_version", "version": format!("{}-reissued", published["version"].as_str().unwrap()),
            "expected_version": published["version"],
        }],
    })).unwrap();
    let reissued = fixture.server.call("commit_workspace", json!({
        "workspace_id": revised["workspace_id"], "expected_revision": revised["revision"],
    })).unwrap();
    assert_ne!(reissued["snapshot_id"], published["snapshot_id"]);

    let mut wrong = test_package_with_returns(37, -1, Some("result >= 0"), None, Some("cleanup-invalid"));
    let report = wrong.server.call("verify_workspace", wrong.revision.clone()).unwrap();
    assert_eq!(report["report"]["ok"], false, "{report}");
    assert!(report["report"]["report"]["native_cleanup_checks"].is_null(), "{report}");
    let refusal = wrong.server.call("commit_workspace", wrong.revision.clone()).unwrap_err();
    assert_eq!(refusal.code, "VerificationFailed");

    let mut plain = test_package_with_returns(37, 36, None, None, Some("cleanup-plain"));
    let published_plain = plain.server.call("commit_workspace", plain.revision.clone()).unwrap();
    let imported_state = private_state_directory();
    let mut consumer = Server::open(imported_state.path()).unwrap();
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    consumer.import(&packages.join("builtin")).unwrap();
    consumer.import(&packages.join("syscalls")).unwrap();
    consumer.import(&packages.join("darwin_io")).unwrap();
    let imported = consumer.import(Path::new(published["package_path"].as_str().unwrap())).unwrap();
    assert_eq!(imported["snapshot_id"], snapshot);
    assert_eq!(imported["verification_status"], "unchecked");
    let imported_reissue = consumer.import(Path::new(reissued["package_path"].as_str().unwrap())).unwrap();
    assert_eq!(imported_reissue["snapshot_id"], reissued["snapshot_id"]);
    assert_eq!(imported_reissue["verification_status"], "unchecked");
    let plain_imported = consumer.import(Path::new(published_plain["package_path"].as_str().unwrap())).unwrap();
    assert_eq!(plain_imported["verification_status"], "unchecked");

    let mut unchecked_provider = wrong.program.clone();
    unchecked_provider.tables.get_mut("verification_runs").unwrap().clear();
    let unchecked_snapshot = crate::snapshot_id(&unchecked_provider).unwrap();
    let wrong_imported = consumer.import_snapshot(unchecked_provider, unchecked_snapshot).unwrap();
    assert_eq!(wrong_imported["verification_status"], "unchecked");

    let plain_snapshot = plain_imported["snapshot_id"].as_str().unwrap();
    let plain_provider = &consumer.state.snapshots[plain_snapshot];
    let catalog = Server::native_catalog(plain_provider).unwrap();
    let binding = &catalog["stdlib.cleanup_edge_probe"];
    let functions = &plain_provider.tables["functions"];
    assert_eq!(binding.select(LINUX_X86_64, functions).unwrap().1, plain.caller);
    let missing = binding.select(native::MACOS_AARCH64, functions).unwrap_err();
    assert_eq!(missing.code, "MissingImplementation", "{missing}");

    let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    let mut original_proof = None;
    for (name, provider, linux, rules, required_failure) in [
        ("linux_plain_cleanup_user", &plain_imported, true, json!([]), None),
        ("linux_strong_cleanup_user", &plain_imported, true,
            json!([{"kind": "ensures", "predicate": "result >= 0"}]), Some("body_conformance")),
        ("portable_strong_cleanup_user", &plain_imported, false,
            json!([{"kind": "ensures", "predicate": "result >= 0"}]), Some("body_conformance")),
        ("linux_verified_package_user", &imported, true, json!([]), None),
        ("linux_reissued_package_user", &imported_reissue, true, json!([]), None),
        ("linux_verified_package_strong", &imported, true,
            json!([{"kind": "ensures", "predicate": "result >= 0"}]), Some("body_conformance")),
        ("portable_verified_package_user", &imported, false, json!([]), Some("call_refinement")),
        ("linux_unproved_package_user", &wrong_imported, true, json!([]), Some("call_refinement")),
    ] {
        let workspace = consumer.call("create_package", json!({"name": name, "language_version": edition})).unwrap();
        let (arch, os) = if linux { LINUX_X86_64 } else { ("", "") };
        let applied = consumer.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "own-provider-public-contract",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "pin_dependency", "name": "stdlib", "version": provider["version"], "expected_version": null},
                {"op": "put_contract", "id": "goal", "rules": rules},
                {"op": "put_function", "id": "probe", "signature": "() -> I32", "arch": arch, "os": os,
                 "canonical_body": "{ stdlib::cleanup_edge_probe() }", "provided_contract": {"local": "goal"}},
                {"op": "put_interface", "id": "api", "name": "probe", "public_contract": {"local": "goal"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "probe"},
                 "expected_implementation": null, "arch": arch, "os": os}
            ],
        })).unwrap();
        let revision = json!({"workspace_id": applied["workspace_id"], "expected_revision": applied["revision"]});
        let verified = consumer.call("verify_workspace", revision.clone()).unwrap();
        let report = &verified["report"]["report"];
        assert_eq!(verified["report"]["ok"], required_failure.is_none(), "{verified}");
        let uses_provider_proof = matches!(name, "linux_verified_package_user" | "linux_reissued_package_user");
        let native_stats = &verified["cache_stats"]["native_cleanup_proofs"];
        if uses_provider_proof || name == "linux_unproved_package_user" {
            assert_eq!(*native_stats, json!({"hits": 0, "misses": 1}), "{verified}");
        } else {
            assert!(native_stats.is_null(), "{verified}");
        }
        if uses_provider_proof {
            let checks = report["native_cleanup_checks"].as_array().unwrap();
            let [proof] = checks.as_slice() else { panic!("expected only the call refinement: {checks:?}") };
            assert_eq!(proof["kind"], "call_refinement");
            assert_eq!(proof["caller_impl_hash"], applied["identities"]["probe"]);
            assert_eq!(proof["implementation_hash"], fixture.caller);
            assert_eq!(proof["contract_hash"], fixture.public_contract);
            let proof_hash = proof["provider_cleanup_proof_hash"].as_str().unwrap();
            if let Some(original) = original_proof.as_deref() {
                assert_ne!(original, proof_hash, "reissued provider used the same proof context");
            } else {
                original_proof = Some(proof_hash.to_owned());
            }
            assert!(proof.get("cleanup").is_none() && proof.get("returns").is_none());
            let repeated = consumer.call("verify_workspace", revision.clone()).unwrap();
            assert_eq!(repeated["report"]["report"]["native_cleanup_checks"], report["native_cleanup_checks"]);
            assert_eq!(repeated["cache_stats"]["native_cleanup_proofs"], json!({"hits": 1, "misses": 0}));
        } else {
            assert!(report["native_cleanup_checks"].is_null(), "{verified}");
        }
        let committed = consumer.call("commit_workspace", revision);
        if let Some(kind) = required_failure {
            assert!(report["unsupported"].as_array().unwrap().iter().any(|row| row["kind"] == kind),
                "{name} should retain {kind}: {report}");
            assert_eq!(committed.unwrap_err().code, "VerificationFailed");
        } else {
            let published = committed.unwrap();
            if uses_provider_proof {
                assert_eq!(published["cache_stats"]["native_cleanup_proofs"], json!({"hits": 1, "misses": 0}));
                let snapshot = published["snapshot_id"].as_str().unwrap();
                let program = &consumer.state.snapshots[snapshot];
                let (key, _) = program.tables["verification_obligations"].iter().find(|(_, row)| {
                    row["kind"] == "call_compatibility" && row["caller_impl_hash"] == applied["identities"]["probe"]
                }).unwrap();
                assert!(program.tables["verification_runs"].values().any(|row| {
                    row["obligation_hash"] == key.as_str() && row["status"] == "VERIFIED"
                }));
            }
        }
    }

    let mut local = test_package_with_returns(37, 36, Some("result >= 0"), Some("public"), Some("cleanup-local"));
    let package = local.server.validate(&local.program).unwrap();
    let plan = local.server.prepare_backend("verify", &local.program, &package, None).unwrap();
    let proof = local.server.prove_own_cleanup_provider(&local.program, &package, &plan.unsupported, "test-projection", None)
        .unwrap().expect("the local caller does not prevent checking the provider's own proof");
    let caller = local.entry().to_owned();
    let provider = &local.caller;
    let is_call = |row: &serde_json::Value| row["kind"] == "call_refinement"
        && row["implementation_hash"] == provider.as_str() && row["caller_impl_hash"] == caller;
    let call = plan.unsupported.iter().find(|row| is_call(row)).expect("required caller edge");
    assert!(!proof.covers(call));

    let verify = local.server.call("verify_workspace", local.revision.clone()).unwrap();
    assert_eq!(verify["report"]["ok"], false, "{verify}");
    let report = &verify["report"]["report"];
    assert!(report["unsupported"].as_array().unwrap().iter().any(is_call));
    assert!(report["native_cleanup_checks"].is_null());
    assert_eq!(local.server.call("commit_workspace", local.revision.clone()).unwrap_err().code, "VerificationFailed");
}

// From the repository root, with the locked dependencies already cached:
// CARGO_BUILD_JOBS=1 cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --lib native::exact_layout_tests::cleanup_exit::
#[test]
fn binds_exact_exit_and_refuses_changed_or_missing_release_pins() {
    use std::sync::Arc;

    let mut fixture = test_package();
    let fact = fixture.bind(None).unwrap().unwrap();
    assert_eq!(fact.caller, fixture.caller);
    assert_eq!(fact.record, fixture.record);
    assert_eq!(fact.owner_package, "stdlib");
    assert_eq!(fact.owner_binding, "file");
    assert_eq!(fact.target, LINUX_X86_64);
    assert_eq!(fact.acquisition.binding.as_ref().unwrap().interface.name, "syscalls.fcntl");
    assert_eq!(fact.disposal.binding.as_ref().unwrap().interface.name, "stdlib.File.dispose");
    assert_eq!(fact.release.binding.as_ref().unwrap().interface.name, "syscalls.close");
    assert!(fact.release_syscall_contract.starts_with("sha256:"));
    assert_eq!(fixture.bind(Some(&fact)).unwrap().as_ref(), Some(&fact));

    // Supply the candidate edge to the verifier. Shared lowering will need to
    // corroborate the edge before this bounded result can be used there.
    let action = Disposal {
        owner: &fact.owner_binding,
        call: &fact.disposal,
        release: &fact.release,
        release_contract: &fact.release_syscall_contract,
    };
    let success_key = fact.key(ExitArm::Success).unwrap();
    let failure_key = fact.key(ExitArm::Failure).unwrap();
    assert_eq!(check_exit(Some(&fact), ExitArm::Success, Some(&success_key), &[action])
        .unwrap().unwrap().release_attempts, 1);
    assert_eq!(check_exit(Some(&fact), ExitArm::Failure, Some(&failure_key), &[])
        .unwrap().unwrap().release_attempts, 0);

    let snapshot = crate::snapshot_id(&fixture.program).unwrap();
    let catalog = Server::native_catalog(&fixture.program).unwrap();
    let pin = &catalog["stdlib.cleanup_edge_probe"].pin;
    let key = |snapshot: &str, projection: &str, verifier: &str, pin: &native::InterfacePin, exit: &CleanupExit| {
        native::provider_cleanup::imported_native_proof_key(snapshot, projection, verifier, pin, exit).unwrap()
    };
    let unchanged = key(&snapshot, "dependency-projection", "verifier", pin, &fact);
    assert_eq!(unchanged, key(&snapshot, "dependency-projection", "verifier", pin, &fact));
    assert_ne!(unchanged, key("other-snapshot", "dependency-projection", "verifier", pin, &fact));
    assert_ne!(unchanged, key(&snapshot, "other-dependencies", "verifier", pin, &fact));
    assert_ne!(unchanged, key(&snapshot, "dependency-projection", "other-verifier", pin, &fact));

    let mut changed_contract = pin.clone();
    changed_contract.required_contract_hash.push_str("-changed");
    assert_ne!(unchanged, key(&snapshot, "dependency-projection", "verifier", &changed_contract, &fact));

    let mut changed_release = fact.clone();
    changed_release.release.binding.as_mut().unwrap().interface.version_hash.push_str("-changed");
    assert_ne!(unchanged, key(&snapshot, "dependency-projection", "verifier", pin, &changed_release));
    let mut changed_owner = fact.clone();
    changed_owner.owner_binding.push_str("_changed");
    assert_ne!(unchanged, key(&snapshot, "dependency-projection", "verifier", pin, &changed_owner));

    let mut stale_disposal = fact.clone();
    stale_disposal.disposal_provided_contract.push_str("-changed");
    assert!(fixture.bind(Some(&stale_disposal)).unwrap().is_none());
    let mut stale_release = fact.clone();
    stale_release.release_syscall_contract.push_str("-changed");
    assert!(fixture.bind(Some(&stale_release)).unwrap().is_none());

    let disposal = &fact.disposal.callee_impl_hash;
    let catalog = Arc::make_mut(fixture.bindings.interfaces.get_mut(disposal).unwrap());
    catalog.get_mut("syscalls.close").unwrap().pin.version_hash.push_str("-changed");
    assert!(fixture.bind(Some(&fact)).unwrap().is_none());

    let catalog = Arc::make_mut(fixture.bindings.interfaces.get_mut(disposal).unwrap());
    let release_pin = &mut catalog.get_mut("syscalls.close").unwrap().pin;
    release_pin.required_contract_hash.push_str("-changed");
    assert!(!matches!(fixture.bind(None), Ok(Some(_))));

    let catalog = Arc::make_mut(fixture.bindings.interfaces.get_mut(disposal).unwrap());
    catalog.remove("syscalls.close").unwrap();
    assert!(fixture.bind(None).is_err());
}

#[test]
fn package_cleanup_witness_drives_affine_verdict() {
    let fixture = test_package();
    let fact = fixture.bind(None).unwrap().unwrap();
    let lower_fixture = |plan: &CleanupExit| {
        lower_checked_exit(&fixture.package, &fixture.bindings, &fixture.owners, plan)
    };
    let lowered = lower_fixture(&fact).unwrap().unwrap();
    let rust = lowered.witness.body.to_token_stream().to_string();
    assert!(rust.contains("let __llmlang_exit_result = - 37i32 ; :: core :: mem :: drop (file) ; return __llmlang_exit_result"));
    assert!(rust.contains("Err (_) => return - 9i32"));
    assert_eq!(rust.matches(":: core :: mem :: drop").count(), 1);

    assert_eq!(lowered.fact, fact);
    assert_eq!(lowered.check(&fact, ExitArm::Success).unwrap().unwrap().release_attempts, 1);
    assert_eq!(lowered.check(&fact, ExitArm::Failure).unwrap().unwrap().release_attempts, 0);

    let plan = |target, candidate| fixture.server.prepare_backend_with_cleanup(
        &fixture.program, &fixture.package, &fixture.caller, target, candidate,
    ).unwrap();
    let has_cleanup_refusal = |plan: &VerificationPlan| plan.unsupported.iter().any(|row| {
        row["kind"] == "structure_cleanup" && row["implementation_hash"] == fact.caller
            && row["struct_impl_hash"] == fact.record
    });
    let (baseline, missing) = plan(LINUX_X86_64, None);
    assert!(has_cleanup_refusal(&baseline));
    assert!(missing.is_none());

    let (success_plan, job) = plan(LINUX_X86_64, Some((&lowered, &fact, ExitArm::Success)));
    assert!(!has_cleanup_refusal(&success_plan));
    let job = job.unwrap();
    assert_eq!(job.solve_matching_receipt(Some(&job.receipt_key)).unwrap().unwrap().release_attempts, 1);
    let (failure_plan, failure) = plan(LINUX_X86_64, Some((&lowered, &fact, ExitArm::Failure)));
    assert!(!has_cleanup_refusal(&failure_plan));
    let failure = failure.unwrap();
    assert_eq!(failure.solve_matching_receipt(Some(&failure.receipt_key)).unwrap().unwrap().release_attempts, 0);
    assert_ne!(job.receipt_key, failure.receipt_key);

    let (wrong_target, job) = plan(("aarch64", "linux"), Some((&lowered, &fact, ExitArm::Success)));
    assert!(has_cleanup_refusal(&wrong_target));
    assert!(job.is_none());

    let mut stale_disposal = fact.clone();
    stale_disposal.disposal.callee_impl_hash = fact.caller.clone();
    assert!(lowered.check(&stale_disposal, ExitArm::Success).unwrap().is_none());
    assert!(lower_fixture(&stale_disposal).unwrap().is_none());
    let (stale_plan, job) = plan(LINUX_X86_64, Some((&lowered, &stale_disposal, ExitArm::Success)));
    assert!(has_cleanup_refusal(&stale_plan));
    assert!(job.is_none());

    let mut stale_record = fact.clone();
    stale_record.record = "0".repeat(64);
    assert!(lower_fixture(&stale_record).unwrap().is_none());
}


#[test]
fn workspace_pinned_call_plans_cleanup_for_the_platform_implementation_only() {
    let fixture = test_package();
    let fact = fixture.bind(None).unwrap().unwrap();
    let entry = &fixture.package.tables["functions"][fixture.entry()];
    assert_eq!(llmlang_spg::target_scope(entry).unwrap(), LINUX_X86_64);
    let calls = native::resolved_calls(&fixture.program.name, &fixture.package, entry,
        &fixture.bindings).unwrap();
    assert_eq!(calls.len(), 1);
    let selected = calls.first().unwrap();
    assert_eq!(selected.required_contract_hash, fixture.public_contract);
    assert_ne!(selected.required_contract_hash,
        fixture.package.tables["functions"][&fact.caller]["provided_contract_hash"].as_str().unwrap());

    let mut linked = fixture.package.clone();
    // Export only the caller as a fixture entry so unrelated stdlib exports do
    // not participate in proof admission. Its body still makes a normal pinned call.
    let (mut output, header) = fixture.server.native_output_for(
        &fixture.program, &mut linked, LINUX_X86_64, true, RuntimeProfile::Auto, None, None,
    ).unwrap();
    assert!(header.unwrap().contains("llmlang_c_cleanup_edge_caller"));
    let candidate = pinned_cleanup_candidate(
        &fixture, &linked, &output, selected, &fact, LINUX_X86_64,
    ).unwrap().unwrap();
    let plan = |target, candidate| fixture.server.prepare_backend_with_cleanup(
        &fixture.program, &linked, fixture.entry(), target, candidate,
    ).unwrap();
    let cleanup_refusal = |plan: &VerificationPlan, implementation: &str| {
        plan.unsupported.iter().any(|row| {
            row["kind"] == "structure_cleanup" && row["implementation_hash"] == implementation
                && row["struct_impl_hash"] == fact.record
        })
    };
    let direct = witness_cleanup_exit(&linked, &output, fact.clone()).unwrap().unwrap();
    let (missing_edge, job) = plan(LINUX_X86_64, Some((&direct, &fact, ExitArm::Success)));
    assert!(cleanup_refusal(&missing_edge, &fact.caller));
    assert!(job.is_none());

    let (ordinary, missing) = plan(LINUX_X86_64, None);
    assert!(cleanup_refusal(&ordinary, &fact.caller));
    assert!(!cleanup_refusal(&ordinary, fixture.entry()));
    assert!(missing.is_none());

    // Use the same per-invocation filter as real scoped native verification.
    // An unrelated rejection and the original (cacheable) plan stay intact.
    let mut unsupported = ordinary.unsupported.clone();
    let unrelated = serde_json::json!({"kind": "some_other_unmodeled_operation"});
    unsupported.push(unrelated.clone());
    let roots = BTreeSet::from([fixture.entry()]);
    let remaining = |output: &native::Output, roots: &BTreeSet<&str>, linked: &Package| {
        native::cleanup_verification::Emission::for_target(
            LINUX_X86_64, output, &fixture.bindings, &fixture.owners,
        ).unwrap().remaining(linked, roots, &unsupported, "test-verifier", "test-projection")
    };
    assert!(native::cleanup_verification::Emission::for_target(
        ("aarch64", "linux"), &output, &fixture.bindings, &fixture.owners,
    ).is_none());
    let filtered = remaining(&output, &roots, &linked);
    assert!(filtered.contains(&&unrelated));
    assert_eq!(filtered.len() + 1, unsupported.len());
    assert!(cleanup_refusal(&ordinary, &fact.caller));
    assert_eq!(remaining(&output, &BTreeSet::from([fact.caller.as_str()]), &linked).len(),
        unsupported.len());
    let mut missing_edge = linked.clone();
    missing_edge.tables.get_mut("verification_obligations").unwrap().clear();
    assert_eq!(remaining(&output, &roots, &missing_edge).len(), unsupported.len());
    let source = std::mem::take(&mut output.source);
    assert_eq!(remaining(&output, &roots, &linked).len(), unsupported.len());
    output.source = source;

    let (private, success) = plan(LINUX_X86_64, Some((&candidate, &fact, ExitArm::Success)));
    let success = success.unwrap();
    assert!(!cleanup_refusal(&private, &fact.caller));
    let (_, failure) = plan(LINUX_X86_64, Some((&candidate, &fact, ExitArm::Failure)));
    let failure = failure.unwrap();
    assert!(success.solve_matching_receipt(None).unwrap().is_none());
    assert!(success.solve_matching_receipt(Some(&failure.receipt_key)).unwrap().is_none());
    assert_eq!(success.solve_matching_receipt(Some(&success.receipt_key))
        .unwrap().unwrap().release_attempts, 1);
    assert_eq!(failure.solve_matching_receipt(Some(&failure.receipt_key))
        .unwrap().unwrap().release_attempts, 0);

    let mut stale_call = selected.clone();
    stale_call.binding.as_mut().unwrap().interface.version_hash.push_str("-stale");
    let mut stale_release = fact.clone();
    stale_release.release_syscall_contract.push_str("-stale");
    for (selected, fact, target) in [
        (&stale_call, &fact, LINUX_X86_64),
        (selected, &stale_release, LINUX_X86_64),
        (selected, &fact, ("aarch64", "linux")),
    ] {
        let missing = pinned_cleanup_candidate(&fixture, &linked, &output, selected, fact, target)
            .unwrap();
        assert!(missing.is_none());
        let (unmatched, job) = plan(target, None);
        assert!(cleanup_refusal(&unmatched, &fact.caller));
        assert!(job.is_none());
    }
}
