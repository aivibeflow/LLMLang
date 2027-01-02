use super::*;
use std::process::Command;

const LIB: &str = "pinned_dependency_probe";
const SIG: &str = "unsafe (cb: CFunction<I32,I32>, n: I32) -> I32";
const FORMS: [(&str, &str); 2] = [
    ("fixed", "static_library_only"),
    ("loaded", "shared_library_only"),
];

fn install(dir: &Path, shared: bool, delta: i32, symbol: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let source = dir.join("provider.c");
    let object = dir.join("provider.o");
    fs::write(
        &source,
        format!("int {symbol}(int (*fn)(int), int n) {{return fn(n)+{delta};}}"),
    )
    .unwrap();
    let path = dir.join(format!("lib{LIB}.{}", if shared { "so" } else { "a" }));
    assert!(Command::new("cc")
        .args(["-fPIC", "-c"])
        .arg(source)
        .arg("-o")
        .arg(&object)
        .status()
        .unwrap()
        .success());
    let mut cmd = if shared {
        let mut c = Command::new("cc");
        c.args(["-shared", "-o"]);
        c
    } else {
        let mut c = Command::new("ar");
        c.arg("rcs");
        c
    };
    assert!(cmd.arg(&path).arg(object).status().unwrap().success());
    path
}

fn interface(owner: &str, name: &str, id: &str) -> Value {
    json!({"op":"put_interface","id":id,"name":format!("{owner}.{name}"),"signature":SIG,"public_contract":{"local":"plain"}})
}

