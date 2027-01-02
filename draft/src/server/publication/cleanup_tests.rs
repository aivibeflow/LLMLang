//! Check cleanup reachability from a selected structure alone, without a
//! function entry point, public export or explicit call of the operation.
use super::*;

#[test]
fn mcp_structure_root_reaches_cleanup_and_its_pinned_provider() -> Result<()> {
    let state = crate::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    let workspace = server.call(
        "create_package",
        json!({
            "name":"syscalls", "unified":true, "language_version":edition
        }),
    )?;
    let id = &workspace["workspace_id"];
    // Only the typed link is under test. No descriptor is opened or closed.
    let staged = server.call("apply_change_set", json!({
        "workspace_id":id, "expected_revision":0,"idempotency_key":"close-provider",
        "operations":[
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_function","id":"close","signature":"(fd: U32) -> I64",
                "canonical_body":"{ return 0i64; }", "provided_contract":{"local":"plain"}},
            {"op":"put_interface","id":"public","name":"syscalls.close","signature":"(fd: U32) -> I64",
                "public_contract":{"local":"plain"}},
            {"op":"bind","interface":{"local":"public"},"implementation":{"local":"close"},
                "expected_implementation":null}
        ]
    }))?;
    let scope = json!({"workspace_id":id,"expected_revision":staged["revision"]});
    let verified = server.call("verify_workspace", scope.clone())?;
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    server.call("commit_workspace", scope)?;
    let close = staged["identities"]["close"].as_str().unwrap();
    let (_, provider) = server.active_unified("syscalls")?.unwrap();
    let version = Server::unified_version_hash(provider)?.to_owned();
    let workspace = server.call("create_package", json!({
        "name": "stdlib", "unified": true, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
    }))?;
    let id = &workspace["workspace_id"];
    let import = |version: &str| json!({"op": "put_import", "library": "syscalls", "type": "native_package", "version": version});
    let variants =
        ["ReadOnly", "WriteOnly", "ReadWrite"].map(|name| json!({"name": name, "payload": []}));
    let prepared = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": workspace["revision"], "idempotency_key": "cleanup-enum",
        "operations": [
            import(&version),
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_interface", "id": "close", "name": "syscalls.close", "signature": "(fd: U32) -> I64",
                "public_contract": {"local": "plain"}},
            {"op": "put_enum", "id": "access", "name": "stdlib.FileAccess", "copy_policy": "copyable",
                "variants": variants},
        ],
    }))?;
    let file = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": prepared["revision"], "idempotency_key": "cleanup-record",
        "operations": [{"op": "put_structure", "id": "File", "name": "stdlib.File", "parents": [],
            "copy_policy": "forbidden", "cleanup": "dispose", "resource": {"field": "fd", "profile": "linux_file_descriptor"},
            "fields": [{"name": "fd", "type": "I32"}, {"name": "access", "type": {
                "constant_hash": prepared["identities"]["access"]
            }}]}],
    }))?;
    let pin = file["identities"]["File"]
        .as_str()
        .expect("File declaration identity");
    let layout = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": file["revision"], "idempotency_key": "cleanup-layout",
        "operations": [
            {"op": "put_structure_layout", "id": "layout", "structure": pin,
                "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1}, "fields": []},
            {"op": "put_structure_type", "id": "record_type", "layout": {"local": "layout"}},
        ],
    }))?;
    let signature = format!(
        r#"safe (self: {{"borrow":"exclusive","type":{{"struct_impl_hash":"{pin}"}}}}) -> Unit"#
    );
    let body = "{ let _ = resource::release(self, |fd| unsafe { syscalls::close(fd) }); }";
    let proposal = |source: &str| {
        json!({"op": "put_function", "id": "dispose", "signature": signature,
        "canonical_body": source, "provided_contract": prepared["identities"]["plain"], "arch": "x86_64", "os": "linux"})
    };
    let request = |revision: &Value, key: &str, operations: Vec<Value>| {
        json!({
            "workspace_id": id, "expected_revision": revision, "idempotency_key": key, "operations": operations,
        })
    };
    let interface = server.call("apply_change_set", request(&layout["revision"],"cleanup-signature",vec![
        json!({"op": "put_interface", "id": "dispose_interface", "name": "stdlib.File.dispose",
            "signature": signature, "public_contract": prepared["identities"]["plain"]}),
    ])).expect("author cleanup signature");
    // The scalar stub has the reviewed slot and prototype but a different
    // publication. Authoring must refuse that version before staging cleanup.
    assert_eq!(crate::syscall_contracts::descriptor_owner()?, "syscalls");
    assert_ne!(version.as_str(), crate::syscall_contracts::descriptor_version()?);
    assert_ne!(close, crate::syscall_contracts::descriptor_implementation("close")?);
    let refusal = server
        .call(
            "apply_change_set",
            request(
                &interface["revision"],
                "cleanup-unbound",
                vec![proposal(body)],
            ),
        )
        .unwrap_err();
    assert_eq!(refusal.code, "InvalidArguments");
    assert_eq!(refusal.message, "descriptor version differs from the selected review");
    assert!(refusal.verification.is_none());
    let unchanged = &server.state.workspaces[id.as_str().unwrap()];
    assert_eq!(interface["revision"], unchanged.revision);

    // Test graph closure independently of native evidence. Construct an
    // in-memory candidate from the retained MCP prototype and exact text.
    // Nothing here commits, authorizes, or lowers the rejected candidate.
    let mut candidate = unchanged.program.clone();
    let mut package = candidate.package();
    let parsed = llmlang_spg::parse_function_signature(&package.manifest, &signature).unwrap();
    let signature_hash = package.stage_function_signature(&parsed.typed).unwrap();
    let operation = llmlang_spg::canonical_ast::file_release::FileRelease {
        record_impl_hash: pin.to_owned(),
        field: "fd".to_owned(),
        close: crate::changes::pinned_package_requirement(&package, "syscalls", "syscalls.close")?,
    };
    let named = llmlang_spg::named_function_text::NamedFunctionText::from_file_release(
        body, &parsed, &operation,
    )
    .unwrap()
    .expect("exact file release text");
    let implementation = llmlang_spg::semantic_identity::SemanticFunction::from_projection(
        &signature_hash,
        operation.canonical_body().unwrap(),
        prepared["identities"]["plain"].as_str().unwrap(),
        "x86_64",
        "linux",
        Some(named),
    )
    .unwrap();
    let cleanup = implementation.impl_hash.as_str();
    package
        .tables
        .get_mut("functions")
        .unwrap()
        .insert(cleanup.into(), implementation.to_row().unwrap());
    package.tables.get_mut("structure_bindings").unwrap().insert("staged".into(),json!({
        "structure_name":"stdlib.File","target_abi_profile":{"abi":"linux-x86_64-sysv","version":1},
        "type_hash":layout["identities"]["record_type"]
    }));
    let api = interface["identities"]["dispose_interface"]
        .as_str()
        .unwrap();
    crate::changes::stamp_unified_selection(
        &candidate.name,
        &mut package,
        None,
        [(
            api.to_owned(),
            "x86_64".into(),
            "linux".into(),
            cleanup.into(),
        )],
    )
    .map_err(validation)?;
    candidate.tables = package.tables;
    let program = &candidate;
    check_revision(&server, program).expect("publication gate");
    check_import(&server, program).expect("import gate");
    let linux = crate::native::LINUX_X86_64;
    // Shared builds root only exported functions. This package has none.
    let members = target_members(&server, program, linux, true).expect("walk cleanup");
    assert!(members.reaches(cleanup));
    assert!(members.reaches(close));
    assert!(members.bindings.contains(&(
        "stdlib".into(),
        interface["identities"]["dispose_interface"]
            .as_str()
            .unwrap()
            .into(),
        cleanup.into()
    )));
    assert_eq!(members.receipt()[0]["version_hash"], version);
    // The graph resolves the prototype. The upgrade gate must still check
    // the implicit call and reject this ordinary scalar as cleanup evidence.
    let gate = crate::dependency_upgrade::check(&server, program, "")?.unwrap();
    assert_eq!(gate["ok"], false);
    let failure = &gate["failures"][0];
    assert_eq!(failure["caller_impl_hash"], cleanup);
    assert_eq!(failure["impl_hash"], close);
    assert_eq!(failure["call_site"], "/canonical_body/body/close");
    assert_eq!(failure["message"], "selected close has no reviewed ordinary syscall body");
    // The unexported cleanup is still an update dependency. A failed
    // tentative selection must leave the previous catalog usable.
    let dependencies = server.resolve_unified_dependencies(program)?;
    let check = |replacement| {
        crate::dependency_upgrade::lifecycle::check(&server, program, &dependencies, replacement)
    };
    let contexts = check(None)?;
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts["x86_64-linux"],
        target_members(&server, program, linux, false)?
            .capability_graph(&server, program, linux, false)?["digest"]);
    let mut absent = server.active_unified("syscalls")?.unwrap().1.clone();
    absent.tables.get_mut("bindings").unwrap().clear();
    assert!(check(Some(&absent)).is_err());
    assert_eq!(check(None)?, contexts);
    let other = target_members(&server, program, crate::native::MACOS_AARCH64, true)?;
    assert!(!other.reaches(close) && !other.reaches(cleanup));
    let mut changed = program.clone();
    changed
        .tables
        .get_mut("imports")
        .unwrap()
        .get_mut("syscalls:native_package")
        .unwrap()["version"] = json!("af".repeat(32));
    let error = target_members(&server, &changed, linux, true)
        .err()
        .unwrap();
    assert_eq!(error.code, "MissingDependency");
    assert!(error.message.contains("stdlib -> syscalls"), "{error}");
    let mut missing = program.clone();
    let mut package = missing.package();
    crate::changes::stamp_unified_selection(&missing.name, &mut package, None, [])
        .map_err(validation)?;
    missing.tables = package.tables;
    assert!(check_revision(&server, &missing).is_err());
    assert!(check_import(&server, &missing).is_err());
    let error = target_members(&server, &missing, linux, true)
        .err()
        .unwrap();
    assert!(error.message.contains("missing owner cleanup"), "{error}");

    // A retained record has the provider's layout and operation. A matching
    // spelling without the exact owner publication or declaration cannot bind.
    server
        .state
        .snapshots
        .insert(crate::unified_key(&program.name), program.clone());
    let mut consumer = program.clone();
    consumer.name = "consumer".into();
    consumer.tables.insert(
        "imports".into(),
        unified_imports::to_rows(
            &[Import {
                library: program.name.clone(),
                kind: unified_imports::ImportType::NativePackage,
                version: Some(Server::unified_version_hash(program)?.to_owned()),
            }],
            true,
        )
        .map_err(validation)?,
    );
    let resolve = |owner: &Program, target| {
        let mut required = crate::unified_resolution::RequiredPins::default();
        required.path.push(owner.name.clone());
        let call = semantic::retained_cleanup(
            &server,
            owner,
            &mut required,
            None,
            target,
            pin,
            "stdlib.File",
            "dispose",
        )?;
        if let Some(error) = required.missing {
            return Err(error);
        }
        call.ok_or_else(|| validation("missing retained operation"))
    };
    assert_eq!(resolve(&consumer, linux)?.required_interface_hash, api);
    assert!(resolve(&consumer, crate::native::MACOS_AARCH64)
        .unwrap_err()
        .message
        .contains("missing retained layout"));
    // A local binding reaches a retained descriptor by an inline field.
    // Only the outer type and its layout belong to the caller's binding.
    let mut nested = consumer.clone();
    let mut package = nested.package();
    for (table, rows) in &mut package.tables {
        if !matches!(table.as_str(), "imports" | "structures" | "constants" | "structure_layouts") {
            rows.clear();
        }
    }
    let abi = TargetAbiProfile::for_native_target(linux).unwrap();
    crate::changes::apply(&nested.name, &mut package, &mut nested.selection, json!([
        {"op":"put_structure","id":"envelope","name":"consumer.Envelope","copy_policy":"forbidden",
         "parents":[],"fields":[{"name":"payload","type":{"struct_impl_hash":pin}}]},
        {"op":"put_structure_layout","id":"outer","structure":{"local":"envelope"},
         "target_abi_profile":abi,
         "fields":[{"name":"payload","options":[{"layout_hash":layout["identities"]["layout"]}]}]},
        {"op":"put_structure_type","id":"ty","layout":{"local":"outer"}},
        {"op":"bind_structure","name":"consumer.Envelope","arch":"x86_64","os":"linux",
         "structure":{"local":"envelope"},"expected_structure":null}
    ]), |_| Ok(vec![]))?;
    nested.tables = package.tables;
    check_revision(&server, &nested)?;
    check_import(&server, &nested)?;
    let reached = target_members(&server, &nested, linux, true)?;
    assert!(reached.reaches(cleanup) && reached.reaches(close));
    assert!(reached.bindings.contains(&("stdlib".into(), api.into(), cleanup.into())));
    assert!(nested.tables["bindings"].is_empty());
    // A stored graph can load before its provider. Selecting the target
    // must still refuse the unavailable version, even with a live alternative.
    nested.tables.get_mut("imports").unwrap().values_mut().next().unwrap()["version"] =
        json!("af".repeat(32));
    check_import(&server, &nested)?;
    let error = target_members(&server, &nested, linux, true).err().unwrap();
    assert_eq!(error.code, "MissingDependency");
    assert!(error.message.contains("consumer -> stdlib"), "{error}");

    let mut stale = consumer.clone();
    stale
        .tables
        .get_mut("imports")
        .unwrap()
        .values_mut()
        .next()
        .unwrap()["version"] = json!("af".repeat(32));
    assert_eq!(
        resolve(&stale, linux).unwrap_err().code,
        "MissingDependency"
    );
    let mut forged = consumer;
    forged
        .tables
        .get_mut("structures")
        .unwrap()
        .get_mut(pin)
        .unwrap()["canonical_declaration"]["cleanup"] = json!("renamed");
    assert!(resolve(&forged, linux)
        .unwrap_err()
        .message
        .contains("retained cleanup declaration differs"));
    Ok(())
}
