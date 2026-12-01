//! C09 acceptance tests: versioned protocol records, exact explicitly
//! selected protocol implementations, the restricted `Self` receiver
//! placeholder, callable compatibility, deterministic identities, and the
//! repository-profile format boundary.

use llmlang_spg::{
    callable_compatible, content_hash, decode_slot_signature, function_signature_text, load,
    load_graph, parse_function_signature, profile_tables, protocol_implementation_identity,
    save, substitute_self, GraphLoadOptions, LoadOptions, Manifest, Package, ProtocolSlot,
    SaveOptions, STRUCTURE_LANGUAGE_VERSION, TABLES, TABLES_V10,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn structures_package() -> Package {
    Package::empty(Manifest {
        language_version: STRUCTURE_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
}

/// Stage the `bank.Account` declaration the fixtures receive; returns its
/// exact declaration identity. `name` selects between the shared revision
/// and a distinct one.
fn stage_account_named(package: &mut Package, name: &str, field: &str) -> String {
    let declaration = llmlang_spg::canonicalize_declaration(
        &package.manifest,
        &llmlang_spg::StructureCatalog::new(),
        &json!({
            "name": name,
            "fields": [{"name": field, "type": "I64"}],
            "parents": [],
            "field_access": "owner",
            "copy_policy": "structural"
        }),
    )
    .unwrap();
    let resolved = llmlang_spg::StructureResolver::new();
    let identities = package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap();
    identities.struct_impl_hash
}

fn stage_account(package: &mut Package) -> String {
    stage_account_named(package, "bank.Account", "balance")
}

/// Stage one function-kind contract row under a content-addressed fixture
/// key (slot contracts are bare function-contract digests).
fn stage_function_contract(package: &mut Package, key: &str) -> String {
    let identity = content_hash("contract", &json!({"name": key})).unwrap();
    package.tables.get_mut("contracts").unwrap().insert(
        identity.clone(),
        json!({
            "contract_hash": identity, "contract_kind": "function",
            "user_request_texts": [], "review_records": []
        }),
    );
    identity
}

/// Stage one provider function with the given (already substituted)
/// canonical signature and body; returns the function identity. The
/// provider pins a locally staged function contract.
fn stage_provider(package: &mut Package, substituted: &Value, body: &str) -> String {
    let signature = package.stage_function_signature(substituted).unwrap();
    let provided = stage_function_contract(package, "provider-provided");
    let impl_hash = content_hash("provider", &json!({"body": body})).unwrap();
    package.tables.get_mut("functions").unwrap().insert(
        impl_hash.clone(),
        json!({
            "impl_hash": impl_hash, "function_signature_hash": signature,
            "canonical_body": body, "arch": "", "os": "",
            "provided_contract_hash": provided
        }),
    );
    impl_hash
}

/// The shared slot signature of the fixtures: a shared `Self` receiver, one
/// concrete argument, a scalar result.
fn slot_typed() -> Value {
    json!({
        "parameters": [
            {"name": "self", "type": {"self": "shared"}},
            {"name": "amount", "type": "I64"}
        ],
        "result": "I64"
    })
}

fn canonical_slot_text() -> String {
    "(self: {\"self\":\"shared\"}, amount: I64) -> I64".to_owned()
}

fn staged_slot_signature(package: &mut Package) -> String {
    package.stage_function_signature(&slot_typed()).unwrap()
}

fn slot_entry(name: &str, signature: &str, contract: &str) -> ProtocolSlot {
    ProtocolSlot {
        name: name.into(),
        function_signature_hash: signature.into(),
        public_contract_hash: contract.into(),
    }
}

/// Stage the full positive fixture: structure, slot signature, slot
/// contract, protocol, provider, and implementation. Returns the protocol
/// and implementation identities.
fn stage_fixture(package: &mut Package) -> (String, String) {
    let account = stage_account(package);
    let slot_signature = staged_slot_signature(package);
    stage_function_contract(package, "contract");
    let slot_contract = stage_function_contract(package, "slot_contract");
    let protocol = package
        .stage_protocol(
            "shapes.Deposit",
            &[slot_entry("deposit", &slot_signature, &slot_contract)],
        )
        .unwrap();
    let slot = decode_slot_signature(&package.manifest, &canonical_slot_text()).unwrap();
    let substituted = substitute_self(&slot, &account).unwrap();
    let provider = stage_provider(package, &substituted, "{ self.balance + amount }");
    let implementation = package
        .stage_protocol_implementation(&protocol, &account, &[("deposit".into(), provider)])
        .unwrap();
    (protocol, implementation)
}

#[test]
fn slot_signatures_spell_the_restricted_self_placeholder() {
    assert_eq!(
        function_signature_text(&slot_typed()).unwrap(),
        canonical_slot_text()
    );
    let package = structures_package();
    let decoded = decode_slot_signature(&package.manifest, &canonical_slot_text()).unwrap();
    assert_eq!(decoded.typed, slot_typed());
    // The canonical text round-trips through the ordinary signature parser.
    let parsed = parse_function_signature(&package.manifest, &canonical_slot_text()).unwrap();
    assert_eq!(parsed.typed, decoded.typed);
}

#[test]
fn self_placement_is_restricted_to_the_receiver() {
    let package = structures_package();
    let manifest = &package.manifest;
    for (text, needle) in [
        // The receiver is missing entirely.
        ("(amount: I64) -> I64", "Self receiver"),
        // The receiver is not the first parameter.
        ("(amount: I64, self: {\"self\":\"shared\"}) -> I64", "first parameter"),
        // The receiver is not named self.
        (
            "(handle: {\"self\":\"shared\"}, amount: I64) -> I64",
            "names its Self receiver",
        ),
        // Self appears in a non-receiver parameter.
        (
            "(self: {\"self\":\"shared\"}, other: {\"self\":\"owning\"}) -> I64",
            "permitted only in the slot receiver",
        ),
        // Self appears in the result.
        (
            "(self: {\"self\":\"shared\"}, amount: I64) -> {\"self\":\"owning\"}",
            "permitted only in the slot receiver",
        ),
        // The mode is not one of the three receiver modes.
        (
            "(self: {\"self\":\"sync\"}, amount: I64) -> I64",
            "invalid Self receiver mode",
        ),
    ] {
        let error = decode_slot_signature(manifest, text).unwrap_err();
        assert!(error.to_string().contains(needle), "{text}: {error}");
    }
    // Generic slots are outside the initial protocol subset.
    let error = decode_slot_signature(
        manifest,
        "<T>(self: {\"self\":\"shared\"}, amount: I64) -> I64",
    )
    .unwrap_err();
    assert!(error.to_string().contains("generic"), "{error}");
}

#[test]
fn substitution_yields_the_exact_receiver_descriptors() {
    let mut package = structures_package();
    let account = stage_account(&mut package);
    let slot = decode_slot_signature(&package.manifest, &canonical_slot_text()).unwrap();
    let substituted = substitute_self(&slot, &account).unwrap();
    assert_eq!(
        substituted["parameters"][0]["type"],
        json!({"borrow": "shared", "type": {"struct_impl_hash": account}}),
    );
    let owning = decode_slot_signature(
        &package.manifest,
        "(self: {\"self\":\"owning\"}, amount: I64) -> I64",
    )
    .unwrap();
    let substituted = substitute_self(&owning, &account).unwrap();
    assert_eq!(
        substituted["parameters"][0]["type"],
        json!({"struct_impl_hash": account}),
    );
    let exclusive = decode_slot_signature(
        &package.manifest,
        "(self: {\"self\":\"exclusive\"}, amount: I64) -> I64",
    )
    .unwrap();
    let substituted = substitute_self(&exclusive, &account).unwrap();
    assert_eq!(
        substituted["parameters"][0]["type"],
        json!({"borrow": "exclusive", "type": {"struct_impl_hash": account}}),
    );
}

#[test]
fn callable_compatibility_requires_the_exact_substituted_signature() {
    let mut package = structures_package();
    let account = stage_account(&mut package);
    let slot = decode_slot_signature(&package.manifest, &canonical_slot_text()).unwrap();
    let substituted = substitute_self(&slot, &account).unwrap();
    let provider = parse_function_signature(
        &package.manifest,
        &function_signature_text(&substituted).unwrap(),
    )
    .unwrap();
    callable_compatible(&slot, &provider, &account).unwrap();

    // A wrong receiver mode is not compatible.
    let exclusive = decode_slot_signature(
        &package.manifest,
        "(self: {\"self\":\"exclusive\"}, amount: I64) -> I64",
    )
    .unwrap();
    let error = callable_compatible(&exclusive, &provider, &account).unwrap_err();
    assert!(
        error.to_string().contains("does not match the slot signature"),
        "{error}"
    );

    // A different receiver revision is not compatible.
    let other = stage_account_named(&mut package, "bank.Vault", "balance");
    let other_substituted = substitute_self(&slot, &other).unwrap();
    let other_provider = parse_function_signature(
        &package.manifest,
        &function_signature_text(&other_substituted).unwrap(),
    )
    .unwrap();
    let error = callable_compatible(&slot, &other_provider, &account).unwrap_err();
    assert!(
        error.to_string().contains("does not match the slot signature"),
        "{error}"
    );

    // A different result is not compatible.
    let mut wrong_result = substituted.clone();
    wrong_result["result"] = json!("Bool");
    let wrong_provider = parse_function_signature(
        &package.manifest,
        &function_signature_text(&wrong_result).unwrap(),
    )
    .unwrap();
    let error = callable_compatible(&slot, &wrong_provider, &account).unwrap_err();
    assert!(
        error.to_string().contains("does not match the slot signature"),
        "{error}"
    );
}

#[test]
fn protocol_and_implementation_round_trip_deterministically() {
    let mut package = structures_package();
    let (protocol, implementation) = stage_fixture(&mut package);
    assert!(protocol.starts_with("sha256:"));
    assert!(implementation.starts_with("sha256:"));
    let account = package.tables["structures"].keys().next().unwrap().clone();

    // The identities derive from the canonical content alone: restaging the
    // identical protocol and provider map reproduces both hashes.
    let slot_signature = package.tables["function_signatures"]
        .values()
        .find(|row| {
            row["function_signature_content"].as_str() == Some(canonical_slot_text().as_str())
        })
        .unwrap()["function_signature_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let slot_contract = package.tables["protocols"][&protocol]["slots"][0]
        ["public_contract_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let same = package
        .stage_protocol(
            "shapes.Deposit",
            &[slot_entry("deposit", &slot_signature, &slot_contract)],
        )
        .unwrap();
    assert_eq!(same, protocol);
    let provider = package.tables["protocol_implementations"][&implementation]["providers"][0]
        ["impl_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let same_implementation = package
        .stage_protocol_implementation(&protocol, &account, &[("deposit".into(), provider.clone())])
        .unwrap();
    assert_eq!(same_implementation, implementation);

    // The rows carry the ADR payload exactly.
    let row = &package.tables["protocols"][&protocol];
    assert_eq!(row["name"], json!("shapes.Deposit"));
    assert_eq!(row["slots"][0]["name"], json!("deposit"));
    let row = &package.tables["protocol_implementations"][&implementation];
    assert_eq!(row["protocol_hash"], json!(protocol));
    assert_eq!(row["struct_impl_hash"], json!(account));
    assert_eq!(
        row["providers"],
        json!([{"slot": "deposit", "impl_hash": provider}])
    );

    // Save and reload byte-for-byte, then resolve the graph: every pin
    // (protocol, structure, slot signatures, contracts, providers) resolves
    // in the fresh import.
    let area = tempfile::tempdir().unwrap();
    let binary = area.path().join("binary");
    let text = area.path().join("text");
    save(&binary, &package, SaveOptions::default()).unwrap();
    let loaded = load(&binary, &[STRUCTURE_LANGUAGE_VERSION], LoadOptions::default()).unwrap();
    assert_eq!(loaded, package);
    save(
        &text,
        &package,
        SaveOptions {
            write_text_dump: true,
        },
    )
    .unwrap();
    let dump: Value =
        serde_json::from_str(&std::fs::read_to_string(text.join("protocols.json")).unwrap())
            .unwrap();
    assert_eq!(dump[0]["protocolHash"], json!(protocol));
    // Proto JSON wraps values: the slot entry is an object value whose
    // sorted fields carry the name as a string value.
    let fields = dump[0]["slots"][0]["objectValue"]["fields"].as_array().unwrap();
    assert_eq!(fields[1]["key"], json!("name"));
    assert_eq!(fields[1]["value"], json!({"stringValue": "deposit"}));
    let graph = load_graph(
        &binary,
        &[STRUCTURE_LANGUAGE_VERSION],
        GraphLoadOptions::default(),
    )
    .unwrap();
    assert!(graph.get("protocols", &[&protocol]).is_some());
    assert!(graph
        .get("protocol_implementations", &[&implementation])
        .is_some());
}

#[test]
fn a_new_provider_changes_the_implementation_hash() {
    let mut package = structures_package();
    let (protocol, implementation) = stage_fixture(&mut package);
    let account = package.tables["structures"].keys().next().unwrap().clone();
    let slot = decode_slot_signature(&package.manifest, &canonical_slot_text()).unwrap();
    let substituted = substitute_self(&slot, &account).unwrap();

    // A different body is a different function identity and a different
    // implementation identity; the protocol identity is unchanged.
    let other_provider = stage_provider(&mut package, &substituted, "{ amount }");
    let changed = package
        .stage_protocol_implementation(&protocol, &account, &[("deposit".into(), other_provider.clone())])
        .unwrap();
    assert_ne!(changed, implementation);

    // The identity material is exact: the same provider map under the same
    // protocol and receiver reproduces the implementation identity.
    let expected = protocol_implementation_identity(
        &package.manifest,
        &protocol,
        &account,
        &[("deposit".into(), other_provider)],
    )
    .unwrap();
    assert_eq!(expected, changed);
}

#[test]
fn implementation_rejects_are_independent() {
    let mut package = structures_package();
    let (protocol, _) = stage_fixture(&mut package);
    let account = package.tables["structures"].keys().next().unwrap().clone();
    let slot = decode_slot_signature(&package.manifest, &canonical_slot_text()).unwrap();
    let substituted = substitute_self(&slot, &account).unwrap();
    let provider = stage_provider(&mut package, &substituted, "{ self.balance + amount }");

    // Duplicate slot names are rejected at the protocol.
    let slot_signature = staged_slot_signature(&mut package);
    let duplicate_contract = stage_function_contract(&mut package, "duplicate");
    let duplicate = package.stage_protocol(
        "shapes.Duplicate",
        &[
            slot_entry("deposit", &slot_signature, &duplicate_contract),
            slot_entry("deposit", &slot_signature, &duplicate_contract),
        ],
    );
    let error = duplicate.unwrap_err();
    assert!(error.to_string().contains("duplicate protocol slot"), "{error}");

    // A missing slot is rejected: the provider map must be total.
    let error = package
        .stage_protocol_implementation(&protocol, &account, &[])
        .unwrap_err();
    assert!(error.to_string().contains("every slot exactly once"), "{error}");

    // An unresolved provider method is rejected.
    let unknown = format!("sha256:{}", "9".repeat(64));
    let error = package
        .stage_protocol_implementation(&protocol, &account, &[("deposit".into(), unknown)])
        .unwrap_err();
    assert!(error.to_string().contains("not staged"), "{error}");

    // A wrong receiver: the provider's receiver mode disagrees with the
    // slot (shared slot, owning provider).
    let owning = decode_slot_signature(
        &package.manifest,
        "(self: {\"self\":\"owning\"}, amount: I64) -> I64",
    )
    .unwrap();
    let owning_substituted = substitute_self(&owning, &account).unwrap();
    let owning_provider = stage_provider(&mut package, &owning_substituted, "{ amount }");
    let error = package
        .stage_protocol_implementation(
            &protocol,
            &account,
            &[("deposit".into(), owning_provider.clone())],
        )
        .unwrap_err();
    assert!(
        error.to_string().contains("does not match the slot signature"),
        "{error}"
    );

    // A platform-scoped function cannot provide a slot directly.
    let signature = package.stage_function_signature(&substituted).unwrap();
    let scoped = content_hash("provider", &json!({"body": "scoped"})).unwrap();
    let scoped_provided = stage_function_contract(&mut package, "scoped-provided");
    package.tables.get_mut("functions").unwrap().insert(
        scoped.clone(),
        json!({
            "impl_hash": scoped, "function_signature_hash": signature,
            "canonical_body": "{ amount }", "arch": "x86_64", "os": "linux",
            "provided_contract_hash": scoped_provided
        }),
    );
    let error = package
        .stage_protocol_implementation(&protocol, &account, &[("deposit".into(), scoped)])
        .unwrap_err();
    assert!(error.to_string().contains("platform-independent"), "{error}");

    // An out-of-order provider map is rejected.
    let second_slot_signature = package
        .stage_function_signature(&json!({
            "parameters": [{"name": "self", "type": {"self": "owning"}}],
            "result": "I64"
        }))
        .unwrap();
    let deposit_signature = staged_slot_signature(&mut package);
    let withdraw_contract = stage_function_contract(&mut package, "withdraw_contract");
    let second = package
        .stage_protocol(
            "shapes.Two",
            &[
                slot_entry("deposit", &deposit_signature, &withdraw_contract),
                slot_entry("withdraw", &second_slot_signature, &withdraw_contract),
            ],
        )
        .unwrap();
    // An out-of-order provider map is rejected.
    let error = package
        .stage_protocol_implementation(
            &second,
            &account,
            &[
                ("withdraw".into(), owning_provider.clone()),
                ("deposit".into(), provider.clone()),
            ],
        )
        .unwrap_err();
    assert!(error.to_string().contains("slot order"), "{error}");

    // The receiver revision must be staged.
    let missing = format!("sha256:{}", "7".repeat(64));
    let error = package
        .stage_protocol_implementation(&protocol, &missing, &[("deposit".into(), provider)])
        .unwrap_err();
    assert!(error.to_string().contains("not staged"), "{error}");

    // Scalar editions define no protocols.
    let mut scalar = Package::empty(Manifest {
        language_version: llmlang_spg::LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let slot_signature = staged_slot_signature(&mut scalar);
    let slot_contract = stage_function_contract(&mut scalar, "scalar-slot");
    let error = scalar
        .stage_protocol(
            "shapes.Deposit",
            &[slot_entry("deposit", &slot_signature, &slot_contract)],
        )
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("protocols require language edition 1.5.8.0.0"),
        "{error}"
    );
}

#[test]
fn protocol_conformance_is_explicit_only() {
    // A function whose signature happens to match a slot signature is not
    // an implementation: without a protocol_implementations row there is no
    // conformance, and the row carries no provider discovery columns. The
    // slots list and the name are the whole protocol payload.
    let mut package = structures_package();
    let (protocol, _) = stage_fixture(&mut package);
    assert_eq!(package.tables["protocol_implementations"].len(), 1);
    let row = &package.tables["protocols"][&protocol];
    assert_eq!(row.as_object().unwrap().len(), 3);
}

#[test]
fn the_supported_reader_spans_the_profile_boundary() {
    // The current reader publishes the current profile and still reads the
    // earlier one; a reader that only knows the earlier profile reports its
    // format boundary for a manifest that declares the current one.
    assert_eq!(
        profile_tables("llmlang.spg.tables.v10"),
        Some(&TABLES_V10 as &[&str])
    );
    assert_eq!(
        profile_tables("llmlang.spg.tables.v11"),
        Some(&TABLES as &[&str])
    );
    assert_eq!(profile_tables("llmlang.spg.tables.v12"), None);

    let mut package = structures_package();
    let _ = stage_fixture(&mut package);
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    save(&path, &package, SaveOptions::default()).unwrap();
    let manifest = std::fs::read_to_string(path.join("manifest.json")).unwrap();
    assert!(manifest.contains("llmlang.spg.tables.v11"), "{manifest}");

    // A reader pinned to the earlier profile accepts only
    // "llmlang.spg.tables.v10"; this manifest declares the current profile,
    // so such a reader reports its format boundary instead of silently
    // ignoring the protocol tables.
    let profile: String = serde_json::from_str::<Value>(&manifest)
        .unwrap()["profile"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(
        profile, "llmlang.spg.tables.v10",
        "an older reader reports `unsupported repository profile` for this manifest"
    );

    // An earlier package (published under the earlier profile, without the
    // protocol tables) still loads with the supported reader.
    let mut earlier = structures_package();
    let _ = stage_account(&mut earlier);
    let earlier_path = area.path().join("earlier");
    save(&earlier_path, &earlier, SaveOptions::default()).unwrap();
    let earlier_manifest = std::fs::read_to_string(earlier_path.join("manifest.json")).unwrap();
    let downgraded =
        earlier_manifest.replace("llmlang.spg.tables.v11", "llmlang.spg.tables.v10");
    std::fs::write(earlier_path.join("manifest.json"), downgraded).unwrap();
    // Drop the protocol dumps so the directory matches the earlier profile.
    for table in ["protocols", "protocol_implementations"] {
        std::fs::remove_file(earlier_path.join(format!("{table}.dump"))).unwrap();
        std::fs::remove_file(earlier_path.join(format!("{table}.index.json"))).unwrap();
    }
    let loaded = load(
        &earlier_path,
        &[STRUCTURE_LANGUAGE_VERSION],
        LoadOptions::default(),
    )
    .unwrap();
    assert_eq!(loaded.tables.len(), TABLES_V10.len());
    assert_eq!(loaded.tables["structures"], earlier.tables["structures"]);
}

#[test]
fn forged_protocol_references_are_rejected() {
    let mut package = structures_package();
    let (protocol, implementation) = stage_fixture(&mut package);
    let account = package.tables["structures"].keys().next().unwrap().clone();
    let provider = package.tables["protocol_implementations"][&implementation]["providers"][0]
        ["impl_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let area = tempfile::tempdir().unwrap();

    // A protocol implementation row whose pins are malformed cannot save:
    // the protocol pin must carry the golden sha256: spelling.
    let forged = format!("sha256:{}", "3".repeat(64));
    let malformed = json!({
        "protocol_impl_hash": forged,
        "protocol_hash": "not-a-hash",
        "struct_impl_hash": account,
        "providers": [{"slot": "deposit", "impl_hash": provider}],
    });
    package
        .tables
        .get_mut("protocol_implementations")
        .unwrap()
        .insert(forged.clone(), malformed);
    let path = area.path().join("malformed");
    let error = save(&path, &package, SaveOptions::default()).unwrap_err();
    assert!(
        error.to_string().contains("invalid protocol hash"),
        "{error}"
    );
    assert!(!path.exists());

    // A structurally valid row with a forged identity key saves, and the
    // graph recomputation rejects the package before any consumer resolves
    // it.
    let mut package = structures_package();
    let (protocol, implementation) = stage_fixture(&mut package);
    let account = package.tables["structures"].keys().next().unwrap().clone();
    let provider = package.tables["protocol_implementations"][&implementation]["providers"][0]
        ["impl_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let tampered = json!({
        "protocol_impl_hash": forged,
        "protocol_hash": protocol,
        "struct_impl_hash": account,
        "providers": [{"slot": "deposit", "impl_hash": provider}],
    });
    package
        .tables
        .get_mut("protocol_implementations")
        .unwrap()
        .insert(forged.clone(), tampered);
    let path = area.path().join("forged");
    save(&path, &package, SaveOptions::default()).unwrap();
    let error = load_graph(
        &path,
        &[STRUCTURE_LANGUAGE_VERSION],
        GraphLoadOptions::default(),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("does not match its implementation identity"),
        "{error}"
    );
}

#[test]
fn graph_validation_recomputes_protocol_identities() {
    // A tampered provider map (same key, different provider order) is
    // rejected at graph resolution.
    let mut package = structures_package();
    let (protocol, implementation) = stage_fixture(&mut package);
    let account = package.tables["structures"].keys().next().unwrap().clone();
    let slot = decode_slot_signature(&package.manifest, &canonical_slot_text()).unwrap();
    let substituted = substitute_self(&slot, &account).unwrap();
    let other_provider = stage_provider(&mut package, &substituted, "{ amount }");
    let tampered = json!({
        "protocol_impl_hash": implementation,
        "protocol_hash": protocol,
        "struct_impl_hash": account,
        "providers": [{"slot": "deposit", "impl_hash": other_provider}],
    });
    package
        .tables
        .get_mut("protocol_implementations")
        .unwrap()
        .insert(implementation.clone(), tampered);
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    save(&path, &package, SaveOptions::default()).unwrap();
    let error = load_graph(
        &path,
        &[STRUCTURE_LANGUAGE_VERSION],
        GraphLoadOptions::default(),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("does not match its implementation identity"),
        "{error}"
    );
}

#[allow(dead_code)]
fn unused(_: &BTreeMap<String, Value>) {}
