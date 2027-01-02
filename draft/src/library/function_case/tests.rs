use super::*;
use crate::record::{TableRecord, WireProfile};
use crate::{language_component_registry_digest, Graph, Package};

fn rule(predicate: Value) -> (String, Value) {
    let mut row = json!({"kind":"function_case","predicate":predicate});
    let hash = content_hash("llmlang-server-rule-v1", &row).unwrap();
    let contract = "ab".repeat(32);
    row["contract_hash"] = json!(contract);
    row["rule_hash"] = json!(hash);
    (format!("{contract}:{hash}"), row)
}

fn package() -> Package {
    Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap()
}

#[test]
fn round_trip_preserves_scalar_types_limits_and_outcome_tags() {
    let mut package = package();
    let contract = "ab".repeat(32);
    package.tables.get_mut("contracts").unwrap().insert(
        contract.clone(),
        json!({
            "contract_hash":contract,"contract_kind":"function","user_request_texts":[],"review_records":[],
        }),
    );
    let table = package.tables.get_mut("contract_rules").unwrap();
    let (key, row) = rule(json!({"args":[i64::MIN, u64::MAX, false, 0],"expect":{"ok":true}}));
    let typed = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).unwrap();
    assert_eq!(
        typed.proto_json()["predicate"],
        json!({"functionCase":{
            "args":[{"negative":"-9223372036854775808"},{"nonnegative":"18446744073709551615"},
                    {"boolean":false},{"nonnegative":"0"}],"ok":{"boolean":true}
        }})
    );
    let bytes = typed.encode_to_vec();
    for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17] {
        assert!(TableRecord::parse_for(profile, "contract_rules", &bytes).is_err());
        assert!(TableRecord::new_for(profile, "contract_rules", &key, &row).is_err());
    }
    let mut wrong = package.manifest.clone();
    wrong.language_version = crate::SIMD_LANGUAGE_VERSION.into();
    assert!(crate::unified_record_proto_json(&wrong, "contract_rules", &key, &row).is_err());
    table.insert(key, row);
    let (key, row) = rule(json!({"args":[0,0,true,1],"expect":{"error":"Overflow"}}));
    table.insert(key, row);
    let (key, row) = rule(json!({
        "args":[{"record":{"struct_impl_hash":1,"constant_hash":true,"type_hash":{"none":true}}},0,true,1],
        "expect":{"ok":{"record":{"package_call":10,"callee_impl_hash":0}}}
    }));
    table.insert(key, row);
    let mut declaration = json!({"kind":"error_declaration","error_label":"Overflow"});
    let hash = content_hash("llmlang-server-rule-v1", &declaration).unwrap();
    declaration["contract_hash"] = json!(contract);
    declaration["rule_hash"] = json!(hash);
    table.insert(format!("{contract}:{hash}"), declaration);
    Graph::from_package(&package).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cases");
    crate::save(
        &path,
        &package,
        crate::SaveOptions {
            write_text_dump: true,
        },
    )
    .unwrap();
    let loaded = crate::load(&path, crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default()).unwrap();
    assert_eq!(loaded, package);
    Graph::from_package(&loaded).unwrap();
}

