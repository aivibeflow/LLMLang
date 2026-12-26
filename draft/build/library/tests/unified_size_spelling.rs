//! The same edition can host historical and unified packages.
use llmlang_spg::{canonical_ast::parse_unified_body_type_annotation_in as annotation, *};
use serde_json::json;
use sha2::{Digest, Sha256};

fn pin(m: &Manifest, text: &str) -> String {
    hex::encode(Sha256::digest(format!(
        "llmlang-function-signature/v2\0{}\0sha256:{}\0{text}",
        m.language_version, m.language_component_registry_digest
    )))
}

#[test]
fn restamp_only_types_and_recheck_raw_rows() {
    let m = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let table = "function_signatures";
    for (old, new) in [
        (
            "(Usize: Usize, keep_Usize: Option<Usize>) -> Option<Usize>",
            "(Usize: USize, keep_Usize: Option<USize>) -> Option<USize>",
        ),
        (
            "(x: Sequence<Usize>) -> Option<Usize>",
            "(x: Sequence<USize>) -> Option<USize>",
        ),
        (
            "(Usize: Usize, dst: WriteBuffer<Usize>) -> I64",
            "(Usize: USize, dst: WriteBuffer<Usize>) -> I64",
        ),
        (
            r#"(x: {"result":["Usize","Option<Usize>"]}) -> Usize"#,
            r#"(x: {"result":["USize","Option<USize>"]}) -> USize"#,
        ),
    ] {
        let mut history = Package::empty(m.clone());
        let mut active = Package::empty(m.clone()).as_unified_profile().unwrap();
        let original = parse_function_signature(&m, old).unwrap();
        let before = history.stage_function_signature(&original.typed).unwrap();
        assert_eq!(before, pin(&m, old));
        let row = &history.tables[table][&before];
        let archived = record_proto_json(&m, table, &before, row).unwrap();
        assert!(unified_record_proto_json(&m, table, &before, row).is_err());
        assert!(active.stage_function_signature(&original.typed).is_err());
        assert!(active.tables[table].is_empty());
        let current = original.restamp_historical_size_types().unwrap();
        assert_eq!(function_signature_text(&current.typed).unwrap(), new);
        let after = active.stage_function_signature(&current.typed).unwrap();
        assert_eq!(after, pin(&m, new));
        let changed = &active.tables[table][&after];
        assert!(unified_record_proto_json(&m, table, &before, changed).is_err());
        unified_record_proto_json(&m, table, &after, changed).unwrap();
        assert_eq!(
            record_proto_json(&m, table, &before, row).unwrap(),
            archived
        );
    }
}

#[test]
fn source_round_trips_without_changing_v1_wire() {
    for source in [
        "USize",
        "Option<USize>",
        "Sequence<USize>",
        "[USize; 3]",
        "Result<USize, U8>",
        "Iterator<Exclusive<USize>>",
        "Callable<USize, Option<USize>>",
        "Option<Result<USize, U8>>",
        "U64",
        "IWord",
        "UWord",
    ] {
        let ty = annotation(source, &[]).unwrap_or_else(|e| panic!("{source}: {e}"));
        assert_eq!(ty.unified_annotation().unwrap(), source);
        if source.contains("USize") {
            let wire = if source == "USize" {
                "usize".into()
            } else {
                source.replace("USize", "Usize")
            };
            assert_eq!(serde_json::to_value(&ty).unwrap(), json!(wire));
            for invalid in ["Usize", "usize", "ISize", "Isize", "isize", "USIZE"] {
                assert!(annotation(&source.replace("USize", invalid), &[]).is_err());
            }
        }
    }
}

#[test]
fn type_variable_and_role_names_are_not_type_leaves() {
    let mut signature = FunctionSignature {
        typed: json!({
            "parameters": [{"name":"Usize","type":{"managed_region":{
                "mode":"shared",
                "domain_contract_hash":"a".repeat(64),
                "record":{"struct_impl_hash":"b".repeat(64)},
                "role_mapping":{"item":"Usize"}
            }}}],
            "result":"Option<Usize>"
        }),
    };
    let mut expected = signature.typed.clone();
    expected["result"] = json!("Option<USize>");
    assert_eq!(
        signature
            .clone()
            .restamp_historical_size_types()
            .unwrap()
            .typed,
        expected
    );
    signature.typed = expected;
    signature.check_unified_size_types().unwrap();
    for name in ["USize", "ISize", "Usize"] {
        signature.typed["type_parameters"] = json!([name]);
        assert!(signature.check_unified_size_types().is_err());
    }
}
