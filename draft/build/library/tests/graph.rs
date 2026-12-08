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
