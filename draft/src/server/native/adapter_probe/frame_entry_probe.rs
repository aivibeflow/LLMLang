//! Recheck the stock framed entry against a cold restored Linux I/O publication.

use super::*;

const FRAME: &str = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
const COMPILER: &str = "bootstrap_rust_compiller";
const IO: [&str; 4] = [
    "stdlib.io.stdin",
    "stdlib.io.read",
    "stdlib.io.stdout",
    "stdlib.io.write_all",
];
const FRAME_ENUMS: [&str; 2] = ["stdlib.ReadOutcome", "stdlib.IoError"];

/// Check exact prototype replay and rejection of the remaining unproved entry.
pub(super) fn check(
    historical_stdlib: &llmlang_spg::Package,
    stdlib: &Value,
    dependencies: [&Path; 2],
) -> Result<()> {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let original = llmlang_spg::load(
        &packages.join(crate::bootstrap_tokens::ARCHIVE),
        crate::VERSIONS,
        llmlang_spg::LoadOptions::default(),
    )
    .map_err(validation)?;
    let row = &original.tables["functions"][FRAME];
    let signature = original.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .expect("archived run_frame body")
        .replace("Usize", "USize");
    let prototype = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    assert_eq!(prototype, "() -> U8");

    for store in [crate::StateStore::File, crate::StateStore::Sqlite] {
        let root = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(root.path(), store)?;
        for path in dependencies {
            server.call("import_package", json!({"path": path}))?;
        }
        let restored = server.call("import_package", json!({"path": stdlib["package_path"]}))?;
        assert_eq!(restored["version_hash"], stdlib["version_hash"]);
        let (_, provider) = server.active_unified("stdlib")?.expect("restored stdlib");
        let provider = provider.package();
        let mut selected_source = source.clone();
        for name in FRAME_ENUMS {
            let (prior, _) = historical_stdlib.tables["constants"]
                .iter()
                .find(|(pin, row)| row["name"] == name && source.contains(pin.as_str()))
                .expect("archived frame enum");
            let (selected, _) = provider.tables["constants"]
                .iter()
                .find(|(_, row)| row["name"] == name)
                .expect("restored frame enum");
            selected_source = selected_source.replace(
                &format!("Constant_{prior}"),
                &format!("Constant_{selected}"),
            );
        }
        let workspace = server.call(
            "create_package",
            json!({"name": COMPILER, "unified": true,
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION}),
        )?;
        let dependency = server.call(
            "apply_change_set",
            json!({"workspace_id": workspace["workspace_id"],
                "expected_revision": workspace["revision"], "idempotency_key": "frame-stdlib",
                "operations": [{"op": "put_import", "library": "stdlib",
                    "type": "native_package", "version": restored["version_hash"]}]}),
        )?;
        let declarations = stdio_entry_probe::retain_declarations(
            &mut server,
            &dependency,
            &provider,
            &["stdlib.ReadOutcome"],
        )?;
        check_prototypes(
            &mut server,
            &declarations,
            &provider,
            &selected_source,
            &prototype,
        )?;
    }
    Ok(())
}

