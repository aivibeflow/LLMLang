//! Check the shipped LLMLang entry with the restored Linux stdlib.

use super::*;
use llmlang_spg::canonical_ast::stdio_entry::StdioEntry;
use std::process::Stdio;

/// Recover the original source and exact interfaces and exercise the compared caller.
pub(super) fn run(
    server: &mut Server,
    directory: &Path,
    built: &Value,
    stdlib: &Value,
    dependencies: [&Path; 2],
) -> Result<()> {
    let version = &stdlib["version_hash"];
    let historical = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/0001-hello-world");
    let original = llmlang_spg::load(
        &historical,
        crate::VERSIONS,
        llmlang_spg::LoadOptions::default(),
    )
    .map_err(validation)?;
    let row = &original.tables["functions"]
        ["d410c6577582f3ae3d005fe518b1a0a328fb5c84887350d0f61c04b7b06026e3"];
    let signature = original.function_signature(row).map_err(validation)?;
    let prototype = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .expect("archived hello-world body");
    let (_, provider) = server.active_unified("stdlib")?.expect("restored stdlib");
    let provider = provider.package();
    let rules: Vec<_> = original.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == row["provided_contract_hash"])
        .map(|rule| json!({"kind": rule["kind"], "predicate": rule["predicate"]}))
        .collect();
    assert_eq!(rules.len(), 5);
    let mut operations = vec![
        json!({"op": "put_contract", "id": "plain", "rules": []}),
        json!({"op": "put_contract", "id": "process", "rules": rules}),
    ];
    for (id, name) in [
        ("stdout", "stdlib.io.stdout"),
        ("write", "stdlib.io.write_all"),
    ] {
        let interface = provider.tables["interfaces"]
            .values()
            .find(|row| row["name"] == name)
            .expect("cold selected stdio interface");
        let signature = provider.function_signature(interface).map_err(validation)?;
        let text = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
        operations.push(json!({"op": "put_interface", "id": id, "name": name,
            "signature": text, "public_contract": {"local": "plain"}}));
    }
    let workspace = server.call(
        "create_package",
        json!({"name": "0001-hello-world",
        "unified": true, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION}),
    )?;
    let dependency = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": workspace["revision"], "idempotency_key": "hello-pinned-provider", "operations": [
            {"op": "put_import", "library": "stdlib", "type": "native_package", "version": version}
        ]}))?;
    let declarations = retain_declarations(server, &dependency, &provider, &[])?;
    let prepared = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": declarations["revision"], "idempotency_key": "hello-stdlib-prototypes", "operations": operations}))?;
    let proposal = |key: &str, source: &str| {
        json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": prepared["revision"], "idempotency_key": key, "operations": [
            {"op": "put_function", "id": "main", "signature": prototype, "canonical_body": source,
                "provided_contract": prepared["identities"]["process"], "arch": "x86_64", "os": "linux"},
            {"op": "put_interface", "id": "entry", "name": "0001-hello-world.main", "signature": prototype,
                "public_contract": prepared["identities"]["process"]},
            {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                "expected_implementation": null, "arch": "x86_64", "os": "linux"},
            {"op": "set_entry_point", "implementation": {"local": "main"}, "expected_implementation": null}
        ]})
    };
    let altered = source.replace("&mut output", "&output");
    assert_ne!(altered, source);
    let rejected = server
        .call(
            "apply_change_set",
            proposal("hello-changed-file-borrow", &altered),
        )
        .unwrap_err();
    assert!(
        rejected.message.contains("changed its File borrow"),
        "{rejected}"
    );

    let staged = server
        .call(
            "apply_change_set",
            proposal("hello-exact-providers", source),
        )
        .expect("stage the exact hosted hello-world");
    let id = staged["identities"]["main"]
        .as_str()
        .expect("authored entry identity");
    let scope =
        json!({"workspace_id": workspace["workspace_id"], "expected_revision": staged["revision"]});
    let pending = server
        .call("verify_workspace", scope.clone())
        .expect("inspect pending hello-world cases");
    assert_eq!(pending["report"]["ok"], false, "{pending}");
    assert_eq!(
        pending["report"]["report"]["status"], "PROCESS_CASES_PENDING",
        "{pending}"
    );
    let mut execute = scope;
    execute["run_process_cases"] = json!(true);
    let verified = server
        .call("verify_workspace", execute.clone())
        .expect("run shipped hello-world cases");
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    assert_eq!(
        verified["report"]["report"]["stdio_entry_native_source"],
        "CHECKED_CONDITIONAL"
    );
    assert_process_cases(&verified, &rules);
    let report = &verified["report"]["report"]["stdio_entry"][id];
    assert_eq!(report["status"], "CHECKED_CONDITIONAL", "{report}");
    assert_eq!(&report["stdlib"]["version_hash"], version, "{report}");
    let program = &server
        .workspace(workspace["workspace_id"].as_str().expect("workspace id"))?
        .program;
    let candidate =
        SemanticFunction::from_row(id, &program.tables["functions"][id]).map_err(validation)?;
    let entry = StdioEntry::from_body(&candidate.canonical_body).map_err(validation)?;
    assert_eq!(
        entry.stdout.required_interface_hash,
        prepared["identities"]["stdout"]
    );
    assert_eq!(
        entry.write.required_interface_hash,
        prepared["identities"]["write"]
    );
    assert_eq!(entry.bytes, b"Hello, world!\n");
    run_native(directory, built, &entry, &report["native"])?;

    let published = server
        .call("commit_workspace", execute)
        .expect("publish verified hello-world");
    let (_, program) = server
        .active_unified("0001-hello-world")?
        .expect("published hello-world");
    let root = crate::tests::private_state_directory();
    let mut cold = Server::open_with_store(root.path(), crate::StateStore::File)?;
    let archive = json!({"path": published["package_path"]});
    assert_eq!(
        cold.call("import_package", archive.clone())
            .unwrap_err()
            .code,
        "MissingDependency"
    );
    for dependency in dependencies {
        cold.call("import_package", json!({"path": dependency}))?;
    }
    cold.call("import_package", json!({"path": stdlib["package_path"]}))?;

    let mut stale = program.clone();
    let rows = stale
        .tables
        .get_mut("verification_obligations")
        .expect("obligation table");
    let key = rows
        .iter()
        .find(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == id)
        .expect("stored main edge")
        .0
        .clone();
    let mut changed = rows.remove(&key).expect("stored main call obligation");
    changed
        .as_object_mut()
        .expect("obligation object")
        .remove("obligation_hash");
    changed["verification_context_hash"] = json!("ff".repeat(32));
    let forged = crate::hash(&("llmlang-verification-obligation/v1", &changed))?;
    changed["obligation_hash"] = json!(forged);
    rows.insert(forged, changed);
    stale
        .tables
        .get_mut("verification_runs")
        .expect("verification runs")
        .retain(|_, run| run["obligation_hash"] != key);
    let substitute = root.path().join("stale-hello-world");
    llmlang_spg::save(
        &substitute,
        &stale.package(),
        llmlang_spg::SaveOptions {
            write_text_dump: false,
        },
    )
    .map_err(validation)?;
    crate::publication_storage::write_package_metadata(&substitute, &stale)?;
    let refused = cold
        .call("import_package", json!({"path": substitute}))
        .unwrap_err();
    assert!(
        refused
            .message
            .contains("call obligations disagree with the resolved source"),
        "{refused}"
    );
    assert!(cold.active_unified("0001-hello-world")?.is_none());

    let restored = cold
        .call("import_package", archive)
        .expect("restore verified hello-world");
    assert_eq!(restored["version_hash"], published["version_hash"]);
    let request = |pin| {
        json!({"package_name": "0001-hello-world", "target": "linux-x86_64",
        "expected_version_hash": restored["version_hash"], "expected_imports": {"stdlib:native_package": pin}})
    };
    let wrong = cold
        .call("build_package", request(json!("ff".repeat(32))))
        .unwrap_err();
    assert_eq!(wrong.code, "MissingDependency", "{wrong}");
    assert!(wrong.message.contains("recorded build inputs"), "{wrong}");
    let built = cold
        .call("build_package", request(version.clone()))
        .expect("build restored LLMLang main");
    let release = cold.call("build_package", {
        let mut release = request(version.clone());
        release["optimize"] = json!(true);
        release
    })?;
    let packages = [
        ("builtin", dependencies[0]),
        ("syscalls", dependencies[1]),
        (
            "stdlib",
            Path::new(
                stdlib["package_path"]
                    .as_str()
                    .expect("published stdlib path"),
            ),
        ),
        (
            "0001-hello-world",
            Path::new(
                published["package_path"]
                    .as_str()
                    .expect("published hello-world path"),
            ),
        ),
    ];
    let checkout = git_package_checkout(directory, &packages)?;
    replay_git(
        &checkout,
        &published,
        version,
        &rules,
        [&built["build_inputs"], &release["build_inputs"]],
    )
}