#[test]
fn tagged_literals_round_trip_with_distinct_tuple_and_outcome_identities() {
    let inputs = json!([{"some":false},{"none":true},{"ok":i64::MIN},{"err":u64::MAX}]);
    let (key, row) = rule(json!({"args":inputs,"expect":{"ok":{"err":0}}}));
    let record = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).unwrap();
    assert_eq!(
        record.proto_json()["predicate"],
        json!({"functionCase":{
            "args":[{"some":{"boolean":false}},{"none":true},
                    {"ok":{"negative":"-9223372036854775808"}},
                    {"err":{"nonnegative":"18446744073709551615"}}],
            "ok":{"err":{"nonnegative":"0"}}
        }})
    );
    let bytes = record.encode_to_vec();
    let (decoded, parsed_key, parsed_row) =
        TableRecord::parse_for(WireProfile::Unified, "contract_rules", &bytes).unwrap();
    assert_eq!(parsed_key, key);
    assert_eq!(parsed_row, row);
    assert_eq!(decoded.encode_to_vec(), bytes);
    validate_function_cases(&[&row]).unwrap();
    let (other_key, other) = rule(json!({"args":inputs,"expect":{"ok":{"ok":0}}}));
    assert_ne!(key, other_key);
    assert!(validate_function_cases(&[&row, &other]).is_err());

    let literals = [
        json!(true),
        json!({"some":true}),
        json!({"none":true}),
        json!({"ok":true}),
        json!({"err":true}),
    ];
    let rules = literals.map(|literal| {
        let predicate = json!({"args":[literal],"expect":{"ok":literal}});
        assert_eq!(
            FunctionCase::from_predicate(&predicate)
                .unwrap()
                .predicate()
                .unwrap(),
            predicate
        );
        rule(predicate).1
    });
    validate_function_cases(&rules.iter().collect::<Vec<_>>()).unwrap();
}

#[test]
fn tagged_literals_require_exactly_one_tag_and_valid_leaves() {
    for invalid in [
        json!({}),
        json!({"Some":1}),
        json!({"none":false}),
        json!({"none":1}),
        json!({"some":null}),
        json!({"ok":1.0}),
        json!({"err":"E"}),
        json!({"error":"E"}),
        json!({"some":1,"none":true}),
        json!({"ok":0,"err":false}),
        json!({"none":true,"extra":0}),
        json!({"some":{"none":false}}),
        json!({"ok":{"some":1.0}}),
        json!({"err":{"ok":true,"err":false}}),
    ] {
        for predicate in [
            json!({"args":[invalid],"expect":{"ok":false}}),
            json!({"args":[],"expect":{"ok":invalid}}),
        ] {
            assert!(validate_function_case(&predicate).is_err(), "{predicate}");
        }
    }
}

#[test]
fn record_case_preserves_paths_empty_records_and_exact_leaf_values() {
    let literal = json!({"record":{
        "right.x":u64::MAX,"left.x":i64::MIN,"a[2]":false,"a[10]":true,"_grid[1][0].n":0
    }});
    let (key, row) = rule(json!({"args":[literal,{"record":{}}],"expect":{"ok":literal}}));
    let record = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).unwrap();
    let proto = record.proto_json();
    let case = &proto["predicate"]["functionCase"];
    assert_eq!(case["args"][0], case["ok"]);
    assert_eq!(case["args"][1], json!({"record":{}}));
    assert_eq!(
        case["ok"]["record"]["fields"],
        json!([
            {"path":"_grid[1][0].n","value":{"nonnegative":"0"}},
            {"path":"a[10]","value":{"boolean":true}},
            {"path":"a[2]","value":{"boolean":false}},
            {"path":"left.x","value":{"negative":"-9223372036854775808"}},
            {"path":"right.x","value":{"nonnegative":"18446744073709551615"}}
        ])
    );
    let bytes = record.encode_to_vec();
    let (decoded, parsed_key, parsed_row) =
        TableRecord::parse_for(WireProfile::Unified, "contract_rules", &bytes).unwrap();
    assert_eq!(parsed_key, key);
    assert_eq!(parsed_row, row);
    assert_eq!(decoded.encode_to_vec(), bytes);
    let reordered = json!({"record":{
        "left.x":i64::MIN,"a[10]":true,"_grid[1][0].n":0,"right.x":u64::MAX,"a[2]":false
    }});
    let (_, duplicate) = rule(json!({"args":[reordered,{"record":{}}],"expect":{"ok":false}}));
    assert!(validate_function_cases(&[&row, &duplicate]).is_err());
    let path = format!("{}_x", "nested.".repeat(25));
    validate_function_case(&json!({"args":[],"expect":{"ok":{"record":{(path):1}}}})).unwrap();
}

