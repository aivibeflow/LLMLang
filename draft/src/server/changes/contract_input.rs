//! Only incoming put_contract rule fields are non-nullable. An absent
//! predicate is legal for some kinds. The ordinary canonicalizer decides which.
//! Leave nullable edit preconditions and stored Rule deserialization unchanged.

use super::Rule;
use serde::{de::Error, Deserialize, Deserializer};
use serde_json::Value;

pub(super) fn rules<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<Rule>, D::Error> {
    Vec::<Value>::deserialize(input)?
        .into_iter()
        .map(|rule| {
            let fields = rule
                .as_object()
                .ok_or_else(|| D::Error::custom("expected contract rule object"))?;
            for (name, value) in fields {
                if value.is_null() {
                    return Err(D::Error::custom(format!("null contract rule field {name}")));
                }
            }
            serde_json::from_value(rule).map_err(D::Error::custom)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{canonical_rule, Operation, Result};
    use serde_json::Value;

    fn fields(bytes: &[u8]) -> serde_json::Result<Operation> {
        serde_json::from_value(serde_json::from_slice::<Value>(bytes)?)
    }

    fn decode(bytes: &[u8]) -> Result<Operation> {
        let operation = fields(bytes)?;
        let Operation::PutContract { rules, .. } = &operation else {
            panic!()
        };
        for rule in rules {
            canonical_rule(rule, false)?;
        }
        Ok(operation)
    }

    // unified_target_word_e2e.py, runtime conversion and its error declaration.
    const CHECKED: &str = r#"{"op":"put_contract","id":"checked","rules":[
        {"kind":"error_declaration","error_label":"ArithmeticOverflow"},
        {"kind":"conversion_check","predicate":{"binding":"v1","level":"runtime"}}]}"#;

    #[test]
    fn preserves_named_contract_and_nullable_edit_fields() {
        // unified_stdlib_byte_sequence_e2e.py, operations("append_byte", ...).
        let raw = br#"{"op":"put_contract","id":"append_byte_rule","rules":[
            {"kind":"ensures","predicate":"append_initialized_byte(dst, prefix, byte)"}],
            "previous":null,"expected_hash":null}"#;
        let Operation::PutContract { id, rules, previous, expected_hash, .. } =
            decode(raw).unwrap()
        else {
            panic!()
        };
        assert_eq!(id, "append_byte_rule");
        assert_eq!(
            serde_json::to_value(rules).unwrap(),
            serde_json::from_slice::<Value>(raw).unwrap()["rules"]
        );
        assert_eq!((previous, expected_hash), (None, None));
        decode(CHECKED.as_bytes()).unwrap();
    }

    #[test]
    fn false_is_present_but_omission_and_null_fail_at_distinct_layers() {
        // unified_owned_byte_vec_e2e.py, CLAIM. Decoding never proves a claim.
        let claim = r#"{"op":"put_contract","id":"claim","rules":[
            {"kind":"ensures","predicate":false}]}"#;
        let Operation::PutContract { rules, .. } = decode(claim.as_bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(rules[0].predicate, Some(Value::Bool(false)));
        let missing = claim.replace(r#","predicate":false"#, "");
        fields(missing.as_bytes()).unwrap();
        assert!(decode(missing.as_bytes()).is_err());
        let null = claim.replace("false", "null");
        assert!(fields(null.as_bytes())
            .unwrap_err()
            .to_string()
            .contains("null contract rule field predicate"));
    }

    #[test]
    fn mixed_change_set_keeps_other_nullable_fields() {
        let batch = format!(
            r#"[{{"op":"set_version","version":"1","expected_version":null}},{CHECKED}]"#
        );
        let operations = |raw: &str| {
            let value = serde_json::from_str::<Value>(raw).unwrap();
            serde_json::from_value::<Vec<Operation>>(value)
        };
        assert_eq!(operations(&batch).unwrap().len(), 2);
        let bad = batch.replace(r#""predicate":"#, r#""error_label":null,"predicate":"#);
        assert!(operations(&bad).is_err());
    }

    #[test]
    fn rejects_wrong_or_missing_typed_fields_and_explicit_null() {
        for raw in [
            CHECKED.replace(r#""id":"checked","#, ""),
            CHECKED.replace(r#""kind":"error_declaration","#, ""),
            CHECKED.replace(r#""ArithmeticOverflow""#, "false"),
            CHECKED.replace(r#""ArithmeticOverflow""#, "null"),
            CHECKED.replace(r#""kind":"error_declaration""#, r#""kind":"error_declaration","predicate":null"#),
            CHECKED.replace(r#""kind":"conversion_check""#, r#""kind":"conversion_check","allowed_features":null"#),
            CHECKED.replace(r#""predicate":"#, r#""error_label":null,"predicate":"#),
            CHECKED.replace("put_contract", "put_function"),
            r#"{"op":"put_contract","id":"checked","rules":[[]]}"#.into(),
            r#"{"op":"put_contract","id":"checked","rules":null}"#.into(),
            r#"{"op":"put_contract","id":"checked"}"#.into(),
            format!("{CHECKED} null"),
        ] {
            assert!(fields(raw.as_bytes()).is_err(), "{raw}");
        }
    }

    #[test]
    fn delegates_required_predicates_and_nested_types_to_ordinary_rules() {
        decode(CHECKED.as_bytes()).unwrap();
        for raw in [
            CHECKED.replace(r#","predicate":{"binding":"v1","level":"runtime"}"#, ""),
            CHECKED.replace(r#""binding":"v1","#, ""),
            CHECKED.replace(r#""v1""#, "null"),
            CHECKED.replace(r#""runtime""#, "false"),
            CHECKED.replace(r#","error_label":"ArithmeticOverflow""#, ""),
        ] {
            assert!(decode(raw.as_bytes()).is_err(), "{raw}");
        }
    }
}
