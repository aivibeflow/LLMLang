//! ADR-040 semantic registration vectors and position-sensitive PC-1..12 admission.
use llmlang_spg::{
    canonical_ast::{decode_body, encode_body, AstEnvelope},
    primitive::{reference, resolve, wrapper_body, wrapper_name},
    semantic_identity::SemanticFunction,
    Graph, GraphLoadOptions, Manifest, Package, CALLABLE_EFFECTS_LANGUAGE_VERSION,
};
use serde_json::{json, Value};

const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const SYSCALL: &str = "(number: USize, arg0: USize, arg1: USize, arg2: USize, arg3: USize, arg4: USize, arg5: USize) -> I64";
const WRAPPERS: [(&str, &str, &str); 4] = [
    (
        "builtin__syscall",
        SYSCALL,
        "sha256:21897e1982b774950870dddc43d15732340ad77b0f85287ff59062d0210690b7",
    ),
    (
        "builtin__trap",
        "() -> Never",
        "sha256:aa2fc70fff084b0ba8b30076da91d2a0c5e56452771ca7f77901d129ccadc3d4",
    ),
    (
        "builtin__libc_thread_errno_slot",
        "() -> CMutPtr<I32>",
        "sha256:8fbe33171c67a46861cbeef13525a0fdc69352d69715e96267eb771c73ed8536",
    ),
    (
        "builtin__libc_task_errno_slot",
        "() -> CMutPtr<I32>",
        "sha256:9b253554efa56ebe1d8ad5d52bf516972bf03c91bee08ee0f4fc89aa0e309909",
    ),
];

fn package() -> Package {
    Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap()
}

fn stage(package: &mut Package, signature: &str, body: Value, contract: &str) {
    stage_on(package, signature, body, contract, ("", ""));
}

fn stage_on(
    package: &mut Package,
    signature: &str,
    body: Value,
    contract: &str,
    (arch, os): (&str, &str),
) {
    let signature = llmlang_spg::parse_function_signature(&package.manifest, signature).unwrap();
    let hash = package.stage_function_signature(&signature.typed).unwrap();
    let function = SemanticFunction::new(&hash, body, contract, arch, os).unwrap();
    package.tables.get_mut("contracts").unwrap().insert(
        contract.into(),
        json!({
            "contract_hash": contract, "contract_kind": "function",
            "user_request_texts": [], "review_records": [],
        }),
    );
    package
        .tables
        .get_mut("functions")
        .unwrap()
        .insert(function.impl_hash.clone(), function.to_row().unwrap());
}

