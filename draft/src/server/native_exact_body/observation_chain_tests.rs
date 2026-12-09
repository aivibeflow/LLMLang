use super::*;
use llmlang_spg::structure_layout::{exact_declaration_row, TargetAbiProfile};
use llmlang_spg::{Manifest, EXACT_LAYOUTS_LANGUAGE_VERSION, LINUX_X86_64_C_ABI};
use serde_json::json;

#[test]
fn exact_private_observer_walk_preserves_order_and_refuses_cycles_and_over_budget() {
    let mut package = Package::empty(Manifest {
        language_version: EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    });
    let state = serde_json::from_value(json!({"roles": [
        {"name": "self", "shape": {"fields": [{"path": ["balance"], "type": "I64"}]}}
    ]})).unwrap();
    let rules: Vec<_> = serde_json::from_value(json!([{
        "kind": "invariant", "check_boundary": "operation_exit",
        "predicate": {"op": "binary", "operator": "ge",
                      "left": {"op": "field", "role": "self", "state": "current", "path": ["balance"]},
                      "right": {"op": "int", "value": 0}},
    }])).unwrap();
    let state = package.stage_state_contract(llmlang_spg::state_contract::Kind::Structure, &state, &rules, &[]).unwrap();
    let record = serde_json::from_value(json!({
        "name": "chain.Account", "parents": [], "copy_policy": "copyable",
        "contract_hash": state, "fields": [{"name": "balance", "type": "I64"}],
    })).unwrap();
    let row = exact_declaration_row(&record, |_| unreachable!()).unwrap();
    let declaration = row["struct_impl_hash"].as_str().unwrap().to_owned();
    let layout = ExactLayout::derive_record(&declaration, &record,
        TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 }, Default::default(), |_| None).unwrap();
    let type_hash = layout.type_hash().unwrap();
    let layout_hash = layout.layout_hash().to_owned();
    for (table, pin, value) in [
        ("structures", declaration, row),
        ("structure_layouts", layout_hash.clone(), json!(layout)),
        ("structure_types", type_hash.clone(), json!({"type_hash": type_hash, "layout_hash": layout_hash})),
    ] {
        package.tables.get_mut(table).unwrap().insert(pin, value);
    }
    let graph = Graph::from_package(&package).unwrap();
    let signature = json!({"parameters": [{"name": "owner", "type": {"type_hash": type_hash}}], "result": "I64"});
    let signature_hash = package.stage_function_signature(&signature).unwrap();
    let plain = "a".repeat(64);
    package.tables.get_mut("contracts").unwrap().insert(plain.clone(), json!({"contract_kind": "function"}));
    let pin = |index| format!("{index:064x}");
    let forward = |index| format!(r#"{{ call("{}", "{plain}", owner) }}"#, pin(index));
    // Synthetic local rows isolate the walk, including a cycle that authoring cannot hash.
    let functions = package.tables.get_mut("functions").unwrap();
    for index in 1..=MAX_OBSERVATION_CALL_EDGES {
        let source = if index == 1 { "{ owner.balance }".to_owned() } else { forward(index - 1) };
        functions.insert(pin(index), json!({"canonical_body": source, "arch": "x86_64", "os": "linux",
            "function_signature_hash": signature_hash, "provided_contract_hash": plain}));
    }
    let walk = |package: &Package, body: &str| {
        private_observer(&graph, package, &signature, &syn::parse_str(body).unwrap())
    };
    let at_limit = walk(&package, &forward(MAX_OBSERVATION_CALL_EDGES - 1)).unwrap().unwrap();
    assert_eq!(at_limit.read, ["balance"]);
    assert_eq!(at_limit.forwarded.iter().map(|edge| edge.callee_impl_hash.clone()).collect::<Vec<_>>(),
               (1..MAX_OBSERVATION_CALL_EDGES).rev().map(pin).collect::<Vec<_>>());
    let error = walk(&package, &forward(MAX_OBSERVATION_CALL_EDGES)).err().unwrap();
    assert!(error.to_string().contains("exceeds eight edges"), "{error}");

    let bindings = package.tables.get_mut("bindings").unwrap();
    bindings.insert("intermediate".into(), json!({"impl_hash": pin(3)}));
    assert!(walk(&package, &forward(MAX_OBSERVATION_CALL_EDGES - 1)).unwrap().is_none());
    package.tables.get_mut("bindings").unwrap().remove("intermediate");

    package.tables.get_mut("functions").unwrap().get_mut(&pin(1)).unwrap()["canonical_body"] =
        json!(forward(3usize));
    let error = walk(&package, &forward(3usize)).err().unwrap();
    assert!(error.to_string().contains("cycle in exact private observation call chain"), "{error}");
}
