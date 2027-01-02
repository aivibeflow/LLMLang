//! Structural bridge from the inspector's borrowed input to the staged logical
//! rule format. No edition registration, storage write or proof judgement.
use super::*;
use llmlang_spg::{FunctionSignature, StagedFunctionRule};

/// Stage normalized effect records for a separately supplied contract identity.
/// The caller must check membership against the full rule set independently.
/// No package reader, MCP operation or verification path selects this codec.
pub fn stage(
    contract_hash: &str,
    signature: &FunctionSignature,
    labels: &[&str],
    blocks: &[Block],
) -> Result<Vec<StagedFunctionRule>, crate::ServerError> {
    let rules = logical_rules(signature, labels, blocks).map_err(|failure| match failure {
        Invalid => super::super::invalid("invalid outcome_effect clause, scope or outcome"),
        Unsupported => crate::ServerError::new(
            "UnsupportedProfile",
            "outcome_effect needs additional type, ownership or verification context",
        ),
    })?;
    rules.iter().map(|rule| {
        StagedFunctionRule::new(contract_hash, rule).map_err(|e| super::super::invalid(e.to_string()))
    }).collect()
}

fn logical_rules(signature: &FunctionSignature, labels: &[&str], blocks: &[Block]) -> Check<Vec<Value>> {
    // Keep the same closed set of cases, signature, duplicate and owner checks.
    // The inspector returns diagnostic IR. Never hash it as a stored rule.
    let Inspection::Unsupported { canonical_rules: _ } =
        inspect_signature(signature, labels, blocks).map_err(|e| match e.code {
            "ValidationFailed" => Invalid,
            _ => Unsupported,
        })?;
    let scope = Scope::from_signature(&signature.typed)?;
    let mut rules = Vec::new();
    for Block(outcome, guard, clauses) in blocks {
        let symbols = scope.symbols(*outcome);
        let mut block = match outcome {
            Outcome::Value => json!({"value":true}),
            Outcome::Error(label) => json!({"error":label}),
        };
        let canonical = |term: Term| -> Check<String> {
            let text = term.canonical();
            if scope.expression(&symbols, &text, term.sort())? != term {
                return Err(Invalid);
            }
            Ok(text)
        };
        block["guard"] = json!(canonical(scope.expression(&symbols, guard, Sort::Bool)?)?);
        let regions = scope.checked_clauses(&symbols, clauses)?.regions;
        if regions.len() != clauses.len() {
            return Err(Unsupported);
        }
        let mut ordered = BTreeMap::new();
        for (access, parameter, lo, hi) in regions {
            let name = match access {
                Access::Reads => "reads",
                Access::Writes => "writes",
                Access::Initializes => "initializes",
            };
            let clause = json!({(name):{"parameter":parameter,"lo":canonical(lo)?,"hi":canonical(hi)?}});
            if ordered.insert(clause.to_string(), clause).is_some() {
                return Err(Invalid);
            }
        }
        block["clauses"] = Value::Array(ordered.into_values().collect());
        rules.push(json!({"kind":"outcome_effect","predicate":{"outcome_effect":block}}));
    }
    Ok(rules)
}

