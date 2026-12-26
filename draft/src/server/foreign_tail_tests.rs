use super::*;
use std::process::Command;

#[test]
fn typed_foreign_tail_references() {
    exercise(Case::Function)
}

#[test]
fn typed_foreign_tail_aggregates() {
    exercise(Case::Record)
}

#[test]
fn typed_foreign_tail_data_pointer_return() {
    exercise(Case::Pointer)
}

#[test]
fn typed_foreign_tail_closed_callback() {
    exercise(Case::Closed)
}

#[test]
fn typed_foreign_tail_closed_record_callback() {
    exercise(Case::ClosedRecord)
}

#[test]
fn typed_foreign_tail_closed_mixed_width() {
    exercise(Case::MixedWidth)
}

#[test]
fn typed_foreign_tail_record_choice() {
    exercise(Case::RecordChoice)
}

#[test]
fn typed_foreign_tail_pointer_choice() {
    exercise(Case::PointerChoice)
}

#[test]
fn typed_foreign_tail_borrowed_record_callback() {
    exercise(Case::Borrowed)
}

#[test]
fn typed_foreign_tail_borrowed_record_pointer() {
    exercise(Case::BorrowedPointer)
}

#[test]
fn typed_foreign_tail_aggregate_callback() {
    exercise(Case::AggregateCallback)
}

#[test]
fn typed_foreign_tail_nested_aggregate_callback() {
    exercise(Case::NestedCallback)
}

#[test]
fn typed_foreign_tail_checked_aggregate_callback() {
    exercise(Case::CheckedAggregate)
}

#[test]
fn typed_foreign_tail_checked_nested_aggregate_callback() {
    exercise(Case::CheckedNested)
}

#[test]
fn typed_foreign_tail_imported_record_callback() {
    exercise(Case::Transform)
}

#[test]
fn typed_foreign_tail_imported_nested_callback() {
    exercise(Case::TransformNested)
}

#[test]
fn typed_foreign_tail_imported_copy_callback() {
    exercise(Case::TransformCopy);
    exercise(Case::TransformExclusive)
}

#[test]
fn typed_foreign_tail_imported_record_refusals() {
    exercise(Case::WrongField);
    exercise(Case::StrongerPremise);
    exercise(Case::MissingGuarantee);
    exercise(Case::UnprovedInvocation);
}

#[test]
fn typed_foreign_tail_rebuild_owned() { exercise(Case::RebuildOwned) }

#[test]
fn typed_foreign_tail_rebuild_shared() { exercise(Case::RebuildShared) }

#[test]
fn typed_foreign_tail_rebuild_exclusive() { exercise(Case::RebuildExclusive) }

#[test]
fn typed_foreign_tail_rebuild_counterexample() { exercise(Case::RebuildWrong) }

enum Case { RebuildOwned, RebuildShared, RebuildExclusive, RebuildWrong, TransformExclusive, WrongField, StrongerPremise, MissingGuarantee, UnprovedInvocation, Transform, TransformNested, TransformCopy, CheckedNested, CheckedAggregate, NestedCallback, AggregateCallback, BorrowedPointer, Borrowed, Function, Record, Pointer, Closed, ClosedRecord, MixedWidth, RecordChoice, PointerChoice }

