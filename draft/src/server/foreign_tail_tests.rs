use super::*;
use std::process::Command;

#[test]
fn typed_foreign_tail_references() {
    exercise(false, false)
}

#[test]
fn typed_foreign_tail_aggregates() {
    exercise(true, false)
}

#[test]
fn typed_foreign_tail_data_pointer_return() {
    exercise(false, true)
}

fn exercise(record: bool, data: bool) {
    let fixtures = tempfile::tempdir().unwrap();
    let source = fixtures.path().join("provider.c");
    let object = fixtures.path().join("provider.o");
    fs::write(&source, if record {
        "typedef struct { int x, y; } Pair; Pair adapt(Pair p, int k) { return (Pair){p.y + k, p.x}; }"
    } else if data {
        "const int *adapt(const int *x, int k) { return k ? x : 0; }"
    } else {
        "typedef int (*Fn)(int); Fn adapt(Fn f, int *p) { if (p && f) *p = f(*p); return f; }"
    }).unwrap();
    assert!(Command::new("cc").args(["-fPIC","-c"]).arg(&source).arg("-o").arg(&object).status().unwrap().success());
    for (policy, linkage) in [("static_library_first","static"),("shared_library_first","shared")] {
        let state = private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::File).unwrap();
        let dir = state.path().join("native-libraries/linux-x86_64");
        fs::create_dir_all(&dir).unwrap();
        assert!(Command::new("ar").arg("rcs").arg(dir.join("libforeign_tail_fixture.a")).arg(&object).status().unwrap().success());
        assert!(Command::new("cc").arg("-shared").arg(&object).arg("-o").arg(dir.join("libforeign_tail_fixture.so")).status().unwrap().success());
        let mut version = String::new();
        let mut tag = String::new();
        let mut pair = Value::Null;
        let mut verified = Value::Null;
        for owner in ["vendor", "client"] {
            let workspace = server.call("create_package", json!({
                "name":owner, "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,"unified":true
            })).unwrap();
            let id = &workspace["workspace_id"];
            let mut ops = vec![
                json!({"op":"put_contract","id":"plain","rules":[]}),
                json!({"op":"set_version","version":"1","expected_version":null}),
            ];
            let definitions = [json!({"op":"put_structure","name":"vendor.Pair","id":"pair","parents":[],
                "fields":[{"name":"x","type":"I32"},{"name":"y","type":"I32"}],"copy_policy":"copyable"}),
                json!({"op":"put_structure_layout","id":"geometry","structure":{"local":"pair"},
                    "target_abi_profile":{"abi":"linux-x86_64-sysv","version":1},"fields":[]}),
                json!({"op":"put_structure_type","id":"pair_type","layout":{"local":"geometry"}})];
            if record && owner == "vendor" { ops.extend(definitions.clone()); }
            ops.push(if owner == "vendor" {
                json!({"op":"put_import","library":"foreign_tail_fixture","type":policy})
            } else {
                json!({"op":"put_import","library":"vendor","type":"native_package","version":version})
            });
            let setup = server.call("apply_change_set",json!({
                "workspace_id":id,"expected_revision":0,"idempotency_key":"setup","operations":ops
            })).unwrap();
            let contract = &setup["identities"]["plain"];
            let (foreign, local) = if record {
                if owner == "vendor" { pair = setup["identities"]["pair"].clone(); }
                let pin = &pair;
                tag = format!("llmlang_record_{}", pin.as_str().unwrap());
                let ty = json!({"struct_impl_hash":pin});
                (format!("unsafe (x: {ty}, k: I32) -> {ty}"), format!("unsafe (n: I32, arg: {ty}) -> {ty}"))
            } else if data {
                ("unsafe (x: CConstPtr<I32>, k: I32) -> CConstPtr<I32>".into(),
                    "unsafe (n: I32, arg: CConstPtr<I32>) -> CConstPtr<I32>".into())
            } else {
                ("unsafe (x: CFunction<I32,I32>, p: CMutPtr<I32>) -> CFunction<I32,I32>".into(),
                    "unsafe (n: CMutPtr<I32>, arg: CFunction<I32,I32>) -> CFunction<I32,I32>".into())
            };
            let mut ops = vec![];
            let (signature, body) = if owner == "vendor" {
                (&foreign, json!({"foreign":{"library":"foreign_tail_fixture","type":policy,"symbol":"adapt","callingConvention":"C"}}))
            } else {
                ops.push(json!({"op":"put_interface","id":"retained","name":"vendor.adapt","signature":foreign,"public_contract":contract}));
                (&local, json!("{ return unsafe { vendor::adapt(arg, n) }; }"))
            };
            ops.extend([
                json!({"op":"put_function","id":"wrapper","signature":signature,"canonical_body":body,
                    "arch":"x86_64","os":"linux","provided_contract":contract}),
                json!({"op":"put_interface","id":"api","name":format!("{owner}.adapt"),"signature":signature,"public_contract":contract}),
                json!({"op":"bind","interface":{"local":"api"},"implementation":{"local":"wrapper"},
                    "expected_implementation":null,"arch":"x86_64","os":"linux"}),
            ]);
            if owner == "client" {
                if record { ops.extend(definitions); }
                ops.push(json!({"op":"put_export","interface":{"local":"api"},
                    "declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_adapt"}}));
                if data {
                    // Both caller and retained interface agree locally. Only
                    // the pinned provider can show that the binding is wrong.
                    let mut changed = ops.clone();
                    for op in &mut changed[..3] {
                        let signature = op["signature"].as_str().unwrap().replace("CConstPtr", "CMutPtr");
                        op["signature"] = json!(signature);
                    }
                    let error = server.call("apply_change_set", json!({
                        "workspace_id":id,"expected_revision":setup["revision"],
                        "idempotency_key":"wrong_provider_prototype","operations":changed
                    })).unwrap_err();
                    assert_eq!(error.code, "ValidationFailed");
                    assert!(error.message.contains("vendor.adapt")
                        && error.message.contains("selected dependency declares signature"), "{error}");
                }
                for (key, bad) in [
                    ("unsafe","{ return vendor::adapt(arg, n); }"),
                    ("order","{ return unsafe { vendor::adapt(n, arg) }; }"),
                    ("unknown","{ return unsafe { vendor::missing(arg, n) }; }"),
                ] {
                    let mut changed = ops.clone();
                    changed[1]["canonical_body"] = json!(bad);
                    assert!(server.call("apply_change_set", json!({
                        "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":key,"operations":changed
                    })).is_err(),"{key}");
                }
            }
            let mut changed = ops.clone();
            if owner == "client" {
                changed[1]["arch"] = json!("aarch64");
                changed[1]["os"] = json!("macos");
            } else {
                changed[0]["canonical_body"]["foreign"]["callingConvention"] = json!("stdcall");
            }
            assert!(server.call("apply_change_set", json!({
                "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":"unsupported","operations":changed
            })).is_err());
            let staged = server.call("apply_change_set",json!({
                "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":"declare","operations":ops
            })).unwrap();
            let scope = json!({"workspace_id":id,"expected_revision":staged["revision"]});
            if owner == "client" && linkage == "shared" {
                let selected = dir.join("libforeign_tail_fixture.so");
                let held = dir.join("valid.so");
                fs::rename(&selected, &held).unwrap();
                let wrong = fixtures.path().join("wrong.c");
                fs::write(&wrong, "int other(void) { return 0; }").unwrap();
                assert!(Command::new("cc").args(["-shared", "-fPIC"]).arg(wrong).arg("-o")
                    .arg(&selected).status().unwrap().success());
                let blocked = server.call("verify_workspace", scope.clone()).unwrap();
                assert_eq!(blocked["report"]["ok"], false, "{blocked}");
                assert!(blocked.to_string().contains("does not define function adapt"), "{blocked}");
                fs::rename(&held, &selected).unwrap();
            }
            let report = server.call("verify_workspace",scope.clone()).unwrap();
            assert_eq!(report["report"]["ok"], true,"{report}");
            if owner == "client" {
                verified = report["dependency_upgrade"]["checks"][0]["implementation_proof"]["native_resolution"].clone();
                assert_eq!(verified["linkage"], linkage,"{report}");
                // Changing availability after verify would silently select
                // the opposite form if commit compared package pins alone.
                let selected = dir.join(if linkage == "static" {
                    "libforeign_tail_fixture.a"
                } else {
                    "libforeign_tail_fixture.so"
                });
                let held = dir.join("held");
                fs::rename(&selected, &held).unwrap();
                let error = server.call("commit_workspace", scope.clone()).unwrap_err();
                assert!(error.message.contains("native provider selection changed"), "{error}");
                fs::rename(&held, &selected).unwrap();
            }
            let commit = server.call("commit_workspace",scope).unwrap();
            let slot = published_slot(&commit);
            if owner == "vendor" {
                version = Server::unified_version_hash(&server.state.snapshots[&slot]).unwrap().into();
            }
        }
        drop(server);
        let mut server = Server::open_with_store(state.path(), StateStore::File).unwrap();
        let mut args = json!({"package_name":"client","target":"linux-x86_64","artifact_kind":"c_shared",
            "expected_native_resolutions":[verified]});
        let built = server.call("build_package", args.clone()).unwrap();
        assert_eq!(built["native_resolutions"][0]["owners"]["vendor"],version);
        assert_eq!(built["native_resolutions"][0]["contract"]["calling_convention"],"C");
        if record {
            let mut stale = args.clone();
            stale["expected_native_resolutions"][0]["layouts"] = json!({});
            assert_eq!(server.call("build_package", stale).unwrap_err().code, "MissingDependency");
        }
        args["expected_native_resolutions"][0]["symbol"] = json!("changed");
        assert_eq!(server.call("build_package",args).unwrap_err().code,"MissingDependency");
        let client = fixtures.path().join("client.c");
        let binary = fixtures.path().join("client");
        fs::write(&client, if record {
            format!("int main(void) {{ struct {tag} p = {{17, 30}}; struct {tag} r = llmlang_c_adapt(12,p); return r.llmlang_field_x != 42 || r.llmlang_field_y != 17; }}")
        } else if data {
            "int main(void){ int x=42; return llmlang_c_adapt(1,&x)!=&x || llmlang_c_adapt(0,&x)!=0; }".into()
        } else {
            "static int twice(int n){return n*2;} int main(void){ int x=21; int (*f)(int)=llmlang_c_adapt(&x,twice); return x!=42 || f!=twice || f(4)!=8 || llmlang_c_adapt(0,0)!=0; }".into()
        }).unwrap();
        assert!(Command::new("cc").args(["-Werror","-include"]).arg(built["header"].as_str().unwrap())
            .arg(&client).arg(built["artifact"].as_str().unwrap()).arg("-o").arg(&binary).status().unwrap().success());
        assert!(Command::new(binary).status().unwrap().success());
    }
}
