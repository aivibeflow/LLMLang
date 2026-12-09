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
        fact.target, None, None)?;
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
    let caller = fixture.entry.as_str();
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
    entry: String,
    public_contract: String,
    record: String,
}

impl TestPackage {
    fn bind(&self, prior: Option<&CleanupExit>) -> Result<Option<CleanupExit>> {
        bind_exit(&self.package, &self.bindings, &self.owners, &self.caller,
            &self.record, LINUX_X86_64, prior)
    }
}

fn test_package() -> TestPackage {
    use crate::tests::private_state_directory;
    use serde_json::json;
    use std::path::Path;

    let directory = private_state_directory();
    let mut server = Server::open(directory.path()).unwrap();
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    server.import(&packages.join("builtin")).unwrap();
    server.import(&packages.join("syscalls")).unwrap();
    let stdlib = server.import(&packages.join("stdlib")).unwrap();
    let workspace = server.call("open_workspace", json!({
        "snapshot_id": stdlib["snapshot_id"],
    })).unwrap();
    let id = workspace["workspace_id"].as_str().unwrap();
    let program = &server.workspace(id).unwrap().program;
    let (record, _) = program.tables["structures"].iter()
        .find(|(_, row)| row["canonical_declaration"]["name"] == "stdlib.File").unwrap();
    let (access, _) = program.tables["constants"].iter()
        .find(|(_, row)| row["name"] == "stdlib.FileAccess").unwrap();
    let record = record.clone();
    let source = format!(r#"{{
        match resource::acquire(
            Record_{record} {{ access: Constant_{access}::ReadOnly }},
            unsafe {{ syscalls::fcntl(0u32, 1030u32, 3u64) }},
        ) {{
            Ok(file) => return -37i32,
            Err(_) => return -9i32,
        }}
    }}"#);
    let edited = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": workspace["revision"], "idempotency_key": "cleanup-exit",
        "operations": [
            {"op": "put_contract", "id": "exit_contract", "rules": [
                {"kind": "ensures", "predicate": "result < 0"}
            ]},
            {"op": "put_function", "id": "exit", "signature": "safe () -> I32",
             "arch": "x86_64", "os": "linux", "canonical_body": source,
             "provided_contract": {"local": "exit_contract"}},
            {"op": "put_contract", "id": "public", "rules": []},
            {"op": "put_interface", "id": "cleanup_api", "name": "stdlib.cleanup_edge_probe",
             "public_contract": {"local": "public"}},
            {"op": "bind", "interface": {"local": "cleanup_api"},
             "implementation": {"local": "exit"}, "expected_implementation": null,
             "arch": "x86_64", "os": "linux"},
            {"op": "put_function", "id": "entry", "signature": "() -> I32",
             "canonical_body": "{ stdlib::cleanup_edge_probe() }",
             "provided_contract": {"local": "public"}},
            {"op": "put_interface", "id": "entry_api", "name": "stdlib.cleanup_edge_caller",
             "public_contract": {"local": "public"}},
            {"op": "bind", "interface": {"local": "entry_api"},
             "implementation": {"local": "entry"}, "expected_implementation": null},
            {"op": "put_export", "interface": {"local": "entry_api"},
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_cleanup_edge_caller"}},
        ],
    })).unwrap();
    let caller = edited["identities"]["exit"].as_str().unwrap().to_owned();
    let entry = edited["identities"]["entry"].as_str().unwrap().to_owned();
    let public_contract = edited["identities"]["public"].as_str().unwrap().to_owned();
    let program = &server.workspace(id).unwrap().program;
    let owners = program.tables["functions"].keys()
        .map(|id| (id.clone(), Some(program.name.clone()))).collect();
    let package = server.combined_package(program).unwrap();
    let bindings = server.native_catalogs(program).unwrap();
    let program = program.clone();
    TestPackage { server, program, _directory: directory, package, bindings, owners,
        caller, entry, public_contract, record }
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
    let entry = &fixture.package.tables["functions"][&fixture.entry];
    assert_eq!(llmlang_spg::target_scope(entry).unwrap(), ("", ""));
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
        &fixture.program, &linked, &fixture.entry, target, candidate,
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
    assert!(!cleanup_refusal(&ordinary, &fixture.entry));
    assert!(missing.is_none());

    // Use the same per-invocation filter as real scoped native verification.
    // An unrelated rejection and the original (cacheable) plan stay intact.
    let mut unsupported = ordinary.unsupported.clone();
    let unrelated = serde_json::json!({"kind": "some_other_unmodeled_operation"});
    unsupported.push(unrelated.clone());
    let roots = BTreeSet::from([fixture.entry.as_str()]);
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