fn exercise(case: Case) {
    let rebuild = matches!(case, Case::RebuildOwned | Case::RebuildShared | Case::RebuildExclusive | Case::RebuildWrong);
    let borrowed_pointer = matches!(case, Case::BorrowedPointer);
    let borrowed = matches!(case, Case::Borrowed);
    let choice = matches!(case, Case::RecordChoice | Case::PointerChoice);
    let exclusive = matches!(case, Case::TransformExclusive | Case::RebuildExclusive);
    let copied = exclusive || matches!(case, Case::TransformCopy | Case::RebuildShared);
    let borrow_mode = if exclusive { "exclusive" } else { "shared" };
    let wrong_field = matches!(case,Case::WrongField | Case::RebuildWrong);
    let incompatible = matches!(case,Case::StrongerPremise | Case::MissingGuarantee | Case::UnprovedInvocation);
    let transform = rebuild || wrong_field || incompatible || copied || matches!(case,Case::Transform | Case::TransformNested);
    let checked_nested = rebuild || matches!(case, Case::CheckedNested | Case::TransformNested);
    let checked_record = transform || checked_nested || matches!(case, Case::CheckedAggregate);
    let nested = checked_nested || matches!(case, Case::NestedCallback);
    let aggregate = checked_record || nested || matches!(case, Case::AggregateCallback);
    let record = aggregate || borrowed_pointer || borrowed || matches!(case, Case::Record | Case::ClosedRecord | Case::RecordChoice);
    let data = matches!(case, Case::Pointer | Case::PointerChoice);
    let mixed = matches!(case, Case::MixedWidth);
    let closed = borrowed || matches!(case, Case::Closed | Case::ClosedRecord | Case::MixedWidth);
    let input = if mixed { "U8" } else { "I32" };
    let imported = closed && record;
    let fixtures = tempfile::tempdir().unwrap();
    let source = fixtures.path().join("provider.c");
    let object = fixtures.path().join("provider.o");
    fs::write(&source, if rebuild {
        "#include <stddef.h>
         typedef struct { int x,y; } Pair;
         typedef struct { Pair p; long a,b; } Frame;
         _Static_assert(sizeof(Pair)==8 && _Alignof(Pair)==4 && offsetof(Pair,y)==4, \"Pair layout\");
         _Static_assert(sizeof(Frame)==24 && _Alignof(Frame)==8 && offsetof(Frame,p)==0 &&
             offsetof(Frame,a)==8 && offsetof(Frame,b)==16, \"Frame layout\");
         Pair adapt(Frame (*fn)(Frame), Pair p) {
             Frame q = fn((Frame){{p.y+11, p.x-11},100,200});
             if(q.p.x!=p.x-11 || q.p.y!=p.y+11 || q.a!=200 || q.b!=100) __builtin_abort();
             return (Pair){q.p.y + q.b+2, q.p.x + p.x + q.a+3};
         }"
    } else if checked_nested {
        "typedef struct { int x,y; } Pair;
         typedef struct { Pair p; long a,b; } Frame;
         Pair adapt(Frame (*fn)(Frame), Pair p) {
             Frame q = fn((Frame){{p.y+11, p.x-11},100,200});
             return (Pair){q.p.y + q.b+2, q.p.x + p.x + q.a+3};
         }"
    } else if checked_record {
        "typedef struct { int x,y; } Pair;
         Pair adapt(Pair (*fn)(Pair), Pair p) {
             Pair q = fn((Pair){p.y+11, p.x-11});
             return (Pair){q.y, q.x + p.x};
         }"
    } else if nested {
        "typedef struct { int x,y; } Pair;
         typedef struct { Pair p; long a,b; } Frame;
         Pair adapt(Frame (*fn)(Frame,int), Pair p) {
             if (!fn) return p;
             Frame q = fn((Frame){p,100,200},11);
             return (Pair){q.p.y + q.a, q.p.x + p.x + q.b};
         }"
    } else if aggregate {
        "typedef struct { int x,y; } Pair;
         Pair adapt(Pair (*fn)(Pair,int), Pair p) {
             if (!fn) return p;
             Pair q = fn(p,11);
             return (Pair){q.y, q.x + p.x};
         }"
    } else if borrowed_pointer {
        "typedef struct { int x,y; } Pair; const int *adapt(Pair p, const int *v) {
            return p.x < p.y ? v : 0;
        }"
    } else if borrowed {
        "typedef struct { int x,y; } Pair; Pair adapt(int (*f)(int), Pair p, Pair q, Pair r) {
            int n = f(p.y); p.y = 0; return (Pair){n + q.y, r.x + p.x};
        }"
    } else if mixed {
        "int adapt(int (*f)(unsigned char), unsigned char n) { return f(n) + n; }"
    } else if closed && record {
        "typedef struct { int x, y; } Pair; Pair adapt(int (*f)(int), Pair p) { return (Pair){f(p.y),p.x}; }"
    } else if closed {
        "typedef int (*Fn)(int); Fn adapt(Fn f, int *p) { if (p) *p = f(*p ^ 1); return f; }"
    } else if record {
        "typedef struct { int x, y; } Pair; Pair adapt(Pair p, int k) { return (Pair){p.y + k, p.x}; }"
    } else if data {
        "const int *adapt(const int *x, int k) { return k ? x : 0; }"
    } else {
        "typedef int (*Fn)(int); Fn adapt(Fn f, int *p) { if (p && f) *p = f(*p); return f; }"
    }).unwrap();
    assert!(Command::new("cc").args(["-fPIC","-c"]).arg(&source).arg("-o").arg(&object).status().unwrap().success());
    for (policy, linkage) in [("static_library_first","static"),("shared_library_first","shared")] {
        // Reopen each persistent backend for a different provider preference.
        let store = if rebuild && linkage == "shared" { StateStore::Sqlite } else { StateStore::File };
        let state = private_state_directory();
        let mut server = Server::open_with_store(state.path(), store).unwrap();
        let dir = state.path().join("native-libraries/linux-x86_64");
        fs::create_dir_all(&dir).unwrap();
        assert!(Command::new("ar").arg("rcs").arg(dir.join("libforeign_tail_fixture.a")).arg(&object).status().unwrap().success());
        assert!(Command::new("cc").arg("-shared").arg(&object).arg("-o").arg(dir.join("libforeign_tail_fixture.so")).status().unwrap().success());
        let mut version = String::new();
        let mut tag = String::new();
        let mut pair = Value::Null;
        let mut geometry = String::new();
        let mut frame = String::new();
        let mut verified = Value::Null;
        let mut candidate = Value::Null;
        let mut record_proof = Value::Null;
        for owner in ["vendor", "client"] {
            let workspace = server.call("create_package", json!({
                "name":owner, "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,"unified":true
            })).unwrap();
            let id = &workspace["workspace_id"];
            let mut ops = vec![
                json!({"op":"put_contract","id":"plain","rules":[]}),
                json!({"op":"set_version","version":"1","expected_version":null}),
            ];
            let mut definitions = vec![json!({"op":"put_structure","name":"vendor.Pair","id":"pair","parents":[],
                "fields":[{"name":"x","type":"I32"},{"name":"y","type":"I32"}],"copy_policy":"copyable"}),
                json!({"op":"put_structure_layout","id":"geometry","structure":{"local":"pair"},
                    "target_abi_profile":{"abi":"linux-x86_64-sysv","version":1},"fields":[]}),
                json!({"op":"put_structure_type","id":"pair_type","layout":{"local":"geometry"}})];
            if nested {
                definitions.extend([
                    json!({"op":"put_structure","name":"vendor.Frame","id":"frame","parents":[],
                        "fields":[{"name":"p","type":{"struct_impl_hash":{"local":"pair"}}},
                            {"name":"a","type":"I64"},{"name":"b","type":"I64"}],"copy_policy":"copyable"}),
                    json!({"op":"put_structure_layout","id":"outer","structure":{"local":"frame"},
                        "target_abi_profile":{"abi":"linux-x86_64-sysv","version":1},
                        "fields":[{"name":"p","options":[{"layout_hash":{"local":"geometry"}}]}]}),
                    json!({"op":"put_structure_type","id":"frame_type","layout":{"local":"outer"}}),
                ]);
            }
            if record && owner == "vendor" { ops.extend(definitions.clone()); }
            if transform {
                let mut rules=if nested {
                    vec![json!({"kind":"ensures","predicate":"result.a == value.b"}),
                        json!({"kind":"ensures","predicate":"result.b == value.a"}),
                        json!({"kind":"ensures","predicate":if rebuild {"result.p.x == value.p.y"} else {"result.p.x == value.p.x"}}),
                        json!({"kind":"ensures","predicate":if rebuild {"result.p.y == value.p.x"} else {"result.p.y == value.p.y"}})]
                } else {
                    vec![json!({"kind":"ensures","predicate":"result.x == value.y"}),
                        json!({"kind":"ensures","predicate":"result.y == value.x"})]
                };
                if owner=="client" {
                    rules.push(json!({"kind":"requires","predicate":if nested {"value.p.x >= -2147483648"} else {"value.x >= -2147483648"}}));
                }
                if owner=="vendor" && matches!(case,Case::StrongerPremise) {
                    rules.push(json!({"kind":"requires","predicate":"value.x >= 0"}));
                }
                if owner=="vendor" && matches!(case,Case::MissingGuarantee) {
                    rules.pop();
                }
                if owner=="client" && matches!(case,Case::UnprovedInvocation) {
                    rules.push(json!({"kind":"requires","predicate":"value.y >= 0"}));
                }
                ops.push(json!({"op":"put_contract","id":"behavior","rules":rules}));
            }
            ops.push(if owner == "vendor" {
                json!({"op":"put_import","library":"foreign_tail_fixture","type":policy})
            } else {
                json!({"op":"put_import","library":"vendor","type":"native_package","version":version})
            });
            if imported {
                // The shared case retains a weaker caller requirement. Only
                // a successful solver-backed replay can authorize the revision.
                let refined = owner == "vendor" && linkage == "shared";
                if refined {
                    ops.push(json!({"op":"put_contract","id":"precise",
                        "rules":[{"kind":"ensures","predicate":"result == 42"}]}));
                }
                let public = if refined { "precise" } else { "plain" };
                ops.push(json!({"op":"put_interface","id":"compute","name":"vendor.compute",
                    "signature":"(value: I32) -> I32","public_contract":{"local":public}}));
                if owner == "vendor" {
                    ops.extend([
                        json!({"op":"put_function","id":"compute_impl","signature":"(value: I32) -> I32",
                            "canonical_body":"{ return 42i32; }","provided_contract":{"local":public}}),
                        json!({"op":"bind","interface":{"local":"compute"},"implementation":{"local":"compute_impl"},
                            "expected_implementation":null}),
                    ]);
                }
            }
            let mut setup = server.call("apply_change_set",json!({
                "workspace_id":id,"expected_revision":0,"idempotency_key":"setup","operations":ops
            })).unwrap();
            let plain = setup["identities"]["plain"].clone();
            let contract = &plain;
            let mut application = String::new();
            let mut leaf = String::new();
            if closed && owner == "client" {
                let pin = plain.as_str().unwrap();
                let scalar = match case {
                    Case::ClosedRecord => "{ return 13i32; }",
                    Case::MixedWidth => "{ return 1000i32; }",
                    _ => "{ return value; }",
                };
                let defs = server.call("apply_change_set", json!({
                    "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":"callbacks",
                    "operations":[
                        {"op":"put_function","id":"leaf","signature":format!("(value: {input}) -> I32"),
                            "canonical_body":scalar,"provided_contract":plain},
                        {"op":"put_function","id":"consume",
                            "signature":format!(r#"(x: {input}, cb: Callable<(value: {input}) -> I32, "{pin}">) -> I32"#),
                            "canonical_body":"{ cb(x) }","provided_contract":plain}
                    ]
                })).unwrap();
                leaf = defs["identities"]["leaf"].as_str().unwrap().into();
                let consumer = defs["identities"]["consume"].as_str().unwrap();
                let bind = |target: &str| json!({"op":"put_function","id":"application","signature":format!("(x: {input}) -> I32"),
                    "canonical_body":format!(r#"{{ call("{consumer}", "{pin}", x, |v| call("{target}", "{pin}", v)) }}"#),
                    "provided_contract":plain});
                for (key,target) in [("missing", "ab".repeat(32)), ("wrong",consumer.into())] {
                    assert!(server.call("apply_change_set",json!({
                        "workspace_id":id,"expected_revision":defs["revision"],"idempotency_key":key,"operations":[bind(&target)]
                    })).is_err());
                }
                let mut wrapper = bind(&leaf);
                if imported {
                    wrapper["canonical_body"] = json!(format!(r#"{{ call("{consumer}", "{pin}", x, |v| vendor::compute(v)) }}"#));
                }
                setup = server.call("apply_change_set",json!({
                    "workspace_id":id,"expected_revision":defs["revision"],"idempotency_key":"checked","operations":[wrapper]
                })).unwrap();
                application = setup["identities"]["application"].as_str().unwrap().into();
            }
            let (foreign, local) = if record {
                if owner == "vendor" {
                    pair = setup["identities"]["pair"].clone();
                    if nested { frame = setup["identities"]["frame"].as_str().unwrap().into(); }
                    geometry = setup["identities"][if nested {"outer"} else {"geometry"}].as_str().unwrap().into();
                }
                let pin = &pair;
                tag = format!("llmlang_record_{}", pin.as_str().unwrap());
                let ty = json!({"struct_impl_hash":pin});
                if aggregate {
                    let operand = format!("Structure<{}:{geometry}>", if nested {&frame} else {pin.as_str().unwrap()});
                    let cb = if checked_record { format!("CFunction<{operand},{operand}>") }
                        else { format!("CFunction<{operand},I32,{operand}>") };
                    (format!("unsafe (x: {cb}, p: {ty}) -> {ty}"), format!("unsafe (n: {ty}, arg: {cb}) -> {ty}"))
                } else if borrowed_pointer {
                    let shared = json!({"borrow":"shared","type":ty});
                    (format!("unsafe (p: {ty}, v: CConstPtr<I32>) -> CConstPtr<I32>"),
                        format!("unsafe (n: CConstPtr<I32>, arg: {shared}) -> CConstPtr<I32>"))
                } else if borrowed {
                    let shared = json!({"borrow":"shared","type":ty});
                    let exclusive = json!({"borrow":"exclusive","type":ty});
                    (format!("unsafe (x: CFunction<I32,I32>, p: {ty}, q: {ty}, r: {ty}) -> {ty}"),
                        format!("unsafe (n: {shared}, second: {exclusive}, third: {shared}) -> {ty}"))
                } else if choice {
                    (format!("unsafe (x: {ty}, k: I32) -> {ty}"),
                        format!("unsafe (flag: Bool, left: {ty}, right: {ty}, n: I32) -> {ty}"))
                } else if closed {
                    (format!("unsafe (x: CFunction<I32,I32>, p: {ty}) -> {ty}"), format!("unsafe (n: {ty}) -> {ty}"))
                } else {
                    (format!("unsafe (x: {ty}, k: I32) -> {ty}"), format!("unsafe (n: I32, arg: {ty}) -> {ty}"))
                }
            } else if mixed {
                ("unsafe (x: CFunction<U8,I32>, k: U8) -> I32".into(), "unsafe (n: U8) -> I32".into())
            } else if closed {
                ("unsafe (x: CFunction<I32,I32>, p: CMutPtr<I32>) -> CFunction<I32,I32>".into(),
                    "unsafe (n: CMutPtr<I32>) -> CFunction<I32,I32>".into())
            } else if choice {
                ("unsafe (x: CConstPtr<I32>, k: I32) -> CConstPtr<I32>".into(),
                    "unsafe (flag: Bool, left: CConstPtr<I32>, right: CConstPtr<I32>, n: I32) -> CConstPtr<I32>".into())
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
                if borrowed_pointer {
                    (&local, json!("{ return unsafe { vendor::adapt(*arg, n) }; }"))
                } else if borrowed {
                    let pin = plain.as_str().unwrap();
                    (&local, json!(format!(r#"{{ return unsafe {{ vendor::adapt(CFunction(|v| call("{application}", "{pin}", v)), *n, *second, *third) }}; }}"#)))
                } else if choice {
                    (&local, json!("{ return unsafe { vendor::adapt(if flag { left } else { right }, n) }; }"))
                } else if closed {
                    let pin = plain.as_str().unwrap();
                    (&local, json!(format!(r#"{{ return unsafe {{ vendor::adapt(CFunction(|v| call("{application}", "{pin}", v)), n) }}; }}"#)))
                } else {
                    (&local, json!("{ return unsafe { vendor::adapt(arg, n) }; }"))
                }
            };
            ops.extend([
                json!({"op":"put_function","id":"wrapper","signature":signature,"canonical_body":body,
                    "arch":"x86_64","os":"linux","provided_contract":contract}),
                json!({"op":"put_interface","id":"api","name":format!("{owner}.adapt"),"signature":signature,"public_contract":contract}),
                json!({"op":"bind","interface":{"local":"api"},"implementation":{"local":"wrapper"},
                    "expected_implementation":null,"arch":"x86_64","os":"linux"}),
            ]);
            if owner == "client" {
                if record {
                    ops.extend(definitions);
                    let mut incompatible = ops.clone();
                    incompatible[5]["fields"] = json!([{"name":"x","options":[{"byte_order":"net"}]}]);
                    let error = server.call("apply_change_set", json!({
                        "workspace_id":id,"expected_revision":setup["revision"],
                        "idempotency_key":"incompatible_layout","operations":incompatible
                    })).unwrap_err();
                    assert!(error.message.contains("byte order") || error.message.contains("layout"), "{error}");
                    let mut owned = ops.clone();
                    owned[4]["copy_policy"] = json!("forbidden");
                    assert!(server.call("apply_change_set", json!({
                        "workspace_id":id,"expected_revision":setup["revision"],
                        "idempotency_key":"incompatible_ownership","operations":owned
                    })).is_err());
                }
                ops.push(json!({"op":"put_export","interface":{"local":"api"},
                    "declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_adapt"}}));
                if closed {
                    let mut wrong = ops.clone();
                    wrong[0]["signature"] = json!(foreign.replacen(&format!("CFunction<{input},I32>"), "CFunction<U32,I32>", 1));
                    let error = server.call("apply_change_set", json!({
                        "workspace_id":id,"expected_revision":setup["revision"],
                        "idempotency_key":"callback_abi","operations":wrong
                    })).unwrap_err();
                    assert!(error.message.contains("checked application and ABI"), "{error}");
                    for (key, from, to) in [
                        ("not_application", application.as_str(), leaf.as_str()),
                        ("capture", ", v)", ", n)"),
                        ("bad_pin", plain.as_str().unwrap(), leaf.as_str()),
                    ] {
                        let mut changed = ops.clone();
                        changed[1]["canonical_body"] = json!(body.as_str().unwrap().replace(from,to));
                        assert!(server.call("apply_change_set",json!({
                            "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":key,"operations":changed
                        })).is_err(), "{key}");
                    }
                }
                if choice {
                    for (key, replacement) in [("duplicate","left"), ("bad_type","n"), ("dereference","*right")] {
                        let mut bad = ops.clone();
                        bad[1]["canonical_body"] = json!(body.as_str().unwrap().replace("right",replacement));
                        assert!(server.call("apply_change_set",json!({
                            "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":key,"operations":bad
                        })).is_err(),"{key}");
                    }
                }
                if borrowed_pointer {
                    let mut bad = ops.clone();
                    bad[1]["canonical_body"] = json!("{ return unsafe { vendor::adapt(*arg, *n) }; }");
                    assert!(server.call("apply_change_set",json!({
                        "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":"raw_read","operations":bad
                    })).is_err());
                }
                if borrowed {
                    for (key, replacement) in [("escape","second"), ("duplicate_read","*n"), ("nested_read","**second")] {
                        let mut bad = ops.clone();
                        bad[1]["canonical_body"] = json!(body.as_str().unwrap().replace("*second",replacement));
                        assert!(server.call("apply_change_set",json!({
                            "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":key,"operations":bad
                        })).is_err(),"{key}");
                    }
                }
                if aggregate {
                    let mut bad_contract = ops.clone();
                    bad_contract[1]["provided_contract"] = json!({"local":"changed"});
                    bad_contract.push(json!({"op":"put_contract","id":"changed","rules":[
                        {"kind":"requires","predicate":"false"}]}));
                    server.call("apply_change_set", json!({
                        "workspace_id":id,"expected_revision":setup["revision"],
                        "idempotency_key":"contract","operations":bad_contract
                    })).unwrap_err();
                    for (key, from, to) in [
                        ("wrong_layout", geometry.as_str(), "00".repeat(32)),
                        ("wrong_arity", ",Structure<", ",I32,Structure<".into()),
                        ("loan", "Structure<", "Shared<".into()),
                        ("effect", "unsafe (", "async (".into()),
                    ] {
                        let mut changed = ops.clone();
                        for op in &mut changed[..3] {
                            op["signature"] = json!(op["signature"].as_str().unwrap().replace(from, &to));
                        }
                        server.call("apply_change_set", json!({
                            "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":key,"operations":changed
                        })).unwrap_err();
                    }
                }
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
            if transform && owner == "vendor" {
                let operand = if nested { frame.as_str() } else { pair.as_str().unwrap() };
                let ty = json!({"struct_impl_hash":operand});
                let sig = format!("unsafe (value: {ty}) -> {ty}");
                let embedded;
                let fields = if rebuild {
                    embedded = format!("p: Record_{} {{ x: value.p.y, y: value.p.x }}, a: value.b, b: value.a",pair.as_str().unwrap());
                    &embedded
                } else if nested {"p: value.p, a: value.b, b: value.a"} else {"x: value.y, y: value.x"};
                let behavior=&setup["identities"]["behavior"];
                let target=json!({"op":"put_function","id":"transform","signature":sig,
                    "canonical_body":format!("{{ return Record_{operand} {{ {fields} }}; }}"),"provided_contract":behavior});
                if rebuild {
                    let body=target["canonical_body"].as_str().unwrap();
                    for (key,invalid) in [
                        ("different_record",body.replace(pair.as_str().unwrap(),operand)),
                        ("wrong_base",body.replace("value.p.y","value.a.y")),
                        ("effect",body.replace("value.p.y","helper(value.p.y)")),
                        ("missing_member",body.replace(", y: value.p.x","")),
                        ("duplicate_member",body.replace("y: value.p.x","x: value.p.x")),
                        ("unknown_projection",body.replace("value.p.y","value.p.z")),
                        ("wrong_width",body.replace("a: value.b","a: value.p")),
                    ] {
                        assert_ne!(invalid,body);
                        let mut bad=target.clone();
                        bad["canonical_body"]=json!(invalid);
                        server.call("apply_change_set",json!({"workspace_id":id,"expected_revision":setup["revision"],
                            "idempotency_key":key,"operations":[bad]})).unwrap_err();
                    }
                }
                let mut wrong=target.clone();
                wrong["canonical_body"]=if rebuild {json!(target["canonical_body"].as_str().unwrap().replace("x: value.p.y","x: value.p.x"))}
                    else {json!(wrong["canonical_body"].as_str().unwrap()
                    .replace("x: value.y","x: value.x").replace("a: value.b","a: value.a"))};
                let target=if wrong_field {wrong} else {target};
                ops.extend([target,
                    json!({"op":"put_interface","id":"compute","name":"vendor.compute","signature":sig,"public_contract":behavior}),
                    json!({"op":"bind","interface":{"local":"compute"},"implementation":{"local":"transform"},"expected_implementation":null})]);
            }
            if owner == "client" && checked_record {
                // Stage an unbound typed forwarder to retain vendor.Pair, then
                // bind only the checked application at the published entry.
                let mut initial = vec![ops[0].clone(),ops[1].clone()];
                initial.extend_from_slice(&ops[4..ops.len()-1]);
                let operand = if nested { frame.as_str() } else { pair.as_str().unwrap() };
                let ty = json!({"struct_impl_hash":operand});
                let input = format!("Record_{operand}");
                let pin = plain.as_str().unwrap();
                let requirement=if transform {setup["identities"]["behavior"].as_str().unwrap()} else {pin};
                initial.extend([
                    json!({"op":"put_function","id":"leaf","signature":format!("unsafe (value: {ty}) -> {ty}"),
                        "canonical_body":"{ return value; }","provided_contract":plain}),
                    json!({"op":"put_function","id":"consume","provided_contract":plain,
                        "signature":format!(r#"unsafe (x: {input}, cb: Callable<unsafe (value: {input}) -> {input}, "{requirement}">) -> {input}"#),
                        "canonical_body":"{ unsafe { cb(x) } }"})
                ]);
                if transform {
                    let idx=initial.len()-2;
                    initial[idx]=json!({"op":"put_interface","id":"compute","name":"vendor.compute",
                        "signature":format!("unsafe (value: {ty}) -> {ty}"),"public_contract":requirement});
                }
                let defs = server.call("apply_change_set",json!({
                    "workspace_id":id,"expected_revision":setup["revision"],"idempotency_key":"retain","operations":initial
                })).unwrap();
                if !transform {leaf = defs["identities"]["leaf"].as_str().unwrap().into();}
                let consumer = defs["identities"]["consume"].as_str().unwrap();
                let call = if transform {
                    format!(r#"{{ unsafe {{ call("{consumer}", "{pin}", x, |v| vendor::compute(v)) }} }}"#)
                } else {format!(r#"{{ unsafe {{ call("{consumer}", "{pin}", x, |v| call("{leaf}", "{pin}", v)) }} }}"#)};
                let binding = json!({"op":"put_function","id":"application","signature":format!("unsafe (x: {ty}) -> {ty}"),
                    "canonical_body":call,"provided_contract":plain});
                if transform {
                    let mut unscoped=binding.clone();
                    unscoped["canonical_body"]=json!(call.replace("unsafe ",""));
                    server.call("apply_change_set",json!({
                        "workspace_id":id,"expected_revision":defs["revision"],"idempotency_key":"scope","operations":[unscoped]
                    })).unwrap_err();
                }
                let mut captured = binding.clone();
                captured["canonical_body"] = json!(call.replace(", v)",", x)").replace("compute(v)","compute(x)"));
                server.call("apply_change_set",json!({
                    "workspace_id":id,"expected_revision":defs["revision"],"idempotency_key":"capture","operations":[captured]
                })).unwrap_err();
                let attempt = server.call("apply_change_set",json!({
                    "workspace_id":id,"expected_revision":defs["revision"],"idempotency_key":"bind_record","operations":[binding]
                }));
                if incompatible {
                    let error=attempt.unwrap_err();
                    assert_eq!(error.code,"VerificationFailed","{error}");
                    assert_eq!(Server::unified_version_hash(server.active_unified("vendor").unwrap().unwrap().1).unwrap(),version);
                    return;
                }
                setup=attempt.unwrap();
                application = setup["identities"]["application"].as_str().unwrap().into();
                let outer = json!({"struct_impl_hash":pair});
                let param=if copied { json!({"borrow":borrow_mode,"type":outer}) } else {outer.clone()};
                let signature = format!("unsafe (n: {param}) -> {outer}");
                ops = vec![ops[1].clone(),ops[2].clone(),ops[3].clone(),ops.last().unwrap().clone()];
                ops[0]["canonical_body"] = json!(format!(r#"{{ return unsafe {{ vendor::adapt(CFunction(|v| call("{application}", "{pin}", v)), n) }}; }}"#));
                if copied {ops[0]["canonical_body"]=json!(ops[0]["canonical_body"].as_str().unwrap().replace(", n)",", *n)"));}
                ops[0]["signature"] = json!(signature);
                ops[1]["signature"] = json!(signature);
            }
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
            if transform && owner=="vendor" {
                let checks=report["report"]["report"]["record_result_checks"].as_array().unwrap_or_else(||panic!("{report}"));
                if wrong_field {
                    assert_eq!(report["report"]["ok"],false);
                    let bad=checks.iter().find(|check|check["status"]=="REJECTED").unwrap();
                    let (input,result)=if rebuild {("value.p.y","result.p.x")} else {("value.y","result.x")};
                    assert_ne!(bad["arguments"][input],bad["result"][result]);
                    server.call("commit_workspace",scope).unwrap_err();
                    assert!(server.active_unified("vendor").unwrap().is_none());
                    return;
                }
                assert_eq!(checks.len(),2);
                assert!(checks.iter().all(|check|check["status"]=="VERIFIED"));
            }
            assert_eq!(report["report"]["ok"], true,"{report}");
            if owner == "client" {
                let checks = report["dependency_upgrade"]["checks"].as_array().unwrap();
                let implementation = &checks.iter().find(|c| c["qualified_interface"] == "vendor.adapt"
                    && (!checked_record || !c["implementation_proof"]["checked_callback"].is_null()))
                    .unwrap()["implementation_proof"];
                verified = implementation["native_resolution"].clone();
                if closed || checked_record {
                    let proof = &implementation["checked_callback"];
                    assert_eq!(proof["application"]["impl_hash"], application);
                    if transform {
                        assert_eq!(proof["body"]["callback"]["reference"]["qualified_interface"],"vendor.compute");
                        let selection=checks.iter().find(|c|c["qualified_interface"]=="vendor.compute").unwrap();
                        assert_eq!(selection["status"],"VERIFIED");
                        assert_ne!(selection["required_contract_hash"],selection["candidate_contract_hash"]);
                        assert_eq!(selection["candidate_contract_hash"],selection["provided_contract_hash"]);
                        if rebuild {
                            record_proof = json!({"refinement_proof":selection["refinement_proof"],
                                "implementation_proof":selection["implementation_proof"]});
                            let effects=&record_proof["implementation_proof"]["record_effects"];
                            assert_eq!(effects["layouts"][&frame],geometry);
                            assert_eq!(effects["layouts"].as_object().unwrap().len(),2);
                            assert_eq!(effects["cleanup"],json!([]));
                            assert_eq!(effects["calls"],json!([]));
                            assert_eq!(effects["features"],json!(["lang.type.i64"]));
                        }
                        for proof in ["refinement_proof","implementation_proof"] {
                            assert_eq!(selection[proof]["backend"],"Boogie");
                        }
                    } else if imported {
                        assert_eq!(proof["body"]["callback"]["reference"]["qualified_interface"], "vendor.compute");
                        let selection = checks.iter().find(|c| c["qualified_interface"] == "vendor.compute").unwrap();
                        assert_eq!(selection["status"],"VERIFIED");
                        if linkage == "shared" {
                            assert_eq!(selection["refinement_proof"]["backend"],"Boogie");
                        }
                    } else {
                        assert_eq!(proof["body"]["callback"]["reference"]["impl_hash"], leaf);
                    }
                }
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
                if matches!(case, Case::NestedCallback) {
                    let mut request = scope.clone();
                    request["native_candidate"] = json!({"target":"linux-x86_64","artifact_kind":"c_shared","optimize":false});
                    let prepared = server.call("verify_workspace",request).unwrap();
                    candidate = prepared["native_candidate"]["build_inputs"].clone();
                    assert_eq!(candidate["native_resolutions"],json!([verified]));
                }
            }
            let commit = server.call("commit_workspace",scope).unwrap();
            let slot = published_slot(&commit);
            if owner == "vendor" {
                version = Server::unified_version_hash(&server.state.snapshots[&slot]).unwrap().into();
            }
        }
        drop(server);
        let mut server = Server::open_with_store(state.path(), store).unwrap();
        if rebuild {
            let (_,client)=server.active_unified("client").unwrap().unwrap();
            let members=publication::target_members(&server,client,native::LINUX_X86_64,true).unwrap();
            let (site,selected)=members.links.iter().find(|((_,edge),_)| edge.qualified_interface=="vendor.compute").unwrap();
            let binding=&members.dependent_bindings[site];
            assert!(members.callbacks.admits(site,selected,binding));
            assert!(members.callbacks.admits_record(site,&record_proof));
            for path in ["/implementation_proof/query_hash","/refinement_proof/query_hash",
                         "/implementation_proof/record_effects/features","/implementation_proof/record_effects/layouts","/implementation_proof/record_effects/cleanup",
                         "/implementation_proof/record_effects/body_hash","/implementation_proof/record_effects/calls"] {
                let mut damaged=record_proof.clone();
                *damaged.pointer_mut(path).unwrap()=json!("stale");
                assert!(!members.callbacks.admits_record(site,&damaged));
            }
            let mut stale=binding.clone();
            stale.provider_inputs_hash=Some("00".repeat(32));
            assert!(!members.callbacks.admits(site,selected,&stale));
            let (_,vendor)=server.active_unified("vendor").unwrap().unwrap();
            for (key,value) in [("cleanup",json!("release")),("contract_hash",json!("00".repeat(32))),
                                ("copy_policy",json!("forbidden"))] {
                let mut damaged=vendor.package();
                let declarations=damaged.tables.get_mut("structures").unwrap();
                declarations.get_mut(pair.as_str().unwrap()).unwrap()["canonical_declaration"][key]=value;
                assert!(dependency_upgrade::callbacks::records::implementation(&damaged,&vendor.tables["functions"][selected]).is_err());
            }
        }
        let args = json!({"package_name":"client","target":"linux-x86_64","artifact_kind":"c_shared",
            "expected_native_resolutions":[verified]});
        for optimize in [false,true].into_iter().take(if aggregate { 2 } else { 1 }) {
            let mut args = args.clone();
            if aggregate { args["optimize"] = json!(optimize); }
            if !optimize && matches!(case, Case::NestedCallback) {
                args["expected_build_inputs"] = candidate.clone();
                let mut stale = args.clone();
                stale.as_object_mut().unwrap().remove("expected_native_resolutions");
                stale["expected_build_inputs"]["native_resolutions"][0]["layouts"][&frame] = json!({});
                assert_eq!(server.call("build_package",stale).unwrap_err().code,"MissingDependency");
            }
            let built = server.call("build_package", args.clone()).unwrap();
            if rebuild { assert_eq!(built["verification_status"], "unchecked"); }
            assert_eq!(built["native_resolutions"][0]["owners"]["vendor"],version);
            assert_eq!(built["native_resolutions"][0]["contract"]["calling_convention"],"C");
            if closed {
                let mut stale = args.clone();
                stale["expected_native_resolutions"][0]["contract"]["callbacks"][0]["contract"]["calling_convention"] = json!("stdcall");
                assert_eq!(server.call("build_package", stale).unwrap_err().code, "MissingDependency");
            }
            if aggregate {
                let callback = &verified["contract"]["callbacks"][0];
                let abi = &callback["contract"];
                let bytes = if nested { 24 } else { 8 };
                assert_eq!(callback["slot"], json!({"parameter":0}));
                assert!(callback["spelling"].as_str().unwrap().contains(&geometry));
                assert_eq!(abi["parameters"][0]["byte_size"], bytes);
                assert_eq!(abi["result"]["byte_size"], bytes);
                if checked_record {
                    let mut stale = args.clone();
                    stale["expected_native_resolutions"][0]["record_callbacks"] = json!({});
                    assert_eq!(server.call("build_package",stale).unwrap_err().code,"MissingDependency");
                } else {
                    assert_eq!(abi["parameters"][1]["placement"], json!({"registers":["rsi"]}));
                }
                if nested {
                    assert_eq!(abi["parameters"][0]["placement"], "stack");
                    assert_eq!(abi["result"]["placement"], json!({"indirect":"rdi"}));
                } else {
                    assert_eq!(abi["parameters"][0]["placement"], json!({"registers":["rdi"]}));
                    assert_eq!(abi["result"]["placement"], json!({"registers":["rax"]}));
                }
                for path in ["/contract/callbacks/0/spelling","/contract/callbacks/0/contract/result/placement",
                             "/assumed_contract_hash","/identity"] {
                    let mut stale = args.clone();
                    *stale["expected_native_resolutions"][0].pointer_mut(path).unwrap() = json!("stale");
                    assert_eq!(server.call("build_package",stale).unwrap_err().code,"MissingDependency");
                }
            }
            if record {
                let mut stale = args.clone();
                stale["expected_native_resolutions"][0]["layouts"] = json!({});
                assert_eq!(server.call("build_package", stale).unwrap_err().code, "MissingDependency");
            }
            if copied {
                let plans=verified["record_reads"].as_object().unwrap();
                assert_eq!(plans.len(),1);
                let (caller,plan)=plans.iter().next().unwrap();
                assert_eq!(plan.as_array().unwrap().len(),1);
                assert_eq!(plan[0]["mode"],borrow_mode);
                assert_eq!(plan[0]["lifetime"],"copy_before_foreign_call");
                assert_eq!(plan[0]["alias"],if exclusive {"disjoint"} else {"shared_reads"});
                assert_eq!(plan[0]["record"],pair);
                let mut stale=args.clone();
                stale["expected_native_resolutions"][0]["record_reads"][caller][0]["lifetime"]=json!("retained");
                assert_eq!(server.call("build_package",stale).unwrap_err().code,"MissingDependency");
            }
            if borrowed {
                let plans = verified["record_reads"].as_object().unwrap();
                assert_eq!(plans.len(), 1);
                let (caller, plan) = plans.iter().next().unwrap();
                assert_eq!(plan[0]["mode"], "shared");
                assert_eq!(plan[1]["mode"], "exclusive");
                assert_eq!(plan[2]["record"], pair);
                assert_eq!(plan[2]["size"], 8);
                for field in ["mode", "layout", "lifetime", "alias"] {
                    let mut stale = args.clone();
                    stale["expected_native_resolutions"][0]["record_reads"][caller][1][field] = json!("stale");
                    assert_eq!(server.call("build_package", stale).unwrap_err().code, "MissingDependency");
                }
                assert_eq!(server.call("build_package", args.clone()).unwrap()["native_resolutions"], built["native_resolutions"]);
            }
            args["expected_native_resolutions"][0]["symbol"] = json!("changed");
            assert_eq!(server.call("build_package",args).unwrap_err().code,"MissingDependency");
            let client = fixtures.path().join("client.c");
            let binary = fixtures.path().join("client");
            fs::write(&client, if transform {
                let borrow=if copied {"&"} else {""};
                let bad=if copied {r#"if(argc>1) {
                    Pair *bad = argv[1][0]=='n' ? 0 : (Pair*)((char*)&p+1);
                    return llmlang_c_adapt(bad).llmlang_field_x;
                }"#} else {""};
                let (x,y,a,b)=if rebuild {(143,226,120,200)} else if nested {(108,261,95,225)} else {(41,23,18,-3)};
                format!(r#"typedef struct {tag} Pair;
                    int main(int argc, char **argv) {{
                        Pair p = {{17,30}};
                        {bad}
                        Pair r = llmlang_c_adapt({borrow}p);
                        Pair q = {{4,7}}, s = llmlang_c_adapt({borrow}q);
                        return r.llmlang_field_x!={x} || r.llmlang_field_y!={y}
                            || s.llmlang_field_x!={a} || s.llmlang_field_y!={b}
                            || p.llmlang_field_x!=17 || p.llmlang_field_y!=30;
                    }}"#)
            } else if checked_nested {
                format!(r#"typedef struct {tag} Pair;
                    int main(void) {{
                        Pair p = {{17,30}}, r = llmlang_c_adapt(p);
                        Pair q = {{4,7}}, s = llmlang_c_adapt(q);
                        return r.llmlang_field_x!=208 || r.llmlang_field_y!=161
                            || s.llmlang_field_x!=195 || s.llmlang_field_y!=125;
                    }}"#)
            } else if checked_record {
                format!(r#"typedef struct {tag} Pair;
                    int main(void) {{
                        Pair p = {{17,30}}, r = llmlang_c_adapt(p);
                        Pair q = {{4,7}}, s = llmlang_c_adapt(q);
                        return r.llmlang_field_x!=6 || r.llmlang_field_y!=58
                            || s.llmlang_field_x!=-7 || s.llmlang_field_y!=22;
                    }}"#)
            } else if nested {
                format!(r#"typedef struct {tag} Pair;
                    typedef struct llmlang_record_{frame} Frame;
                    static int count;
                    static Frame transform(Frame p, int k) {{
                        ++count;
                        Pair v = p.llmlang_field_p;
                        return (Frame){{{{v.llmlang_field_y + k, v.llmlang_field_x - k}},
                            p.llmlang_field_b + 2, p.llmlang_field_a + 3}};
                    }}
                    int main(void) {{
                        Pair p = {{17,30}}, r = llmlang_c_adapt(p,transform);
                        Pair z = llmlang_c_adapt(p,0);
                        return count!=1 || r.llmlang_field_x!=208 || r.llmlang_field_y!=161
                            || z.llmlang_field_x!=17 || z.llmlang_field_y!=30;
                    }}"#)
            } else if aggregate {
                format!(r#"typedef struct {tag} Pair;
                    static int count;
                    static Pair transform(Pair p, int k) {{
                        ++count;
                        return (Pair){{p.llmlang_field_y + k, p.llmlang_field_x - k}};
                    }}
                    int main(void) {{
                        Pair p = {{17,30}}, r = llmlang_c_adapt(p,transform);
                        Pair z = llmlang_c_adapt(p,0);
                        return count!=1 || r.llmlang_field_x!=6 || r.llmlang_field_y!=58
                            || z.llmlang_field_x!=17 || z.llmlang_field_y!=30;
                    }}"#)
            } else if borrowed_pointer {
                format!(r#"int main(void) {{
                    struct {tag} p = {{1,2}}, q = {{3,2}};
                    int value = 7;
                    return llmlang_c_adapt(&value,&p) != &value || llmlang_c_adapt(&value,&q) != 0 ||
                        llmlang_c_adapt(0,&p) != 0 || value != 7;
                }}"#)
            } else if borrowed {
                format!(r#"#include <sys/resource.h>
                    typedef struct {tag} Pair;
                    int main(int argc, char **argv) {{
                        struct rlimit limit = {{0,0}};
                        setrlimit(RLIMIT_CORE, &limit);
                        Pair pair[2] = {{{{17,30}},{{4,5}}}};
                        Pair *a = pair, *b = pair+1, *c = pair;
                        if (argc > 1) switch (argv[1][0]) {{
                            case 'n': a = 0; break;
                            case 'm': b = (Pair*)((char*)a+1); break;
                            case 'p': b = (Pair*)((char*)a+4); break;
                            case 'a': c = b; break;
                            case 'w': b = (Pair*)(UINTPTR_MAX-3); break;
                        }}
                        Pair r = llmlang_c_adapt(a,b,c);
                        return r.llmlang_field_x!=47 || r.llmlang_field_y!=34 ||
                            a->llmlang_field_y!=30 || b->llmlang_field_y!=5;
                    }}"#)
            } else if choice && record {
                format!("int main(void) {{ struct {tag} a={{2,3}}, b={{5,7}}; struct {tag} x=llmlang_c_adapt(true,a,b,11), y=llmlang_c_adapt(false,a,b,13); return x.llmlang_field_x!=14 || x.llmlang_field_y!=2 || y.llmlang_field_x!=20 || y.llmlang_field_y!=5; }}")
            } else if choice {
                "int main(void){int a=1,b=2; return llmlang_c_adapt(true,&a,&b,1)!=&a || llmlang_c_adapt(false,&a,&b,1)!=&b || llmlang_c_adapt(false,&a,0,1)!=0;}".into()
            } else if mixed {
                "int main(void){return llmlang_c_adapt(255)!=1255 || llmlang_c_adapt(0)!=1000;}".into()
            } else if closed && record {
                format!("int main(void) {{ struct {tag} p = {{17,30}}; struct {tag} r = llmlang_c_adapt(p); return r.llmlang_field_x != 42 || r.llmlang_field_y != 17; }}")
            } else if closed {
                "int main(void){ int x=21; int (*f)(int)=llmlang_c_adapt(&x); return x!=20 || !f || f(4)!=4 || f(-7)!=-7 || llmlang_c_adapt(0)!=f; }".into()
            } else if record {
                format!("int main(void) {{ struct {tag} p = {{17, 30}}; struct {tag} r = llmlang_c_adapt(12,p); return r.llmlang_field_x != 42 || r.llmlang_field_y != 17; }}")
            } else if data {
                "int main(void){ int x=42; return llmlang_c_adapt(1,&x)!=&x || llmlang_c_adapt(0,&x)!=0; }".into()
            } else {
                "static int twice(int n){return n*2;} int main(void){ int x=21; int (*f)(int)=llmlang_c_adapt(&x,twice); return x!=42 || f!=twice || f(4)!=8 || llmlang_c_adapt(0,0)!=0; }".into()
            }).unwrap();
            assert!(Command::new("cc").arg(if optimize { "-O3" } else { "-O0" }).args(["-Werror","-include"]).arg(built["header"].as_str().unwrap())
                .arg(&client).arg(built["artifact"].as_str().unwrap()).arg("-o").arg(&binary).status().unwrap().success());
            if copied {
                use std::os::unix::process::ExitStatusExt;
                for bad in ["null","misaligned"] {
                    assert_eq!(Command::new(&binary).arg(bad).status().unwrap().signal(), Some(6), "{bad}");
                }
            }
            if borrowed {
                use std::os::unix::process::ExitStatusExt;
                for bad in ["null","misaligned","partial","alias","wrap"] {
                    assert_eq!(Command::new(&binary).arg(bad).status().unwrap().signal(), Some(6), "{bad}");
                }
            }
            assert!(Command::new(binary).status().unwrap().success());
        }
    }
}