fn check_prototypes(
    server: &mut Server,
    workspace: &Value,
    provider: &llmlang_spg::Package,
    source: &str,
    prototype: &str,
) -> Result<()> {
    let proposed = |key: &str, revision: &Value, operations: &[Value]| {
        json!({"workspace_id": workspace["workspace_id"],
            "expected_revision": revision, "idempotency_key": key, "operations": operations})
    };
    let mut operations = vec![json!({"op": "put_contract", "id": "plain", "rules": []})];
    let mut expected = Vec::new();
    for name in IO {
        let (pin, interface) = provider.tables["interfaces"]
            .iter()
            .find(|(_, row)| row["name"] == name)
            .expect("restored Linux frame interface");
        let signature = provider.function_signature(interface).map_err(validation)?;
        let text = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
        let contract = &interface["public_contract_hash"];
        let rules: Vec<_> = provider.tables["contract_rules"]
            .values()
            .filter(|row| row["contract_hash"] == *contract)
            .map(|row| json!({"kind": row["kind"], "predicate": row["predicate"]}))
            .collect();
        let id = name.rsplit_once('.').expect("qualified I/O name").1;
        let contract_id = format!("{id}_contract");
        operations.push(json!({"op": "put_contract", "id": contract_id, "rules": rules}));
        operations.push(json!({"op": "put_interface", "id": id, "name": name,
            "signature": text, "public_contract": {"local": contract_id}}));
        expected.push((id, pin));
    }
    let frame = |contract: &Value, body: &str| {
        json!({"op": "put_function", "id": "run_frame", "signature": prototype,
            "canonical_body": body, "provided_contract": contract, "arch": "x86_64", "os": "linux"})
    };
    let without_write = server.call(
        "apply_change_set",
        proposed(
            "frame-missing-write-prototype",
            &workspace["revision"],
            &operations[..operations.len() - 2],
        ),
    )?;
    let rejected = server
        .call(
            "apply_change_set",
            proposed(
                "frame-missing-write",
                &without_write["revision"],
                &[frame(&without_write["identities"]["plain"], source)],
            ),
        )
        .unwrap_err();
    assert!(
        rejected
            .message
            .contains("requires the exact stdlib.io.write_all prototype"),
        "{rejected}"
    );
    let prepared = server.call(
        "apply_change_set",
        proposed(
            "frame-exact-prototypes",
            &without_write["revision"],
            &operations[operations.len() - 2..],
        ),
    )?;
    for (id, pin) in expected {
        let retained = if id == "write_all" {
            &prepared
        } else {
            &without_write
        };
        assert_eq!(retained["identities"][id], *pin);
    }
    let rejected = server
        .call(
            "apply_change_set",
            proposed(
                "frame-verification-boundary",
                &prepared["revision"],
                &[frame(&without_write["identities"]["plain"], source)],
            ),
        )
        .unwrap_err();
    assert!(
        rejected.message.contains(
            "requires verified resource transfer, cleanup and validator/renderer providers"
        ),
        "{rejected}"
    );
    let report = &rejected.verification.expect("frame provider diagnostic")["compiler_frame_io"];
    let dispatch = &report["dispatch"];
    llmlang_spg::check_hash(dispatch["append_source_hash"].as_str().expect("append site"))
        .map_err(validation)?;
    assert_eq!(dispatch["append_provider"]["status"], "REJECTED");
    assert!(dispatch["append_provider"]["message"].as_str().unwrap()
        .contains("exact stdlib.extend_from_slice prototype"));
    for (name, pin) in [
        (
            "validator",
            "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4",
        ),
        (
            "renderer",
            "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3",
        ),
    ] {
        assert_eq!(dispatch[name]["reference"]["impl_hash"], pin);
        assert_eq!(dispatch[name]["status"], "MISSING_UNIFIED_PROVIDER");
    }
    for (key, from, to) in [
        ("frame-reordered-guard", "|| ! call", "&& ! call"),
        (
            "frame-changed-render-mode",
            "helper_body , true",
            "helper_body , false",
        ),
        (
            "frame-changed-append",
            "stdlib :: extend_from_slice",
            "stdlib :: push_value",
        ),
    ] {
        let changed = source.replacen(from, to, 1);
        assert_ne!(changed, source, "{from}");
        let rejected = server
            .call(
                "apply_change_set",
                proposed(
                    key,
                    &prepared["revision"],
                    &[frame(&without_write["identities"]["plain"], &changed)],
                ),
            )
            .unwrap_err();
        assert!(
            rejected
                .message
                .contains("must preserve both validation guards"),
            "{rejected}"
        );
        assert!(rejected.verification.is_none(), "{rejected}");
    }
    let evidence = &report["provider_evidence"];
    assert_eq!(evidence["status"], "CHECKED_CONDITIONAL", "{report}");
    assert_eq!(evidence["stdlib"]["version_hash"], report["stdlib_version"]);
    let receive = &evidence["receive_bounds"];
    assert_eq!(receive["status"], "CHECKED_CONDITIONAL", "{receive}");
    assert_eq!(receive["capacity"], 1285);
    assert_eq!(receive["read_query_hash"], evidence["read_query_hash"]);
    assert_eq!(receive["arithmetic"]["termination"], "unproved");
    let calls = evidence["calls"].as_array().expect("exact I/O calls");
    assert_eq!(calls.len(), IO.len());
    for (call, name) in calls.iter().zip(IO) {
        let interface = &call["binding"]["interface"];
        let (pin, _) = provider.tables["interfaces"]
            .iter()
            .find(|(_, row)| row["name"] == name)
            .expect("restored frame prototype");
        assert_eq!(interface["interface_hash"], *pin);
        assert_eq!(interface["version_hash"], report["stdlib_version"]);
        assert!(provider.tables["functions"].contains_key(
            call["callee_impl_hash"]
                .as_str()
                .expect("resolved implementation")
        ));
    }
    for key in [
        "query_hash",
        "stdin_ownership_query_hash",
        "stdout_ownership_query_hash",
        "read_query_hash",
        "read_native_query_hash",
        "write_all_query_hash",
        "write_all_native_query_hash",
    ] {
        assert!(
            evidence[key].as_str().is_some_and(|pin| pin.len() == 64),
            "{evidence}"
        );
    }
    let owner = &server
        .workspace(workspace["workspace_id"].as_str().expect("frame workspace"))?
        .program;
    for (field, substituted) in [
        ("stdlib_version", json!("ff".repeat(32))),
        ("receive_source", {
            let source = report["receive_source"]
                .as_str()
                .expect("checked receive prefix");
            let changed = source.replacen("1285", "1286", 1);
            assert_ne!(changed, source);
            json!(changed)
        }),
        ("requirements", {
            let mut changed = report["requirements"].clone();
            changed[1]["required_interface_hash"] = json!("ff".repeat(32));
            changed
        }),
    ] {
        let mut changed = report.clone();
        changed[field] = substituted;
        let rejected = crate::startup_frame::with_io_selection(
            server,
            owner,
            validation("frame remains unadmitted")
                .with_verification(json!({"compiler_frame_io": changed})),
        );
        assert_eq!(
            rejected.verification.expect("rejected provider diagnostic")["compiler_frame_io"]
                ["provider_evidence"]["status"],
            "REJECTED"
        );
    }
    let current = server.call(
        "inspect_workspace",
        json!({"workspace_id": workspace["workspace_id"]}),
    )?;
    assert_eq!(current["revision"], prepared["revision"]);
    assert!(current["entry_point"].is_null(), "{current}");
    assert_eq!(current["exports"], json!([]));
    Ok(())
}