fn stage(server: &mut Server, owner: &str, dep: Option<(&str, &str)>) -> Result<Value> {
    let ws = server.call(
        "create_package",
        json!({"name":owner,"unified":true,
        "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION}),
    )?;
    let mut ops = vec![
        json!({"op":"put_contract","id":"plain","rules":[]}),
        json!({"op":"set_version","version":"1","expected_version":null}),
    ];
    let mut revision = json!(0);
    if let Some((slot, pin)) = dep {
        ops.push(json!({"op":"put_import","library":slot,"type":"native_package","version":pin}));
        for (name, _) in FORMS {
            ops.push(interface(slot, name, &format!("require_{name}")));
        }
        let retained = server.call(
            "apply_change_set",
            json!({"workspace_id":ws["workspace_id"],
            "expected_revision":0,"idempotency_key":"requirements","operations":ops}),
        )?;
        revision = retained["revision"].clone();
        ops = vec![json!({"op":"put_contract","id":"plain","rules":[]})];
    } else {
        ops.push(
            json!({"op":"put_import","library":"absent_darwin_probe","type":"shared_library_only"}),
        );
    }
    for (name, policy) in FORMS {
        let body = if let Some((slot, _)) = dep {
            json!(format!("{{ return unsafe {{ {slot}::{name}(cb, n) }}; }}"))
        } else {
            ops.push(json!({"op":"put_import","library":LIB,"type":policy}));
            json!({"foreign":{"library":LIB,"type":policy,"symbol":"dispatch","callingConvention":"C"}})
        };
        let api = format!("api_{name}");
        ops.extend([
            interface(owner, name, &api),
            json!({"op":"put_function","id":name,"signature":SIG,"canonical_body":body,
                "provided_contract":{"local":"plain"},"arch":"x86_64","os":"linux"}),
            json!({"op":"bind","interface":{"local":api},"implementation":{"local":name},
                "expected_implementation":null,"arch":"x86_64","os":"linux"}),
        ]);
        if dep.is_none() && name == "fixed" {
            ops.extend([json!({"op":"put_function","id":"darwin","signature":SIG,"arch":"aarch64","os":"macos",
                "canonical_body":{"foreign":{"library":"absent_darwin_probe","type":"shared_library_only","symbol":"dispatch","callingConvention":"C"}},
                "provided_contract":{"local":"plain"}}),
                json!({"op":"bind","interface":{"local":api},"implementation":{"local":"darwin"},
                    "expected_implementation":null,"arch":"aarch64","os":"macos"})]);
        }
        let export = match owner {
            "relay" => false,
            "archiveonly" => name == "fixed",
            "sharedonly" => name == "loaded",
            _ => true,
        };
        if export {
            ops.push(json!({"op":"put_export","interface":{"local":api},
                "declaration":{"abi":"linux-x86_64-sysv","symbol":format!("llmlang_c_{owner}_{name}")}}));
        }
    }
    let staged = server.call(
        "apply_change_set",
        json!({"workspace_id":ws["workspace_id"],
        "expected_revision":revision,"idempotency_key":"native","operations":ops}),
    )?;
    Ok(json!({"workspace_id":ws["workspace_id"],"expected_revision":staged["revision"]}))
}

fn candidate(scope: &Value) -> Value {
    let mut request = scope.clone();
    request["native_candidate"] =
        json!({"target":"linux-x86_64","artifact_kind":"c_shared","optimize":false});
    request
}

fn verify(server: &mut Server, scope: Value) -> Result<Value> {
    let response = server.call("verify_workspace", scope)?;
    assert_eq!(response["report"]["ok"], true, "{response}");
    Ok(response)
}

fn observe(root: &Path, built: &Value) {
    let client = root.join("caller.c");
    let binary = root.join("caller");
    fs::write(
        &client,
        "static int twice(int n) {return n*2;} int main(void) {
        return llmlang_c_client_fixed(twice,10)!=23 || llmlang_c_client_loaded(twice,10)!=27;
    }",
    )
    .unwrap();
    assert!(Command::new("cc")
        .args(["-Werror", "-include", built["header"].as_str().unwrap()])
        .arg(client)
        .arg(built["artifact"].as_str().unwrap())
        .arg("-o")
        .arg(&binary)
        .status()
        .unwrap()
        .success());
    assert!(Command::new(binary).status().unwrap().success());
}

#[test]
fn mixed_native_receipts() -> Result<()> {
    let state = private_state_directory();
    let open = || Server::open_with_store(state.path(), StateStore::File);
    let mut server = open()?;
    let vendor = stage(&mut server, "vendor", None)?;
    let dir = state.path().join("native-libraries/linux-x86_64");
    let request = candidate(&vendor);
    let mut darwin = request.clone();
    darwin["native_candidate"]["target"] = json!("macos-aarch64");
    assert_eq!(
        server.call("verify_workspace", darwin).unwrap_err().code,
        "UnsupportedProfile"
    );
    let archive = install(&dir, false, 3, "dispatch");
    assert!(server.call("verify_workspace", request.clone()).is_err());
    let shared = install(&dir, true, 7, "dispatch");
    let mut wrong_machine = fs::read(&shared)?;
    let saved_shared = wrong_machine.clone();
    wrong_machine[18..20].copy_from_slice(&183u16.to_le_bytes());
    fs::write(&shared, wrong_machine)?;
    let mismatch = server
        .call("verify_workspace", request.clone())
        .unwrap_err();
    assert!(mismatch.message.contains("target ABI"), "{mismatch}");
    fs::write(&shared, &saved_shared)?;
    let saved = fs::read(&archive)?;
    fs::rename(&archive, dir.join("hold"))?;
    assert!(server.call("verify_workspace", request.clone()).is_err());
    fs::rename(dir.join("hold"), &archive)?;
    for (dynamic, delta) in [(true, 7), (false, 3)] {
        install(&dir, dynamic, delta, "other");
        let error = server
            .call("verify_workspace", request.clone())
            .unwrap_err();
        assert!(error.message.contains("dispatch"), "{error}");
        install(&dir, dynamic, delta, "dispatch");
    }
    let checked = verify(&mut server, request)?;
    let vendor_inputs = &checked["native_candidate"]["build_inputs"];
    assert_eq!(
        vendor_inputs["native_resolutions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(vendor_inputs["bindings"].as_array().unwrap().len(), 2);
    drop(server);
    let mut server = open()?;
    install(&dir, false, 5, "dispatch");
    let stale = server.call("commit_workspace", vendor.clone()).unwrap_err();
    assert!(
        stale.message.contains("native candidate inputs changed"),
        "{stale}"
    );
    assert!(server.active_unified("vendor")?.is_none());
    fs::write(&archive, saved)?;
    let published = server.call("commit_workspace", vendor)?;
    let version = published["version_hash"].as_str().unwrap();
    let vendor_program = server.active_unified("vendor")?.unwrap().1;
    let other = publication::target_members(&server, vendor_program, native::MACOS_AARCH64, false)?;
    assert_eq!(other.foreign.len(), 1);
    let (impl_id, selected) = other.foreign.iter().next().unwrap();
    assert_eq!(selected.slot.library, "absent_darwin_probe");
    assert!(vendor_inputs["native_resolutions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["impl_hash"] != *impl_id));
    let relay = stage(&mut server, "relay", Some(("vendor", version)))?;
    let mut current = verify(&mut server, relay.clone())?;
    // The relay requested no native candidate. Its dependency checks alone
    // identify the providers, even before local process cases complete.
    let mut waiting = server
        .workspace(relay["workspace_id"].as_str().unwrap())?
        .clone();
    let pending = waiting.reports.get_mut(&waiting.revision).unwrap();
    pending["report"] = json!({"ok":false,"report":{"status":"PROCESS_CASES_PENDING"}});
    waiting.check_verified_selection(&current)?;
    let receipt = current["dependency_upgrade"]["checks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find_map(|check| check["implementation_proof"].get_mut("native_resolution"))
        .unwrap();
    assert!(receipt["identity"].is_string());
    receipt["identity"] = json!("ab".repeat(32));
    let error = waiting.check_verified_selection(&current).unwrap_err();
    assert!(
        error.message.contains("native provider selection changed"),
        "{error}"
    );
    let forwarded = server.call("commit_workspace", relay)?;
    let client = stage(
        &mut server,
        "client",
        Some(("relay", forwarded["version_hash"].as_str().unwrap())),
    )?;
    let report = verify(&mut server, candidate(&client))?;
    let inputs = &report["native_candidate"]["build_inputs"];
    let resolutions = inputs["native_resolutions"].as_array().unwrap();
    assert_eq!(resolutions.len(), 2);
    // Two direct and two relayed foreign obligations have distinct
    // evidence even though the only public contract is empty.
    let contexts = inputs["refinement_contexts"].as_array().unwrap();
    assert_eq!(contexts.len(), 4);
    assert_eq!(inputs["resolved_dependencies"].as_array().unwrap().len(), 2);
    for (linkage, file, policy) in [
        ("static", &archive, "static_library_only"),
        ("shared", &shared, "shared_library_only"),
    ] {
        let r = resolutions
            .iter()
            .find(|r| r["linkage"] == linkage)
            .unwrap();
        assert_eq!(r["type"], policy);
        assert_eq!(r["owners"], json!({"vendor":version}));
        assert_eq!(
            r["identity"],
            format!("{:x}", Sha256::digest(fs::read(file)?))
        );
        assert_eq!(
            r["contract"]["callbacks"][0]["spelling"],
            "CFunction<I32,I32>"
        );
        assert!(foreign_tail::selections(&report).contains(&r));
    }
    drop(server);
    let mut server = open()?;
    // A failed re-verification must not allow commit against a different
    // artifact once the missing transitive slot becomes available.
    fs::rename(&shared, dir.join("missing"))?;
    assert_eq!(
        server
            .call("verify_workspace", client.clone())
            .unwrap_err()
            .code,
        "VerificationFailed"
    );
    install(&dir, true, 9, "dispatch");
    let changed = server.call("commit_workspace", client.clone()).unwrap_err();
    assert!(
        changed.message.contains("native candidate inputs changed"),
        "{changed}"
    );
    assert!(server.active_unified("client")?.is_none());
    fs::write(&shared, saved_shared)?;
    server.call("commit_workspace", client)?;
    drop(server);
    let mut server = open()?;
    let replay = json!({"package_name":"client","target":"linux-x86_64","artifact_kind":"c_shared","expected_build_inputs":inputs});
    let built = server.call("build_package", replay.clone())?;
    assert_eq!(built["verification_status"], "unchecked");
    assert_eq!(built["build_inputs"], *inputs);
    let header = Path::new(built["header"].as_str().unwrap());
    assert_eq!(
        inputs["generated_header_sha256"],
        format!("{:x}", Sha256::digest(fs::read(header)?))
    );
    observe(state.path(), &built);
    let artifact = Path::new(built["artifact"].as_str().unwrap());
    let before = verification_runs::file_digest(artifact)?;
    for path in [
        "/refinement_contexts/0",
        "/generated_header_sha256",
        "/generated_source_sha256",
        "/rustc",
        "/native_compiler/compiler_sha256",
        "/native_compiler/verbose",
        "/target",
        "/resolved_dependencies/1/version_hash",
        "/native_resolutions/1/type",
        "/native_resolutions/0/contract/callbacks/0/contract/calling_convention",
    ] {
        let mut stale = replay.clone();
        *stale["expected_build_inputs"].pointer_mut(path).unwrap() = json!("changed");
        assert_eq!(
            server.call("build_package", stale).unwrap_err().code,
            "MissingDependency",
            "{path}"
        );
    }
    install(&dir, true, 9, "dispatch");
    assert_eq!(
        server.call("build_package", replay).unwrap_err().code,
        "MissingDependency"
    );
    assert_eq!(verification_runs::file_digest(artifact)?, before);
    observe(state.path(), &built);
    // A fresh selection is possible. Only the two edges relying on the
    // replaced shared provider should change their proof context.
    let changed = server.call("build_package", json!({
        "package_name":"client","target":"linux-x86_64","artifact_kind":"c_shared"
    }))?;
    let revised = &changed["build_inputs"];
    assert_eq!(revised["resolved_dependencies"], inputs["resolved_dependencies"]);
    let current = revised["refinement_contexts"].as_array().unwrap();
    assert_eq!(current.len(), 4);
    assert_eq!(contexts.iter().filter(|c| current.contains(c)).count(), 2);
    Ok(())
}

#[test]
fn native_candidate_filters_unreachable_policy() -> Result<()> {
    for (owner, selected, dynamic, linkage) in [
        ("archiveonly", "fixed", false, "static"),
        ("sharedonly", "loaded", true, "shared"),
    ] {
        let state = private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::File)?;
        let scope = stage(&mut server, owner, None)?;
        let dir = state.path().join("native-libraries/linux-x86_64");
        install(&dir, dynamic, 13, "dispatch");
        // The other Linux implementation and its import are present in
        // the package. Its artifact does not exist in the target scope.
        let report = verify(&mut server, candidate(&scope))?;
        let inputs = &report["native_candidate"]["build_inputs"];
        assert_eq!(inputs["bindings"].as_array().unwrap().len(), 1);
        assert_eq!(inputs["native_resolutions"].as_array().unwrap().len(), 1);
        assert_eq!(inputs["native_resolutions"][0]["linkage"], linkage);
        install(&dir, !dynamic, 19, "other");
        server.call("commit_workspace", scope)?;
        drop(server);
        let mut server = Server::open_with_store(state.path(), StateStore::File)?;
        let built = server.call(
            "build_package",
            json!({"package_name":owner,
            "target":"linux-x86_64","artifact_kind":"c_shared","expected_build_inputs":inputs}),
        )?;
        assert_eq!(built["build_inputs"], *inputs);
        let header = fs::read_to_string(built["header"].as_str().unwrap())?;
        for (name, _) in FORMS {
            assert_eq!(
                header.contains(&format!("llmlang_c_{owner}_{name}")),
                name == selected
            );
        }
        let caller = state.path().join("check.c");
        let binary = state.path().join("check");
        fs::write(
            &caller,
            format!(
                "static int twice(int x) {{return 2*x;}}
            int main(void) {{return llmlang_c_{owner}_{selected}(twice,10)!=33;}}"
            ),
        )?;
        assert!(Command::new("cc")
            .args(["-Werror", "-include", built["header"].as_str().unwrap()])
            .arg(caller)
            .arg(built["artifact"].as_str().unwrap())
            .arg("-o")
            .arg(&binary)
            .status()?
            .success());
        assert!(Command::new(binary).status()?.success());
    }
    Ok(())
}

#[test]
fn mixed_native_staging_requires_the_lowered_slots() -> Result<()> {
    use llmlang_spg::unified_imports::ImportType;
    let state = private_state_directory();
    let mut server = Server::open(state.path())?;
    let dir = state.path().join("native-libraries/linux-x86_64");
    install(&dir, false, 3, "dispatch");
    install(&dir, true, 7, "dispatch");
    let vendor = stage(&mut server, "vendor", None)?;
    server.call("commit_workspace", vendor)?;
    let program = server.active_unified("vendor")?.unwrap().1;
    let target = native::LINUX_X86_64;
    let members = publication::target_members(&server, program, target, true)?;
    let dependencies = server.selected_providers(&members)?;
    let graph = members.capability_graph(&server, program, target, true)?;
    let proofs = dependency_upgrade::build_refinements(
        &server, program, &dependencies, target, &members, &graph["digest"],
    )?;
    let mut package = server.combine_selected(program, &dependencies)?;
    let (mut output, _) = server.native_output_selected(
        program,
        &mut package,
        target,
        true,
        RuntimeProfile::Auto,
        None,
        Some((&dependencies, members)),
        None,
        None,
    )?;
    assert_eq!(output.native_slots.len(), 2);
    proofs.check_native(&output)?;
    // These are direct native exports. Even a valid lowered declaration
    // gives no authority to add an unproved copy or callback application.
    let key = output.native_slots.keys().next().unwrap().clone();
    let caller = "ab".repeat(32);
    let original = output.native_resolutions[&key].clone();
    let mut read = original.clone();
    read.record_reads.insert(caller.clone(), vec![]);
    let mut record = original.clone();
    record.record_callbacks.insert(caller.clone(), BTreeMap::new());
    let mut pointer = original.clone();
    pointer.pointer_callbacks.insert(caller, BTreeMap::new());
    for bad in [read, record, pointer] {
        output.native_resolutions.insert(key.clone(), bad);
        let error = proofs.check_native(&output).unwrap_err();
        assert_eq!(error.code, "MissingDependency");
        assert!(error.message.contains("unproved native caller plan"));
    }
    output.native_resolutions.insert(key, original);
    let scratch = tempfile::tempdir_in(state.path())?;
    let stage = |o: &native::Output| {
        c_abi::stage_archives(o, Some(state.path()), scratch.path(), target).map(drop)
    };
    assert!(c_abi::stage_archives(
        &output,
        Some(state.path()),
        scratch.path(),
        native::MACOS_AARCH64
    )
    .is_err());
    for (key, slot) in output.native_slots.clone() {
        // Both providers still exist. Neither can supply an absent receipt.
        let original = output.native_resolutions.remove(&key).unwrap();
        assert!(unified_native::receipt(&output).is_err());
        assert!(stage(&output)
            .unwrap_err()
            .message
            .contains("missing or unexpected"));
        let mut policy = original.clone();
        policy.kind = match slot.kind {
            ImportType::StaticLibraryOnly => ImportType::StaticLibraryFirst,
            _ => ImportType::SharedLibraryFirst,
        };
        let mut unknown = original.clone();
        unknown.contract.calling_convention = "stdcall";
        let mut convention = original.clone();
        convention.contract.calling_convention = llmlang_spg::abi_contract::WIN64_CALLING_CONVENTION;
        let mut callback = original.clone();
        callback.contract.callbacks[0].contract.calling_convention = "stdcall";
        for bad in [policy, unknown, convention, callback] {
            output.native_resolutions.insert(key.clone(), bad);
            assert!(stage(&output)
                .unwrap_err()
                .message
                .contains("inconsistent native"));
        }
        let sidecar = original
            .path
            .with_extension(if original.linkage == "static" {
                "a.native.json"
            } else {
                "so.native.json"
            });
        fs::write(&sidecar, b"{}")?;
        assert!(unified_native::inventory::recheck_metadata(&original).is_err());
        fs::remove_file(&sidecar)?;
        unified_native::inventory::recheck_metadata(&original)?;
        output.native_resolutions.insert(key, original);
    }
    stage(&output)?;
    Ok(())
}

#[test]
fn switched_native_commit_preserves_verified_selection() -> Result<()> {
    for store in [StateStore::File, StateStore::Sqlite] {
        let dir = private_state_directory();
        let root = dir.path();
        let libs = root.join("native-libraries/linux-x86_64");
        install(&libs, false, 3, "dispatch");
        install(&libs, true, 7, "dispatch");
        let mut server = Server::open_with_store(root, store)?;
        let source = stage(&mut server, "vendor", None)?;
        let vendor = server.call("commit_workspace", source)?;
        let client = stage(
            &mut server,
            "client",
            Some(("vendor", vendor["version_hash"].as_str().unwrap())),
        )?;
        server.call("commit_workspace", client)?;
        let open = |s: &mut Server| s.call("open_workspace", json!({"package_name":"client"}));
        let rival = open(&mut server)?;
        let rival_scope = json!({"workspace_id":rival["workspace_id"],"expected_revision":0});
        verify(&mut server, candidate(&rival_scope))?;
        let edit = open(&mut server)?;
        let key = edit["workspace_id"].as_str().unwrap();
        let api = edit["exports"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == "client.loaded")
            .unwrap()["interface_hash"]
            .clone();
        let staged = server.call(
            "apply_change_set",
            json!({
                "workspace_id": key, "expected_revision":0, "idempotency_key":"remove",
                "operations":[{"op":"remove_export","interface":api}]
            }),
        )?;
        let args = json!({"workspace_id":key,"expected_revision":staged["revision"]});
        let report = verify(&mut server, candidate(&args))?;
        assert_eq!(
            report["native_candidate"]["build_inputs"]["native_resolutions"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(foreign_tail::selections(&report).len(), 2);
        let predecessor = server.state.clone();
        drop(server);
        transaction_tests::interrupt(
            root,
            "publication-switched",
            json!({
                "sqlite":store == StateStore::Sqlite,"tool":"commit_workspace","args":args
            }),
        );
        let mut server = Server::open_state(root, store)?;
        let valid = server.storage.pending()?.unwrap();
        for field in ["candidate", "resolution", "providers"] {
            let mut broken = valid.clone();
            let winner = broken.state.workspaces.get_mut(key).unwrap();
            let report = winner.reports.get_mut(&winner.revision).unwrap();
            match field {
                "candidate" => {
                    report["native_candidate"]["build_inputs"]["native_resolutions"][0]
                        ["identity"] = json!("ab".repeat(32));
                }
                "resolution" => {
                    report["dependency_upgrade"]["checks"][0]["implementation_proof"]
                        ["native_resolution"]["identity"] = json!("cd".repeat(32));
                }
                _ => report["dependency_upgrade"]["providers"] = json!({}),
            }
            server.storage.save_pending(broken)?;
            drop(server);
            let error = Server::open_with_store(root, store).err().expect(field);
            assert!(error.message.contains("journal"), "{field}: {error}");
            server = Server::open_state(root, store)?;
            assert!(server.state == predecessor && server.storage.has_pending()?);
        }
        server.storage.save_pending(valid)?;
        drop(server);
        let mut server = Server::open_with_store(root, store)?;
        assert!(!server.storage.has_pending()?);
        assert_eq!(
            server
                .call("commit_workspace", rival_scope)
                .unwrap_err()
                .code,
            "Conflict"
        );
        let built = server.call(
            "build_package",
            json!({
                "package_name":"client", "target":"linux-x86_64","artifact_kind":"c_shared",
                "expected_build_inputs":report["native_candidate"]["build_inputs"],
            }),
        )?;
        assert_eq!(
            built["build_inputs"],
            report["native_candidate"]["build_inputs"]
        );
    }
    Ok(())
}

/// Inventory the ordinary Linux build graph without compiling every dependent.
/// Load exact checked-in snapshots only in this disposable graph fixture.
#[cfg(any())]
#[test]
#[ignore = "requires the maintained Linux package catalog"]
fn usize_feature_consumers() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let catalog: Value = serde_json::from_slice(
        &fs::read(root.join("tests/fixtures/maintained_feature_profiles.json")).unwrap(),
    ).unwrap();
    let state = private_state_directory();
    let mut server = Server::open(state.path())?;
    let mut syscalls = BTreeMap::new();
    let target = native::LINUX_X86_64;
    let paths = catalog["profiles"]["current"].as_array().unwrap();
    for path in paths {
        let path = path.as_str().unwrap();
        // The Darwin adapter and independent math library have no Linux syscall edges.
        if matches!(path, "packages/darwin_io" | "packages/libm") {
            continue;
        }
        let (program, id) = Server::load_snapshot(&root.join("../..").join(path))?;
        assert_eq!(catalog["pins"][path], Server::unified_version_hash(&program)?);
        let name = program.name.clone();
        server.state.activate(&id, program);
        let program = server.active_unified(&name)?.unwrap().1;
        if name == "syscalls" {
            for (interface, binding) in Server::native_catalog(program)? {
                let (_, pin) = binding.select(target, &program.tables["functions"])?;
                syscalls.insert(pin.to_owned(), interface);
            }
        }
        let members = publication::target_members(&server, program, target, false)?;
        let graph = members.capability_graph(&server, program, target, false)?;
        let inventory = &graph["inventory"];
        assert_eq!(graph["digest"], hash(&("adr-076/selected-graph/v1", inventory))?);
        let mut affected = BTreeSet::new();
        for (owner, info) in inventory["owners"].as_object().unwrap() {
            if !owner.starts_with("syscalls[") {
                continue;
            }
            for (pin, row) in info["functions"].as_object().unwrap() {
                assert_eq!(row["status"], "complete", "{path} {}: {row}", syscalls[pin]);
                assert_eq!(row["diagnostics"], json!([]));
                assert_eq!(row["direct_features"], json!(["lang.type.i64", "lang.type.u64"]));
                affected.insert(syscalls[pin].as_str());
            }
        }
        let expected: &[&str] = match name.as_str() {
            "syscalls" => &["syscalls.close", "syscalls.dup", "syscalls.dup3", "syscalls.fchmod",
                "syscalls.fcntl", "syscalls.fstat", "syscalls.fsync", "syscalls.ftruncate",
                "syscalls.lseek", "syscalls.open", "syscalls.openat", "syscalls.read",
                "syscalls.stat", "syscalls.write"],
            "libc" => &["syscalls.close", "syscalls.dup", "syscalls.dup3", "syscalls.fchmod",
                "syscalls.fsync", "syscalls.ftruncate", "syscalls.lseek"],
            "stdlib" => &["syscalls.close", "syscalls.fcntl", "syscalls.fstat", "syscalls.lseek",
                "syscalls.openat", "syscalls.read", "syscalls.stat", "syscalls.write"],
            // The framing reader opens a file, including the path and descriptor
            // metadata checks that guard the selected open operation.
            "bootstrap_spg_framing" => &["syscalls.close", "syscalls.fcntl", "syscalls.fstat",
                "syscalls.openat", "syscalls.read", "syscalls.stat", "syscalls.write"],
            "bootstrap_rust_compiller" | "bootstrap_scalar_stdio" | "0003-calculator" =>
                &["syscalls.close", "syscalls.fcntl", "syscalls.read", "syscalls.write"],
            "0001-hello-world" | "0002-echo" =>
                &["syscalls.close", "syscalls.fcntl", "syscalls.write"],
            "0009-syscall-hello-world" => &["syscalls.write"],
            _ => &[],
        };
        assert_eq!(affected, expected.iter().copied().collect(), "{path}");
    }
    assert!(!syscalls.is_empty());
    Ok(())
}