#[test]
fn record_case_requires_flat_canonical_paths_and_valid_leaves() {
    for path in [
        "", ".x", "left.", "left..x", "left.0", "1x", "x-y", "x y", "x[01]", "x[]", "x[0]y", "[0]",
        "x[-1]", "x[+1]", "x[1.0]", "x[ 0]", "x.[0]", "x[0", "x]",
    ] {
        assert!(
            CaseLiteral::from_literal(&json!({"record":{(path):0}})).is_err(),
            "{path}"
        );
    }
    for bad in [
        json!({"record":[]}),
        json!({"record":null}),
        json!({"record":{"left":{"x":1}}}),
        json!({"record":{"a":[0]}}),
        json!({"record":{"a":1.0}}),
        json!({"record":{"x":"1"}}),
        json!({"record":{"a":0,"a.x":1}}),
        json!({"record":{"a":0,"a0":1,"a[0]":2}}),
        json!({"record":{"x":{"some":1.0}}}),
        json!({"record":{"x":{"record":{"y":1}}}}),
        json!({"some":{"record":{"x":{"none":false}}}}),
    ] {
        assert!(
            validate_function_case(&json!({"args":[bad],"expect":{"ok":0}})).is_err(),
            "{bad}"
        );
        assert!(
            validate_function_case(&json!({"args":[],"expect":{"ok":bad}})).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn record_wire_rejects_duplicate_unordered_and_invalid_fields() {
    use prost::Message;
    let record = CaseRecord::parse(&json!({"x":1,"y":2}), MAX_FUNCTION_CASE_DEPTH).unwrap();
    for mutation in 0..6 {
        let mut candidate = record.clone();
        let fields = &mut candidate.fields;
        match mutation {
            0 => fields.swap(0, 1),
            1 => fields[1].path = "x".into(),
            2 => fields[1].path = "x.y".into(),
            3 => fields[1].value = None,
            4 => fields[1].value = Some(CaseLiteral::from_literal(&json!({"record":{}})).unwrap()),
            _ => {
                fields[1].value = Some(CaseLiteral {
                    value: Some(Tag::Negative(0)),
                })
            }
        }
        let raw = CaseLiteral {
            value: Some(Tag::Record(candidate)),
        }
        .encode_to_vec();
        let decoded = CaseLiteral::decode(raw.as_slice()).unwrap();
        assert!(decoded.literal().is_err());
        assert!(decoded.proto_json().is_none());
    }
}

#[test]
fn records_and_sum_payloads_round_trip_without_changing_field_paths() {
    let argument = json!({"record":{
        "left.x":{"some":{"record":{"cells[0]":{"err":i64::MIN}}}},
        "right.x":{"none":true}
    }});
    let result = json!({"ok":{"record":{"x":{"some":u64::MAX},"y":{"err":{"record":{}}}}}});
    let (key, row) = rule(json!({"args":[argument],"expect":{"ok":result}}));
    let record = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).unwrap();
    let case = &record.proto_json()["predicate"]["functionCase"];
    assert_eq!(
        case["args"][0]["record"]["fields"],
        json!([
            {"path":"left.x","value":{"some":{"record":{"fields":[
                {"path":"cells[0]","value":{"err":{"negative":"-9223372036854775808"}}}
            ]}}}},
            {"path":"right.x","value":{"none":true}}
        ])
    );
    assert_eq!(
        case["ok"]["ok"]["record"]["fields"],
        json!([
            {"path":"x","value":{"some":{"nonnegative":"18446744073709551615"}}},
            {"path":"y","value":{"err":{"record":{}}}}
        ])
    );
    let bytes = record.encode_to_vec();
    let (decoded, parsed_key, parsed_row) =
        TableRecord::parse_for(WireProfile::Unified, "contract_rules", &bytes).unwrap();
    assert_eq!(parsed_row, row);
    assert_eq!(parsed_key, key);
    assert_eq!(decoded.encode_to_vec(), bytes);
}

#[test]
fn only_sum_constructors_spend_depth_along_each_record_path() {
    use prost::Message;
    // Finish eight alternating records and sums with a record whose leaves
    // are scalars. A sibling field has an independent budget.
    let path = "inner.".repeat(17) + "x";
    let value = (0..MAX_FUNCTION_CASE_DEPTH).fold(json!({"record":{"last":true}}), |item, i| {
        let tag = ["ok", "some", "err"][i % 3];
        json!({"record":{(path.clone()):{(tag):item},"sibling":{"none":true}}})
    });
    let predicate = json!({"args":[value],"expect":{"ok":value}});
    let wire = FunctionCase::from_predicate(&predicate).unwrap();
    let decoded = FunctionCase::decode(wire.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded.predicate().unwrap(), predicate);
    let excessive = json!({"some":value});
    for invalid in [
        json!({"args":[excessive],"expect":{"ok":false}}),
        json!({"args":[],"expect":{"ok":excessive}}),
    ] {
        assert!(validate_function_case(&invalid).is_err());
    }
    let too_deep = CaseLiteral {
        value: Some(Tag::Some(Box::new(decoded.args[0].clone()))),
    };
    let decoded = CaseLiteral::decode(too_deep.encode_to_vec().as_slice()).unwrap();
    assert!(decoded.literal().is_err());
    assert!(decoded.proto_json().is_none());
}

#[test]
fn existing_scalar_and_one_level_case_bytes_are_unchanged() {
    use prost::Message;
    // The original length-delimited CaseScalar used the same leaf tags.
    let bytes = [
        0x0a, 2, 0x08, 0, // false
        0x0a, 4, 0x22, 2, 0x10, 1, // some(-1)
        0x0a, 2, 0x28, 1, // none
        0x0a, 4, 0x32, 2, 0x18, 0, // ok(0)
        0x0a, 4, 0x3a, 2, 0x08, 1, // err(true)
        0x12, 4, 0x3a, 2, 0x18, 7, // expect.ok = err(7)
    ];
    let predicate = json!({"args":[false,{"some":-1},{"none":true},{"ok":0},{"err":true}],
                           "expect":{"ok":{"err":7}}});
    assert_eq!(
        FunctionCase::decode(bytes.as_slice())
            .unwrap()
            .predicate()
            .unwrap(),
        predicate
    );
    assert_eq!(
        FunctionCase::from_predicate(&predicate)
            .unwrap()
            .encode_to_vec(),
        bytes
    );
}

#[test]
fn nested_wire_cannot_reinterpret_or_shadow_a_scalar_payload() {
    let (key, row) = rule(json!({"args":[{"some":0}],"expect":{"ok":false}}));
    let record = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).unwrap();
    let bytes = record.encode_to_vec();
    // Predicate -> function_case -> args[0] -> some -> nonnegative(0), expect.ok(false).
    let prefix = bytes.strip_suffix(&[
        0x32, 12, 0x52, 10, 0x0a, 4, 0x22, 2, 0x18, 0, 0x12, 2, 0x08, 0,
    ]).unwrap();
    for payload in [
        &[0x10, 0][..],             // negative zero
        &[0x28, 1][..],             // valid nested none, wrong rule identity
        &[0x28, 1, 0x18, 0][..],    // last oneof arm would hide the first
        &[0x18, 0x80, 0][..],       // overlong zero
    ] {
        let n = payload.len() as u8;
        let mut altered = prefix.to_vec();
        altered.extend([0x32, 10 + n, 0x52, 8 + n, 0x0a, 2 + n, 0x22, n]);
        altered.extend_from_slice(payload);
        altered.extend([0x12, 2, 0x08, 0]);
        assert!(TableRecord::parse_for(WireProfile::Unified, "contract_rules", &altered).is_err());
    }
}

#[test]
fn nested_case_literals_bound_both_authoring_and_wire_depth() {
    use prost::Message;
    assert_eq!(MAX_FUNCTION_CASE_DEPTH, 8);
    // Count a terminating none, but do not charge the outer expect.ok.
    for (leaf, depth) in [(json!(u64::MAX), 8), (json!({"none":true}), 7)] {
        let literal = (0..depth).fold(leaf, |value, i| match i % 3 {
            0 => json!({"some":value}),
            1 => json!({"err":value}),
            _ => json!({"ok":value}),
        });
        let (key, row) = rule(json!({"args":[literal],"expect":{"ok":literal}}));
        let record =
            TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).unwrap();
        let (_, parsed_key, parsed_row) = TableRecord::parse_for(
            WireProfile::Unified,
            "contract_rules",
            &record.encode_to_vec(),
        )
        .unwrap();
        assert_eq!(parsed_key, key);
        assert_eq!(parsed_row, row);
        let wire = FunctionCase::from_predicate(&row["predicate"]).unwrap();
        let proto = wire.proto_json().unwrap();
        assert_eq!(proto["args"][0], proto["ok"]);
        assert!(proto["ok"].is_object());
        let deep = json!({"err":literal});
        for predicate in [
            json!({"args":[deep],"expect":{"ok":0}}),
            json!({"args":[],"expect":{"ok":deep}}),
        ] {
            assert!(validate_function_case(&predicate).is_err());
        }
        let too_deep = CaseLiteral {
            value: Some(Tag::Err(Box::new(wire.args[0].clone()))),
        };
        let invalid = CaseLiteral::decode(too_deep.encode_to_vec().as_slice()).unwrap();
        assert!(invalid.literal().is_err());
        assert!(invalid.proto_json().is_none());
    }
}