/// Commit only the generated package archives and extract their tracked bytes into a clean tree.
pub(super) fn git_package_checkout(
    directory: &Path,
    packages: &[(&str, &Path)],
) -> Result<std::path::PathBuf> {
    let parent = tempfile::tempdir_in(directory)?;
    let source = parent.path().join("source");
    fs::create_dir(&source)?;
    let git = || {
        let mut command = Command::new("git");
        command.current_dir(&source).args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.attributesFile=/dev/null",
            "-c",
            "commit.gpgsign=false",
        ]);
        command
    };
    run_build_tool(git().args(["init", "--quiet", "--template="]))?;
    for (name, archive) in packages {
        crate::upgrade::copy_package_entry(archive, &source.join(name))?;
    }
    run_build_tool(git().args(["add", "--force", "--", "."]))?;
    run_build_tool(git().args([
        "-c",
        "user.name=LLMLang",
        "-c",
        "user.email=llmlang@example.invalid",
        "commit",
        "--quiet",
        "-m",
        "Record the Linux I/O package archives",
    ]))?;
    let archive = parent.path().join("packages.tar");
    run_build_tool(
        git()
            .args(["archive", "--format=tar"])
            .arg("--output")
            .arg(&archive)
            .arg("HEAD"),
    )?;
    let checkout = directory.join("stdio-git-checkout");
    fs::create_dir(&checkout)?;
    run_build_tool(
        Command::new("tar")
            .args(["-xf"])
            .arg(&archive)
            .current_dir(&checkout),
    )?;
    Ok(checkout)
}

