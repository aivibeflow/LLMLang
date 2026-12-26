use llmlang_spg::{
    load_graph, save, GraphLoadOptions, Manifest, Package, Relation, Row, SaveOptions,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, sync::Arc};

const VERSIONS: &[&str] = &[llmlang_spg::LANGUAGE_VERSION];
const CALLEE: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const CALLER: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const REMOVED: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const CONTRACT: &str = "3333333333333333333333333333333333333333333333333333333333333333";
const CALL: &str = "4444444444444444444444444444444444444444444444444444444444444444";
const CONTEXT: &str = "5555555555555555555555555555555555555555555555555555555555555555";
const MISSING: &str = "6666666666666666666666666666666666666666666666666666666666666666";
const FUNCTION: &str = "7777777777777777777777777777777777777777777777777777777777777777";

fn package() -> Package {
    Package::empty(Manifest {
        language_version: VERSIONS[0].into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
}

#[test]
fn exact_layout_archive_selects_the_adopting_graph() {
    use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};
    use llmlang_spg::{load, LoadOptions, EXACT_LAYOUTS_LANGUAGE_VERSION, LINUX_X86_64_C_ABI};

    let mut exact = package();
    exact.manifest.language_version = EXACT_LAYOUTS_LANGUAGE_VERSION.into();
    let declaration = serde_json::from_value(json!({
        "name": "example.Address", "parents": [], "copy_policy": "copyable",
        "fields": [{"name": "family", "type": "U16"}, {"name": "port", "type": "U16"}],
    })).unwrap();
    let structure = exact_declaration_row(&declaration, |_| unreachable!()).unwrap();
    let structure_hash = structure["struct_impl_hash"].as_str().unwrap().to_owned();
    let target = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
    let layout = ExactLayout::derive_record(
        &structure_hash, &declaration, target.clone(),
        serde_json::from_value(json!({"port": {"byte_order": "net"}})).unwrap(), |_| None,
    ).unwrap();
    let hash = layout.layout_hash();
    let ty = layout.type_hash().unwrap();
    let host = ExactLayout::derive_record(
        &structure_hash, &declaration, target.clone(), Default::default(), |_| None,
    ).unwrap();
    let host_ty = host.type_hash().unwrap();
    let version = "a".repeat(64);
    let key = format!("{version}:example.Address:{LINUX_X86_64_C_ABI}:1");
    insert(&mut exact, "structures", &structure_hash, structure);
    insert(&mut exact, "structure_layouts", hash, serde_json::to_value(&layout).unwrap());
    insert(&mut exact, "structure_types", &ty, json!({"type_hash": ty, "layout_hash": hash}));
    insert(&mut exact, "structure_layouts", host.layout_hash(), serde_json::to_value(&host).unwrap());
    insert(&mut exact, "structure_types", &host_ty, json!({
        "type_hash": host_ty, "layout_hash": host.layout_hash(),
    }));
    insert(&mut exact, "versions", &version, json!({
        "version_hash": version, "version": "1", "binding_hash": "b".repeat(64),
    }));
    insert(&mut exact, "structure_bindings", &key, json!({
        "version_hash": version, "structure_name": "example.Address",
        "target_abi_profile": target, "type_hash": ty,
    }));
    let signature = llmlang_spg::parse_authored_function_signature(
        &exact.manifest, r#"safe (self: {"borrow":"shared","type":"Structure<example.Address>"}) -> U16"#,
        |name| {
            assert_eq!(name, "example.Address");
            Ok(ty.clone())
        },
    ).unwrap();
    assert_eq!(signature.typed["parameters"][0]["type"]["type"]["type_hash"], ty);
    let signature_hash = exact.stage_function_signature(&signature.typed).unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("exact");
    let supported = [llmlang_spg::LANGUAGE_VERSION, EXACT_LAYOUTS_LANGUAGE_VERSION];
    save(&path, &exact, SaveOptions::default()).unwrap();
    assert_eq!(load(&path, &supported, LoadOptions::default()).unwrap(), exact);
    let graph = load_graph(&path, &supported, GraphLoadOptions::default()).unwrap();
    // Historical version rows never acquire unified publication edges.
    assert!(graph.objects().all(|node| node.incoming().chain(node.outgoing())
        .all(|(relation, _)| relation != Relation::SelectedMember)));
    let binding = graph.get("structure_bindings", &[&version, "example.Address", LINUX_X86_64_C_ABI, "1"]).unwrap();
    let (relation, ty) = binding.outgoing().find(|(relation, _)| *relation == Relation::StructureType).unwrap();
    assert_eq!(relation, Relation::StructureType);
    let (relation, layout_node) = ty.outgoing().next().unwrap();
    assert_eq!(relation, Relation::StructureLayout);
    let (relation, record) = layout_node.outgoing().next().unwrap();
    assert_eq!(relation, Relation::Structure);
    assert_eq!(record.object().storage_key, structure_hash);
    assert_eq!(graph.exact_structure_layout(hash), Some(&layout));
    let (definition, selected_layout) = graph.exact_structure_type(ty.object().storage_key.as_str()).unwrap();
    assert_eq!(definition.struct_impl_hash, structure_hash);
    assert_eq!(selected_layout, &layout);
    let signature_node = graph.get("function_signatures", &[&signature_hash]).unwrap();
    assert!(signature_node.outgoing().any(|(relation, selected)| {
        relation == Relation::StructureType && selected.object().content_hash == ty.object().content_hash
    }));

    let mut legacy_package = package();
    legacy_package.manifest.language_version = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    let legacy_structure = legacy_package.stage_structure(&declaration).unwrap();
    let legacy_type = legacy_package.tables["structures"][&legacy_structure]["type_hash"]
        .as_str().unwrap();
    let legacy = directory.path().join("legacy");
    let supported = [llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION, EXACT_LAYOUTS_LANGUAGE_VERSION];
    save(&legacy, &legacy_package, SaveOptions::default()).unwrap();
    assert_eq!(load(&legacy, &supported, LoadOptions::default()).unwrap(), legacy_package);
    let legacy_graph = load_graph(&legacy, &supported, GraphLoadOptions::default()).unwrap();
    assert_eq!(legacy_graph.c_structure_layout(legacy_type), Some(layout.geometry()));

    let mut client = package();
    client.manifest.language_version = EXACT_LAYOUTS_LANGUAGE_VERSION.into();
    client.manifest.dependencies.insert("example".into(), "1".into());
    let container = serde_json::from_value(json!({
        "name": "client.Container", "parents": [], "copy_policy": "copyable",
        "fields": [{"name": "address", "type": {"struct_impl_hash": structure_hash}}],
    })).unwrap();
    let container_decl = exact_declaration_row(&container, |pin| {
        Ok(exact.tables["structures"][pin]["identity_hash"].as_str().unwrap().to_owned())
    }).unwrap();
    let container_hash = container_decl["struct_impl_hash"].as_str().unwrap().to_owned();
    let container_layout = ExactLayout::derive_record(
        &container_hash, &container,
        TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 },
        serde_json::from_value(json!({"address": {"layout_hash": hash}})).unwrap(),
        |pin| graph.exact_structure_layout(pin),
    ).unwrap();
    insert(&mut client, "structures", &container_hash, container_decl);
    insert(&mut client, "structure_layouts", container_layout.layout_hash(), serde_json::to_value(&container_layout).unwrap());
    let container_type = container_layout.type_hash().unwrap();
    insert(&mut client, "structure_types", &container_type, json!({
        "type_hash": container_type, "layout_hash": container_layout.layout_hash(),
    }));
    let client_path = directory.path().join("client");
    save(&client_path, &client, SaveOptions::default()).unwrap();
    let linked = load_graph(&client_path, &supported, GraphLoadOptions {
        dependencies: BTreeMap::from([(("example", "1"), &graph)]),
        ..GraphLoadOptions::default()
    }).unwrap();
    let container_node = linked.get("structure_layouts", &[container_layout.layout_hash()]).unwrap();
    assert!(container_node.outgoing().any(|(relation, nested)| {
        relation == Relation::StructureLayout && nested.object().storage_key == hash
    }));
    linked.check_exact_type_layouts([
        (container_type.as_str(), "entry -> consumer".into()),
        (ty.object().storage_key.as_str(), "entry -> network address".into()),
    ]).unwrap();
    let conflict = linked.check_exact_type_layouts([
        (container_type.as_str(), "entry -> consumer".into()),
        (host_ty.as_str(), "entry -> host address".into()),
    ]).unwrap_err().to_string();
    for expected in [hash, host.layout_hash(), "entry -> consumer -> address", "entry -> host address"] {
        assert!(conflict.contains(expected), "{conflict}");
    }

    let manifest = fs::read_to_string(path.join("manifest.json")).unwrap();
    assert!(manifest.contains("llmlang.spg.tables.v16"));
    fs::write(path.join("manifest.json"), manifest.replace("tables.v16", "tables.v15")).unwrap();
    assert!(load(&path, &supported, LoadOptions::default()).unwrap_err().to_string()
        .contains("unsupported repository profile"));

    let mut stale = exact.clone();
    stale.stage_function_signature(&json!({
        "parameters": [{"name": "addr", "type": {"type_hash": "e".repeat(64)}}], "result": "U16",
    })).unwrap();
    let stale_path = directory.path().join("stale");
    save(&stale_path, &stale, SaveOptions::default()).unwrap();
    let error = load(&stale_path, &supported, LoadOptions::default()).unwrap_err();
    assert!(error.to_string().contains("missing StructureType target"), "{error}");

    let forged = directory.path().join("forged");
    exact.tables.get_mut("structure_layouts").unwrap().get_mut(hash).unwrap()
        ["layout_descriptor"]["array_stride"] = json!(8);
    save(&forged, &exact, SaveOptions::default()).unwrap();
    for error in [
        load(&forged, &supported, LoadOptions::default()).unwrap_err(),
        load_graph(&forged, &supported, GraphLoadOptions {
            previous: Some(&graph), ..GraphLoadOptions::default()
        }).unwrap_err(),
    ] {
        assert!(error.to_string().contains("exact structure layout identity or geometry mismatch"), "{error}");
    }
}