#[test]
fn closed_predicate_and_membership() {
    for bad in [
        json!({"args":[1.0],"expect":{"ok":1}}),
        json!({"args":[],"expect":{"ok":"1"}}),
        json!({"args":[null],"expect":{"ok":0}}),
        json!({"args":[],"expect":{"error":""}}),
        json!({"args":[],"expect":{"error":"E","ok":0}}),
        json!({"args":[],"expect":{"ok":1},"extra":0}),
        json!({"args":[],"expect":{}}),
        json!({"expect":{"ok":0}}),
    ] {
        assert!(validate_function_case(&bad).is_err(), "{bad}");
    }
    let (key, row) = rule(json!({"args":[],"expect":{"ok":0}}));
    for (field, value) in [
        ("kind", json!("ensures")),
        ("error_label", json!(null)),
        ("check_boundary", json!("entry")),
        ("predicate", json!({"args":[],"expect":{"ok":false}})),
    ] {
        let mut invalid = row.clone();
        invalid[field] = value;
        assert!(TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &invalid).is_err());
    }
    let (_, other) = rule(json!({"args":[],"expect":{"ok":1}}));
    assert!(validate_function_cases(&[&row, &other]).is_err());
    let (_, error) = rule(json!({"args":[0],"expect":{"error":"E"}}));
    assert!(validate_function_cases(&[&row, &error]).is_err());
    let declaration = json!({"kind":"error_declaration","error_label":"E"});
    validate_function_cases(&[&row, &error, &declaration]).unwrap();
}

