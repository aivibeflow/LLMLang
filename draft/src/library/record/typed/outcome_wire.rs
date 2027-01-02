//! Staged ADR-091 structural codec. Expressions are already canonical text.
//! No package profile uses these conversions.
use super::*;
#[cfg(test)]
mod edition;
mod staged;
pub use staged::StagedFunctionRule;
#[cfg(test)]
use crate::language_version::OUTCOME_EFFECTS_CANDIDATE;
use crate::record::{canonical_json, content_hash, TableRecord, WireProfile};
use crate::structure::identifier;
use prost::Message;
use wire::{
    outcome_clause::Kind as Clause, outcome_effect::Outcome, rule_predicate::Kind, OutcomeClause,
    OutcomeEffect, OutcomeOwner, OutcomeRegion, RulePredicate,
};

message!(OutcomeRegion {
    parameter => ("parameter", "parameter", true),
    lo => ("lo", "lo", true),
    hi => ("hi", "hi", true)
});
message!(OutcomeOwner {path => ("path", "path", true)});

fn text(value: Option<&str>) -> Result<&str> {
    value
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| invalid("missing outcome_effect text"))
}

impl Column for OutcomeClause {
    fn read(value: Option<&Value>) -> Result<Self> {
        let fields = object(
            value,
            &[
                "reads",
                "writes",
                "initializes",
                "retain",
                "consume",
                "quarantine",
            ],
        )?;
        if fields.len() != 1 {
            return Err(invalid("expected one effect clause"));
        }
        let (name, arg) = fields.iter().next().unwrap();
        let kind = match name.as_str() {
            "reads" => Clause::Reads(OutcomeRegion::read(Some(arg))?),
            "writes" => Clause::Writes(OutcomeRegion::read(Some(arg))?),
            "initializes" => Clause::Initializes(OutcomeRegion::read(Some(arg))?),
            "retain" => Clause::Retain(OutcomeOwner::read(Some(arg))?),
            "consume" => Clause::Consume(OutcomeOwner::read(Some(arg))?),
            "quarantine" => Clause::Quarantine(OutcomeOwner::read(Some(arg))?),
            _ => return Err(invalid("unknown effect clause")),
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        let kind = self
            .kind
            .as_ref()
            .ok_or_else(|| invalid("missing effect clause"))?;
        let (name, payload) = match kind {
            Clause::Reads(region) | Clause::Writes(region) | Clause::Initializes(region) => {
                if !identifier(text(region.parameter.as_deref())?) {
                    return Err(invalid("invalid region name"));
                }
                text(region.lo.as_deref())?;
                text(region.hi.as_deref())?;
                let name = match kind {
                    Clause::Reads(_) => "reads",
                    Clause::Writes(_) => "writes",
                    _ => "initializes",
                };
                (name, region.logical()?)
            }
            Clause::Retain(owner) | Clause::Consume(owner) | Clause::Quarantine(owner) => {
                if owner.path.is_empty() || owner.path.iter().any(|s| !identifier(s)) {
                    return Err(invalid("invalid owner path"));
                }
                let name = match kind {
                    Clause::Retain(_) => "retain",
                    Clause::Consume(_) => "consume",
                    _ => "quarantine",
                };
                (name, owner.logical()?)
            }
        };
        Ok(Some(json!({(name):payload})))
    }

    fn proto_json(&self) -> Option<Value> {
        self.logical().ok().flatten()
    }
}

// Sort sets by canonical JSON bytes. Preserve expression text and path order.
fn encode(rule: &Value) -> Result<RulePredicate> {
    let row = object(Some(rule), &["kind", "predicate"])?;
    if row.get("kind") != Some(&json!("outcome_effect")) {
        return Err(invalid("wrong effect kind"));
    }
    let wrapper = object(row.get("predicate"), &["outcome_effect"])?;
    let block = object(
        wrapper.get("outcome_effect"),
        &["value", "error", "guard", "clauses"],
    )?;
    let outcome = match (block.get("value"), block.get("error")) {
        (Some(Value::Bool(true)), None) => Outcome::Value(true),
        (None, Some(Value::String(s))) if identifier(s) => Outcome::Error(s.clone()),
        _ => return Err(invalid("invalid outcome selector")),
    };
    let guard = text(block.get("guard").and_then(Value::as_str))?;
    let mut ordered = std::collections::BTreeMap::new();
    for clause in Vec::<OutcomeClause>::read(block.get("clauses"))? {
        let mut key = Vec::new();
        canonical_json(
            &clause.logical()?.ok_or_else(|| invalid("missing clause"))?,
            &mut key,
        )?;
        if ordered.insert(key, clause).is_some() {
            return Err(invalid("duplicate effect clause"));
        }
    }
    Ok(RulePredicate {
        kind: Some(Kind::OutcomeEffect(OutcomeEffect {
            outcome: Some(outcome),
            guard: Some(guard.into()),
            clauses: ordered.into_values().collect(),
        })),
    })
}

fn logical_effect(predicate: &RulePredicate) -> Result<Value> {
    let Some(Kind::OutcomeEffect(effect)) = &predicate.kind else {
        return Err(invalid("expected effect arm"));
    };
    let mut block = json!({"guard":effect.guard,"clauses":effect.clauses.logical()?});
    match &effect.outcome {
        Some(Outcome::Value(v)) => block["value"] = json!(v),
        Some(Outcome::Error(label)) => block["error"] = json!(label),
        None => return Err(invalid("missing selector")),
    }
    Ok(json!({"kind":"outcome_effect","predicate":{"outcome_effect":block}}))
}

#[cfg(test)]
fn decode(raw: &[u8]) -> Result<(Value, Value)> {
    let predicate = RulePredicate::decode(raw).map_err(crate::Error::Protobuf)?;
    let rule = logical_effect(&predicate)?;
    if encode(&rule)?.encode_to_vec() != raw {
        return Err(invalid("noncanonical effect predicate"));
    }
    let mut block = rule["predicate"]["outcome_effect"].clone();
    if block["clauses"] == json!([]) {
        block.as_object_mut().unwrap().remove("clauses");
    }
    Ok((rule, json!({"outcomeEffect":block})))
}

#[cfg(test)]
fn rule(block: Value) -> Value {
    json!({"kind":"outcome_effect","predicate":{"outcome_effect":block}})
}

#[cfg(test)]
fn append() -> [Value; 3] {
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../server/tests/unified_stdlib_byte_sequence_e2e.py"
    ));
    let condition = fixture
        .lines()
        .find_map(|l| l.strip_prefix("UPDATE_RULE = "))
        .unwrap();
    let predicate: String = serde_json::from_str(condition).unwrap();
    assert_eq!(predicate, "append_initialized_byte(dst, prefix, byte)");
    let region = json!({"parameter":"dst","lo":"prefix","hi":"(prefix + 1)"});
    [
        json!({"kind":"ensures","predicate":predicate}),
        rule(
            json!({"value":true,"guard":"(prefix < len(dst))","clauses":[{"writes":region},{"initializes":region}]}),
        ),
        rule(json!({"value":true,"guard":"(prefix >= len(dst))","clauses":[]})),
    ]
}

