//! Bind the bounded cleanup exit before it becomes a verifier input.

use crate::native::{self, cleanup_provider, resolve_source_body, syscall_target, CallBindings, Target, LINUX_X86_64};
use crate::{
    native_record, native_resource::direct_acquisition_exit, obligations::{self, ResolvedBinding, ResolvedCall},
    native_resource::affine::cleanup_exit::{check_exit, CheckedExit, CleanupExit, CleanupJob, Disposal, ExitArm},
    primitive_contracts, syscall_contracts, validation, Package, Program, Result, Server, VerificationPlan,
};
use llmlang_spg::structure::ResourceProfile;
use quote::ToTokens;

#[path = "cleanup_lowering.rs"]
mod cleanup_lowering;
use std::collections::{BTreeMap, BTreeSet};

// The caller's content identity fixes this terminal match and both arms.
// This fact names the selected providers. It supplies no verified outcome.
fn bind_exit(
    package: &Package,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    caller: &str,
    record: &str,
    target: Target<'_>,
    prior: Option<&CleanupExit>,
) -> Result<Option<CleanupExit>> {
    if target != LINUX_X86_64
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Ok(None);
    }
    let functions = &package.tables["functions"];
    let row = functions.get(caller).ok_or_else(|| validation("missing cleanup exit caller"))?;
    let Some(source) = row["canonical_body"].as_str() else { return Ok(None) };
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters = signature.typed["parameters"].as_array().expect("parsed parameters");
    if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || signature.typed.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let body: syn::Block = syn::parse_str(source).map_err(validation)?;
    let Some(exit) = direct_acquisition_exit(&body, parameters.len(), record) else { return Ok(None) };
    let owner = owners.get(caller).and_then(Option::as_deref)
        .ok_or_else(|| validation("cleanup exit caller needs an exact package owner"))?;
    let declaration = native_record::declaration(package, &exit.record_impl_hash)?;
    let Some(operation) = &declaration.cleanup else { return Ok(None) };
    if declaration.name.rsplit_once('.').map(|(package, _)| package) != Some(owner)
        || !declaration.resource.as_ref().is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor)
        || declaration.dependencies().next().is_some()
    {
        return Ok(None);
    }
    let Some(acquisition) = single_call(resolve_source_body(owner, package, row, bindings, target)?.resolved)
    else { return Ok(None) };
    let name = format!("{}.{operation}", declaration.name);
    let selected = cleanup_provider(package, bindings, owners, record, target)?;
    let binding = bindings.interfaces.get(caller).and_then(|catalog| catalog.get(&name))
        .filter(|binding| binding.associated)
        .ok_or_else(|| validation("cleanup missing in the owner's native catalog"))?;
    let ((arch, os), implementation) = binding.select(target, functions)?;
    // The shared selector returns the implementation only. Refuse divergent pins
    // even if they happen to choose the same body today.
    if implementation != selected.as_str()
        || bindings.interfaces.values().filter_map(|catalog| catalog.get(&name))
            .any(|candidate| candidate.pin != binding.pin)
    {
        return Ok(None);
    }
    let disposal = ResolvedCall {
        callee_impl_hash: selected.clone(),
        required_contract_hash: binding.pin.required_contract_hash.clone(),
        binding: Some(ResolvedBinding {
            target_arch: target.0.into(),
            target_os: target.1.into(),
            binding_arch: arch.into(),
            binding_os: os.into(),
            interface: binding.pin.clone(),
        }),
    };
    let disposal_row = &functions[&selected];
    let disposal_provided_contract = provided_contract(disposal_row)?;
    if disposal.required_contract_hash != disposal_provided_contract {
        return Ok(None);
    }
    let Some(release) = single_call(resolve_source_body(owner, package, disposal_row, bindings, target)?.resolved)
    else { return Ok(None) };
    let Some(release_scope) = &release.binding else { return Ok(None) };
    let Some((namespace, "close")) = release_scope.interface.name.rsplit_once('.') else { return Ok(None) };
    let release_row = &functions[&release.callee_impl_hash];
    let release_provided_contract = provided_contract(release_row)?;
    if release.required_contract_hash != release_provided_contract
        || !native::is_syscall_wrapper(namespace, release_row)
    {
        return Ok(None);
    }
    let Some(release_syscall_contract) = approved_release(package, bindings, &selected, &release, namespace, target)?
    else { return Ok(None) };
    let fact = CleanupExit {
        caller: caller.into(),
        owner_package: owner.into(),
        owner_binding: exit.owner.to_string(),
        record: exit.record_impl_hash,
        target: LINUX_X86_64,
        acquisition,
        disposal,
        disposal_provided_contract,
        release,
        release_provided_contract,
        release_syscall_contract,
    };
    Ok(prior.is_none_or(|previous| previous == &fact).then_some(fact))
}