#[test]
fn v16_signatures_pin_the_selected_exact_type_and_reject_declaration_pins() {
    use llmlang_spg::{
        function_signature_text, parse_authored_function_signature, parse_function_signature,
        CALLABLE_EFFECTS_LANGUAGE_VERSION, EXACT_LAYOUTS_LANGUAGE_VERSION,
    };

    let mut catalogue = package();
    catalogue.manifest.language_version = EXACT_LAYOUTS_LANGUAGE_VERSION.into();
    let first = "a".repeat(64);
    let second = "b".repeat(64);
    let authored = r#"(value: Structure<example.Record>) -> {"result":["Structure<example.Record>","I32"]}"#;
    let mut signatures = Vec::new();
    for selected in [&first, &second] {
        let signature = parse_authored_function_signature(&catalogue.manifest, authored, |name| {
            assert_eq!(name, "example.Record");
            Ok(selected.clone())
        }).unwrap();
        let pin = json!({"type_hash": selected});
        assert_eq!(signature.typed["parameters"][0]["type"], pin);
        assert_eq!(signature.typed["result"]["result"][0], pin);
        let hash = catalogue.stage_function_signature(&signature.typed).unwrap();
        let text = function_signature_text(&signature.typed).unwrap();
        assert_eq!(parse_function_signature(&catalogue.manifest, &text).unwrap(), signature);
        signatures.push((hash, text));
    }
    assert_ne!(signatures[0].0, signatures[1].0);
    let declaration = signatures[0].1.replace("type_hash", "struct_impl_hash");
    assert!(parse_function_signature(&catalogue.manifest, &declaration).unwrap_err().to_string()
        .contains("require type hashes"));
    let invalid_borrow = format!(r#"(arg: {{"borrow":"global","type":{{"type_hash":"{first}"}}}}) -> Unit"#);
    assert!(parse_function_signature(&catalogue.manifest, &invalid_borrow).unwrap_err().to_string()
        .contains("shared or exclusive"));
    let invalid_hash = signatures[0].1.replace(&first, "stale");
    assert!(parse_function_signature(&catalogue.manifest, &invalid_hash).unwrap_err().to_string()
        .contains("invalid exact structure type reference"));

    catalogue.manifest.language_version = CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    assert!(parse_function_signature(&catalogue.manifest, &signatures[0].1).is_err());
    assert!(parse_function_signature(&catalogue.manifest, &declaration).is_ok());
}

#[test]
fn legacy_system_signature_keeps_its_edition_in_linked_graphs() {
    use llmlang_spg::{CALLABLE_EFFECTS_LANGUAGE_VERSION, SIMD_LANGUAGE_VERSION};

    let mut system = package();
    system.manifest.language_version = SIMD_LANGUAGE_VERSION.into();
    let signature = json!({"parameters": [], "result": "I32"});
    let legacy_hash = system.stage_function_signature(&signature).unwrap();

    let mut consumer = package();
    consumer.manifest.language_version = CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    let own_hash = consumer.stage_function_signature(&signature).unwrap();
    assert_ne!(own_hash, legacy_hash);
    consumer.manifest.dependencies.insert("builtin".into(), "0.3.1".into());

    let directory = tempfile::tempdir().unwrap();
    let legacy_path = directory.path().join("legacy");
    let consumer_path = directory.path().join("consumer");
    save(&legacy_path, &system, SaveOptions::default()).unwrap();
    save(&consumer_path, &consumer, SaveOptions::default()).unwrap();
    let profiles = [CALLABLE_EFFECTS_LANGUAGE_VERSION, SIMD_LANGUAGE_VERSION];
    let legacy = load_graph(&legacy_path, &profiles, GraphLoadOptions::default()).unwrap();
    let graph = load_graph(&consumer_path, &profiles, GraphLoadOptions {
        dependencies: BTreeMap::from([(("builtin", "0.3.1"), &legacy)]),
        ..GraphLoadOptions::default()
    }).unwrap();
    assert!(graph.get("function_signatures", &[&own_hash]).is_some());
    assert!(graph.get("function_signatures", &[&legacy_hash]).is_some());

    let mut stateful_system = system.clone();
    insert(&mut stateful_system, "contracts", CONTRACT, json!({
        "contract_hash": CONTRACT, "contract_kind": "domain", "state_signature": {"roles": []},
        "user_request_texts": [], "review_records": [],
    }));
    let stateful_path = directory.path().join("stateful-legacy");
    save(&stateful_path, &stateful_system, SaveOptions::default()).unwrap();
    let stateful = load_graph(&stateful_path, &profiles, GraphLoadOptions::default()).unwrap();
    assert!(load_graph(&consumer_path, &profiles, GraphLoadOptions {
        dependencies: BTreeMap::from([(("builtin", "0.3.1"), &stateful)]),
        ..GraphLoadOptions::default()
    }).unwrap_err().to_string().contains("legacy system dependency builtin has a state contract"));

    let mut outer = package();
    outer.manifest.language_version = CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    outer.manifest.dependencies.insert("consumer".into(), "1".into());
    let outer_path = directory.path().join("outer");
    save(&outer_path, &outer, SaveOptions::default()).unwrap();
    let outer_graph = load_graph(&outer_path, &profiles, GraphLoadOptions {
        dependencies: BTreeMap::from([(("consumer", "1"), &graph)]),
        ..GraphLoadOptions::default()
    }).unwrap();
    assert!(outer_graph.get("function_signatures", &[&legacy_hash]).is_some());

    let mut forged = consumer.clone();
    contract(&mut forged);
    insert(&mut forged, "functions", FUNCTION, json!({
        "impl_hash": FUNCTION,
        "function_signature_hash": legacy_hash,
        "canonical_body": "{ 1 }",
        "provided_contract_hash": CONTRACT,
        "arch": "",
        "os": "",
    }));
    let forged_path = directory.path().join("forged");
    save(&forged_path, &forged, SaveOptions::default()).unwrap();
    assert!(load_graph(&forged_path, &profiles, GraphLoadOptions {
        dependencies: BTreeMap::from([(("builtin", "0.3.1"), &legacy)]),
        ..GraphLoadOptions::default()
    }).unwrap_err().to_string().contains("local function signature uses a dependency language edition"));

    consumer.manifest.dependencies.clear();
    consumer.manifest.dependencies.insert("other".into(), "0.3.1".into());
    let other_path = directory.path().join("other");
    save(&other_path, &consumer, SaveOptions::default()).unwrap();
    assert!(load_graph(&other_path, &profiles, GraphLoadOptions {
        dependencies: BTreeMap::from([(("other", "0.3.1"), &legacy)]),
        ..GraphLoadOptions::default()
    }).unwrap_err().to_string().contains("dependency language definition differs"));
}

#[test]
fn graph_resolves_exact_constant_pins_from_signatures_and_source() {
    use llmlang_spg::{
        constant::{Declaration, Variant}, structure::CopyPolicy, Graph,
        CALLABLE_EFFECTS_LANGUAGE_VERSION,
    };

    let mut package = package();
    package.manifest.language_version = CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    contract(&mut package);
    let status = package.stage_constant("example.Status", &Declaration::Enum {
        variants: vec![Variant { name: "Ready".into(), payload: Vec::new() }],
        copy_policy: CopyPolicy::Copyable,
    }).unwrap();
    let code = package.stage_constant("example.Code", &Declaration::Literal {
        kind: "I32".into(), value: json!("7"),
    }).unwrap();
    let signature = package.stage_function_signature(&json!({
        "parameters": [{"name": "status", "type": {"constant_hash": status}}], "result": "I32",
    })).unwrap();
    insert(&mut package, "functions", FUNCTION, json!({
        "impl_hash": FUNCTION,
        "function_signature_hash": signature,
        "canonical_body": format!(r#"{{
            // Constant_{MISSING}
            let text = "Constant_{MISSING}";
            Constant_{code}
        }}"#),
        "provided_contract_hash": CONTRACT, "arch": "", "os": "",
    }));
    let graph = Graph::from_package(&package).unwrap();
    let signature_row = graph.get("function_signatures", &[&signature]).unwrap();
    assert!(signature_row.outgoing().any(|(relation, node)| {
        relation == Relation::Constant && node.object().storage_key == status
    }));
    let function_row = graph.get("functions", &[FUNCTION]).unwrap();
    assert!(function_row.outgoing().any(|(relation, node)| {
        relation == Relation::Constant && node.object().storage_key == code
    }));

    let mut forged = package.clone();
    forged.tables.get_mut("functions").unwrap().get_mut(FUNCTION).unwrap()
        ["canonical_body"] = json!(format!("{{ r#Constant_{MISSING} }}"));
    assert!(Graph::from_package(&forged).unwrap_err().to_string()
        .contains("missing Constant target constants"));

    let bad_signature = package.stage_function_signature(&json!({
        "parameters": [{"name": "code", "type": {"constant_hash": code}}], "result": "I32",
    })).unwrap();
    package.tables.get_mut("functions").unwrap().get_mut(FUNCTION).unwrap()
        ["function_signature_hash"] = json!(bad_signature);
    assert!(Graph::from_package(&package).unwrap_err().to_string()
        .contains("constant pin must name a nominal enum"));
}

#[test]
fn generic_builtin_signature_round_trips() {
    let mut package = package();
    let text = "<T, U>(value: Iterator<T>, other: Iterator<U>) -> Iterator<Pair<T,U>>";
    let signature = llmlang_spg::parse_function_signature(&package.manifest, text).unwrap();
    assert_eq!(signature.typed["type_parameters"], json!(["T", "U"]));
    assert_eq!(llmlang_spg::function_signature_text(&signature.typed).unwrap(), text);
    let id = package.stage_function_signature(&signature.typed).unwrap();
    assert_eq!(
        package.function_signature(&json!({"function_signature_hash": id})).unwrap(),
        signature
    );
    assert!(llmlang_spg::parse_function_signature(
        &package.manifest, "<T, T>(value: T) -> T"
    ).is_err());
}

#[test]
fn explicit_callable_safety_changes_signature_identity() {
    let mut package = package();
    assert!(llmlang_spg::parse_function_signature(&package.manifest, "unsafe () -> I32").is_err());
    package.manifest.language_version = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    let mut hashes = std::collections::BTreeSet::new();
    for (text, safety) in [
        ("() -> I32", Value::Null),
        ("safe () -> I32", json!("safe")),
        ("unsafe () -> I32", json!("unsafe")),
    ] {
        let parsed = llmlang_spg::parse_function_signature(&package.manifest, text).unwrap();
        assert_eq!(parsed.typed["safety"], safety);
        let hash = package.stage_function_signature(&parsed.typed).unwrap();
        assert_eq!(
            llmlang_spg::resolve_function_signature(&package.manifest, &hash, text).unwrap(),
            parsed
        );
        assert!(hashes.insert(hash));
    }
    for text in [
        "safe async () -> I32",
        "safe () -> AbiResult",
        "safe (p: CConstPtr<I32>) -> I32",
    ] {
        assert!(llmlang_spg::parse_function_signature(&package.manifest, text).is_err());
    }
}

#[test]
fn float_signatures_require_the_float_language_version() {
    let mut package = package();
    let f64_signature = "(value: F64) -> F64";
    let f32_signature = "(value: F32) -> F32";
    assert!(llmlang_spg::parse_function_signature(&package.manifest, f64_signature).is_err());
    assert!(llmlang_spg::parse_function_signature(&package.manifest, f32_signature).is_err());
    package.manifest.language_version = llmlang_spg::F64_LANGUAGE_VERSION.into();
    assert!(llmlang_spg::parse_function_signature(&package.manifest, f64_signature).is_ok());
    assert!(llmlang_spg::parse_function_signature(&package.manifest, f32_signature).is_err());
    package.manifest.language_version = llmlang_spg::F32_LANGUAGE_VERSION.into();
    for text in [f32_signature, f64_signature] {
        let signature = llmlang_spg::parse_function_signature(&package.manifest, text).unwrap();
        let id = package.stage_function_signature(&signature.typed).unwrap();
        assert_eq!(
            package
                .function_signature(&json!({"function_signature_hash": id}))
                .unwrap(),
            signature
        );
    }
    for kind in ["F16", "F8E4M3FN", "F8E5M2"] {
        let text = format!("(value: {kind}) -> {kind}");
        assert!(llmlang_spg::parse_function_signature(&package.manifest, &text).is_err());
        let mut small = package.clone();
        small.manifest.language_version = llmlang_spg::SMALL_FLOAT_LANGUAGE_VERSION.into();
        let signature = llmlang_spg::parse_function_signature(&small.manifest, &text).unwrap();
        let id = small.stage_function_signature(&signature.typed).unwrap();
        assert_eq!(
            small
                .function_signature(&json!({"function_signature_hash": id}))
                .unwrap(),
            signature
        );
    }
    let mut extended = package.clone();
    extended.manifest.language_version = llmlang_spg::F80_LANGUAGE_VERSION.into();
    for text in ["(value: F80) -> F80", "(values: Vec<F80>) -> F80"] {
        assert!(llmlang_spg::parse_function_signature(&package.manifest, text).is_err());
        let signature = llmlang_spg::parse_function_signature(&extended.manifest, text).unwrap();
        let id = extended.stage_function_signature(&signature.typed).unwrap();
        assert_eq!(
            extended
                .function_signature(&json!({"function_signature_hash": id}))
                .unwrap(),
            signature
        );
    }
    assert!(llmlang_spg::parse_function_signature(&extended.manifest, "(x: F8E5M2) -> F64").is_ok());
    for (previous, current) in [("E4M3FN", "F8E4M3FN"), ("E5M2", "F8E5M2")] {
        let previous = format!("(value: {previous}) -> {previous}");
        let current = format!("(value: {current}) -> {current}");
        package.manifest.language_version =
            llmlang_spg::INITIAL_SMALL_FLOAT_LANGUAGE_VERSION.into();
        assert!(llmlang_spg::parse_function_signature(&package.manifest, &previous).is_ok());
        assert!(llmlang_spg::parse_function_signature(&package.manifest, &current).is_err());
        package.manifest.language_version = llmlang_spg::SMALL_FLOAT_LANGUAGE_VERSION.into();
        assert!(llmlang_spg::parse_function_signature(&package.manifest, &previous).is_err());
        assert!(llmlang_spg::parse_function_signature(&package.manifest, &current).is_ok());
    }
}

