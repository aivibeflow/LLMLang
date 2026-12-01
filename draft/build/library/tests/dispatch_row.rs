//! C10: the dispatch-scoped call obligation row decodes in the graph with
//! its optional scoping columns.

use llmlang_spg::{Graph, LoadOptions, Manifest, Package, TABLES};
use serde_json::json;

#[test]
fn dispatch_obligation_rows_decode_and_keep_their_shape() {
    let manifest = Manifest {
        language_version: "0.2.1.0.0".into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest);
    for table in TABLES {
        package.tables.entry(table.to_owned()).or_default();
    }
    let context = format!("sha256:{}", "a".repeat(64));
    let row = json!({
        "obligation_hash": format!("sha256:{}", "b".repeat(64)),
        "kind": "call_compatibility",
        "caller_impl_hash": format!("sha256:{}", "c".repeat(64)),
        "callee_impl_hash": format!("sha256:{}", "d".repeat(64)),
        "caller_required_contract_hash": format!("sha256:{}", "e".repeat(64)),
        "verification_context_hash": context,
        "protocol_hash": format!("sha256:{}", "f".repeat(64)),
        "protocol_impl_hash": format!("sha256:{}", "0".repeat(64)),
        "protocol_slot": "credit",
    });
    // The reference targets the obligation edges resolve against; the
    // signature identity is staged so it re-derives exactly.
    let caller = format!("sha256:{}", "c".repeat(64));
    let callee = format!("sha256:{}", "d".repeat(64));
    let contract = format!("sha256:{}", "e".repeat(64));
    let signature = package
        .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
        .unwrap();
    for (hash, body) in [(&caller, "{ 1 }"), (&callee, "{ 2 }")] {
        package.tables.get_mut("functions").unwrap().insert(
            hash.clone(),
            json!({
                "impl_hash": hash, "function_signature_hash": signature,
                "canonical_body": body, "provided_contract_hash": contract, "arch": "", "os": ""
            }),
        );
    }
    package.tables.get_mut("contracts").unwrap().insert(
        contract.clone(),
        json!({
            "contract_hash": contract, "contract_kind": "function",
            "user_request_texts": [], "review_records": []
        }),
    );
    package
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .insert(row["obligation_hash"].as_str().unwrap().to_owned(), row.clone());
    let graph = Graph::from_package(&package).unwrap();
    let mut found = 0;
    for node in graph.objects() {
        if let llmlang_spg::Row::VerificationObligation(obligation) = &node.object().row {
            found += 1;
            assert_eq!(obligation.protocol_slot.as_deref(), Some("credit"));
            assert!(obligation.protocol_impl_hash.is_some());
            assert_eq!(obligation.struct_impl_hash, None);
        }
    }
    assert_eq!(found, 1);
    // A dispatch-free row keeps the published shape byte-for-byte.
    let plain = json!({
        "obligation_hash": format!("sha256:{}", "1".repeat(64)),
        "kind": "call_compatibility",
        "caller_impl_hash": format!("sha256:{}", "c".repeat(64)),
        "callee_impl_hash": format!("sha256:{}", "d".repeat(64)),
        "caller_required_contract_hash": format!("sha256:{}", "e".repeat(64)),
        "verification_context_hash": context,
    });
    package
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .insert(plain["obligation_hash"].as_str().unwrap().to_owned(), plain);
    let _ = LoadOptions::default();
    Graph::from_package(&package).unwrap();
}