fn single_call(calls: BTreeSet<ResolvedCall>) -> Option<ResolvedCall> {
    (calls.len() == 1).then(|| calls.into_iter().next()).flatten()
}

fn provided_contract(row: &serde_json::Value) -> Result<String> {
    row["provided_contract_hash"].as_str().map(str::to_owned)
        .ok_or_else(|| validation("cleanup exit provider has no provided contract"))
}

fn approved_release(
    package: &Package,
    bindings: &CallBindings,
    disposal: &str,
    release: &ResolvedCall,
    namespace: &str,
    target: Target<'_>,
) -> Result<Option<String>> {
    let wrapper = release.callee_impl_hash.as_str();
    let row = &package.tables["functions"][wrapper];
    let (primitive, raw_calls) = syscall_target(namespace, package, row, bindings, target)?;
    // Resolve the existing trust receipt using only these exact call edges.
    let edges = BTreeMap::from([(disposal, vec![wrapper]), (wrapper, vec![primitive.as_str()])]);
    let reachable = BTreeSet::from([disposal, wrapper, primitive.as_str()]);
    let mut scoped = package.clone();
    let calls = BTreeMap::from([
        (disposal.into(), BTreeSet::from([release.clone()])),
        (wrapper.into(), raw_calls),
    ]);
    scoped.tables.insert("verification_obligations".into(), obligations::rows(package, &calls)?);
    let primitives = primitive_contracts::resolve(&scoped, &reachable, &edges, target)?;
    let trusted = syscall_contracts::resolve(
        &scoped, &reachable, &BTreeSet::from([wrapper]), &primitives, &bindings.syscall_contracts,
    )?;
    Ok(trusted.rows.iter().find(|row| {
        row["status"] == "ASSUMED" && row["implementation_hash"] == wrapper
    }).and_then(|row| row["syscall_contract_hash"].as_str()).map(str::to_owned))
}

struct LoweredCleanup {
    witness: cleanup_lowering::Witness,
    fact: CleanupExit,
    emitted_release: ResolvedCall,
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
    Ok(witness.map(|witness| LoweredCleanup {
        witness, fact, emitted_release: emitted_release.clone(),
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
        if target != lowered.fact.target || caller != lowered.fact.caller {
            return Ok((plan, None));
        }
        let Some(slot) = plan.unsupported.iter().position(|row| {
            row["kind"] == "structure_cleanup" && row["implementation_hash"] == caller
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

struct TestPackage {
    server: Server,
    program: Program,
    _directory: tempfile::TempDir,
    package: Package,
    bindings: CallBindings,
    owners: BTreeMap<String, Option<String>>,
    caller: String,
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
            {"op": "put_function", "id": "exit", "signature": "() -> I32",
             "arch": "x86_64", "os": "linux", "canonical_body": source,
             "provided_contract": {"local": "exit_contract"}},
        ],
    })).unwrap();
    let caller = edited["identities"]["exit"].as_str().unwrap().to_owned();
    let program = &server.workspace(id).unwrap().program;
    let owners = program.tables["functions"].keys()
        .map(|id| (id.clone(), Some(program.name.clone()))).collect();
    let package = server.combined_package(program).unwrap();
    let bindings = server.native_catalogs(program).unwrap();
    let program = program.clone();
    TestPackage { server, program, _directory: directory, package, bindings, owners, caller, record }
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
    assert_eq!(job.solve().unwrap().unwrap().release_attempts, 1);
    let (failure_plan, failure) = plan(LINUX_X86_64, Some((&lowered, &fact, ExitArm::Failure)));
    assert!(!has_cleanup_refusal(&failure_plan));
    let failure = failure.unwrap();
    assert_eq!(failure.solve().unwrap().unwrap().release_attempts, 0);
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