#[test]
fn typed_append_rules_match_wire_vectors() {
    let (typed, ensures) = append_declaration();
    let signature = FunctionSignature { typed };
    let canonical = |guard, hi| {
        logical_rules(&signature, &[], &[
            Block(Success, guard, &[
                Region(Writes, "dst", "(prefix)", hi),
                Region(Initializes, "dst", "prefix", hi),
            ]),
            Block(Success, "prefix >= len(dst)", &[]),
        ])
    };
    let rules = canonical("(prefix<len( dst ))", "prefix+0x1").unwrap();
    assert_eq!(rules, canonical("prefix < len(dst)", "(prefix + 1)").unwrap());
    assert_ne!(rules, canonical("len(dst) > prefix", "prefix + 1").unwrap());
    let mut keys: Vec<_> = std::iter::once(&ensures).chain(&rules)
        .map(|rule| rule_identity(rule).unwrap()).collect();
    assert_eq!(keys[1], "60943e0d56965a84a2b08f4177698052c35cfb789be7614a44518d4e9bbb8628");
    assert_eq!(keys[2], "8b1c4dd968cf9a28f99bd601fd9f514cc9a4c51780e2bda0b45401663a77c0ac");
    keys.sort();
    // Hash vector only. No claim that a package can load this edition.
    let mut candidate = manifest();
    candidate.language_version = "2.5.8.2.1".into();
    assert!(!llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS.contains(&candidate.language_version.as_str()));
    assert_eq!(contract_identity(&candidate, "function", &Value::Null, keys.iter()).unwrap(),
        "a5b14328f35dccd14d8eb5d12eb5ea50fbc31039b9e2278e5e3175ecdf737ce9");

    // Distinct spellings of one interval cannot become two set members.
    let duplicate = [
        Region(Writes, "dst", "prefix", "prefix + 1"),
        Region(Writes, "dst", "(prefix)", "prefix+0x1"),
    ];
    assert_eq!(logical_rules(&signature, &[], &[Block(Success, "True", &duplicate)]), Err(Invalid));
    let owner = [Owner(Consume, &["byte"])];
    assert_eq!(logical_rules(&signature, &[], &[Block(Success, "True", &owner)]), Err(Unsupported));
    for guard in ["prefix", "result == True", "missing < len(dst)", "len(byte) == 0", "True junk"] {
        assert_eq!(canonical(guard, "prefix + 1"), Err(Invalid));
    }
    for hi in ["False", "missing + 1", "len(unknown)", "prefix +", "prefix < result"] {
        assert_eq!(canonical("prefix < len(dst)", hi), Err(Invalid));
    }
}

#[test]
fn result_is_scoped_to_value_cases() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/0003-calculator");
    let package = llmlang_spg::load(&root, crate::VERSIONS, Default::default()).unwrap();
    let api = package.tables["interfaces"].values().find(|r| r["name"] == "0003-calculator.add").unwrap();
    let sig = package.function_signature(api).unwrap();
    let label = package.tables["contract_rules"].values().find(|r| {
        r["contract_hash"] == api["public_contract_hash"] && r["kind"] == "error_declaration"
    }).unwrap()["error_label"].as_str().unwrap();
    let convert = |guard| logical_rules(&sig, &[label], &[
        Block(Success, "result==0", &[]), Block(Error(label), guard, &[]),
    ]);
    let cases = convert("True").unwrap();
    assert_eq!(cases[0]["predicate"]["outcome_effect"]["guard"], "(result == 0)");
    assert_eq!(cases[1]["predicate"]["outcome_effect"]["error"], label);
    assert_eq!(convert("result == 0"), Err(Invalid));
}

#[test]
fn stage_signature_checked_records_and_read_them_back() {
    let (typed, _) = append_declaration();
    let signature = FunctionSignature { typed };
    let parent = "e".repeat(64);
    let blocks = [
        Block(Success, "prefix<len(dst)", &[Region(Writes, "dst", "prefix", "prefix+0x1")]),
        Block(Success, "prefix >= len(dst)", &[]),
    ];
    let records = stage(&parent, &signature, &[], &blocks).unwrap();
    let restored: Vec<_> = records.iter().map(|record| {
        StagedFunctionRule::decode(&parent, &record.encode()).unwrap().rule().unwrap()
    }).collect();
    assert_eq!(restored, logical_rules(&signature, &[], &blocks).unwrap());
    assert_eq!(restored[0]["predicate"]["outcome_effect"]["clauses"][0]["writes"]["hi"], "(prefix + 1)");
    assert!(stage(&parent, &signature, &[], &[Block(Success, "missing < len(dst)", &[])]).is_err());
    assert!(stage(&parent, &signature, &["E"], &[
        Block(Success, "True", &[]), Block(Error("E"), "result == 0", &[]),
    ]).is_err());
}