#[test]
fn wire_rejects_missing_mixed_and_noncanonical_literals() {
    let (key, row) = rule(json!({"args":[0],"expect":{"ok":false}}));
    let record = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).unwrap();
    let mut mixed = record.encode_to_vec();
    // An extra predicate field may be merged by Protobuf. Canonical re-encoding rejects it.
    mixed.extend_from_slice(&[0x32, 0x02, 0x08, 0x01]);
    assert!(TableRecord::parse_for(WireProfile::Unified, "contract_rules", &mixed).is_err());
    for value in [
        None,
        Some(Tag::Negative(0)),
        Some(Tag::Negative(1)),
        Some(Tag::None(false)),
        Some(Tag::Some(Box::new(CaseLiteral { value: None }))),
        Some(Tag::Ok(Box::new(CaseLiteral {
            value: Some(Tag::Negative(0)),
        }))),
        Some(Tag::Err(Box::new(CaseLiteral {
            value: Some(Tag::Negative(1)),
        }))),
    ] {
        let mut bad = FunctionCase::from_predicate(&row["predicate"]).unwrap();
        bad.args[0].value = value;
        assert!(bad.predicate().is_err());
        assert!(bad.proto_json().is_none());
    }
}

#[test]
fn only_the_three_function_case_obligation_shapes_are_admitted() {
    let key = "aa".repeat(32);
    for mask in 0u8..16 {
        let mut row = json!({"obligation_hash":key,"kind":"function_case","caller_impl_hash":"bb".repeat(32),
            "verification_context_hash":"cc".repeat(32)});
        for (i, field) in [
            "callee_impl_hash",
            "caller_required_contract_hash",
            "public_contract_hash",
            "struct_impl_hash",
        ]
        .iter()
        .enumerate()
        {
            if mask & (1 << i) != 0 {
                row[*field] = json!("dd".repeat(32));
            }
        }
        let result = TableRecord::new_for(WireProfile::Unified, "verification_obligations", &key, &row);
        assert_eq!(result.is_ok(), matches!(mask, 0 | 3 | 4), "{row}");
        if let Ok(record) = result {
            let raw = record.encode_to_vec();
            assert_eq!(
                TableRecord::parse_for(WireProfile::Unified, "verification_obligations", &raw)
                    .unwrap()
                    .2,
                row
            );
            assert!(TableRecord::parse_for(WireProfile::V15, "verification_obligations", &raw).is_err());
        }
    }
}