#[test]
fn signatures_use_only_canonical_unsigned_types() {
    let mut package = package();
    package.manifest.language_version = llmlang_spg::UNSIGNED_LANGUAGE_VERSION.into();
    for width in [8, 16, 32, 64] {
        let text = format!("(value: U{width}) -> Option<U{width}>");
        let parsed = llmlang_spg::parse_function_signature(&package.manifest, &text).unwrap();
        let hash = package.stage_function_signature(&parsed.typed).unwrap();
        assert_eq!(
            llmlang_spg::resolve_function_signature(&package.manifest, &hash, &text).unwrap(),
            parsed
        );
        for obsolete in [format!("UI{width}"), format!("ui{width}")] {
            let text = format!("() -> Option<{obsolete}>");
            assert!(llmlang_spg::parse_function_signature(&package.manifest, &text).is_err());
            assert!(llmlang_spg::scalar_integer_kind(&obsolete).is_none());
        }
    }
}

#[test]
fn simd_signatures_require_a_registered_shape_and_language_definition() {
    let mut package = package();
    let text = "(block: ReadBlock<U8,16>) -> Vector<U8,16>";
    assert!(llmlang_spg::parse_function_signature(&package.manifest, text).is_err());
    package.manifest.language_version = llmlang_spg::SIMD_LANGUAGE_VERSION.into();
    for text in [
        "(block: ReadBlock<U8,16>) -> Vector<U8,16>",
        "(block: WriteBlock<I16,8>, vector: Vector<I16,8>) -> Unit",
        "(value: Vector<I32,4>) -> Vector<I32,4>",
    ] {
        let sig = llmlang_spg::parse_function_signature(&package.manifest, text).unwrap();
        let id = package.stage_function_signature(&sig.typed).unwrap();
        assert_eq!(llmlang_spg::resolve_function_signature(&package.manifest, &id, text).unwrap(), sig);
    }
    for text in [
        "() -> Vector<U8,016>", "() -> Vector<U8,0>", "() -> Vector<U8, 16>",
        "() -> Vector<I16,16>", "() -> Vector<I64,2>", "() -> ReadBlock<U8,16>",
        "(input: WriteBlock<U8,15>) -> Unit",
    ] {
        assert!(llmlang_spg::parse_function_signature(&package.manifest, text).is_err(), "{text}");
    }
}

fn insert(package: &mut Package, table: &str, key: &str, row: Value) {
    package
        .tables
        .get_mut(table)
        .unwrap()
        .insert(key.into(), row);
}

fn contract(package: &mut Package) {
    insert(
        package,
        "contracts",
        CONTRACT,
        json!({
            "contract_hash": CONTRACT, "contract_kind": "function",
            "user_request_texts": [], "review_records": []
        }),
    );
}

fn function(package: &mut Package, key: &str, body: Value) {
    let signature = package
        .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
        .unwrap();
    insert(
        package,
        "functions",
        key,
        json!({
            "impl_hash": key, "function_signature_hash": signature, "canonical_body": body, "arch": "", "os": "",
            "provided_contract_hash": CONTRACT
        }),
    );
}

fn call(package: &mut Package, callee: &str) {
    insert(
        package,
        "verification_obligations",
        CALL,
        json!({
            "obligation_hash": CALL, "kind": "call_compatibility",
            "caller_impl_hash": CALLER, "callee_impl_hash": callee,
            "caller_required_contract_hash": CONTRACT,
            "verification_context_hash": CONTEXT
        }),
    );
}