/// Restore the Git archives into both empty stores, replay exact receipts, and run the published program.
fn replay_git(
    checkout: &Path,
    published: &Value,
    stdlib_version: &Value,
    rules: &[Value],
    receipts: [&Value; 2],
) -> Result<()> {
    for store in [crate::StateStore::File, crate::StateStore::Sqlite] {
        let root = crate::tests::private_state_directory();
        let mut cold = Server::open_with_store(root.path(), store)?;
        let entry = json!({"path": checkout.join("0001-hello-world")});
        assert_eq!(cold.call("inspect_spg", json!({}))?["packages"], json!([]));
        assert_eq!(
            cold.call("import_package", entry.clone()).unwrap_err().code,
            "MissingDependency"
        );
        for name in ["builtin", "syscalls", "stdlib"] {
            cold.call("import_package", json!({"path": checkout.join(name)}))?;
        }
        let restored = cold.call("import_package", entry)?;
        assert_eq!(restored["version_hash"], published["version_hash"]);
        assert_eq!(restored["imports"], published["imports"]);

        let workspace = cold.call(
            "open_workspace",
            json!({"package_name": "0001-hello-world"}),
        )?;
        let tested = cold.call(
            "verify_workspace",
            json!({"workspace_id": workspace["workspace_id"],
            "expected_revision": workspace["revision"], "run_process_cases": true}),
        )?;
        assert_process_cases(&tested, rules);

        for (optimize, expected) in [false, true].into_iter().zip(receipts) {
            let request = json!({
                "package_name": "0001-hello-world", "target": "linux-x86_64", "optimize": optimize,
                "expected_version_hash": restored["version_hash"],
                "expected_imports": {"stdlib:native_package": stdlib_version},
                "expected_build_inputs": expected,
            });
            let mut stale = request.clone();
            stale["expected_build_inputs"]["generated_source_sha256"] = json!("ff".repeat(32));
            assert_eq!(
                cold.call("build_package", stale).unwrap_err().code,
                "MissingDependency"
            );
            let built = cold.call("build_package", request)?;
            assert_eq!(&built["build_inputs"], expected);
            observe(Path::new(
                built["artifact"]
                    .as_str()
                    .expect("restored hello-world artifact"),
            ))?;
        }
    }
    Ok(())
}

/// Compare the observed process case identities and their declared predicates with the original rules.
fn assert_process_cases(report: &Value, rules: &[Value]) {
    assert_eq!(report["report"]["ok"], true, "{report}");
    let observed = report["report"]["report"]["process_cases"]
        .as_array()
        .expect("process observations");
    assert_eq!(observed.len(), rules.len());
    for rule in rules {
        let predicate = &rule["predicate"];
        assert!(
            observed
                .iter()
                .any(|case| case["case"] == *predicate && case["status"] == "PASSED"),
            "missing passing process observation for {predicate}: {observed:?}"
        );
    }
}

