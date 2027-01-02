//! Closed fixed-integer instantiation of checked arithmetic proofs.

use super::{
    hash, native, scalar_backend::integer_type, scalar_source, validation,
    verification_runs::scalar_status, BTreeMap, BTreeSet, Package, Result, Tables, Value,
};
use serde_json::json;

const KINDS: [&str; 8] = ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"];

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Subject {
    implementation: String,
    contract: String,
    interface: Option<String>,
}

#[derive(Default)]
pub(super) struct Projection {
    cases: BTreeMap<(String, String), BTreeSet<Subject>>,
    kinds: BTreeMap<String, &'static str>,
}

pub(super) fn providers<'a>(
    package: &Package,
    ids: &BTreeSet<&'a str>,
) -> Result<BTreeSet<&'a str>> {
    let mut providers = BTreeSet::new();
    for &id in ids {
        let row = &package.tables["functions"][id];
        if unified(row) || row["canonical_body"]
            .as_str()
            .is_some_and(|source| source.contains("try_arithmetic"))
        {
            let signature = package.function_signature(row).map_err(validation)?;
            if native::generic_arithmetic(package, row, &signature.typed).is_some() {
                providers.insert(id);
            }
        }
    }
    Ok(providers)
}

pub(super) fn unified(row: &Value) -> bool {
    row["canonical_body"]["body"]["callable_form"] == "fixed_integer_option"
}

/// One typed lowering for the native method and all eight scalar proof instances.
pub(super) fn checked_ir(package: &Package, row: &Value) -> Result<Value> {
    use llmlang_spg::canonical_ast::{CheckedArithmetic, Expression, Statement};
    if let Some(source) = row["canonical_body"].as_str() {
        return scalar_source::lower_overflow_option(source);
    }
    let envelope = super::unified_source::decode_row(package, row)?;
    let [Statement::Return { value: Expression::CheckedArithmetic { operator, left, right } }] =
        envelope.body.statements.as_slice() else {
        return Err(validation("expected checked integer operation"));
    };
    if !unified(row) || !matches!(left.as_ref(), Expression::Binding { id: 0 })
        || !matches!(right.as_ref(), Expression::Binding { id: 1 }) {
        return Err(validation("changed checked integer receiver or operand"));
    }
    let symbol = match operator {
        CheckedArithmetic::Add => "+",
        CheckedArithmetic::Subtract => "-",
        CheckedArithmetic::Multiply => "*",
        _ => return Err(validation("unsupported checked integer operator")),
    };
    let signature = package.function_signature(row).map_err(validation)?;
    let params = &signature.typed["parameters"];
    let name = |slot: usize| params[slot]["name"].as_str()
        .ok_or_else(|| validation("missing checked arithmetic parameter"));
    Ok(json!([["return", ["bin", symbol, ["var", name(0)?], ["var", name(1)?]]]]))
}

fn substitute_bounds(predicate: &str, low: i128, high: i128) -> String {
    let mut output = String::new();
    let mut start = 0;
    for (offset, character) in predicate.char_indices() {
        if character.is_ascii_alphanumeric() || character == '_' {
            continue;
        }
        let name = &predicate[start..offset];
        append_bound(&mut output, name, low, high);
        output.push(character);
        start = offset + character.len_utf8();
    }
    append_bound(&mut output, &predicate[start..], low, high);
    output
}

fn append_bound(output: &mut String, word: &str, low: i128, high: i128) {
    use std::fmt::Write as _;
    match word {
        "integer_min" => write!(output, "({low})").expect("write to string"),
        "integer_max" => write!(output, "({high})").expect("write to string"),
        _ => output.push_str(word),
    }
}