#[test]
fn reload_shares_cached_objects_and_resolves_new_edges() {
    let directory = tempfile::tempdir().unwrap();
    let initial_path = directory.path().join("initial");
    let updated_path = directory.path().join("updated");
    let mut data = package();
    contract(&mut data);
    function(&mut data, CALLEE, json!("{ 1 }"));
    function(&mut data, REMOVED, json!("{ 2 }"));
    save(&initial_path, &data, SaveOptions::default()).unwrap();
    let initial = load_graph(&initial_path, VERSIONS, GraphLoadOptions::default()).unwrap();
    assert_eq!(data.tables["function_signatures"].len(), 1);
    let shared = |name| {
        initial
            .get("functions", &[name])
            .unwrap()
            .outgoing()
            .find(|(relation, _)| *relation == Relation::Signature)
            .unwrap()
            .1
    };
    assert!(Arc::ptr_eq(
        shared(CALLEE).object(),
        shared(REMOVED).object()
    ));

    data.tables.get_mut("functions").unwrap().remove(REMOVED);
    function(&mut data, CALLER, json!("{ callee() }"));
    call(&mut data, CALLEE);
    save(&updated_path, &data, SaveOptions::default()).unwrap();
    // A fully cached table must work without opening its dump at all.
    fs::remove_file(updated_path.join("contracts.dump")).unwrap();
    // The first frame in the mixed table is cached. Corrupt just its LZ4 payload.
    let path = updated_path.join("functions.dump");
    let mut dump = fs::read(&path).unwrap();
    dump[48] ^= 255;
    fs::write(path, dump).unwrap();

    let updated = load_graph(
        &updated_path,
        VERSIONS,
        GraphLoadOptions {
            previous: Some(&initial),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(updated.get("functions", &[REMOVED]).is_none());
    let call = updated.get("verification_obligations", &[CALL]).unwrap();
    let callee = call
        .outgoing()
        .find(|(relation, _)| *relation == Relation::Callee)
        .unwrap()
        .1;
    let required = call
        .outgoing()
        .find(|(relation, _)| *relation == Relation::RequiredContract)
        .unwrap()
        .1;
    assert!(matches!(callee.object().row, Row::Function(_)));
    assert!(Arc::ptr_eq(
        callee.object(),
        initial.get("functions", &[CALLEE]).unwrap().object()
    ));
    assert!(Arc::ptr_eq(
        required.object(),
        initial.get("contracts", &[CONTRACT]).unwrap().object()
    ));
    assert!(callee
        .incoming()
        .any(|(relation, node)| relation == Relation::Callee
            && Arc::ptr_eq(node.object(), call.object())));
}

#[test]
fn resolves_declared_dependency_and_rejects_missing_targets() {
    let directory = tempfile::tempdir().unwrap();
    let dependency_path = directory.path().join("dependency");
    let mut dependency = package();
    contract(&mut dependency);
    let signature_hash = dependency
        .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
        .unwrap();
    save(&dependency_path, &dependency, SaveOptions::default()).unwrap();
    let dependency = load_graph(&dependency_path, VERSIONS, GraphLoadOptions::default()).unwrap();

    let mut data = package();
    data.manifest
        .dependencies
        .insert("stdlib".into(), "1.0.0".into());
    function(&mut data, CALLER, json!("{ 0 }"));
    data.tables
        .get_mut("function_signatures")
        .unwrap()
        .remove(&signature_hash);
    let path = directory.path().join("package");
    save(&path, &data, SaveOptions::default()).unwrap();
    assert!(load_graph(&path, VERSIONS, GraphLoadOptions::default()).is_err());
    let wrong_package = GraphLoadOptions {
        dependencies: BTreeMap::from([(("other", "1.0.0"), &dependency)]),
        ..Default::default()
    };
    assert!(load_graph(&path, VERSIONS, wrong_package).is_err());
    let resolve = || GraphLoadOptions {
        dependencies: BTreeMap::from([(("stdlib", "1.0.0"), &dependency)]),
        ..Default::default()
    };
    let graph = load_graph(&path, VERSIONS, resolve()).unwrap();
    let caller = graph.get("functions", &[CALLER]).unwrap();
    let signature = caller
        .outgoing()
        .find(|(relation, _)| *relation == Relation::Signature)
        .unwrap()
        .1;
    assert!(Arc::ptr_eq(
        signature.object(),
        dependency
            .get("function_signatures", &[&signature_hash])
            .unwrap()
            .object(),
    ));
    let (relation, target) = caller.outgoing().next().unwrap();
    assert_eq!(relation, Relation::ProvidedContract);
    assert!(Arc::ptr_eq(
        target.object(),
        dependency.get("contracts", &[CONTRACT]).unwrap().object()
    ));

    contract(&mut data);
    data.tables
        .get_mut("contracts")
        .unwrap()
        .get_mut(CONTRACT)
        .unwrap()["user_request_texts"] = json!(["local request"]);
    let local = directory.path().join("local_metadata");
    save(&local, &data, SaveOptions::default()).unwrap();
    let graph = load_graph(&local, VERSIONS, resolve()).unwrap();
    let contract = graph.get("contracts", &[CONTRACT]).unwrap();
    let Row::Contract(contract) = &contract.object().row else {
        panic!("expected a contract");
    };
    assert_eq!(contract.user_request_texts, ["local request"]);

    call(&mut data, MISSING);
    let invalid = directory.path().join("invalid");
    save(&invalid, &data, SaveOptions::default()).unwrap();
    assert!(load_graph(&invalid, VERSIONS, resolve())
        .unwrap_err()
        .to_string()
        .contains("missing Callee target"));
}

#[test]
fn canonical_signatures_validate_exact_type_pins_and_hashes() {
    let directory = tempfile::tempdir().unwrap();
    let mut data = package();
    contract(&mut data);
    let typed = json!({
        "parameters": [{"name": "value", "type": {"struct_impl_hash": "structure"}}],
        "result": "I64",
    });
    let hash = data.stage_function_signature(&typed).unwrap();
    let text = data.tables["function_signatures"][&hash]["function_signature_content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        llmlang_spg::resolve_function_signature(&data.manifest, &hash, &text)
            .unwrap()
            .typed,
        typed
    );
    assert!(
        llmlang_spg::resolve_function_signature(&data.manifest, &hash, &format!("{text} "))
            .is_err()
    );
    assert!(llmlang_spg::resolve_function_signature(&data.manifest, "wrong", &text).is_err());

    let changed = json!({
        "parameters": [{"name": "value", "type": {"struct_impl_hash": "another"}}],
        "result": "I64",
    });
    assert_ne!(data.stage_function_signature(&changed).unwrap(), hash);
    let left = json!({"parameters": [{"name":"left","type":"I64"},{"name":"right","type":"Bool"}], "result":"I64"});
    let mut right = left.clone();
    right["parameters"].as_array_mut().unwrap().reverse();
    assert_ne!(
        data.stage_function_signature(&left).unwrap(),
        data.stage_function_signature(&right).unwrap()
    );
    right["result"] = json!("Bool");
    assert_ne!(
        data.stage_function_signature(&left).unwrap(),
        data.stage_function_signature(&right).unwrap()
    );

    let row = json!({"impl_hash": FUNCTION, "function_signature_hash": hash,
        "provided_contract_hash": CONTRACT, "canonical_body": "{ value }", "arch": "", "os": ""});
    insert(&mut data, "functions", FUNCTION, row.clone());
    let missing_type = directory.path().join("missing-type");
    save(&missing_type, &data, SaveOptions::default()).unwrap();
    assert!(
        load_graph(&missing_type, VERSIONS, GraphLoadOptions::default())
            .unwrap_err()
            .to_string()
            .contains("missing Structure target")
    );

    let mut embedded = row.clone();
    embedded["canonical_body"] = json!("fn f(value: I64) -> I64 { value }");
    insert(&mut data, "functions", FUNCTION, embedded);
    let invalid_body = directory.path().join("invalid-body");
    assert!(save(&invalid_body, &data, SaveOptions::default()).is_err());

    let mut structured = row.clone();
    structured["canonical_body"] = json!([["return", ["i64", 1]]]);
    insert(&mut data, "functions", FUNCTION, structured);
    assert!(save(&invalid_body, &data, SaveOptions::default())
        .unwrap_err()
        .to_string()
        .contains("canonical body must be source text"));

    insert(&mut data, "functions", FUNCTION, row);
    data.tables
        .get_mut("function_signatures")
        .unwrap()
        .remove(&hash);
    let missing_signature = directory.path().join("missing-signature");
    assert!(save(&missing_signature, &data, SaveOptions::default())
        .unwrap_err()
        .to_string()
        .contains("unresolved function signature"));
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn c_record_layout_matches_independent_native_compiler() {
    use llmlang_spg::structure::{CopyPolicy, Declaration, Field, MemberType};
    use std::process::Command;

    let mut data = package();
    let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    data.manifest.language_version = edition.into();
    let scalar = |name: &str, kind: &str| Field {
        name: name.into(),
        kind: MemberType::Scalar(kind.into()),
    };
    let declaration = |name: &str, fields| Declaration {
        name: name.into(),
        fields,
        parents: vec![],
        copy_policy: CopyPolicy::Copyable,
        contract_hash: None,
        cleanup: None,
        resource: None,
        variants: None,
    };
    let pair = data.stage_structure(
        &declaration("layout.Inner", vec![scalar("value", "I32"), scalar("tag", "U8")]),
    ).unwrap();
    let outer = data.stage_structure(
        &declaration("layout.Outer", vec![
            scalar("start", "U8"),
            Field { name: "inner".into(), kind: MemberType::Structure { struct_impl_hash: pair } },
            scalar("total", "U64"),
            scalar("end", "U8"),
        ]),
    ).unwrap();
    let type_hash = data.tables["structures"][&outer]["type_hash"].as_str().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let package = directory.path().join("package");
    save(&package, &data, SaveOptions::default()).unwrap();
    let graph = load_graph(&package, &[edition], GraphLoadOptions::default()).unwrap();
    let layout = graph.c_structure_layout(type_hash).unwrap();
    assert_eq!(layout.trailing_padding, 7);
    assert_eq!(layout.array_stride, layout.size);

    let source = directory.path().join("probe.c");
    let probe = directory.path().join("probe");
    fs::write(&source, r#"
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
struct Inner { int32_t value; uint8_t tag; };
struct Outer { uint8_t start; struct Inner inner; uint64_t total; uint8_t end; };
int main(void) {
    printf("%zu %zu %zu %zu %zu %zu", sizeof(struct Outer), _Alignof(struct Outer),
           offsetof(struct Outer, start), offsetof(struct Outer, inner),
           offsetof(struct Outer, total), offsetof(struct Outer, end));
}
"#).unwrap();
    assert!(Command::new("cc").args(["-std=c17", "-Wall", "-Wextra", "-Werror"])
        .arg(&source).arg("-o").arg(&probe).status().unwrap().success());
    let result = Command::new(probe).output().unwrap();
    assert!(result.status.success());
    let observed: Vec<u64> = std::str::from_utf8(&result.stdout).unwrap().split_whitespace()
        .map(|value| value.parse().unwrap()).collect();
    let expected: Vec<_> = [layout.size, layout.alignment].into_iter()
        .chain(layout.field_offsets.iter().copied()).collect();
    assert_eq!(observed, expected);

    let type_hash = type_hash.to_owned();
    data.tables.get_mut("structure_types").unwrap().get_mut(&type_hash).unwrap()
        ["ordered_member_types"][0] = json!("I64");
    let forged = directory.path().join("forged");
    save(&forged, &data, SaveOptions::default()).unwrap();
    let error = load_graph(&forged, &[edition], GraphLoadOptions::default()).unwrap_err();
    assert!(error.to_string().contains("structure declaration or type identity mismatch"), "{error}");
}

#[test]
fn state_contract_graph_rejects_rewritten_predicates_with_stale_identities() {
    use llmlang_spg::state_contract::{Kind, Rule, Signature};
    use llmlang_spg::Graph;

    let mut data = package();
    data.manifest.language_version = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    let signature: Signature = serde_json::from_value(json!({
        "roles": [{"name": "self", "shape": {"fields": [{"path": ["balance"], "type": "I64"}]}}]
    })).unwrap();
    let rule: Rule = serde_json::from_value(json!({
        "kind": "invariant", "check_boundary": "operation_exit",
        "predicate": {"op": "binary", "operator": "ge",
            "left": {"op": "field", "role": "self", "path": ["balance"], "state": "current"},
            "right": {"op": "int", "value": 0}}
    })).unwrap();
    data.stage_state_contract(Kind::Structure, &signature, &[rule], &[]).unwrap();
    assert!(Graph::from_package(&data).is_ok());

    let rules = data.tables.get_mut("contract_rules").unwrap();
    let changed = rules.values_mut().next().unwrap();
    changed["predicate"]["right"]["value"] = json!(1);
    let error = Graph::from_package(&data).unwrap_err();
    assert!(error.to_string().contains("invalid state rule identity"), "{error}");
}

#[test]
fn syscall_contract_rules_link_to_their_package_wrappers() {
    use std::path::Path;

    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let versions = llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS;
    let package = llmlang_spg::load(
        &packages.join("syscalls"), versions, llmlang_spg::LoadOptions::default(),
    ).unwrap();
    let builtin = load_graph(&packages.join("builtin"), versions, GraphLoadOptions::default()).unwrap();
    let graph = load_graph(&packages.join("syscalls"), versions, GraphLoadOptions {
        dependencies: BTreeMap::from([(("builtin", package.manifest.dependencies["builtin"].as_str()), &builtin)]),
        ..GraphLoadOptions::default()
    }).unwrap();
    assert_eq!(package.tables["contract_rules"].len(), 358);
    for row in package.tables["contract_rules"].values() {
        let owner = row["contract_hash"].as_str().unwrap();
        let hash = row["rule_hash"].as_str().unwrap();
        let implementation = row["predicate"]["syscall_boundary"]["implementation_hash"]
            .as_str().unwrap();
        let node = graph.get("contract_rules", &[owner, hash]).unwrap();
        assert!(node.outgoing().any(|(relation, target)| {
            relation == Relation::Implementation && target.object().storage_key == implementation
        }));
    }
}

/// Unified-profile graph admission (plan items 034-036). The fixture is one
/// complete unified package: an internal direct call, a package call, a
/// foreign declaration, exact structures, a static variable, imports with
/// their selected versions, and a version-stamped binding and export.
mod unified_admission {
    use super::*;
    use llmlang_spg::Graph;
    use llmlang_spg::selected_manifest::SelectedManifest;
    use llmlang_spg::semantic_identity::{static_revision_key, SemanticFunction};
    use llmlang_spg::structure::Declaration;
    use llmlang_spg::structure_layout::exact_declaration_row;
    use llmlang_spg::unified_imports::{self, Import, ImportType};
    use llmlang_spg::{
        CALLABLE_EFFECTS_LANGUAGE_VERSION, LINUX_X86_64_C_ABI, language_component_registry_digest,
    };

    const PACKAGE_NAME: &str = "example.pkg";

    fn hash(prefix: char) -> String {
        prefix.to_string().repeat(64)
    }
    const SLOT: &str = "provider.pkg";
    const QUALIFIED: &str = "provider.pkg.io.read";

    struct Fixture {
        package: Package,
        callee: String,
        caller: String,
        package_caller: String,
        foreign: String,
        required: String,
        package_contract: String,
        package_interface: String,
        interface: String,
        required_signature: String,
        structure: String,
        static_hash: String,
        init: String,
        version: String,
    }

    fn contract_row(hash: &str) -> Value {
        json!({
            "contract_hash": hash, "contract_kind": "function",
            "user_request_texts": [], "review_records": [],
        })
    }

    fn body(statements: Value) -> Value {
        json!({"encoding_version":1, "body":{"parameters":[], "result":"i64", "statements": statements}})
    }

    const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

    fn constructor(package: &mut Package, structure: &str, first: i64) -> String {
        use llmlang_spg::structure_layout::{ExactLayout, TargetAbiProfile};
        let declaration: Declaration = serde_json::from_value(
            package.tables["structures"][structure]["canonical_declaration"].clone(),
        ).unwrap();
        let layout = ExactLayout::derive_record(
            structure, &declaration,
            TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 },
            Default::default(), |_| None,
        ).unwrap();
        let ty = layout.type_hash().unwrap();
        package.tables.get_mut("structure_types").unwrap().insert(ty.clone(),
            json!({"type_hash":ty,"layout_hash":layout.layout_hash()}));
        package.tables.get_mut("structure_layouts").unwrap().insert(layout.layout_hash().into(), json!(layout));
        let sig = package.stage_function_signature(&json!({
            "parameters":[], "result":{"struct_impl_hash":structure}
        })).unwrap();
        let signature = llmlang_spg::resolve_function_signature(&package.manifest, &sig,
            package.tables["function_signatures"][&sig]["function_signature_content"].as_str().unwrap()).unwrap();
        let (text, ast) = llmlang_spg::named_function_text::NamedFunctionText::from_record_constructor(
            &format!("{{ return Record_{structure} {{ first: {first}i64, second: 0i64 }}; }}"), &signature, ty,
        ).unwrap();
        let mut init = SemanticFunction::new(&sig, json!(ast), PLAIN, "x86_64", "linux").unwrap();
        init.named_text = Some(text);
        package.tables.get_mut("functions").unwrap().insert(init.impl_hash.clone(), json!(init));
        init.impl_hash
    }

    fn fixture() -> Fixture {
        let edition = CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let manifest = Manifest {
            language_version: edition.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = Package::empty(manifest).as_unified_profile().unwrap();
        let signature = package
            .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
            .unwrap();
        let required_signature = package
            .stage_function_signature(
                &json!({"parameters": [{"name": "value", "type": "I64"}], "result": "I64"}),
            )
            .unwrap();

        let (public, entry, required, package_contract) =
            (hash('c'), hash('e'), hash('d'), hash('b'));
        let interface = llmlang_spg::semantic_identity::interface_hash("example.API", &entry, &signature).unwrap();
        let package_interface = llmlang_spg::semantic_identity::interface_hash(
            QUALIFIED, &package_contract, &required_signature,
        ).unwrap();
        {
            let contracts = package.tables.get_mut("contracts").unwrap();
            for hash_value in [&public, &entry, &required, &package_contract] {
                contracts.insert(hash_value.clone(), contract_row(hash_value));
            }
        }
        package.tables.get_mut("interfaces").unwrap().insert(
            interface.clone(),
            json!({
                "interface_hash": interface, "name": "example.API",
                "public_contract_hash": entry, "function_signature_hash": signature,
            }),
        );
        package.tables.get_mut("interfaces").unwrap().insert(
            package_interface.clone(),
            json!({
                "interface_hash": package_interface, "name": QUALIFIED,
                "public_contract_hash": package_contract, "function_signature_hash": required_signature,
            }),
        );

        // The declared imports: one package slot for the package call and
        // one native library for the foreign declaration.
        let imports = vec![
            Import {
                library: SLOT.into(),
                kind: ImportType::NativePackage,
                version: Some("12".repeat(32)),
            },
            Import {
                library: "support".into(),
                kind: ImportType::SharedLibraryOnly,
                version: Some("1.2".into()),
            },
        ];
        *package.tables.get_mut("imports").unwrap() =
            unified_imports::to_rows(&imports, true).unwrap();

        // One exact structure for the static variable's revision.
        let declaration: Declaration = serde_json::from_value(json!({
            "name": "example.Pair", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "first", "type": "I64"}, {"name": "second", "type": "I64"}],
        })).unwrap();
        let structure_row = exact_declaration_row(&declaration, |_| unreachable!()).unwrap();
        let structure = structure_row["struct_impl_hash"].as_str().unwrap().to_owned();
        package
            .tables
            .get_mut("structures")
            .unwrap()
            .insert(structure.clone(), structure_row);

        // The static variable with its package-bound identity (U-SV-2).
        package.tables.get_mut("contracts").unwrap().insert(PLAIN.into(), contract_row(PLAIN));
        let init = constructor(&mut package, &structure, 0);
        let initializer = format!(r#"call("{init}", "{PLAIN}")"#);
        let static_hash = static_revision_key(PACKAGE_NAME,
            "counter", &structure, &initializer,
        ).unwrap();
        package.tables.get_mut("static_variables").unwrap().insert(
            static_hash.clone(),
            json!({
                "name": "counter",
                "struct_impl_hash": structure,
                "canonical_initializer": initializer,
            }),
        );

        // The functions: an internal callee, a direct caller, a package
        // caller and a foreign declaration, all through canonical AST
        // envelopes.
        let callee_body = body(json!([{"kind":"return","value":{"kind":"i64","value":8}}]));
        let callee = SemanticFunction::new(&signature, callee_body, &public, "", "").unwrap();
        let caller_body = body(json!([{"kind":"return","value":{"kind":"direct_call",
            "reference":{"impl_hash": callee.impl_hash, "required_contract_hash": required},
            "signature":{"parameters":[], "result":"i64"}, "arguments":[]}}]));
        let caller = SemanticFunction::new(&signature, caller_body, &entry, "", "").unwrap();
        let package_body = body(json!([{"kind":"return","value":{"kind":"package_call",
            "reference":{
                "package_slot": SLOT, "qualified_interface": QUALIFIED,
                "required_interface_hash": package_interface, "required_contract_hash": package_contract,
                "function_signature_hash": required_signature,
            },
            "signature":{"parameters":["i64"], "result":"i64"},
            "arguments":[{"kind":"i64","value":1}]}}]));
        let package_caller = SemanticFunction::new(&signature, package_body, &entry, "", "").unwrap();
        let foreign_body = json!({"encoding_version":1, "foreign":{
            "library": "support", "type": "shared_library_only",
            "symbol": "work", "callingConvention": "C"}});
        let foreign = SemanticFunction::new(&signature, foreign_body, &public, "x86_64", "linux").unwrap();
        {
            let functions = package.tables.get_mut("functions").unwrap();
            for function in [&callee, &caller, &package_caller, &foreign] {
                functions.insert(
                    function.impl_hash.clone(),
                    serde_json::to_value(function).unwrap(),
                );
            }
        }

        // The version-stamped selection: one binding, one export, one
        // version row carrying the canonical selected manifest.
        let selected = SelectedManifest {
            profile: edition.into(),
            implementations: vec![caller.impl_hash.clone(), callee.impl_hash.clone(), init.clone()],
            interfaces: vec![interface.clone()],
            bindings: vec![llmlang_spg::selected_manifest::FunctionBinding {
                interface_hash: interface.clone(),
                impl_hash: caller.impl_hash.clone(),
                arch: String::new(),
                os: String::new(),
            }],
            structure_bindings: vec![],
            imports: imports.clone(),
            exports: vec![llmlang_spg::selected_manifest::Export {
                interface_hash: interface.clone(),
                declaration: llmlang_spg::CExport {
                    abi: LINUX_X86_64_C_ABI.into(),
                    symbol: "llmlang_c_f".into(),
                    signature: None,
                },
            }],
            constants: vec![],
            structures: vec![structure.clone()],
            static_variables: vec![llmlang_spg::semantic_identity::static_revision(&static_hash).unwrap().1],
            contract_requests: [entry, public, required.clone(), PLAIN.to_owned()].into_iter()
                .map(|contract_hash| llmlang_spg::selected_manifest::ContractRequest {
                    contract_hash, user_request_texts: Default::default(),
                }).collect(),
            roots: vec![llmlang_spg::selected_manifest::SemanticRoot::EntryPoint {
                impl_hash: caller.impl_hash.clone(),
            }],
        };
        let version = selected.version_hash().unwrap();
        package.tables.get_mut("versions").unwrap().insert(
            version.clone(),
            json!({"version_hash": version, "selected_manifest": selected.projection().unwrap()}),
        );
        package.tables.get_mut("bindings").unwrap().insert(
            format!("{version}:{interface}::"),
            json!({
                "version_hash": version, "interface_hash": interface,
                "impl_hash": caller.impl_hash, "arch": "", "os": "",
            }),
        );
        package.tables.get_mut("exports").unwrap().insert(
            format!("{version}:{interface}"),
            json!({
                "version_hash": version, "interface_hash": interface,
                "declaration": {"abi": LINUX_X86_64_C_ABI, "symbol": "llmlang_c_f"},
            }),
        );

        Fixture {
            package,
            callee: callee.impl_hash,
            caller: caller.impl_hash,
            package_caller: package_caller.impl_hash,
            foreign: foreign.impl_hash,
            required,
            package_contract,
            package_interface,
            interface,
            required_signature,
            structure,
            static_hash,
            init,
            version,
        }
    }

    #[test]
    fn unified_interfaces_resolve_their_declared_prototypes_and_enforce_binding_signatures() {
        let fixture = fixture();
        let graph = Graph::from_named_package(&fixture.package, Some(PACKAGE_NAME)).unwrap();
        let interface = graph.get("interfaces", &[&fixture.package_interface]).unwrap();
        assert!(interface.outgoing().any(|(relation, target)| {
            relation == Relation::Signature && target.object().storage_key == fixture.required_signature
        }));

        // The extra revision has no caller or binding. Its own prototype is
        // nevertheless a required foreign key.
        let mut missing = fixture.package.clone();
        let absent = hash('9');
        let hash = llmlang_spg::semantic_identity::interface_hash(
            "example.unbound", &fixture.package_contract, &absent,
        ).unwrap();
        missing.tables.get_mut("interfaces").unwrap().insert(hash.clone(), json!({
            "interface_hash":hash, "name":"example.unbound",
            "public_contract_hash":fixture.package_contract, "function_signature_hash":absent,
        }));
        let error = Graph::from_named_package(&missing, Some(PACKAGE_NAME)).unwrap_err().to_string();
        assert!(error.contains("missing Signature target"), "{error}");

        let mut mismatch = fixture.package.clone();
        let bindings = mismatch.tables.get_mut("bindings").unwrap();
        let mut binding = bindings.remove(&format!("{}:{}::", fixture.version, fixture.interface)).unwrap();
        binding["interface_hash"] = json!(fixture.package_interface);
        bindings.insert(format!("{}:{}::", fixture.version, fixture.package_interface), binding);
        let error = Graph::from_named_package(&mismatch, Some(PACKAGE_NAME)).unwrap_err().to_string();
        assert!(error.contains("requires signature"), "{error}");
    }

    #[test]
    fn unified_package_call_cannot_mix_individually_valid_pins() {
        let fixture = fixture();
        let mut package = fixture.package;
        let functions = package.tables.get_mut("functions").unwrap();
        let row = functions.remove(&fixture.package_caller).unwrap();
        let mut ast = row["canonical_body"].clone();
        let signature = row["function_signature_hash"].as_str().unwrap();
        ast["body"]["statements"][0]["value"]["reference"]["function_signature_hash"] = json!(signature);
        let caller = SemanticFunction::new(
            signature, ast, row["provided_contract_hash"].as_str().unwrap(), "", "",
        ).unwrap();
        functions.insert(caller.impl_hash.clone(), caller.to_row().unwrap());
        let error = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap_err().to_string();
        assert!(error.contains("required interface prototype"), "{error}");
    }

    #[test]
    fn valid_syscall_adapter_identity_cannot_authorize_a_unified_graph() {
        use llmlang_spg::canonical_ast::{
            syscall_adapter::{SyscallAdapter, Transfer, Word},
            PackageCall,
        };
        let mut package = fixture().package;
        let signature = "1".repeat(64);
        let contract = "2".repeat(64);
        let name = "builtin.syscall";
        let interface = llmlang_spg::semantic_identity::interface_hash(name, &contract, &signature).unwrap();
        let adapter = SyscallAdapter {
            call: PackageCall {
                package_slot: "builtin".into(),
                qualified_interface: name.into(),
                required_interface_hash: interface,
                required_contract_hash: contract.clone(),
                function_signature_hash: signature.clone(),
            },
            number_operand: 39,
            words: vec![Word::Zero; 6],
            transfer: Transfer::Return,
        };
        let function = SemanticFunction::new(
            &signature, adapter.canonical_body().unwrap(), &contract, "x86_64", "linux",
        ).unwrap();
        package.tables.get_mut("functions").unwrap()
            .insert(function.impl_hash.clone(), function.to_row().unwrap());
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("unreviewed");
        for error in [
            Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap_err(),
            Graph::from_linked_package(&package, Some(PACKAGE_NAME)).unwrap_err(),
            save(&path, &package, SaveOptions::default()).unwrap_err(),
        ] {
            assert!(error.to_string().contains("dedicated syscall adapter is comparison-only"), "{error}");
        }
    }

    #[test]
    fn unified_package_builds_the_graph_from_unified_tables() {
        let fixture = fixture();

        // Without the owning package name the static variable fails closed
        // (U-SV-5); the name is never inferred.
        let error = Graph::from_package(&fixture.package).unwrap_err().to_string();
        assert!(error.contains("requires the owning package name"), "{error}");

        let graph = Graph::from_named_package(&fixture.package, Some(PACKAGE_NAME)).unwrap();
        // The admitted unified IMPORTS table carries the complete rows.
        assert_eq!(graph.unified_imports().len(), 2);
        let slot = graph
            .get("imports", &[&format!("{SLOT}:native_package")])
            .unwrap();
        assert!(matches!(slot.object().row, Row::UnifiedImport(_)));

        // The direct call is an admitted call reference: the exact callee
        // and its required contract (plan item 035).
        let caller = graph.get("functions", &[&fixture.caller]).unwrap();
        let calls: Vec<_> = caller.call_references().collect();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0.object().storage_key, fixture.callee);
        assert!(matches!(calls[0].0.object().row, Row::UnifiedFunction(_)));
        assert_eq!(calls[0].1.object().storage_key, fixture.required);
        assert!(caller.outgoing().any(|(relation, target)| {
            relation == Relation::Callee && target.object().storage_key == fixture.callee
        }));

        // The package call pins the exact interface, contract, signature
        // and the declared package slot's import row (ADR-073).
        let package_caller = graph.get("functions", &[&fixture.package_caller]).unwrap();
        for (relation, key) in [
            (Relation::Interface, fixture.package_interface.clone()),
            (Relation::RequiredContract, fixture.package_contract.clone()),
            (Relation::Signature, fixture.required_signature.clone()),
        ] {
            assert!(
                package_caller.outgoing().any(|(edge, target)| {
                    edge == relation && target.object().storage_key == key
                }),
                "{relation:?}"
            );
        }
        assert!(package_caller.outgoing().any(|(relation, target)| {
            relation == Relation::Import
                && target.object().storage_key == format!("{SLOT}:native_package")
        }));

        // The foreign declaration resolves its exact `(library, type)`
        // import row of a native-library type (U-FN-10).
        let foreign = graph.get("functions", &[&fixture.foreign]).unwrap();
        assert!(foreign.outgoing().any(|(relation, target)| {
            relation == Relation::Import
                && target.object().storage_key == "support:shared_library_only"
        }));

        // The version-stamped tables bind the selected version row.
        let binding = graph
            .get("bindings", &[&fixture.version, &fixture.interface, "", ""])
            .unwrap();
        assert!(binding.outgoing().any(|(relation, target)| {
            relation == Relation::Version && target.object().storage_key == fixture.version
        }));
        assert!(matches!(
            graph.get("versions", &[&fixture.version]).unwrap().object().row,
            Row::SelectedVersion(_)
        ));

        // The static variable resolves its exact structure revision.
        let static_variable = graph.get("static_variables", &[&fixture.static_hash]).unwrap();
        assert!(matches!(static_variable.object().row, Row::StaticVariable(_)));
        assert!(static_variable.outgoing().any(|(relation, target)| {
            relation == Relation::Implementation && target.object().storage_key == fixture.init
        }));
        assert!(static_variable.outgoing().any(|(relation, target)| {
            relation == Relation::RequiredContract && target.object().storage_key == PLAIN
        }));
        assert!(static_variable.outgoing().any(|(relation, target)| {
            relation == Relation::Structure && target.object().storage_key == fixture.structure
        }));
    }

    // Compare the complete lists in both directions. Sorting retains duplicate
    // edges, including any repeated reference through an entry or a typed root.
    fn check_selected_members(graph: &Graph, version: &str, expected: &[(&str, &str)]) {
        let publication = graph.get("versions", &[version]).unwrap();
        let mut outgoing = Vec::new();
        let mut incoming = Vec::new();
        for row in graph.objects() {
            for (relation, target) in row.outgoing() {
                if relation == Relation::SelectedMember {
                    assert!(Arc::ptr_eq(row.object(), publication.object()));
                    outgoing.push((target.object().table, target.object().storage_key.as_str()));
                }
            }
            for (relation, source) in row.incoming() {
                if relation == Relation::SelectedMember {
                    assert!(Arc::ptr_eq(source.object(), publication.object()));
                    incoming.push((row.object().table, row.object().storage_key.as_str()));
                }
            }
        }
        let mut expected = expected.to_vec();
        expected.sort_unstable();
        outgoing.sort_unstable();
        incoming.sort_unstable();
        assert_eq!(outgoing, expected, "outgoing publication edges");
        assert_eq!(incoming, expected, "incoming publication edges");
    }

    #[test]
    fn selected_member_edges_match_the_exact_publication() {
        let f = fixture();
        // Both import slots are selected even though the package caller and
        // foreign function, their extra interface and its contract are not.
        let binding = format!("{}:{}::", f.version, f.interface);
        let export = format!("{}:{}", f.version, f.interface);
        let expected: &[(&str, &str)] = &[
            ("functions", &f.caller), ("functions", &f.callee),
            ("functions", &f.init), ("contracts", PLAIN),
            ("interfaces", &f.interface), ("contracts", &f.required),
            ("contracts", &hash('c')), ("contracts", &hash('e')),
            ("bindings", &binding), ("exports", &export),
            ("imports", "provider.pkg:native_package"),
            ("imports", "support:shared_library_only"),
            ("static_variables", &f.static_hash), ("structures", &f.structure),
        ];
        let graph = Graph::from_named_package(&f.package, Some(PACKAGE_NAME)).unwrap();
        check_selected_members(&graph, &f.version, expected);
    }

    #[test]
    fn selected_member_edges_cover_typed_roots_and_the_structure_binding_once() {
        use llmlang_spg::graph_membership::{
            selected_manifest_from_graph, ContractRequestRoot, PublicationSelection, StructureBindingRoot,
        };
        use llmlang_spg::structure_layout::{ExactLayout, TargetAbiProfile};

        let f = fixture();
        let mut package = f.package;
        for table in ["versions", "bindings", "exports"] {
            package.tables.get_mut(table).unwrap().clear();
        }
        let literal = llmlang_spg::constant::Declaration::Literal {
            kind: "I64".into(), value: json!("7"),
        };
        let constant = package.stage_constant("example.Selected", &literal).unwrap();
        package.stage_constant("example.Unselected", &literal).unwrap();
        let declaration = serde_json::from_value(
            package.tables["structures"][&f.structure]["canonical_declaration"].clone(),
        ).unwrap();
        let target = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
        let layout = ExactLayout::derive_record(
            &f.structure, &declaration, target.clone(), Default::default(), |_| None,
        ).unwrap();
        let ty = layout.type_hash().unwrap();
        let hash = layout.layout_hash();
        insert(&mut package, "structure_layouts", hash, json!(layout));
        insert(&mut package, "structure_types", &ty, json!({"type_hash": ty, "layout_hash": hash}));
        let draft = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        assert!(draft.objects().all(|node| node.incoming().chain(node.outgoing())
            .all(|(relation, _)| relation != Relation::SelectedMember)));
        let selected = selected_manifest_from_graph(&draft, &PublicationSelection {
            constants: vec![constant.clone()],
            contract_requests: vec![ContractRequestRoot {
                contract_hash: f.required.clone(), user_request_texts: vec![],
            }],
            structure_type_roots: vec![ty.clone()],
            structure_layout_roots: vec![hash.into()],
            structure_bindings: vec![StructureBindingRoot {
                structure_name: "example.Pair".into(), target_abi_profile: target.clone(),
                type_hash: ty.clone(),
            }],
            ..Default::default()
        }).unwrap();
        let version = selected.version_hash().unwrap();
        let binding = target.binding_key(&version, "example.Pair").unwrap();
        insert(&mut package, "versions", &version, json!({
            "version_hash": version, "selected_manifest": selected.projection().unwrap(),
        }));
        insert(&mut package, "structure_bindings", &binding, json!({
            "version_hash": version, "structure_name": "example.Pair",
            "target_abi_profile": target, "type_hash": ty,
        }));
        let graph = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        check_selected_members(&graph, &version, &[
            ("constants", &constant), ("contracts", &f.required),
            ("structure_bindings", &binding), ("structures", &f.structure),
            ("structure_types", &ty), ("structure_layouts", hash),
            ("imports", "provider.pkg:native_package"),
            ("imports", "support:shared_library_only"),
        ]);
    }

    fn rejects_publication(package: &Package, diagnostic: &str) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("unified");
        for error in [
            Graph::from_named_package(package, Some(PACKAGE_NAME)).unwrap_err(),
            save(&path, package, Default::default()).unwrap_err(),
        ] {
            assert!(error.to_string().contains(diagnostic), "expected {diagnostic}, got {error}");
        }
        assert!(!path.exists());
    }

    fn rejects_storage(path: &std::path::Path, diagnostic: &str) {
        let editions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
        let options = GraphLoadOptions { package_name: Some(PACKAGE_NAME), ..Default::default() };
        for error in [
            load_graph(path, editions, options).unwrap_err(),
            llmlang_spg::load(path, editions, Default::default()).unwrap_err(),
        ] {
            assert!(error.to_string().contains(diagnostic), "expected {diagnostic}, got {error}");
        }
    }

    /// Assemble a mismatched publication from independently valid tables.
    /// The reader must reject it even though every frame hash, index and
    /// VersionHash still verifies.
    fn rejects_substitution(mut package: Package, table: &str, diagnostic: &str) {
        rejects_publication(&package, diagnostic);
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("complete");
        let draft = root.path().join("draft");
        save(&path, &fixture().package, Default::default()).unwrap();
        for stamp in ["versions", "bindings", "structure_bindings", "exports"] {
            package.tables.get_mut(stamp).unwrap().clear();
        }
        save(&draft, &package, Default::default()).unwrap();
        for suffix in ["dump", "index.pb"] {
            let name = format!("{table}.{suffix}");
            fs::copy(draft.join(&name), path.join(&name)).unwrap();
        }
        rejects_storage(&path, diagnostic);
    }

    #[test]
    fn unified_readers_reject_inconsistent_publication_membership() {
        let fixture = fixture();
        let mut unstamped = fixture.package.clone();
        unstamped.tables.get_mut("exports").unwrap().clear();
        rejects_substitution(unstamped, "exports", "not stamped by a version-stamped export");

        let mut missing = fixture.package.clone();
        missing.tables.get_mut("static_variables").unwrap().clear();
        rejects_substitution(missing, "static_variables", "selects a missing static_variables row");

        let mut changed = fixture.package.clone();
        changed.tables.get_mut("contracts").unwrap().get_mut(&fixture.required).unwrap()
            ["user_request_texts"] = json!(["different request"]);
        rejects_substitution(changed, "contracts", "membership does not close");

        let mut imports = fixture.package.clone();
        imports.tables.get_mut("imports").unwrap().insert(
            "extra:static_library_only".into(),
            json!({"library": "extra", "type": "static_library_only"}),
        );
        rejects_substitution(imports, "imports", "membership does not close");
    }

    #[test]
    fn a_second_self_verifying_version_is_ambiguous() {
        let mut package = fixture().package;
        let mut other = Package::empty(package.manifest.clone()).as_unified_profile().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("unified");
        let second_path = directory.path().join("second");
        save(&path, &package, Default::default()).unwrap();
        let selected = llmlang_spg::graph_membership::selected_manifest_from_graph(
            &Graph::from_package(&other).unwrap(), &Default::default(),
        ).unwrap();
        let version = selected.version_hash().unwrap();
        let row = json!({"version_hash": version, "selected_manifest": selected.projection().unwrap()});
        other.tables.get_mut("versions").unwrap().insert(version.clone(), row.clone());
        save(&second_path, &other, Default::default()).unwrap();
        let versions = package.tables.get_mut("versions").unwrap();
        let first = versions.keys().next().unwrap().clone();
        versions.insert(version.clone(), row);
        rejects_publication(&package, "exactly one version row");

        let mut dump = fs::read(path.join("versions.dump")).unwrap();
        let mut second = fs::read(second_path.join("versions.dump")).unwrap();
        if first > version {
            std::mem::swap(&mut dump, &mut second);
        }
        dump.extend_from_slice(&second[b"LLSPG\x0b\r\n".len()..]);
        fs::write(path.join("versions.dump"), dump).unwrap();
        llmlang_spg::rebuild_index(&path, &[CALLABLE_EFFECTS_LANGUAGE_VERSION], "versions").unwrap();
        rejects_storage(&path, "exactly one version row");
    }

    #[test]
    fn a_binding_cannot_widen_or_contradict_a_unified_function_scope() {
        let fixture = fixture();
        // The foreign implementation has the correct prototype but is
        // restricted to x86_64/linux. Exercise both dimensions separately.
        for (arch, os) in [("", "linux"), ("x86_64", ""), ("aarch64", "linux"), ("x86_64", "macos")] {
            let mut package = fixture.package.clone();
            let bindings = package.tables.get_mut("bindings").unwrap();
            bindings.clear();
            bindings.insert(
                format!("{}:{}:{arch}:{os}", fixture.version, fixture.interface),
                json!({"version_hash": fixture.version, "interface_hash": fixture.interface,
                    "impl_hash": fixture.foreign, "arch": arch, "os": os}),
            );
            rejects_publication(&package, "must preserve function");
        }
    }

    #[test]
    fn interface_calls_admit_exact_edges_and_close_over_both_targets() {
        use llmlang_spg::graph_membership::{selected_manifest_from_graph, PublicationSelection};
        let fixture = fixture();
        let mut package = fixture.package;
        // A pre-stamp authoring view has no binding to the old caller.
        for table in ["versions", "bindings", "exports"] {
            package.tables.get_mut(table).unwrap().clear();
        }
        let functions = package.tables.get_mut("functions").unwrap();
        let original = functions.remove(&fixture.caller).unwrap();
        let mut body = original["canonical_body"].clone();
        body["body"]["statements"][0]["value"]["kind"] = json!("interface_call");
        let caller = SemanticFunction::new(
            original["function_signature_hash"].as_str().unwrap(), body,
            original["provided_contract_hash"].as_str().unwrap(), "", "",
        ).unwrap();
        functions.insert(caller.impl_hash.clone(), caller.to_row().unwrap());
        let graph = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        let node = graph.get("functions", &[&caller.impl_hash]).unwrap();
        let (callee, contract) = node.call_references().next().unwrap();
        assert_eq!(callee.object().storage_key, fixture.callee);
        assert_eq!(contract.object().storage_key, fixture.required);
        let manifest = selected_manifest_from_graph(&graph, &PublicationSelection {
            entry_point: Some(caller.impl_hash), ..Default::default()
        }).unwrap();
        assert!(manifest.implementations.contains(&fixture.callee));
        assert!(manifest.contract_requests.iter().any(|r| r.contract_hash == fixture.required));
        for (table, key, relation) in [
            ("functions", fixture.callee, "Callee"),
            ("contracts", fixture.required, "RequiredContract"),
        ] {
            let mut dangling = package.clone();
            dangling.tables.get_mut(table).unwrap().remove(&key);
            let error = Graph::from_named_package(&dangling, Some(PACKAGE_NAME)).unwrap_err();
            assert!(error.to_string().contains(&format!("missing {relation} target {table}[{key}]")), "{error}");
        }
    }

    /// Graph-only proof edges use the caller's retained interface prototype.
    #[test]
    fn proof_only_package_requirement_rejects_mixed_pins() {
        let fixture = fixture();
        let mut package = fixture.package;
        for table in ["versions", "bindings", "exports"] {
            package.tables.get_mut(table).unwrap().clear();
        }
        let reference = package.tables["functions"][&fixture.package_caller]
            ["canonical_body"]["body"]["statements"][0]["value"]["reference"].clone();
        let rule = hash('a');
        let key = format!("{}:{rule}",fixture.required);
        package.tables.get_mut("contract_rules").unwrap().insert(key.clone(), json!({
            "contract_hash":fixture.required,"rule_hash":rule,"kind":"ensures",
            "predicate":{"package_call":reference,"arguments":[]}
        }));
        let graph = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        let node = graph.get("contract_rules", &[&fixture.required, &rule]).unwrap();
        let caller = graph.get("functions", &[&fixture.package_caller]).unwrap();
        let required: llmlang_spg::canonical_ast::PackageCall =
            serde_json::from_value(reference).unwrap();
        for origin in [node, caller] {
            assert_eq!(origin.package_references(), &std::collections::BTreeSet::from([required.clone()]));
        }
        assert!(graph.get("functions", &[&fixture.caller]).unwrap().package_references().is_empty());
        assert!(node.outgoing().any(|(relation, target)| relation == llmlang_spg::Relation::Import
            && target.object().storage_key == format!("{SLOT}:native_package")));
        for (field, other) in [("required_contract_hash",fixture.required),
            ("required_interface_hash",fixture.interface)] {
            let mut mixed = package.clone();
            mixed.tables.get_mut("contract_rules").unwrap().get_mut(&key).unwrap()
                ["predicate"]["package_call"][field] = json!(other);
            let error = Graph::from_named_package(&mixed, Some(PACKAGE_NAME)).unwrap_err();
            assert!(error.to_string().contains("required interface prototype"), "{error}");
        }
    }

    #[test]
    fn inline_closure_retains_its_exact_callee_and_requirement() {
        use llmlang_spg::graph_membership::{selected_manifest_from_graph, PublicationSelection};
        let fixture = fixture();
        let mut package = fixture.package;
        // A pre-stamp authoring view has no binding to the old caller.
        for table in ["versions", "bindings", "exports"] {
            package.tables.get_mut(table).unwrap().clear();
        }
        let functions = package.tables.get_mut("functions").unwrap();
        let original = functions.remove(&fixture.caller).unwrap();
        let mut body = original["canonical_body"].clone();
        let inner = body["body"]["statements"].take();
        body["body"]["statements"] = json!([
            {"kind":"discard","value":{"kind":"closure","parameters":[],"captures":[],
                "result":"i64","statements":inner}},
            {"kind":"return","value":{"kind":"i64","value":0}}
        ]);
        let caller = SemanticFunction::new(
            original["function_signature_hash"].as_str().unwrap(), body,
            original["provided_contract_hash"].as_str().unwrap(), "", "",
        ).unwrap();
        functions.insert(caller.impl_hash.clone(), caller.to_row().unwrap());
        let graph = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        let node = graph.get("functions", &[&caller.impl_hash]).unwrap();
        let (callee, contract) = node.call_references().next().unwrap();
        assert_eq!(callee.object().storage_key, fixture.callee);
        assert_eq!(contract.object().storage_key, fixture.required);
        let manifest = selected_manifest_from_graph(&graph, &PublicationSelection {
            entry_point: Some(caller.impl_hash), ..Default::default()
        }).unwrap();
        assert!(manifest.implementations.contains(&fixture.callee));
        assert!(manifest.contract_requests.iter().any(|r| r.contract_hash == fixture.required));
        for (table, key, relation) in [
            ("functions", fixture.callee, "Callee"),
            ("contracts", fixture.required, "RequiredContract"),
        ] {
            let mut dangling = package.clone();
            dangling.tables.get_mut(table).unwrap().remove(&key);
            let error = Graph::from_named_package(&dangling, Some(PACKAGE_NAME)).unwrap_err();
            assert!(error.to_string().contains(&format!("missing {relation} target {table}[{key}]")), "{error}");
        }
    }

    #[test]
    fn in_memory_admission_checks_hash_spelling_and_provided_contracts() {
        let fixture = fixture();
        let mut malformed = fixture.package.clone();
        malformed.tables.get_mut("contracts").unwrap().insert(hash('A'), contract_row(&hash('A')));
        let error = Graph::from_named_package(&malformed, Some(PACKAGE_NAME)).unwrap_err();
        assert!(error.to_string().contains("contracts: invalid contract_hash"), "{error}");

        let mut package = fixture.package;
        let row = &package.tables["functions"][&fixture.callee];
        let missing = SemanticFunction::new(
            row["function_signature_hash"].as_str().unwrap(),
            row["canonical_body"].clone(), &hash('8'), "", "",
        ).unwrap();
        package.tables.get_mut("functions").unwrap().insert(missing.impl_hash.clone(), missing.to_row().unwrap());
        rejects_publication(&package, "missing ProvidedContract target");
    }

    #[test]
    fn static_initializer_rejects_literal_and_extra_argument_even_with_fresh_identity() {
        let f = fixture();
        for source in [
            "Pair { first: 0, second: 0 }".to_owned(),
            format!(r#"call("{}", "{PLAIN}", 0)"#, f.init),
        ] {
            let mut package = f.package.clone();
            let key = static_revision_key(PACKAGE_NAME, "counter", &f.structure, &source).unwrap();
            let slots = package.tables.get_mut("static_variables").unwrap();
            let mut row = slots.remove(&f.static_hash).unwrap();
            row["canonical_initializer"] = json!(source);
            slots.insert(key, row);
            let error = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap_err();
            assert!(error.to_string().contains("static initializer requires an exact nullary call"), "{error}");
        }
    }

    #[test]
    fn static_names_are_unique_even_for_unselected_rows() {
        let fixture = fixture();
        let mut package = fixture.package;
        let other = constructor(&mut package, &fixture.structure, 1);
        let initializer = format!(r#"call("{other}", "{PLAIN}")"#);
        let hash = static_revision_key(PACKAGE_NAME,
            "counter", &fixture.structure, &initializer,
        ).unwrap();
        package.tables.get_mut("static_variables").unwrap().insert(hash.clone(), json!({
            "name": "counter",
            "struct_impl_hash": fixture.structure, "canonical_initializer": initializer,
        }));
        let error = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap_err();
        assert!(error.to_string().contains("duplicate static variable name counter"), "{error}");
    }

    #[test]
    fn unified_graph_loads_from_storage_with_the_package_name() {
        let fixture = fixture();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("unified");
        save(&path, &fixture.package, SaveOptions::default()).unwrap();

        let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
        // Without the name the static variable fails closed on the read
        // path too.
        assert!(load_graph(&path, versions, GraphLoadOptions::default()).is_err());
        let graph = load_graph(
            &path,
            versions,
            GraphLoadOptions { package_name: Some(PACKAGE_NAME), ..Default::default() },
        )
        .unwrap();
        let caller = graph.get("functions", &[&fixture.caller]).unwrap();
        assert_eq!(caller.call_references().count(), 1);
        let expected: llmlang_spg::canonical_ast::PackageCall = serde_json::from_value(
            fixture.package.tables["functions"][&fixture.package_caller]
                ["canonical_body"]["body"]["statements"][0]["value"]["reference"].clone(),
        ).unwrap();
        let restored = graph.get("functions", &[&fixture.package_caller]).unwrap();
        assert_eq!(restored.package_references(), &std::collections::BTreeSet::from([expected]));
        assert_eq!(graph.unified_imports().len(), 2);
    }

    #[test]
    fn unified_static_variable_identity_binds_the_supplied_package() {
        let fixture = fixture();
        // A different owning package name moves the U-SV-2 hash away from
        // the row key: the binding fails with the exact diagnostic.
        let error = Graph::from_named_package(&fixture.package, Some("other.pkg"))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("identity does not bind the owning package other.pkg"),
            "{error}"
        );
    }

    #[test]
    fn tampered_unified_function_identity_fails_graph_admission() {
        let fixture = fixture();
        // A substituted BodyHash fails the shared identity re-derivation
        // (U-FN-2) before any node is built.
        let mut substituted = fixture.package.clone();
        let key = substituted.tables["functions"].keys().next().unwrap().clone();
        substituted.tables.get_mut("functions").unwrap().get_mut(&key).unwrap()
            ["body_hash"] = json!("11".repeat(32));
        let error = Graph::from_named_package(&substituted, Some(PACKAGE_NAME))
            .unwrap_err()
            .to_string();
        assert!(error.contains("identity mismatch"), "{error}");

        // A tampered body moves the recomputed BodyHash away from the
        // carried one (U-FN-2).
        let mut tampered = fixture.package.clone();
        let key = tampered.tables["functions"].keys().next().unwrap().clone();
        tampered.tables.get_mut("functions").unwrap().get_mut(&key).unwrap()
            ["canonical_body"]["body"]["statements"][0]["value"]["value"] = json!(9);
        let error = Graph::from_named_package(&tampered, Some(PACKAGE_NAME))
            .unwrap_err()
            .to_string();
        assert!(error.contains("identity mismatch"), "{error}");

        // A row keyed under a foreign impl_hash fails the primary key
        // correspondence (U-FN-5).
        let mut relabeled = fixture.package.clone();
        let key = relabeled.tables["functions"].keys().next().unwrap().clone();
        let row = relabeled.tables["functions"][&key].clone();
        relabeled.tables.get_mut("functions").unwrap().remove(&key);
        relabeled.tables.get_mut("functions").unwrap().insert("99".repeat(32), row);
        let error = Graph::from_named_package(&relabeled, Some(PACKAGE_NAME))
            .unwrap_err()
            .to_string();
        assert!(error.contains("row key does not match primary key columns"), "{error}");
    }

    #[test]
    fn unresolved_unified_references_fail_with_exact_diagnostics() {
        // A missing required contract fails the pin resolution.
        let mut missing = fixture();
        missing.package.tables.get_mut("contracts").unwrap().remove(&missing.required);
        let error = Graph::from_named_package(&missing.package, Some(PACKAGE_NAME))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!("missing RequiredContract target contracts[{}]", missing.required)),
            "{error}"
        );

        // A missing native-library import fails the foreign declaration's
        // exact `(library, type)` resolution.
        let mut no_import = fixture();
        no_import
            .package
            .tables
            .get_mut("imports")
            .unwrap()
            .remove("support:shared_library_only");
        let error = Graph::from_named_package(&no_import.package, Some(PACKAGE_NAME))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("missing Import target imports[support:shared_library_only]"),
            "{error}"
        );

        // A package call to an undeclared slot fails closed.
        let fixture = fixture();
        let row = fixture.package.tables["functions"][&fixture.package_caller].clone();
        let mut bad_body = row["canonical_body"].clone();
        bad_body["body"]["statements"][0]["value"]["reference"]["package_slot"] = json!("provider.pkg.sub");
        bad_body["body"]["statements"][0]["value"]["reference"]["qualified_interface"] =
            json!("provider.pkg.sub.io.read");
        let bad = SemanticFunction::new(
            &row["function_signature_hash"].as_str().unwrap(),
            bad_body,
            &row["provided_contract_hash"].as_str().unwrap(),
            &row["arch"].as_str().unwrap(),
            &row["os"].as_str().unwrap(),
        )
        .unwrap();
        let mut undeclared = fixture.package.clone();
        undeclared.tables.get_mut("functions").unwrap().remove(&fixture.package_caller);
        undeclared.tables.get_mut("functions").unwrap().insert(
            bad.impl_hash.clone(),
            serde_json::to_value(&bad).unwrap(),
        );
        let error = Graph::from_named_package(&undeclared, Some(PACKAGE_NAME))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("package call references an undeclared package slot provider.pkg.sub"),
            "{error}"
        );
    }

    #[test]
    fn checked_callback_closed_scalar_shapes_and_constraints() {
        use llmlang_spg::checked_callback::{consumer_body, elaborate, requirement};
        let fixture = fixture();
        let mut package = Package::empty(fixture.package.manifest.clone()).as_unified_profile().unwrap();
        let contract = &fixture.required;
        package.tables.get_mut("contracts").unwrap().insert(contract.clone(), contract_row(contract));
        let types = ["Bool","I8","I16","I32","I64","U8","U16","U32","U64"];
        let mut nested = std::collections::BTreeSet::new();
        for input in types {
            for output in types {
                let text = format!(r#"(x: {input}, f: Callable<(p: {input}) -> {output}, "{contract}">) -> {output}"#);
                let sig = elaborate(&mut package, &text).unwrap();
                let pin = requirement(&sig.typed["parameters"][1]["type"]).unwrap().unwrap();
                assert!(nested.insert(pin.signature_hash));
                let hash = package.stage_function_signature(&sig.typed).unwrap();
                let ast = consumer_body(&sig.typed).unwrap();
                let function = SemanticFunction::new(&hash, ast, contract, "", "").unwrap();
                package.tables.get_mut("functions").unwrap().insert(function.impl_hash.clone(), function.to_row().unwrap());
            }
        }
        Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        for shape in ["(p: I32) -> U8", "(p: U8) -> I32", "(p: U8, q: U8) -> U8", "unsafe (p: U8) -> U8"] {
            let text = format!(r#"(x: U8, f: Callable<{shape}, "{contract}">) -> U8"#);
            assert!(elaborate(&mut package, &text).is_err(), "{shape}");
        }
    }

    #[test]
    fn checked_callback_pointer_identity_is_closed_and_preserves_mutability() {
        use llmlang_spg::{canonical_ast::{bootstrap_stdio_forward::EMPTY, DirectCall},
            checked_callback::{consumer_body, elaborate, pointer_body, requirement, Application, Target}};
        let mut package = Package::empty(fixture().package.manifest).as_unified_profile().unwrap();
        package.tables.get_mut("contracts").unwrap().insert(EMPTY.into(), contract_row(EMPTY));
        let signature = |kind: &str| format!(
            r#"unsafe (x: {kind}, cb: Callable<unsafe (p: {kind}) -> {kind}, "{EMPTY}">) -> {kind}"#);
        let base = signature("CConstPtr<U8>");
        for invalid in [
            base.replacen("unsafe ", "", 1),
            base.replace("Callable<unsafe ", "Callable<"),
            base.replacen("CConstPtr", "CMutPtr", 1),
            base.replace("CConstPtr<U8>", "CFunction<U8,U8>"),
            base.replace("CConstPtr<U8>", "CMutPtr<CConstPtr<Void>>"),
            base.replace("CConstPtr<U8>", "Structure<vendor.Pair>"),
        ] {
            assert!(elaborate(&mut package, &invalid).is_err(), "{invalid}");
        }
        let mut targets = Vec::new();
        for kind in ["CConstPtr<U8>", "CMutPtr<U8>", "CMutPtr<CMutPtr<Void>>"] {
            let typed = elaborate(&mut package, &signature(kind)).unwrap().typed;
            let pin = requirement(&typed["parameters"][1]["type"]).unwrap().unwrap();
            let hash = package.stage_function_signature(&typed).unwrap();
            let consumer = SemanticFunction::new(&hash, consumer_body(&typed).unwrap(), EMPTY, "", "").unwrap();
            let leaf = SemanticFunction::new(&pin.signature_hash, pointer_body(false), EMPTY, "", "").unwrap();
            let direct = |f: &SemanticFunction| DirectCall {
                impl_hash:f.impl_hash.clone(), required_contract_hash:EMPTY.into(),
            };
            let apply = |target: &SemanticFunction| {
                let app = Application {consumer:direct(&consumer), target:Target::DirectCall(direct(target))};
                SemanticFunction::new(&pin.signature_hash, app.canonical_body().unwrap(), EMPTY, "", "").unwrap()
            };
            let application = apply(&leaf);
            for node in [&consumer,&application,&leaf] {
                package.tables.get_mut("functions").unwrap().insert(node.impl_hash.clone(),node.to_row().unwrap());
            }
            Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
            for other in targets.iter().chain([&application]) {
                let mut bad = package.clone();
                let wrong = apply(other);
                bad.tables.get_mut("functions").unwrap().insert(wrong.impl_hash.clone(),wrong.to_row().unwrap());
                assert!(Graph::from_named_package(&bad, Some(PACKAGE_NAME)).is_err());
            }
            targets.push(leaf);
        }
    }

    #[test]
    fn checked_callback_wire_pins_nested_signature_and_contract() {
        use llmlang_spg::checked_callback::{consumer_body, elaborate, requirement};
        let fixture = fixture();
        let mut package = Package::empty(fixture.package.manifest.clone()).as_unified_profile().unwrap();
        let contract = &fixture.required;
        package.tables.get_mut("contracts").unwrap().insert(contract.clone(), contract_row(contract));
        let signature = |digest: &str| format!(r#"(x: I64, cb: Callable<(value: I64) -> I64, "{digest}">) -> I64"#);
        assert!(elaborate(&mut package, &signature("bad")).is_err());
        assert!(elaborate(&mut package, &signature(&fixture.package_contract)).is_err());
        let typed = elaborate(&mut package, &signature(contract)).unwrap().typed;
        let alternate = &fixture.package_contract;
        let mut edited = package.clone();
        edited.tables.get_mut("contracts").unwrap().insert(alternate.clone(), contract_row(alternate));
        let spaced = signature(contract).replace(" -> ", "->").replace(", ", ",");
        assert_eq!(typed, elaborate(&mut edited, &spaced).unwrap().typed);
        let changed = elaborate(&mut edited, &signature(alternate)).unwrap().typed;
        assert_ne!(edited.stage_function_signature(&typed).unwrap(), edited.stage_function_signature(&changed).unwrap());
        let mut legacy = Package::empty(package.manifest.clone());
        *legacy.tables.get_mut("contracts").unwrap() = package.tables["contracts"].clone();
        assert!(elaborate(&mut legacy, &signature(contract)).is_err());
        let pin = requirement(&typed["parameters"][1]["type"]).unwrap().unwrap();
        assert_eq!(pin.signature_hash, fixture.required_signature);
        assert_eq!(&pin.required_contract_hash, contract);
        let outer = package.stage_function_signature(&typed).unwrap();
        let consumer = SemanticFunction::new(&outer, consumer_body(&typed).unwrap(), contract, "", "").unwrap();
        package.tables.get_mut("functions").unwrap().insert(consumer.impl_hash.clone(), consumer.to_row().unwrap());
        let graph = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        let mut selection = llmlang_spg::graph_membership::PublicationSelection::default();
        selection.entry_point = Some(consumer.impl_hash.clone());
        assert!(llmlang_spg::graph_membership::selected_manifest_from_graph(&graph, &selection).is_err());
        for (table, key) in [("function_signatures", &pin.signature_hash), ("contracts", contract)] {
            let mut missing = package.clone();
            missing.tables.get_mut(table).unwrap().remove(key);
            assert!(Graph::from_named_package(&missing, Some(PACKAGE_NAME)).is_err());
        }
        use llmlang_spg::{canonical_ast::DirectCall, checked_callback::{Application, Target}};
        let target = SemanticFunction::new(&pin.signature_hash, json!({
            "encoding_version":1, "body":{"parameters":["i64"],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"binding","id":0}}]}
        }), contract, "", "").unwrap();
        let direct = |f: &SemanticFunction| DirectCall {
            impl_hash: f.impl_hash.clone(), required_contract_hash: contract.clone(),
        };
        let app = Application {consumer: direct(&consumer), target: Target::DirectCall(direct(&target))};
        let wrapper = SemanticFunction::new(&pin.signature_hash, app.canonical_body().unwrap(), contract, "", "").unwrap();
        for node in [&target, &wrapper] {
            package.tables.get_mut("functions").unwrap().insert(node.impl_hash.clone(), node.to_row().unwrap());
        }
        // Rebuild each changed row with fresh digests so these fail semantic
        // checks independently of outer body identity and missing-object checks.
        for (provided, arch, os) in [(alternate, "", ""), (contract, "aarch64", "macos")] {
            let mut bad = package.clone();
            bad.tables.get_mut("contracts").unwrap().insert(alternate.clone(), contract_row(alternate));
            let other = SemanticFunction::new(&pin.signature_hash, target.canonical_body.clone(), provided, arch, os).unwrap();
            let site = Application {consumer: direct(&consumer), target: Target::DirectCall(direct(&other))};
            let caller = SemanticFunction::new(&pin.signature_hash, site.canonical_body().unwrap(), contract, "", "").unwrap();
            for node in [&other, &caller] {
                bad.tables.get_mut("functions").unwrap().insert(node.impl_hash.clone(), node.to_row().unwrap());
            }
            let error = Graph::from_named_package(&bad, Some(PACKAGE_NAME)).unwrap_err();
            assert!(error.to_string().contains("callback implementation contract or target mismatch"), "{error}");
        }
        selection.entry_point = Some(wrapper.impl_hash.clone());
        let graph = Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
        let selected = llmlang_spg::graph_membership::selected_manifest_from_graph(&graph, &selection).unwrap();
        assert_eq!(selected.implementations.len(), 3);
        let version = selected.version_hash().unwrap();
        package.tables.get_mut("versions").unwrap().insert(version.clone(),
            json!({"version_hash":version,"selected_manifest":selected.projection().unwrap()}));
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("checked");
        save(&path, &package, Default::default()).unwrap();
        let graph = load_graph(&path, &[CALLABLE_EFFECTS_LANGUAGE_VERSION],
            GraphLoadOptions { package_name: Some(PACKAGE_NAME), ..Default::default() }).unwrap();
        assert_eq!(graph.get("functions", &[&wrapper.impl_hash]).unwrap().call_references().count(), 2);
        let nested = graph.get("function_signatures", &[&outer]).unwrap();
        assert!(nested.outgoing().any(|(r, node)| r == Relation::Signature && node.object().storage_key == pin.signature_hash));
        assert!(nested.outgoing().any(|(r, node)| r == Relation::RequiredContract && node.object().storage_key == *contract));
    }

    #[test]
    fn unresolved_callback_parameter_fails_closed() {
        // The callback and indirect-target families are the AG-3 debt of
        // plan item 035: a body that carries them fails admission instead
        // of silently under-approximating the membership.
        let fixture = fixture();
        let row = fixture.package.tables["functions"][&fixture.callee].clone();
        let callback_body = json!({"encoding_version":1, "body":{
            "parameters":["Callable<I64, I64>"], "result":"i64",
            "statements":[{"kind":"return","value":{"kind":"callback_call",
                "parameter":0, "arguments":[{"kind":"i64","value":1}]}}]}});
        let callback = SemanticFunction::new(
            &row["function_signature_hash"].as_str().unwrap(),
            callback_body,
            &row["provided_contract_hash"].as_str().unwrap(),
            "", "",
        )
        .unwrap();
        let mut package = fixture.package.clone();
        let functions = package.tables.get_mut("functions").unwrap();
        functions.remove(&fixture.callee);
        functions.remove(&fixture.caller);
        functions.insert(callback.impl_hash.clone(), serde_json::to_value(&callback).unwrap());
        // The caller's binding row pins the removed caller implementation.
        let version = package.tables["versions"].keys().next().unwrap().clone();
        package
            .tables
            .get_mut("bindings")
            .unwrap()
            .remove(&format!("{version}:{}::", fixture.interface));
        let error = Graph::from_named_package(&package, Some(PACKAGE_NAME))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("unresolved callback_call parameter 0"),
            "{error}"
        );
    }