#[test]
fn append_canonical_hash_and_roundtrip() {
    let [ensures, mut update, empty] = append();
    let raw = encode(&update).unwrap().encode_to_vec();
    assert_eq!(raw[0], 0x4a);
    update["predicate"]["outcome_effect"]["clauses"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(encode(&update).unwrap().encode_to_vec(), raw);
    let (logical, proto) = decode(&raw).unwrap();
    assert_eq!(logical, update);
    assert_eq!(proto["outcomeEffect"], update["predicate"]["outcome_effect"]);
    let (unchanged, proto) = decode(&encode(&empty).unwrap().encode_to_vec()).unwrap();
    assert_eq!(unchanged, empty);
    assert_eq!(
        proto,
        json!({"outcomeEffect":{"value":true,"guard":"(prefix >= len(dst))"}})
    );
    let mut hashes =
        [ensures, logical, unchanged].map(|r| content_hash("llmlang-server-rule-v1", &r).unwrap());
    assert_eq!(
        hashes,
        [
            "1e50cb8b2b7217af8c7ba0e63869dc26a6ed332e92b2e3ea9ae11616eb200de1",
            "60943e0d56965a84a2b08f4177698052c35cfb789be7614a44518d4e9bbb8628",
            "8b1c4dd968cf9a28f99bd601fd9f514cc9a4c51780e2bda0b45401663a77c0ac"
        ]
    );
    hashes.sort();
    let contract = json!({"kind":"function","state_signature":null,"language_version":OUTCOME_EFFECTS_CANDIDATE,
        "language_component_registry_digest":format!("sha256:{}",crate::language_component_registry_digest()),"rules":hashes});
    assert_eq!(
        content_hash("llmlang-server-contract-v3", &contract).unwrap(),
        "a5b14328f35dccd14d8eb5d12eb5ea50fbc31039b9e2278e5e3175ecdf737ce9"
    );
    let mut reversed = encode(&update).unwrap();
    let Some(Kind::OutcomeEffect(ref mut effect)) = reversed.kind else {
        unreachable!()
    };
    effect.clauses.reverse();
    assert!(decode(&reversed.encode_to_vec()).is_err());
    let first = update["predicate"]["outcome_effect"]["clauses"][0].clone();
    update["predicate"]["outcome_effect"]["clauses"][1] = first;
    assert!(encode(&update).is_err());
}

#[test]
fn error_and_owner_paths_round_trip() {
    for tag in ["retain", "consume", "quarantine"] {
        let block = rule(json!({"error":"E","guard":"True","clauses":[{(tag):{"path":["owner","field"]}}]}));
        let raw = encode(&block).unwrap().encode_to_vec();
        assert_eq!(decode(&raw).unwrap().0, block);
    }
    let read =
        rule(json!({"error":"E","guard":"True","clauses":[{"reads":{"parameter":"dst","lo":"0","hi":"1"}}]}));
    assert_eq!(decode(&encode(&read).unwrap().encode_to_vec()).unwrap().0, read);
}

#[test]
fn malformed_and_noncanonical_predicates_fail() {
    for block in [
        json!({"value":false,"guard":"True","clauses":[]}),
        json!({"error":"E","value":true,"guard":"True","clauses":[]}),
        json!({"guard":"True","clauses":[]}),
        json!({"value":true,"clauses":[]}),
        json!({"value":true,"guard":"True"}),
        json!({"value":true,"guard":"True","clauses":[],"status":"ok"}),
        json!({"value":true,"guard":"True","clauses":[{"reads":{"parameter":"dst","lo":"0"}}]}),
        json!({"value":true,"guard":"True","clauses":[{"retain":{"path":[]}}]}),
        json!({"value":true,"guard":"True","clauses":[{"retain":{"path":["o"]},"consume":{"path":["o"]}}]}),
    ] {
        assert!(encode(&rule(block)).is_err());
    }
    let mut wrong = append()[1].clone();
    wrong["kind"] = json!("ensures");
    assert!(encode(&wrong).is_err());
    let raw = encode(&append()[2]).unwrap().encode_to_vec();
    for bad in [
        vec![],
        vec![0x4a, 0],
        vec![0x08, 1],
        [raw.as_slice(), &raw].concat(),
        [&[0x08, 1][..], &raw].concat(),
        [raw.as_slice(), &[0x50, 1]].concat(),
        raw[..raw.len() - 1].to_vec(),
    ] {
        assert!(decode(&bad).is_err());
    }
}

#[test]
fn no_current_profile_can_write_or_load_the_arm() {
    assert!(!crate::SUPPORTED_LANGUAGE_VERSIONS.contains(&OUTCOME_EFFECTS_CANDIDATE));
    let mut row = append()[1].clone();
    let predicate = encode(&row).unwrap();
    assert!(RulePredicate::read(row.get("predicate")).is_err());
    assert!(predicate.logical().is_err());
    let contract = "a".repeat(64);
    let hash = content_hash("llmlang-server-rule-v1", &row).unwrap();
    let key = format!("{contract}:{hash}");
    row["contract_hash"] = json!(contract);
    row["rule_hash"] = json!(hash);
    let bytes = wire::ContractRuleRecord {
        contract_hash: Some(contract),
        rule_hash: Some(hash),
        kind: Some("outcome_effect".into()),
        predicate: Some(predicate),
        ..Default::default()
    }
    .encode_to_vec();
    for profile in [
        WireProfile::V15,
        WireProfile::V16,
        WireProfile::V17,
        WireProfile::Unified,
    ] {
        assert!(TableRecord::new_for(profile, "contract_rules", &key, &row).is_err());
        assert!(TableRecord::parse_for(profile, "contract_rules", &bytes).is_err());
    }
}