fn contract(package: &Package, tables: &mut Tables, original: &str, kind: &str) -> Result<String> {
    let id = hash(&("llmlang-fixed-integer-contract/v1", original, kind))?;
    if tables["contracts"].contains_key(&id) {
        return Ok(id);
    }
    let mut row = package.tables["contracts"][original].clone();
    row["contract_hash"] = json!(id);
    tables.get_mut("contracts").unwrap().insert(id.clone(), row);
    let (low, high) = integer_type(kind).expect("fixed integer kind");
    for rule in package.tables["contract_rules"]
        .values()
        .filter(|row| row["contract_hash"] == original)
    {
        if !matches!(
            rule["kind"].as_str(),
            Some("ensures" | "error_declaration" | "error_guard")
        ) || !matches!(
            rule["error_label"].as_str(),
            None | Some("ArithmeticOverflow")
        ) {
            return Err(validation("generic checked arithmetic contracts admit successful values and ArithmeticOverflow"));
        }
        let mut rule = rule.clone();
        if let Some(predicate) = rule["predicate"].as_str() {
            rule["predicate"] = json!(substitute_bounds(predicate, low, high));
        }
        rule["contract_hash"] = json!(id);
        let key = hash(&("llmlang-fixed-integer-contract-rule/v1", &rule))?;
        tables.get_mut("contract_rules").unwrap().insert(key, rule);
    }
    Ok(id)
}

pub(super) fn specialize(
    package: &Package,
    providers: &BTreeSet<&str>,
    tables: &mut Tables,
) -> Result<Projection> {
    let mut projection = Projection::default();
    for &implementation in providers {
        let row = &package.tables["functions"][implementation];
        let provided = row["provided_contract_hash"]
            .as_str()
            .expect("validated contract");
        let signature = package.function_signature(row).map_err(validation)?;
        let parameters = signature.typed["parameters"]
            .as_array()
            .expect("generic parameters");
        let names = parameters
            .iter()
            .map(|parameter| parameter["name"].as_str().expect("validated parameter"))
            .collect::<Vec<_>>();
        if names
            .iter()
            .any(|name| matches!(*name, "integer_min" | "integer_max"))
        {
            return Err(validation(
                "integer_min and integer_max are reserved for fixed integer bounds",
            ));
        }
        let body = checked_ir(package, row)?;
        let bindings = package.tables["bindings"]
            .iter()
            .filter(|(_, row)| row["impl_hash"] == implementation);
        for kind in KINDS {
            let id = hash(&(
                "llmlang-fixed-integer-implementation/v1",
                implementation,
                kind,
            ))?;
            let specialized_contract = contract(package, tables, provided, kind)?;
            let mut function = row.clone();
            function["impl_hash"] = json!(id);
            function["provided_contract_hash"] = json!(specialized_contract);
            function["canonical_body"] = body.clone();
            function["typed_signature"] = json!({
                "params": names.iter().map(|name| [*name, kind]).collect::<Vec<_>>(),
                "result": kind,
            });
            tables
                .get_mut("functions")
                .unwrap()
                .insert(id.clone(), function);
            projection.kinds.insert(id.clone(), kind);
            projection
                .cases
                .entry((id.clone(), specialized_contract))
                .or_default()
                .insert(Subject {
                    implementation: implementation.into(),
                    contract: provided.into(),
                    interface: None,
                });
            for (key, binding) in bindings.clone() {
                let interface = binding["interface_hash"]
                    .as_str()
                    .expect("validated interface");
                let public = &package.tables["interfaces"][interface];
                let public_contract = public["public_contract_hash"]
                    .as_str()
                    .expect("validated contract");
                let specialized_contract = contract(package, tables, public_contract, kind)?;
                let specialized_interface =
                    hash(&("llmlang-fixed-integer-interface/v1", interface, kind))?;
                let mut public = public.clone();
                public["interface_hash"] = json!(specialized_interface);
                public["public_contract_hash"] = json!(specialized_contract);
                public["name"] = json!(format!(
                    "{}.{}",
                    public["name"].as_str().expect("interface name"),
                    kind
                ));
                tables
                    .get_mut("interfaces")
                    .unwrap()
                    .insert(specialized_interface.clone(), public);
                let mut binding = binding.clone();
                binding["impl_hash"] = json!(id);
                binding["interface_hash"] = json!(specialized_interface);
                let key = hash(&("llmlang-fixed-integer-binding/v1", key, kind))?;
                tables.get_mut("bindings").unwrap().insert(key, binding);
                projection
                    .cases
                    .entry((id.clone(), specialized_contract))
                    .or_default()
                    .insert(Subject {
                        implementation: implementation.into(),
                        contract: public_contract.into(),
                        interface: Some(interface.into()),
                    });
            }
        }
    }
    Ok(projection)
}

