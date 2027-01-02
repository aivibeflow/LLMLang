//! Isolated CONTRACT_RULES transport for already normalized function syntax.
//! No edition selection, expression parsing, signature resolution or admission.
use super::*;
use wire::ContractRuleRecord;

/// A standalone structural record. Callers supply canonical expressions from
/// the relevant frontend. Their text (including operand and binder order) is
/// opaque here. This record cannot select a package profile or grant evidence.
pub struct StagedFunctionRule(ContractRuleRecord);

impl StagedFunctionRule {
    /// Build a record from the enclosing contract hash and logical rule content.
    /// Only the effect clause set is unordered. Ordinary rules retain the
    /// exact unified table encoding and hash.
    pub fn new(contract_hash: &str, rule: &Value) -> Result<Self> {
        crate::check_hash(contract_hash)?;
        let fields = object(Some(rule), &["kind", "predicate", "error_label"])?;
        let kind = fields.get("kind").and_then(Value::as_str);
        if kind == Some("outcome_effect") {
            let predicate = encode(rule)?;
            let canonical = logical_effect(&predicate)?;
            return Ok(Self(ContractRuleRecord {
                contract_hash: Some(contract_hash.into()),
                rule_hash: Some(content_hash("llmlang-server-rule-v1", &canonical)?),
                kind: Some("outcome_effect".into()),
                predicate: Some(predicate),
                ..Default::default()
            }));
        }
        let label = fields.get("error_label");
        let predicate = fields.get("predicate");
        let has_label = label
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty());
        let expression = matches!(predicate, Some(Value::Bool(_)))
            || predicate
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty());
        match kind {
            Some("requires" | "ensures") if label.is_none() && expression => {}
            Some("error_guard") if has_label && expression => {}
            Some("error_declaration") if has_label && predicate.is_none() => {}
            _ => return Err(invalid("unsupported staged function rule")),
        }
        let hash = content_hash("llmlang-server-rule-v1", rule)?;
        let mut row = rule.clone();
        row["rule_hash"] = json!(hash);
        row["contract_hash"] = json!(contract_hash);
        let key = format!("{contract_hash}:{hash}");
        let TableRecord::ContractRule(record) =
            TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row)?
        else {
            unreachable!()
        };
        Ok(Self(record))
    }

    /// Canonical Protobuf bytes, without a package or dump header.
    pub fn encode(&self) -> Vec<u8> {
        self.0.encode_to_vec()
    }

    /// Read under an independently supplied parent. Re-encoding checks
    /// discriminants, rule identity, clause order, presence and unknown fields.
    pub fn decode(contract_hash: &str, raw: &[u8]) -> Result<Self> {
        let stored = Self(ContractRuleRecord::decode(raw).map_err(crate::Error::Protobuf)?);
        let canonical = Self::new(contract_hash, &stored.rule()?)?;
        if canonical.encode() != raw {
            return Err(invalid("noncanonical or mismatched staged function rule"));
        }
        Ok(canonical)
    }

    /// Logical rule content without the enclosing identity columns.
    pub fn rule(&self) -> Result<Value> {
        let mut rule = json!({"kind": self.0.kind});
        if let Some(label) = &self.0.error_label {
            rule["error_label"] = json!(label);
        }
        if let Some(predicate) = &self.0.predicate {
            if matches!(predicate.kind, Some(Kind::OutcomeEffect(_))) {
                let effect = logical_effect(predicate)?;
                rule["predicate"] = effect["predicate"].clone();
            } else {
                rule["predicate"] = predicate
                    .logical()?
                    .ok_or_else(|| invalid("missing predicate"))?;
            }
        }
        Ok(rule)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_bytes_bind_the_exact_parent_and_preserve_operand_and_path_order() {
        let parent = "a".repeat(64);
        let mk = |content: &Value| StagedFunctionRule::new(&parent, content).unwrap().encode();
        let mut effect = rule(json!({"value":true,"guard":"(left < right)","clauses":[
            {"writes":{"parameter":"buf","lo":"left","hi":"right"}},
            {"retain":{"path":["handle","stream"]}}
        ]}));
        let raw = mk(&effect);
        let block = &mut effect["predicate"]["outcome_effect"];
        block["clauses"].as_array_mut().unwrap().reverse();
        assert_eq!(mk(&effect), raw);
        assert_eq!(
            StagedFunctionRule::decode(&parent, &raw)
                .unwrap()
                .rule()
                .unwrap(),
            effect
        );
        effect["predicate"]["outcome_effect"]["clauses"][0]["retain"]["path"] =
            json!(["stream", "handle"]);
        assert_ne!(mk(&effect), raw);
        assert!(StagedFunctionRule::decode(&"b".repeat(64), &raw).is_err());
        let mut bad = ContractRuleRecord::decode(raw.as_slice()).unwrap();
        bad.kind = Some("ensures".into());
        assert!(StagedFunctionRule::decode(&parent, &bad.encode_to_vec()).is_err());
        bad.kind = Some("outcome_effect".into());
        bad.rule_hash = Some("0".repeat(64));
        assert!(StagedFunctionRule::decode(&parent, &bad.encode_to_vec()).is_err());
        assert!(StagedFunctionRule::decode(&parent, &[raw.as_slice(), &raw].concat()).is_err());
    }

    #[test]
    fn ordinary_columns_use_unified_bytes_and_keep_expression_text_opaque() {
        let parent = "c".repeat(64);
        for content in [
            json!({"kind":"requires","predicate":true}),
            json!({"kind":"ensures","predicate":"guard or post_at(dst, i) == v"}),
            json!({"kind":"ensures","predicate":"match result { Some(i) => i < len(bytes), None => True }"}),
            json!({"kind":"ensures","predicate":"prefix(prefix, j => entry_at(bytes, j) != needle)"}),
            json!({"kind":"error_declaration","error_label":"Short"}),
            json!({"kind":"error_guard","error_label":"Short","predicate":"n < limit"}),
        ] {
            let bytes = StagedFunctionRule::new(&parent, &content).unwrap().encode();
            let (_, _, mut row) =
                TableRecord::parse_for(WireProfile::Unified, "contract_rules", &bytes).unwrap();
            let fields = row.as_object_mut().unwrap();
            assert_eq!(fields.remove("contract_hash"), Some(json!(parent)));
            assert_eq!(
                fields.remove("rule_hash"),
                Some(json!(
                    content_hash("llmlang-server-rule-v1", &content).unwrap()
                ))
            );
            assert_eq!(row, content);
            assert_eq!(
                StagedFunctionRule::decode(&parent, &bytes)
                    .unwrap()
                    .rule()
                    .unwrap(),
                content
            );
        }
        for bad in [
            json!({"kind":"ensures","predicate":{"outcome_effect":{}}}),
            json!({"kind":"error_guard","predicate":true}),
            json!({"kind":"requires","predicate":true,"error_label":null}),
            json!({"kind":"outcome_effect","predicate":"True"}),
            json!({"kind":"ensures","predicate":"x","authorized":true}),
        ] {
            assert!(StagedFunctionRule::new(&parent, &bad).is_err());
        }
    }
}