#[test]
fn registered_wrapper_vectors_round_trip_and_require_the_owner() {
    let mut package = package();
    for (name, signature, expected) in WRAPPERS {
        assert_eq!(reference(name, CONTRACT).unwrap(), expected);
        assert_eq!(resolve(expected, CONTRACT).unwrap(), name);
        let body = wrapper_body(name, CONTRACT).unwrap();
        assert_eq!(wrapper_name(&body, CONTRACT).unwrap(), Some(name));
        let bytes = encode_body(&body).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), body);
        let typed = AstEnvelope::decode(&bytes).unwrap();
        assert_eq!(serde_json::to_value(typed).unwrap(), body);
        let target = if name == "builtin__syscall" {
            ("x86_64", "linux")
        } else {
            ("", "")
        };
        stage_on(&mut package, signature, body, CONTRACT, target);
    }
    Graph::from_named_package(&package, Some("builtin")).unwrap();
    for owner in [None, Some("app")] {
        let error = Graph::from_named_package(&package, owner).unwrap_err();
        assert!(
            error.to_string().contains("owning package builtin"),
            "{error}"
        );
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pkg");
    llmlang_spg::save(&path, &package, Default::default()).unwrap();
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let graph = llmlang_spg::load_graph(
        &path,
        versions,
        GraphLoadOptions {
            package_name: Some("builtin"),
            ..Default::default()
        },
    )
    .unwrap();
    let error = llmlang_spg::load_graph(
        &path,
        versions,
        GraphLoadOptions {
            package_name: Some("app"),
            previous: Some(&graph),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("owning package builtin"),
        "{error}"
    );
}

#[test]
fn references_must_bind_the_registered_contract_outcome_and_prototype() {
    let trap = wrapper_body("builtin__trap", CONTRACT).unwrap();
    let mut stale = trap.clone();
    // An ADR-040 verification-context digest is correctly spelled but is
    // never a registration reference (PC-7).
    use sha2::{Digest, Sha256};
    let premise = json!([
        "llmlang-primitive-contracts/v1", {"arch":"x86_64", "os":"linux"},
        "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324",
        format!("sha256:{}", "ab".repeat(32)), CALLABLE_EFFECTS_LANGUAGE_VERSION,
        llmlang_spg::language_component_registry_digest(),
        llmlang_spg::primitive::registration("builtin__trap", CONTRACT).unwrap(),
    ]);
    let context = Sha256::digest(serde_json::to_vec(&premise).unwrap());
    stale["body"]["statements"][0]["value"]["reference"] = json!(format!("sha256:{context:x}"));
    let mut mismatch = trap.clone();
    mismatch["body"]["statements"][0]["value"]["reference"] = json!(WRAPPERS[0].2);
    let wrong = "11".repeat(32);
    for (signature, body, provided, diagnostic) in [
        ("() -> Never", stale, CONTRACT, "registered primitive"),
        (
            "() -> Never",
            mismatch,
            CONTRACT,
            "does not match its registration",
        ),
        ("() -> I64", trap.clone(), CONTRACT, "registered signature"),
        ("() -> Never", trap, &wrong, "registered primitive"),
    ] {
        let mut package = package();
        stage(&mut package, signature, body, provided);
        let error = Graph::from_named_package(&package, Some("builtin")).unwrap_err();
        assert!(error.to_string().contains(diagnostic), "{error}");
    }
}

#[test]
fn historical_syscall_body_remains_decodable_and_cannot_bind_the_active_registration() {
    const HISTORICAL: &str = "(number: Usize, arg0: Usize, arg1: Usize, arg2: Usize, arg3: Usize, arg4: Usize, arg5: Usize) -> AbiResult";
    const REFERENCE: &str =
        "sha256:40df6df1fc736bb80e32fc1830a008e21531450ccf2d072af9528c5f5f37b3f2";
    let active = wrapper_body("builtin__syscall", CONTRACT).unwrap();
    assert_eq!(
        llmlang_spg::semantic_identity::body_hash(&active).unwrap(),
        "c529afadfe2b2a3ef29b3ddc6d942192c74f802d9c3394d9ef701a800b235abd",
    );
    let mut historical = active;
    historical["body"]["result"] = json!("AbiResult");
    let call = &mut historical["body"]["statements"][0]["value"];
    call["result"] = json!("AbiResult");
    call["reference"] = json!(REFERENCE);
    let bytes = encode_body(&historical).unwrap();
    assert_eq!(decode_body(&bytes).unwrap(), historical);
    assert_eq!(
        llmlang_spg::semantic_identity::body_hash(&historical).unwrap(),
        "96dab0f3871b5adc18c7ee81aa16428574fd9c7e311fd0c3458fd5bca7fd0fc1",
    );
    assert!(resolve(REFERENCE, CONTRACT).is_err());
    let mut archived = package();
    let signature = llmlang_spg::parse_function_signature(&archived.manifest, HISTORICAL).unwrap();
    let mut old = Package::empty(archived.manifest.clone());
    let exact = old.stage_function_signature(&signature.typed).unwrap();
    assert_eq!(old.tables["function_signatures"][&exact]["function_signature_content"], HISTORICAL);
    let error = archived.stage_function_signature(&signature.typed).unwrap_err();
    assert_eq!(error.to_string(), "unified scalar signatures require USize");
    assert!(archived.tables["function_signatures"].is_empty());

    // Restamp the size type alone. The historical result, reference and
    // encoded body must still fail independent primitive registration.
    let current = signature.restamp_historical_size_types().unwrap();
    let text = llmlang_spg::function_signature_text(&current.typed).unwrap();
    assert_eq!(text, HISTORICAL.replace("Usize", "USize"));
    stage_on(
        &mut archived,
        &text,
        historical,
        CONTRACT,
        ("x86_64", "linux"),
    );
    let error = Graph::from_named_package(&archived, Some("builtin")).unwrap_err();
    assert!(
        error.to_string().contains("registered primitive"),
        "{error}"
    );
}

#[test]
fn primitive_wrapper_arguments_are_exact_and_ordered() {
    let syscall = wrapper_body("builtin__syscall", CONTRACT).unwrap();
    let mutate = |change: fn(&mut Value)| {
        let mut ast = syscall.clone();
        change(&mut ast["body"]["statements"][0]["value"]);
        assert!(encode_body(&ast).is_err(), "{ast}");
    };
    mutate(|node| node["operand"] = json!({"kind":"binding", "id":0}));
    mutate(|node| {
        node["arguments"].as_array_mut().unwrap().pop();
    });
    mutate(|node| node["arguments"].as_array_mut().unwrap().swap(0, 1));
    mutate(|node| node["arguments"][0] = json!({"kind":"i64","value":0}));
    mutate(|node| node["result"] = json!("Never"));
    let mut trap = wrapper_body("builtin__trap", CONTRACT).unwrap();
    trap["body"]["statements"][0]["value"]["arguments"] = json!([]);
    assert!(encode_body(&trap).is_err());
}

#[test]
fn primitive_outcomes_are_excluded_from_all_ordinary_value_positions() {
    for surface in ["AbiResult", "Never", "CMutPtr<I32>"] {
        let primitive =
            json!({"kind":"primitive_call", "reference":WRAPPERS[0].2, "result":surface});
        let close = json!({"kind":"return","value":{"kind":"i64","value":0}});
        let binding = json!({"kind":"binding","id":0});
        let call = json!({"kind":"interface_call",
            "reference":{"impl_hash":"ab".repeat(32),"required_contract_hash":CONTRACT},
            "signature":{"parameters":[surface],"result":"i64"},"arguments":[primitive]});
        for body in [
            json!({"parameters":[surface],"result":"i64","statements":[close]}),
            json!({"parameters":[],"result":surface,"statements":[close]}),
            json!({"parameters":[format!("Option<{surface}>")],"result":"i64","statements":[close]}),
            json!({"parameters":[],"result":"i64","statements":[
                {"kind":"let","id":0,"ty":surface,"initializer":primitive},close]}),
            json!({"parameters":[],"result":"i64","statements":[{"kind":"return","value":call}]}),
            json!({"parameters":[],"result":"i64","statements":[{"kind":"discard","value":{
                "kind":"primitive_call","reference":WRAPPERS[1].2,"result":"Unit","operand":primitive}},close]}),
            json!({"parameters":[surface],"result":surface,"statements":[{"kind":"return","value":binding}]}),
        ] {
            let ast = json!({"encoding_version":1,"body":body});
            assert!(encode_body(&ast).is_err(), "{ast}");
        }
    }
}

#[test]
fn guarded_float_references_admit_only_their_typed_operand_and_outcome() {
    let provider = "077ec430c0ec3bed86fe8dff1c5e39a05c96e60ca9c549beacdb29ed3a92ba3a";
    let reference = llmlang_spg::primitive::guarded_reference(provider).unwrap();
    let body = json!({"encoding_version":1,"body":{
        "parameters":["f64"],"result":"f64","statements":[{"kind":"return","value":{
            "kind":"primitive_call", "reference":reference,
            "operand":{"kind":"binding","id":0}, "result":"f64",
        }}],
    }});
    let mut valid = package();
    stage(&mut valid, "(value: F64) -> F64", body.clone(), CONTRACT);
    Graph::from_named_package(&valid, Some("builtin")).unwrap();
    let mut wrong = package();
    stage(&mut wrong, "(other: F64) -> F64", body.clone(), CONTRACT);
    let error = Graph::from_named_package(&wrong, Some("builtin")).unwrap_err();
    assert!(error.to_string().contains("signature mismatch"), "{error}");
    let mut missing = package();
    let mut without_operand = body;
    without_operand["body"]["statements"][0]["value"]
        .as_object_mut()
        .unwrap()
        .remove("operand");
    stage(
        &mut missing,
        "(value: F64) -> F64",
        without_operand,
        CONTRACT,
    );
    let error = Graph::from_named_package(&missing, Some("builtin")).unwrap_err();
    assert!(
        error.to_string().contains("operand or result mismatch"),
        "{error}"
    );
}

#[test]
fn primitive_availability_is_separate_from_language_admission() {
    // The active Linux I64 registration requires the exact target scope.
    // Edition admission is still an independent check.
    let mut valid = package();
    let body = wrapper_body("builtin__syscall", CONTRACT).unwrap();
    stage_on(
        &mut valid,
        SYSCALL,
        body.clone(),
        CONTRACT,
        ("x86_64", "linux"),
    );
    Graph::from_named_package(&valid, Some("builtin")).unwrap();

    for target in [("", ""), ("aarch64", "linux"), ("aarch64", "macos")] {
        let mut incompatible = package();
        stage_on(&mut incompatible, SYSCALL, body.clone(), CONTRACT, target);
        let error = Graph::from_named_package(&incompatible, Some("builtin")).unwrap_err();
        assert!(
            error.to_string().contains("requires Linux x86-64 scope"),
            "{error}"
        );
    }

    let mut other = package();
    other.manifest.language_version = llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into();
    // Row validation checks the edition before any signature lookup.
    let function = SemanticFunction::new(&"aa".repeat(32), body, CONTRACT, "", "").unwrap();
    other
        .tables
        .get_mut("functions")
        .unwrap()
        .insert(function.impl_hash.clone(), function.to_row().unwrap());
    let error = Graph::from_named_package(&other, Some("builtin")).unwrap_err();
    assert!(
        error.to_string().contains("primitive_call is disabled"),
        "{error}"
    );
}