impl Projection {
    // Published generic obligations cover the complete set of integer
    // specializations. Never accept one fixed-width proof for that set.
    pub(super) fn trusted<'a>(
        &self, history: &crate::verification_runs::History<'a>, identity: &Value,
    ) -> Option<Vec<&'a Value>> {
        let implementation = identity["implementation_hash"].as_str()?;
        if !self.kinds.contains_key(implementation) { return None; }
        let provided = identity["provided_contract_hash"].as_str()?;
        let required = identity["required_or_public_contract_hash"].as_str()?;
        let mut subjects = self.cases.get(&(implementation.into(), provided.into()))?.clone();
        subjects.extend(self.cases.get(&(implementation.into(), required.into()))?.iter().cloned());
        subjects.into_iter().map(|subject| {
            let kind = if subject.interface.is_some() { "public_refinement" } else { "body_conformance" };
            history.ordinary(&json!({"kind":kind,"implementation_hash":subject.implementation,
                "interface_hash":subject.interface,"contract_hash":subject.contract,
                "specializations":KINDS.map(|kind| json!({"integer_type":kind.to_ascii_uppercase()}))}))
        }).collect()
    }

    pub(super) fn aggregate(&self, reply: &mut Value) {
        if self.cases.is_empty() {
            return;
        }
        let report = &mut reply["report"];
        let mut aggregates = BTreeMap::<Subject, BTreeMap<&str, Value>>::new();
        for subjects in self.cases.values() {
            for subject in subjects {
                aggregates.entry(subject.clone()).or_default();
            }
        }
        let mut regular = Vec::new();
        if let Value::Array(checks) = report["checks"].take() {
            for check in checks {
                let alias = check["function"].as_str().unwrap_or_default();
                let identity = &report["identities"][alias];
                let Some(implementation) = identity["implementation_hash"].as_str() else {
                    regular.push(check);
                    continue;
                };
                let Some(&kind) = self.kinds.get(implementation) else {
                    regular.push(check);
                    continue;
                };
                let required = identity["required_or_public_contract_hash"]
                    .as_str()
                    .unwrap_or_default();
                if let Some(subjects) = self.cases.get(&(implementation.into(), required.into())) {
                    for subject in subjects {
                        let part = if subject.interface.is_some() {
                            "refinement"
                        } else {
                            "body"
                        };
                        aggregates.get_mut(subject).unwrap().insert(
                            kind,
                            json!({
                                "integer_type": kind.to_ascii_uppercase(),
                                "status": scalar_status(report, &check, part),
                                "identity": identity,
                                "contract_ir": report["contract_ir"][implementation][required],
                                "proof": check,
                            }),
                        );
                    }
                }
            }
        }
        report["checks"] = json!(regular);
        if let Some(identities) = report["identities"].as_object_mut() {
            identities.retain(|_, identity| {
                !identity["implementation_hash"]
                    .as_str()
                    .is_some_and(|implementation| self.kinds.contains_key(implementation))
            });
        }
        if let Some(contracts) = report["contract_ir"].as_object_mut() {
            contracts.retain(|implementation, _| !self.kinds.contains_key(implementation));
        }
        let mut complete = true;
        let checks = aggregates.into_iter().map(|(subject, cases)| {
            let status = if cases.values().any(|case| case["status"] == "REJECTED") {
                "REJECTED"
            } else if cases.len() == KINDS.len() && cases.values().all(|case| case["status"] == "VERIFIED") {
                "VERIFIED"
            } else {
                "UNKNOWN"
            };
            complete &= status == "VERIFIED";
            let kind = if subject.interface.is_some() { "public_refinement" } else { "body_conformance" };
            let mut row = json!({
                "kind": kind, "contract_hash": subject.contract, "implementation_hash": subject.implementation,
                "interface_hash": subject.interface, "status": status,
                "specializations": KINDS.into_iter().filter_map(|kind| cases.get(kind)).collect::<Vec<_>>(),
            });
            if let Some(runs) = cases.values().find_map(|case| case["proof"].get("trusted_runs")) {
                row["trusted_runs"] = runs.clone();
            }
            row
        }).collect::<Vec<_>>();
        report["generic_arithmetic_checks"] = json!(checks);
        if !complete && reply["ok"] == true {
            reply["ok"] = json!(false);
            reply["report"]["status"] = json!("UNKNOWN");
            reply["message"] =
                json!("generic arithmetic requires a proof for every fixed integer type");
        }
    }
}