/// Build a canonical Protobuf frame for a local function without running
/// the semantic identity checks that would prevent crafting this fixture.
fn semantic_function_record(function: &Value) -> Vec<u8> {
    use prost::encoding::{bytes, string, uint32};
    let ast = &function["canonical_body"];
    let mut envelope = Vec::new();
    uint32::encode(1, &(ast["encoding_version"].as_u64().unwrap() as u32), &mut envelope);
    bytes::encode(2, &llmlang_spg::encode_object(&ast["body"]).unwrap(), &mut envelope);

    let mut out = Vec::new();
    for (i, name) in ["impl_hash", "function_signature_hash", "canonical_body", "body_hash",
                      "provided_contract_hash", "arch", "os"].iter().enumerate() {
        let tag = (i + 1) as u32;
        if *name == "canonical_body" {
            bytes::encode(tag, &envelope, &mut out);
        } else {
            string::encode(tag, &function[*name].as_str().unwrap().to_owned(), &mut out);
        }
    }
    out
}

/// Rebuild the test index independently from the raw frame headers. The
/// normal rebuild would reject the forged body before graph admission.
fn index_from_frames(dump: &[u8]) -> Vec<u8> {
    use prost::encoding::{bytes, uint64};
    let mut index = BTreeMap::new();
    let mut offset = b"LLSPG\x0b\r\n".len();
    while offset < dump.len() {
        let frame = &dump[offset..];
        let compressed = u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize;
        assert!(index.insert(frame[8..40].to_vec(), offset as u64).is_none());
        offset += 40 + compressed;
    }
    assert_eq!(offset, dump.len());
    let mut out = Vec::new();
    for (hash, offset) in index {
        let mut entry = Vec::new();
        bytes::encode(1, &hash, &mut entry);
        uint64::encode(2, &offset, &mut entry);
        bytes::encode(1, &entry, &mut out);
    }
    out
}