#[test]
fn history_cannot_supply_its_own_call_edge() {
    use crate::semantic_identity::SemanticFunction;

    let mut package = package();
    let contract = "ab".repeat(32);
    package.tables.get_mut("contracts").unwrap().insert(
        contract.clone(),
        json!({
            "contract_hash":contract, "contract_kind":"function", "user_request_texts":[], "review_records":[],
        }),
    );
    let (key, row) = rule(json!({"args":[], "expect":{"ok":8}}));
    package.tables.get_mut("contract_rules").unwrap().insert(key, row);
    let signature = package
        .stage_function_signature(&json!({"parameters":[],"result":"I64"}))
        .unwrap();
    let function = |value: Value| {
        let body = json!({"encoding_version":1, "body":{"parameters":[], "result":"i64",
            "statements":[{"kind":"return","value":value}]}});
        SemanticFunction::new(&signature, body, &contract, "", "").unwrap()
    };
    let provider = function(json!({"kind":"i64","value":8}));
    let caller = function(json!({"kind":"direct_call", "arguments":[],
        "reference":{"impl_hash":provider.impl_hash,"required_contract_hash":contract},
        "signature":{"parameters":[],"result":"i64"}}));
    for subject in [&caller, &provider] {
        package
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(subject.impl_hash.clone(), subject.to_row().unwrap());
    }

    let id = "11".repeat(32);
    let mut history = json!({"obligation_hash":id,"kind":"function_case",
        "caller_impl_hash":provider.impl_hash, "verification_context_hash":"22".repeat(32)});
    package
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .insert(id.clone(), history.clone());
    Graph::from_package(&package).unwrap();
    history["caller_impl_hash"] = json!(caller.impl_hash);
    history["callee_impl_hash"] = json!(provider.impl_hash);
    history["caller_required_contract_hash"] = json!(contract);
    package
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .insert(id.clone(), history.clone());
    Graph::from_package(&package).unwrap();

    // A forged compatibility record must not be accepted as a body pin.
    history["callee_impl_hash"] = json!(caller.impl_hash);
    let rows = package.tables.get_mut("verification_obligations").unwrap();
    rows.insert(id, history.clone());
    history["kind"] = json!("call_compatibility");
    history["obligation_hash"] = json!("33".repeat(32));
    rows.insert("33".repeat(32), history);
    let error = Graph::from_package(&package).unwrap_err();
    assert!(error.to_string().contains("pinned call"), "{error}");
}