/// Retain the nominal signature declarations by their original unified identities.
pub(super) fn retain_declarations(
    server: &mut Server,
    workspace: &Value,
    provider: &llmlang_spg::Package,
    additional_enums: &[&str],
) -> Result<Value> {
    let records: Vec<_> = ["stdlib.File", "stdlib.TransferError"]
        .into_iter()
        .map(|name| {
            provider.tables["structures"]
                .iter()
                .find(|(_, row)| row["canonical_declaration"]["name"] == name)
                .expect("restored File signature declaration")
        })
        .collect();
    let mut constants: BTreeSet<_> = records
        .iter()
        .flat_map(|(_, row)| {
            row["canonical_declaration"]["fields"]
                .as_array()
                .expect("nominal record fields")
                .iter()
                .filter_map(|field| field["type"]["constant_hash"].as_str())
        })
        .collect();
    for name in additional_enums {
        let (pin, _) = provider.tables["constants"]
            .iter()
            .find(|(_, row)| row["name"] == *name)
            .expect("restored stdio outcome declaration");
        constants.insert(pin);
    }
    let operations: Vec<_> = constants
        .iter()
        .map(|pin| {
            let row = &provider.tables["constants"][*pin];
            let declaration = &row["canonical_declaration"];
            json!({"op": "put_enum", "id": format!("enum_{pin}"), "name": row["name"],
            "copy_policy": declaration["copy_policy"], "variants": declaration["variants"]})
        })
        .collect();
    let mut forged = operations
        .iter()
        .find(|operation| additional_enums.first().is_some_and(|name| operation["name"] == *name))
        .unwrap_or(&operations[0])
        .clone();
    forged["variants"]
        .as_array_mut()
        .expect("variants")
        .push(json!({"name": "Invented", "payload": []}));
    let rejected = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": workspace["revision"], "idempotency_key": "hello-forged-enum", "operations": [forged]})).unwrap_err();
    assert!(
        rejected
            .message
            .contains("constant declaration must belong"),
        "{rejected}"
    );
    let enums = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": workspace["revision"], "idempotency_key": "hello-retained-enums", "operations": operations}))?;
    for pin in constants {
        assert_eq!(enums["identities"][format!("enum_{pin}")], pin);
    }
    let operations: Vec<_> = records
        .iter()
        .map(|(pin, row)| {
            let source = &row["canonical_declaration"];
            let mut operation = json!({"op": "put_structure", "id": format!("record_{pin}"),
            "name": source["name"], "copy_policy": source["copy_policy"],
            "fields": source["fields"], "parents": source["parents"]});
            for property in ["resource", "cleanup"] {
                if let Some(value) = source.get(property) {
                    operation[property] = value.clone();
                }
            }
            operation
        })
        .collect();
    let declarations = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": enums["revision"], "idempotency_key": "hello-retained-records", "operations": operations}))?;
    for (pin, _) in records {
        assert_eq!(declarations["identities"][format!("record_{pin}")], *pin);
    }
    Ok(declarations)
}

/// Run the same exact-provider comparison at O0 and O3 with three independent sinks.
fn run_native(directory: &Path, built: &Value, entry: &StdioEntry, evidence: &Value) -> Result<()> {
    let stdout = evidence["stdout"]
        .as_str()
        .expect("checked stdout implementation");
    let write = evidence["write_all"]
        .as_str()
        .expect("checked write_all implementation");
    let source = evidence["rust_source"]
        .as_str()
        .expect("checked generated entry");
    assert_eq!(evidence["status"], "CHECKED_RUST_COMPARISON");
    let item: syn::ItemFn = syn::parse_str(source).map_err(validation)?;
    for (original, altered) in [
        ("& mut output", "& output"),
        ("return Ok (1)", "return Ok (0)"),
    ] {
        let changed = source.replace(original, altered);
        assert_ne!(changed, source);
        assert!(crate::stdio_entry::check_item(
            entry,
            stdout,
            write,
            &syn::parse_str(&changed).map_err(validation)?
        )
        .is_err());
    }
    let acquire = super::source_symbol(stdout);
    let write = super::source_symbol(write);
    let rust = directory.join("stdio-entry-comparison.rs");
    let binary = directory.join("stdio-entry-comparison");
    let library = directory.join("libstdio_entry.rlib");
    fs::copy(
        built["artifact"].as_str().expect("cold stdlib artifact"),
        &library,
    )?;
    fs::write(
        &rust,
        quote! {
            use stdio_entry::{#acquire, #write, LlmlangError};
            #item
            fn main() { std::process::exit(checked_stdio_entry().unwrap()); }
        }
        .to_string(),
    )?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        run_build_tool(
            Command::new(&rustc)
                .args([
                    "--edition=2021",
                    "--target",
                    "x86_64-unknown-linux-gnu",
                    "-C",
                    opt,
                    "--extern",
                ])
                .arg(format!("stdio_entry={}", library.display()))
                .arg(&rust)
                .arg("-o")
                .arg(&binary),
        )?;
        observe(&binary)?;
    }
    Ok(())
}

/// Compare exact bytes and status on success, write failure, and acquisition failure.
fn observe(binary: &Path) -> Result<()> {
    let output = Command::new(binary).arg("ignored").output()?;
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"Hello, world!\n");
    assert!(output.stderr.is_empty());
    let full = fs::OpenOptions::new().write(true).open("/dev/full")?;
    let readonly = fs::File::open("/dev/null")?;
    for sink in [full, readonly] {
        let output = Command::new(binary).stdout(Stdio::from(sink)).output()?;
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stderr.is_empty());
    }
    Ok(())
}