fn unified_function_frame(key: &str, row: &Value) -> Vec<u8> {
    let raw = semantic_function_record(row);
    let compressed = lz4::block::compress(&raw, Some(lz4::block::CompressionMode::FAST(1)), false).unwrap();
    let mut frame = Vec::new();
    frame.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    frame.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    frame.extend_from_slice(&hex::decode(llmlang_spg::content_hash(key, row).unwrap()).unwrap());
    frame.extend_from_slice(&compressed);
    frame
}

#[test]
fn a_second_payload_under_one_impl_hash_fails_admission() {
    let fixture = fixture();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("unified");
    save(&path, &fixture.package, SaveOptions::default()).unwrap();
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];

    // A crafted second frame under the already occupied impl_hash key: the
    // payload is a tampered callee body. Content-addressed identity means
    // no second valid payload can exist under one ImplHash, so the frame
    // must fail the identity re-derivation before a node is built.
    let callee_row = fixture.package.tables["functions"][&fixture.callee].clone();
    let mut tampered = callee_row.clone();
    tampered["canonical_body"]["body"]["statements"][0]["value"]["value"] = json!(9);
    let mut dump = fs::read(path.join("functions.dump")).unwrap();
    dump.extend_from_slice(&unified_function_frame(&fixture.callee, &tampered));
    fs::write(path.join("functions.dump"), &dump).unwrap();
    fs::write(path.join("functions.index.pb"), index_from_frames(&dump)).unwrap();

    let error = load_graph(
        &path,
        versions,
        GraphLoadOptions { package_name: Some(PACKAGE_NAME), ..Default::default() },
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("identity mismatch"), "{error}");
}
}
