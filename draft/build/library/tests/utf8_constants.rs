use llmlang_spg::{
    constant::{row, validate_row, Declaration},
    language_component_registry_digest, save, Manifest, Package, SaveOptions,
    CALLABLE_EFFECTS_LANGUAGE_VERSION, EXACT_LAYOUTS_LANGUAGE_VERSION, SIMD_LANGUAGE_VERSION,
};
use serde_json::{json, Value};

const NAME: &str = "example.Message";

fn literal(kind: &str, value: Value) -> Declaration {
    Declaration::Literal {
        kind: kind.into(),
        value,
    }
}

fn identity(row: &Value) -> &str {
    row["constant_hash"].as_str().unwrap()
}

#[test]
fn logical_utf8_round_trips_exact_scalar_values() {
    for (text, expected) in [
        ("", "947571c96e15938d83de43a008e7274dd34b3fdcb3cd55a348adc2d5a8b2b5aa"),
        ("ascii", "5b011caf38cfd63ef58f92c7d27cff8cff05b79950b74fb66093ac57c052c3af"),
        ("é\u{10000}\0", "d912f6c203c9f2f96fcfd2fbb7846288126f97b98da96e183155a7849db8fb40"),
    ] {
        let original = row(NAME, &literal("Utf8", json!(text))).unwrap();
        let encoded = serde_json::to_vec(&original).unwrap();
        let decoded: Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, original);
        assert_eq!(decoded["canonical_declaration"], json!({
            "kind": "literal", "type": "Utf8", "value": text,
        }));
        assert_eq!(identity(&decoded), expected);
        validate_row(expected, NAME, &decoded["canonical_declaration"]).unwrap();
    }

    let composed = row(NAME, &literal("Utf8", json!("é"))).unwrap();
    let escaped: Declaration = serde_json::from_str(
        r#"{"type":"Utf8","value":"\u00e9","kind":"literal"}"#,
    ).unwrap();
    assert_eq!(row(NAME, &escaped).unwrap(), composed);

    let decomposed = row(NAME, &literal("Utf8", json!("e\u{0301}"))).unwrap();
    assert_ne!(identity(&decomposed), identity(&composed));
    assert!(validate_row(identity(&composed), NAME, &decomposed["canonical_declaration"]).is_err());
    let renamed = row("example.Other", &escaped).unwrap();
    assert_ne!(identity(&renamed), identity(&composed));

    let old = row("example.Counter", &literal("U8", json!("0"))).unwrap();
    assert_eq!(
        identity(&old),
        "71a993cc927a4958f92ef0a903e373e77fb5da7d264cc864866346403e8d8bf4",
    );
}

#[test]
fn utf8_is_only_allowed_in_a_named_utf8_literal_value() {
    for input in [
        br#"{"kind":"literal","type":"Utf8","value":"\ud800"}"#.as_slice(),
        br#"{"kind":"literal","type":"Utf8","value":"\udfff"}"#.as_slice(),
        b"{\"kind\":\"literal\",\"type\":\"Utf8\",\"value\":\"\xff\"}".as_slice(),
    ] {
        assert!(serde_json::from_slice::<Declaration>(input).is_err());
    }

    for name in ["", "Message", "example.Méssage", "example.T\tab", "example.T\r"] {
        assert!(row(name, &literal("Utf8", json!("text"))).is_err(), "{name:?}");
    }
    for value in [json!(null), json!(42), json!(true), json!(["text"])] {
        assert!(row(NAME, &literal("Utf8", value)).is_err());
    }
    assert!(row(NAME, &literal("U8", json!("１"))).is_err());
    assert!(row(NAME, &literal("Utƒ8", json!("text"))).is_err());
    assert!(serde_json::from_value::<Declaration>(json!({
        "kind": "literal", "type": "Utf8", "value": "text", "extra": "é",
    })).is_err());

    for (name, payload) in [("Present", "Utf8"), ("Présent", "U8")] {
        let declaration = serde_json::from_value(json!({
            "kind": "enum", "copy_policy": "copyable",
            "variants": [{"name": name, "payload": [payload]}],
        })).unwrap();
        assert!(row(NAME, &declaration).is_err());
    }
}

#[test]
fn current_packages_reject_utf8_at_staging_and_storage() {
    let area = tempfile::tempdir().unwrap();
    let declaration = literal("Utf8", json!("é\0"));
    let logical = row(NAME, &declaration).unwrap();
    for version in [SIMD_LANGUAGE_VERSION, CALLABLE_EFFECTS_LANGUAGE_VERSION, EXACT_LAYOUTS_LANGUAGE_VERSION] {
        let mut package = Package::empty(Manifest {
            language_version: version.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        });
        assert!(package.stage_constant(NAME, &declaration).is_err());
        assert!(package.tables["constants"].is_empty());

        package.tables.get_mut("constants").unwrap().insert(identity(&logical).into(), logical.clone());
        let destination = area.path().join(version);
        assert!(save(&destination, &package, SaveOptions::default()).is_err());
        assert!(!destination.exists());
    }
}
