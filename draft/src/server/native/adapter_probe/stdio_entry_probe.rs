//! Check the shipped LLMLang entry with the restored Linux stdlib.

use super::*;
use llmlang_spg::canonical_ast::stdio_entry::StdioEntry;
use std::process::Stdio;

/// Recover the original source and exact interfaces and exercise the compared caller.
pub(super) fn run(
    server: &mut Server,
    directory: &Path,
    built: &Value,
    version: &Value,
) -> Result<()> {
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
    let mut operations = vec![json!({"op": "put_contract", "id": "plain", "rules": []})];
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
    let declarations = retain_declarations(server, &dependency, &provider)?;
    let prepared = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": declarations["revision"], "idempotency_key": "hello-stdlib-prototypes", "operations": operations}))?;
    let proposal = |key: &str, source: &str| {
        json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": prepared["revision"], "idempotency_key": key, "operations": [
            {"op": "put_function", "id": "main", "signature": prototype, "canonical_body": source,
                "provided_contract": prepared["identities"]["plain"], "arch": "x86_64", "os": "linux"}
        ]})
    };
    let refused = server
        .call(
            "apply_change_set",
            proposal("hello-exact-providers", source),
        )
        .unwrap_err();
    assert!(
        refused
            .message
            .contains("requires checked executable admission"),
        "{refused}"
    );
    let report = &refused.verification.expect("hosted stdio diagnostic")["stdio_entry"];
    assert_eq!(
        report["status"], "REQUIRES_EXECUTABLE_ADMISSION",
        "{report}"
    );
    assert_eq!(
        report["evidence"]["status"], "CHECKED_CONDITIONAL",
        "{report}"
    );
    assert_eq!(
        &report["evidence"]["stdlib"]["version_hash"], version,
        "{report}"
    );
    let candidate: SemanticFunction = serde_json::from_value(report["candidate"].clone())?;
    candidate.validate().map_err(validation)?;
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

    let mut stale = server
        .workspace(workspace["workspace_id"].as_str().expect("workspace id"))?
        .program
        .clone();
    for import in stale
        .tables
        .get_mut("imports")
        .expect("import table")
        .values_mut()
    {
        import["version"] = json!("ff".repeat(32));
    }
    let rejected = crate::stdio_entry::with_selection(
        server,
        &stale,
        crate::invalid("check stale stdlib").with_verification(json!({"stdio_entry": report})),
    );
    let diagnostic = &rejected.verification.expect("stale stdlib diagnostic")["stdio_entry"];
    assert_eq!(diagnostic["status"], "UNRESOLVED", "{diagnostic}");
    assert!(diagnostic.get("evidence").is_none());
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
    run_native(directory, built, &entry, &report["evidence"]["native"])
}

/// Retain the nominal signature declarations by their original unified identities.
fn retain_declarations(
    server: &mut Server,
    workspace: &Value,
    provider: &llmlang_spg::Package,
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
    let constants: BTreeSet<_> = records
        .iter()
        .flat_map(|(_, row)| {
            row["canonical_declaration"]["fields"]
                .as_array()
                .expect("nominal record fields")
                .iter()
                .filter_map(|field| field["type"]["constant_hash"].as_str())
        })
        .collect();
    let operations: Vec<_> = constants
        .iter()
        .map(|pin| {
            let row = &provider.tables["constants"][*pin];
            let declaration = &row["canonical_declaration"];
            json!({"op": "put_enum", "id": format!("enum_{pin}"), "name": row["name"],
            "copy_policy": declaration["copy_policy"], "variants": declaration["variants"]})
        })
        .collect();
    let mut forged = operations[0].clone();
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
        let output = Command::new(&binary).arg("ignored").output()?;
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stdout, b"Hello, world!\n");
        assert!(output.stderr.is_empty());
        let full = fs::OpenOptions::new().write(true).open("/dev/full")?;
        let readonly = fs::File::open("/dev/null")?;
        for sink in [full, readonly] {
            let output = Command::new(&binary).stdout(Stdio::from(sink)).output()?;
            assert_eq!(output.status.code(), Some(1));
            assert!(output.stderr.is_empty());
        }
    }
    Ok(())
}
