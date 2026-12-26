use super::*;
use crate::changes::{apply, Selection};
use llmlang_spg::{checked_callback::Application, Manifest, Package};

#[test]
fn checked_callback_publication_union_and_selected_targets() -> Result<()> {
    let state = crate::tests::private_state_directory();
    let server = Server::open(state.path())?;
    let mut p = Package::empty(Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap();
    let mut s = Selection::default();
    let stage =
        |p: &mut Package, s: &mut Selection, ops| apply("client", p, s, ops, |_| Ok(Vec::new()));
    let targets=stage(&mut p,&mut s,json!([
        {"op":"put_contract","id":"plain","rules":[]},
        {"op":"put_function","id":"one","signature":"(value: I32) -> I32","canonical_body":"{ return 1i32; }","provided_contract":{"local":"plain"}},
        {"op":"put_function","id":"two","signature":"(value: I32) -> I32","canonical_body":"{ return 2i32; }","provided_contract":{"local":"plain"}},
        {"op":"put_function","id":"wrong","signature":"(value: I64) -> I64","canonical_body":"{ return 3i64; }","provided_contract":{"local":"plain"}}
    ]))?.identities;
    let plain = &targets["plain"];
    let consumer = |body: &str| json!([{"op":"put_function","id":"apply","signature":format!(r#"(x: I32, cb: Callable<(value: I32) -> I32, "{plain}">) -> I32"#),"canonical_body":body,"provided_contract":plain}]);
    assert!(stage(&mut p.clone(), &mut s.clone(), consumer("{ cb(x, x) }")).is_err());
    let callee = &stage(&mut p, &mut s, consumer("{ cb(x) }"))?.identities["apply"];
    let site = |id: &str, arch: &str, os: &str, target: &str, required: &str| {
        json!({"op":"put_function","id":id,"signature":"(x: I32) -> I32","arch":arch,"os":os,
        "canonical_body":format!(r#"{{ call("{callee}", "{plain}", x, |v| call("{target}", "{required}", v)) }}"#),"provided_contract":plain})
    };
    let linux = |t: &str, r: &str| site("linux", "x86_64", "linux", t, r);
    for invalid in [
        linux(&targets["wrong"], plain),
        linux(&"ab".repeat(32), plain),
        linux(&targets["one"], &"ac".repeat(32)),
    ] {
        assert!(stage(&mut p.clone(), &mut s.clone(), json!([invalid])).is_err());
    }
    let wrappers=stage(&mut p,&mut s,json!([
        linux(&targets["one"],plain),site("mac","aarch64","macos",&targets["two"],plain),
        {"op":"put_interface","id":"api","name":"client.apply","signature":"(x: I32) -> I32","public_contract":plain},
        {"op":"bind","interface":{"local":"api"},"implementation":{"local":"linux"},"expected_implementation":null,"arch":"x86_64","os":"linux"},
        {"op":"bind","interface":{"local":"api"},"implementation":{"local":"mac"},"expected_implementation":null,"arch":"aarch64","os":"macos"}
    ]))?.identities;
    let ast = &p.tables["functions"][&wrappers["linux"]]["canonical_body"];
    let app = Application::from_body(ast).unwrap().unwrap();
    assert_eq!(app.consumer.impl_hash, *callee);
    let mut forged = ast.clone();
    forged["body"]["callback"]["override"] = json!(true);
    assert!(Application::from_body(&forged).is_err());
    let program = Program {
        name: "client".into(),
        manifest: p.manifest,
        tables: p.tables,
        selection: s,
        unified: true,
    };
    check_revision(&server, &program)?;
    check_import(&server, &program)?;
    let version = Server::unified_version_hash(&program)?;
    let members = program.tables["versions"][version]["selected_manifest"]["implementations"]
        .as_array()
        .unwrap();
    for pin in [
        callee,
        &targets["one"],
        &targets["two"],
        &wrappers["linux"],
        &wrappers["mac"],
    ] {
        assert!(members.contains(&json!(pin)));
    }
    assert!(!members.contains(&json!(targets["wrong"])));
    for (target, yes, no) in [
        (crate::native::LINUX_X86_64, "one", "two"),
        (crate::native::MACOS_AARCH64, "two", "one"),
    ] {
        let root = &wrappers[if yes == "one" { "linux" } else { "mac" }];
        let effects = json!(crate::dependency_upgrade::effects::resolve(
            &server, &program, root, target
        )?);
        assert_eq!(effects["features"], json!(["lang.indirect_call"]));
        let origin = format!("client@{callee}:{root}");
        assert_eq!(
            effects["feature_paths"]["lang.indirect_call"],
            json!([format!("client@{root}"), origin])
        );
        assert_eq!(
            effects["inline_calls"][&origin],
            json!([format!("client@{}", targets[yes])])
        );
        assert!(!effects["inline_calls"]
            .as_object()
            .unwrap()
            .contains_key(&format!("client@{}", targets[no])));
        let reached = target_members(&server, &program, target, false)?;
        let graph = reached.capability_graph(&server, &program, target, false)?;
        let selected = &graph["inventory"]["owners"]["client[candidate]"]["functions"];
        assert_eq!(selected[callee]["direct_features"], json!(["lang.indirect_call"]));
        assert!(selected.get(&targets[yes]).is_some());
        assert!(selected.get(&targets[no]).is_none());
        assert!(selected.get(&targets["wrong"]).is_none());
        assert!(reached.reaches(callee));
        assert!(reached.reaches(&targets[yes]));
        assert!(!reached.reaches(&targets[no]));
        assert!(!reached.reaches(&targets["wrong"]));
    }
    Ok(())
}

#[test]
fn checked_callback_exact_package_selection() -> Result<()> {
    let state = crate::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    let workspace = server.call(
        "create_package",
        json!({"name":"math","unified":true,"language_version":edition}),
    )?;
    let id = &workspace["workspace_id"];
    let staged = server.call("apply_change_set",json!({
        "workspace_id":id,"expected_revision":0,"idempotency_key":"callback-provider",
        "operations":[
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_function","id":"f","signature":"(value: I32) -> I32","canonical_body":"{ return 1i32; }","provided_contract":{"local":"plain"}},
            {"op":"put_interface","id":"api","name":"math.f","signature":"(value: I32) -> I32","public_contract":{"local":"plain"}},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"f"},"expected_implementation":null}
        ]
    }))?;
    let scope = json!({"workspace_id":id,"expected_revision":staged["revision"]});
    let verified = server.call("verify_workspace", scope.clone())?;
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    server.call("commit_workspace", scope)?;
    let version = Server::unified_version_hash(server.active_unified("math")?.unwrap().1)?;
    let mut p = Package::empty(Manifest {
        language_version: edition.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap();
    let mut s = Selection::default();
    let stage =
        |p: &mut Package, s: &mut Selection, ops| apply("client", p, s, ops, |_| Ok(Vec::new()));
    let init=stage(&mut p,&mut s,json!([
        {"op":"put_import","library":"math","type":"native_package","version":version},
        {"op":"put_contract","id":"plain","rules":[]},
        {"op":"put_interface","id":"req","name":"math.f","signature":"(value: I32) -> I32","public_contract":{"local":"plain"}}
    ]))?.identities;
    let plain = &init["plain"];
    let callee=&stage(&mut p,&mut s,json!([
        {"op":"put_function","id":"apply","signature":format!(r#"(x: I32, cb: Callable<(value: I32) -> I32, "{plain}">) -> I32"#),"canonical_body":"{ cb(x) }","provided_contract":plain}
    ]))?.identities["apply"];
    let app = json!([
        {"op":"put_function","id":"wrapper","signature":"(x: I32) -> I32","canonical_body":format!(r#"{{ call("{callee}", "{plain}", x, |v| math::f(v)) }}"#),"provided_contract":plain},
        {"op":"put_interface","id":"api","name":"client.apply","signature":"(x: I32) -> I32","public_contract":plain},
        {"op":"bind","interface":{"local":"api"},"implementation":{"local":"wrapper"},"expected_implementation":null}
    ]);
    let mut ambiguous = p.clone();
    let second = ambiguous.tables["interfaces"][&init["req"]].clone();
    ambiguous
        .tables
        .get_mut("interfaces")
        .unwrap()
        .insert("f1".repeat(32), second);
    let error = stage(&mut ambiguous, &mut s.clone(), app.clone())
        .err()
        .unwrap();
    assert!(error.message.contains("ambiguous"), "{error}");
    stage(&mut p, &mut s, app)?;
    let mut program = Program {
        name: "client".into(),
        manifest: p.manifest,
        tables: p.tables,
        selection: s,
        unified: true,
    };
    check_revision(&server, &program)?;
    check_import(&server, &program)?;
    let target = crate::native::LINUX_X86_64;
    let reached = target_members(&server, &program, target, false)?;
    assert!(reached.reaches(staged["identities"]["f"].as_str().unwrap()));
    assert_eq!(reached.receipt()[0]["version_hash"], version);
    program
        .tables
        .get_mut("imports")
        .unwrap()
        .get_mut("math:native_package")
        .unwrap()["version"] = json!("ab".repeat(32));
    assert!(target_members(&server, &program, target, false).is_err());
    Ok(())
}

#[test]
fn checked_callback_typed_mcp_refinement() -> Result<()> {
    let state = crate::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    let workspace = server.call(
        "create_package",
        json!({"name":"typed","unified":true,"language_version":edition}),
    )?;
    let id = &workspace["workspace_id"];
    let mut stage = |rev: &Value, key: &str, ops: Value| {
        server.call(
            "apply_change_set",
            json!({
                "workspace_id":id,"expected_revision":rev,"idempotency_key":key,"operations":ops
            }),
        )
    };
    let contracts = stage(
        &json!(0),
        "requirements",
        json!([
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_contract","id":"precise","rules":[{"kind":"ensures","predicate":"result == 7"}]},
            {"op":"put_contract","id":"premise","rules":[{"kind":"requires","predicate":"value > 0"}]}
        ]),
    )?;
    let plain = &contracts["identities"]["plain"];
    let precise = &contracts["identities"]["precise"];
    let required = plain.as_str().unwrap();
    let sig = format!(r#"(x: U8, cb: Callable<(value: U8) -> I32, "{required}">) -> I32"#);
    let target = |id: &str, provided: &Value, result: i32| {
        json!({"op":"put_function","id":id,"signature":"(value: U8) -> I32",
        "canonical_body":format!("{{ return {result}i32; }}"),"provided_contract":provided})
    };
    let defs = stage(
        &contracts["revision"],
        "targets",
        json!([
            target("seven",precise,7),target("wrong",precise,5),target("stronger",&contracts["identities"]["premise"],7),
            {"op":"put_function","id":"consume","signature":sig,"canonical_body":"{ cb(x) }","provided_contract":plain}
        ]),
    )?;
    let consumer = defs["identities"]["consume"].as_str().unwrap();
    let wrapper = |which: &str| {
        let hash = defs["identities"][which].as_str().unwrap();
        json!({"op":"put_function","id":"wrapper","signature":"(x: U8) -> I32",
            "canonical_body":format!(r#"{{ call("{consumer}", "{required}", x, |v| call("{hash}", "{required}", v)) }}"#),
            "provided_contract":plain})
    };
    for (name, reason) in [
        ("wrong", "lacks verified body conformance"),
        ("stronger", "precondition may be stronger"),
    ] {
        let error = stage(&defs["revision"], name, json!([wrapper(name)])).unwrap_err();
        assert!(error.message.contains(reason), "{error}");
    }
    let bound = stage(
        &defs["revision"],
        "accepted",
        json!([
            wrapper("seven"),
            {"op":"put_interface","id":"api","name":"typed.run","signature":"(x: U8) -> I32","public_contract":plain},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"wrapper"},"expected_implementation":null}
        ]),
    )?;
    let program = &server.state.workspaces[id.as_str().unwrap()].program;
    check_revision(&server, program)?;
    let members = target_members(&server, program, crate::native::LINUX_X86_64, false)?;
    assert!(members.reaches(bound["identities"]["wrapper"].as_str().unwrap()));
    assert!(members.reaches(defs["identities"]["seven"].as_str().unwrap()));
    assert!(!members.reaches(defs["identities"]["wrong"].as_str().unwrap()));
    assert!(members
        .semantic
        .lifecycle_features
        .contains("lang.indirect_call"));
    let error = target_members(&server, program, ("unknown", "linux"), false)
        .err()
        .unwrap();
    assert!(
        error.message.contains("unsupported callback target"),
        "{error}"
    );
    Ok(())
}

/// Quantify arbitrary input and result, not only the provider's observed
/// return. Each failing proposal uses the same unchanged workspace revision.
#[test]
fn checked_callback_universal_obligations() -> Result<()> {
    let state = crate::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    let ws = server.call(
        "create_package",
        json!({"name":"quantified","unified":true,
        "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION}),
    )?;
    let id = &ws["workspace_id"];
    let mut edit = |rev: &Value, key: &str, operations: Value| {
        server.call("apply_change_set",json!({
        "workspace_id":id,"expected_revision":rev,"idempotency_key":key,"operations":operations
    }))
    };
    let contract = |name: &str, pre: &str, post: &str| {
        json!({"op":"put_contract","id":name,"rules":[
        {"kind":"requires","predicate":pre},{"kind":"ensures","predicate":post}]})
    };
    let contracts = edit(
        &json!(0),
        "contracts",
        json!([
            {"op":"put_contract","id":"plain","rules":[]},
            contract("required","value >= 0","result >= 0"),
            contract("good","value >= -1","result == 7"),
            contract("stronger","value > 0","result == 7"),
            contract("weaker","value >= -1","result >= -1"),
            contract("valid","x >= 0","result >= 0"),
            contract("unguarded","x >= -1","result >= 0"),
            contract("overreach","x >= 0","result == 7")
        ]),
    )?;
    let pins = &contracts["identities"];
    let required = pins["required"].as_str().unwrap();
    let plain = pins["plain"].as_str().unwrap();
    let target = |name: &str| {
        json!({"op":"put_function","id":name,"signature":"(value: I32) -> I32",
        "provided_contract":pins[name],"canonical_body":"{ return 7i32; }"})
    };
    let defs = edit(
        &contracts["revision"],
        "definitions",
        json!([
            target("good"),target("stronger"),target("weaker"),
            {"op":"put_function","id":"consume","provided_contract":plain,"canonical_body":"{ cb(x) }",
                "signature":format!(r#"(x: I32, cb: Callable<(value: I32) -> I32, "{required}">) -> I32"#)}
        ]),
    )?;
    let consumer = defs["identities"]["consume"].as_str().unwrap();
    let wrapper = |name: &str, claim: &str| {
        let target = defs["identities"][name].as_str().unwrap();
        json!({"op":"put_function","id":"wrapper","signature":"(x: I32) -> I32","provided_contract":pins[claim],
        "canonical_body":format!(r#"{{ call("{consumer}", "{plain}", x, |v| call("{target}", "{required}", v)) }}"#)})
    };
    for (target, claim, reason) in [
        ("stronger", "valid", "precondition may be stronger"),
        ("weaker", "valid", "guarantees may be weaker"),
        ("good", "unguarded", "lacks verified body"),
        ("good", "overreach", "lacks verified body"),
    ] {
        let error = edit(
            &defs["revision"],
            &format!("bad-{target}-{claim}"),
            json!([wrapper(target, claim)]),
        )
        .unwrap_err();
        assert!(error.message.contains(reason), "{target}/{claim}: {error}");
    }
    let selected = edit(
        &defs["revision"],
        "selected",
        json!([
            wrapper("good","valid"),
            {"op":"put_interface","id":"api","name":"quantified.run","signature":"(x: I32) -> I32","public_contract":pins["valid"]},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"wrapper"},"expected_implementation":null}
        ]),
    )?;
    let scope = json!({"workspace_id":id,"expected_revision":selected["revision"]});
    let report = server.call("verify_workspace", scope.clone())?;
    assert_eq!(report["report"]["ok"], true, "{report}");
    server.call("commit_workspace", scope)?;
    Ok(())
}

#[test]
fn checked_callback_transitive_helper_profile() -> Result<()> {
    use crate::dependency_upgrade::callbacks::provider_closure;
    let state = crate::tests::private_state_directory();
    let server = Server::open(state.path())?;
    let mut p = Package::empty(Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap();
    let mut s = Selection::default();
    let stage =
        |p: &mut Package, s: &mut Selection, ops| apply("client", p, s, ops, |_| Ok(Vec::new()));
    let ids = stage(&mut p,&mut s,json!([
        {"op":"put_contract","id":"plain","rules":[]},
        {"op":"put_contract","id":"checked","rules":[{"kind":"conversion_check","predicate":{"binding":"v1","level":"runtime"}}]},
        {"op":"put_function","id":"leaf","signature":"(value: I64) -> I64","arch":"aarch64","os":"macos","canonical_body":"{ return value; }","provided_contract":{"local":"plain"}}
    ]))?.identities;
    let leaf = &ids["leaf"];
    let plain = &ids["plain"];
    let mut ops = json!([
        {"op":"put_function","id":"root","signature":"(value: I64) -> I64",
         "canonical_body":format!(r#"{{ return call("{leaf}", "{plain}", value); }}"#),"provided_contract":plain}
    ]);
    let error = stage(&mut p.clone(), &mut s.clone(), ops.clone())
        .err()
        .unwrap();
    assert!(error
        .message
        .contains("callee does not cover caller target scope"));
    ops[0]["arch"] = json!("aarch64");
    ops[0]["os"] = json!("macos");
    let parent = stage(&mut p, &mut s, ops)?.identities;
    let program = Program {
        name: "client".into(),
        manifest: p.manifest,
        tables: p.tables,
        selection: s,
        unified: true,
    };
    let root = &parent["root"];
    let mac = ("aarch64", "macos");
    assert!(provider_closure(&server, &program, root, mac)?.contains("lang.type.i64"));
    // Simulate an invalid wider root independently of the authoring gate.
    let mut wider = program.clone();
    let row = wider
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(root)
        .unwrap();
    row["arch"] = json!("");
    row["os"] = json!("");
    let err = provider_closure(&server, &wider, root, crate::native::LINUX_X86_64).unwrap_err();
    assert!(
        err.message
            .contains(&format!("incompatible callback helper {leaf}")),
        "{err:?}"
    );
    // Isolate the profile check from canonical hash validation.
    let mut changed = program.clone();
    changed
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(leaf)
        .unwrap()["provided_contract_hash"] = json!(ids["checked"]);
    let err = provider_closure(&server, &changed, root, mac).unwrap_err();
    assert_eq!(err.code, "UnsupportedProfile");
    assert!(err.message.contains(&ids["checked"]));
    Ok(())
}
