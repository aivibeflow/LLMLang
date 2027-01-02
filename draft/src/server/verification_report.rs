//! Resolve failed obligations against the exact SPG used for verification.

use super::{Package, Result, ServerError};
use llmlang_spg::structure::MemberType;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Dependency checks retain the native error message without the full backend
/// report. Preserve the actual reason for an inconclusive proof at that boundary.
pub(super) fn native_failure_message(
    reply: &Value,
    exports: &BTreeMap<String, String>,
    requirements: &[(bool, &str)],
) -> String {
    let missing = requirements.iter().find_map(|&(absent, reason)| absent.then_some(reason));
    let report = &reply["report"];
    let message = reply["message"].as_str().filter(|text| !text.is_empty());
    if matches!(report["status"].as_str(), Some("UNKNOWN" | "ERROR")) {
        for (section, checks) in report.as_object().into_iter().flatten() {
            if !section.ends_with("_checks") {
                continue;
            }
            for check in checks.as_array().into_iter().flatten() {
                if matches!(check["status"].as_str(), Some("UNKNOWN" | "ERROR")) {
                    // Floating checks store the solver outcome in diagnostic.
                    // A missing downstream receipt may concern a different operation.
                    let detail = ["reason", "diagnostic"].into_iter()
                        .filter_map(|key| check[key].as_str())
                        .find(|text| !text.is_empty());
                    if let Some(reason) = detail {
                        let id = check["implementation_hash"].as_str().unwrap_or(section);
                        let summary = message.unwrap_or("native verification was inconclusive");
                        // A dependency edge can trigger verification of the whole
                        // linked output. Name the failing body only when the target
                        // has exactly one exported spelling for its implementation.
                        let mut names = exports.iter().filter_map(|(name, pin)| (pin == id).then_some(name));
                        if let (Some(name), None) = (names.next(), names.next()) {
                            return format!("{summary}: {name} ({id}): {reason}");
                        }
                        return format!("{summary}: {id}: {reason}");
                    }
                }
            }
        }
        // Boogie also records diagnostic output on success. It cannot explain
        // an inconclusive check in another backend.
        let summary = message.or(missing).unwrap_or("native verification was inconclusive");
        if matches!(report["scalar_status"].as_str(), None | Some("UNKNOWN" | "ERROR")) {
            if let Some(detail) = report["diagnostic"].as_str().filter(|text| !text.is_empty()) {
                return format!("{summary}: {detail}");
            }
        }
        return summary.to_owned();
    }
    missing.or(message).unwrap_or("native compilation requires a complete verification report").to_owned()
}

#[test]
fn native_failure_identifies_the_inconclusive_proof_in_a_mixed_report() {
    let mut reply = json!({
        "ok": false, "message": "required sequence verification was inconclusive",
        "report": {"status": "UNKNOWN", "scalar_status": "VERIFIED",
            "diagnostic": "Boogie program verifier finished with 50 verified, 0 errors",
            "sequence_checks": [
                {"status": "VERIFIED", "implementation_hash": "first"},
                {"status": "UNKNOWN", "implementation_hash": "second", "reason": "verification time limit"}
            ]}
    });
    let mut exports = BTreeMap::from([
        ("owner.trigger".to_owned(), "first".to_owned()),
        ("owner.copy".to_owned(), "second".to_owned()),
    ]);
    assert_eq!(native_failure_message(&reply, &exports, &[(false, "missing scalar proof")]),
        "required sequence verification was inconclusive: owner.copy (second): verification time limit");
    exports.insert("owner.alias".to_owned(), "second".to_owned());
    assert_eq!(native_failure_message(&reply, &exports, &[]),
        "required sequence verification was inconclusive: second: verification time limit");
    reply["report"]["sequence_checks"][1]["reason"] = Value::Null;
    assert_eq!(native_failure_message(&reply, &BTreeMap::new(), &[]), "required sequence verification was inconclusive");
    let reply = json!({"ok": false, "message": "scalar verification returned UNKNOWN",
        "report": {"status": "UNKNOWN", "diagnostic": "verification deadline exceeded"}});
    assert_eq!(native_failure_message(&reply, &BTreeMap::new(), &[(true, "missing scalar proof")]),
        "scalar verification returned UNKNOWN: verification deadline exceeded");
    let reply = json!({"report": {"status": "UNKNOWN", "floating_checks": [
        {"status": "VERIFIED", "implementation_hash": "first"},
        {"status": "UNKNOWN", "implementation_hash": "second",
         "reason": "", "diagnostic": "verification time limit"}
    ]}});
    assert_eq!(native_failure_message(&reply, &BTreeMap::new(), &[(true, "missing buffer proof")]),
        "native verification was inconclusive: second: verification time limit");
    let reply = json!({"ok": true, "report": {"status": "PARTIALLY_VERIFIED"}});
    assert_eq!(
        native_failure_message(&reply, &BTreeMap::new(), &[(false, "missing scalar proof"), (true, "missing buffer proof")]),
        "missing buffer proof"
    );
}

/// Find the state checks due for records present in a function.
pub(super) fn structure_checks(
    package: &Package,
    implementation: &str,
    rules_by_contract: &BTreeMap<&str, Vec<&Value>>,
) -> Result<Vec<Value>> {
    if package.tables["structures"].is_empty() {
        return Ok(Vec::new());
    }
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(super::validation)?;
    let mut records = super::native_record::Reachable::default();
    records.add_signature(&signature.typed);
    if let Some(source) = row["canonical_body"].as_str() {
        records.add_source(source)?;
    }
    let mut pending = records.into_pins();
    let mut seen = BTreeSet::new();
    let mut checks = Vec::new();
    while let Some(hash) = pending.pop_first() {
        if !seen.insert(hash.clone()) {
            continue;
        }
        let declaration = super::native_record::declaration(package, &hash)?;
        if let Some(contract) = declaration.contract_hash.as_deref() {
            let check = json!({
                "kind": "state_contract",
                "implementation_hash": implementation,
                "struct_impl_hash": hash,
                "structure_name": declaration.name,
                "contract_hash": contract,
                "reason": "the verifier has no model for the required structure state checks",
            });
            if let Some(rules) = rules_by_contract.get(contract) {
                for rule in rules {
                    let mut check = check.clone();
                    check["rule_hash"] = rule["rule_hash"].clone();
                    check["rule_kind"] = rule["kind"].clone();
                    check["check_boundary"] = rule["check_boundary"].clone();
                    checks.push(check);
                }
            } else {
                checks.push(check);
            }
        }
        pending.extend(
            declaration.parents.into_iter().map(|parent| parent.struct_impl_hash),
        );
        pending.extend(
            declaration.fields.into_iter().filter_map(|field| match field.kind {
                MemberType::Structure { struct_impl_hash } => Some(struct_impl_hash),
                MemberType::Scalar(_) | MemberType::Constant { .. } | MemberType::FixedArray { .. } => None,
            }),
        );
    }
    Ok(checks)
}

pub(super) fn behavioral_checks<'a>(
    package: &'a Package,
    reachable: &BTreeSet<&'a str>,
) -> BTreeMap<&'a str, Vec<Value>> {
    let mut ruled = BTreeSet::new();
    let mut preconditions = BTreeSet::new();
    for rule in package.tables["contract_rules"].values() {
        if rule["kind"] == super::process_contract::KIND || rule["kind"] == llmlang_spg::FOREIGN_EFFECT_RULE
            || rule["kind"] == llmlang_spg::FOREIGN_ABI_RULE {
            continue;
        }
        if let Some(contract) = rule["contract_hash"].as_str() {
            ruled.insert(contract);
            if rule["kind"] == "requires" {
                preconditions.insert(contract);
            }
        }
    }

    let mut checks = BTreeMap::<_, Vec<_>>::new();
    for &implementation in reachable {
        let row = &package.tables["functions"][implementation];
        // An imported floating edge uses an expanded ADR-044 body even
        // when the outer contract has no result predicate. This also
        // checks the preconditions of nested calls and both domains.
        if let Some(contract) = row["provided_contract_hash"]
            .as_str()
            .filter(|id| ruled.contains(id) || super::unified_float::has_imports(row))
        {
            checks.entry(implementation).or_default().push(json!({
                "kind": "body_conformance", "contract_hash": contract,
            }));
        }
    }
    let needs_refinement = |implementation: &str, contract: &str| {
        ruled.contains(contract)
            || package.tables["functions"][implementation]["provided_contract_hash"]
                .as_str()
                .is_some_and(|provided| ruled.contains(provided))
    };
    for binding in package.tables["bindings"].values() {
        let Some(implementation) = binding["impl_hash"]
            .as_str()
            .filter(|id| reachable.contains(id))
        else {
            continue;
        };
        let Some(interface) = binding["interface_hash"].as_str() else {
            continue;
        };
        let row = &package.tables["interfaces"][interface];
        if let Some(contract) = row["public_contract_hash"]
            .as_str()
            .filter(|id| needs_refinement(implementation, id))
        {
            checks.entry(implementation).or_default().push(json!({
                "kind": "public_refinement", "contract_hash": contract, "interface_hash": interface,
            }));
        }
    }
    for call in package.tables["verification_obligations"].values() {
        if call["kind"] != "call_compatibility" {
            continue;
        }
        let Some(caller) = call["caller_impl_hash"]
            .as_str()
            .filter(|id| reachable.contains(id))
        else {
            continue;
        };
        let (Some(callee), Some(contract)) = (
            call["callee_impl_hash"].as_str(),
            call["caller_required_contract_hash"].as_str(),
        ) else {
            continue;
        };
        if preconditions.contains(contract) {
            checks.entry(caller).or_default().push(json!({
                "kind": "callee_precondition", "contract_hash": contract, "callee_impl_hash": callee,
            }));
        }
        if needs_refinement(callee, contract) {
            checks.entry(callee).or_default().push(json!({
                "kind": "call_refinement", "contract_hash": contract, "caller_impl_hash": caller,
            }));
        }
    }
    checks
}

pub(super) fn failures(package: &Package, report: &Value) -> Result<Vec<Value>> {
    let mut failures = Vec::new();
    for case in report["function_cases"].as_array().into_iter().flatten() {
        if case["status"] != "VERIFIED" {
            failures.push(resolved_failure(
                package,
                report,
                case,
                "function_case",
                field(case, "role")?,
                field(case, "contract_hash")?,
                case,
            )?);
        }
    }
    for evidence in report["generic_arithmetic_checks"].as_array().into_iter().flatten() {
        if evidence["status"] == "REJECTED" {
            let role = if evidence["kind"] == "public_refinement" { "public" } else { "provided" };
            failures.push(resolved_failure(
                package, report, evidence, "generic-arithmetic-specialization",
                role, field(evidence, "contract_hash")?, evidence,
            )?);
        }
    }
    for evidence in report["state_compatibility_checks"].as_array().into_iter().flatten() {
        let kind = match evidence["status"].as_str() {
            Some("REJECTED") => "incompatible-state-invariants",
            Some("UNKNOWN") => "unknown-state-invariant-compatibility",
            _ => continue,
        };
        failures.push(json!({
            "kind": kind,
            "contract": contract(package, report, "", field(evidence, "contract_hash")?)?,
            "evidence": evidence,
        }));
    }
    for evidence in report["state_composition_checks"].as_array().into_iter().flatten() {
        let kind = match evidence["status"].as_str() {
            Some("REJECTED") => "incompatible-structure-invariants",
            Some("UNKNOWN") => "unknown-structure-invariant-compatibility",
            _ => continue,
        };
        failures.push(json!({
            "kind": kind,
            "structure": row(package, "structures", field(evidence, "struct_impl_hash")?)?,
            "evidence": evidence,
        }));
    }
    let state_checks = ["state_construction_checks", "state_mutation_checks", "managed_region_checks"].into_iter()
        .flat_map(|section| report[section].as_array().into_iter().flatten());
    for evidence in state_checks {
        let kind = match (evidence["kind"].as_str(), evidence["status"].as_str()) {
            (Some("structure_construction" | "structure_mutation"), Some("REJECTED"))
                if evidence["check_boundary"] == "observation" => "state-invariant-on-observation",
            (Some("structure_construction"), Some("REJECTED")) => "state-invariant-on-construction",
            (Some("structure_construction"), Some("UNKNOWN")) => "unknown-state-on-construction",
            (Some("structure_mutation"), Some("REJECTED")) => "state-contract-on-mutation",
            (Some("structure_mutation"), Some("UNKNOWN")) => "unknown-state-on-mutation",
            (Some("managed_region_update"), Some("REJECTED"))
                if evidence["phase"] == "arithmetic" => "managed-arithmetic-out-of-range",
            (Some("managed_region_update"), Some("REJECTED")) => "managed-publication-rejected",
            (Some("managed_region_update"), Some("UNKNOWN")) => "unknown-managed-publication",
            _ => continue,
        };
        let hash = field(evidence, "implementation_hash")?;
        failures.push(json!({
            "kind": kind,
            "function": function(package, report, evidence)?,
            "structure": row(package, "structures", field(evidence, "struct_impl_hash")?)?,
            "contract": contract(package, report, hash, field(evidence, "contract_hash")?)?,
            "evidence": evidence,
        }));
    }
    for evidence in report["record_result_checks"].as_array().into_iter().flatten() {
        if evidence["status"] == "REJECTED" {
            let role = match field(evidence, "kind")? {
                "public_refinement" => "public",
                "call_refinement" => "required",
                _ => "provided",
            };
            failures.push(resolved_failure(
                package, report, evidence, "record-result-postcondition", role,
                field(evidence, "contract_hash")?, evidence,
            )?);
        }
    }
    for evidence in report["syscall_checks"].as_array().into_iter().flatten() {
        if evidence["status"] == "REJECTED" {
            let role = match field(evidence, "kind")? {
                "public_refinement" => "public",
                "call_refinement" => "required",
                _ => "provided",
            };
            let kind = if super::read_prefix::operand(evidence).is_some() {
                "read-writes-outside-prefix"
            } else {
                "syscall-result-domain"
            };
            failures.push(resolved_failure(
                package, report, evidence, kind, role, field(evidence, "contract_hash")?, evidence,
            )?);
        }
    }
    for evidence in report["pointer_origin_checks"].as_array().into_iter().flatten() {
        if evidence["status"] == "REJECTED" {
            let role = match field(evidence, "kind")? {
                "public_refinement" => "public",
                "call_refinement" => "required",
                _ => "provided",
            };
            failures.push(resolved_failure(
                package, report, evidence, "pointer-origin", role,
                field(evidence, "contract_hash")?, evidence,
            )?);
        }
    }
    for evidence in report["concurrency_checks"].as_array().into_iter().flatten() {
        let kind = match evidence["status"].as_str() {
            Some("REJECTED") if evidence["model"] == super::completion::MODEL => "completion-result-domain",
            Some("REJECTED") => "concurrent-result-domain",
            Some("UNSUPPORTED") => "unsupported-concurrency-proof",
            _ => continue,
        };
        let role = match field(evidence, "kind")? {
            "public_refinement" => "public",
            "call_refinement" => "required",
            _ => "provided",
        };
        failures.push(resolved_failure(
            package, report, evidence, kind, role, field(evidence, "contract_hash")?, evidence,
        )?);
    }
    for evidence in report["floating_checks"].as_array().into_iter().flatten() {
        if evidence["status"] == "REJECTED" {
            let failed = field(evidence, "failed")?;
            if failed == "callee-precondition" {
                let call = &evidence["call"];
                let callee = field(call, "callee_impl_hash")?;
                let hash = field(call, "contract_hash")?;
                let role = if call["contract_hash"] == call["required_contract_hash"] {
                    "required"
                } else {
                    "provided"
                };
                failures.push(json!({
                    "kind": failed,
                    "contract_role": role,
                    "function": function(package, report, evidence)?,
                    "callee": function(package, report, &json!({"implementation_hash": callee}))?,
                    "contract": contract(package, report, callee, hash)?,
                    "evidence": evidence,
                }));
                continue;
            }
            let required = field(evidence, "contract_hash")?;
            let provided = field(evidence, "provided_contract_hash")?;
            let (hash, role) = if failed == "provider-precondition" || required == provided {
                (provided, "provided")
            } else if evidence["kind"] == "public_refinement" {
                (required, "public")
            } else {
                (required, "required")
            };
            let mut failure =
                resolved_failure(package, report, evidence, failed, role, hash, evidence)?;
            if matches!(failed, "provider-precondition" | "provider-guarantee") {
                let comparison = if failed == "provider-precondition" {
                    required
                } else {
                    provided
                };
                failure["comparison_contract"] = contract(
                    package,
                    report,
                    field(evidence, "implementation_hash")?,
                    comparison,
                )?;
            }
            failures.push(failure);
        }
    }
    for evidence in report["floating_checks"].as_array().into_iter().flatten().filter(|row| {
        row["status"] == "UNSUPPORTED" && row.get("platform_premise").is_some()
    }) {
        failures.push(resolved_failure(
            package, report, evidence, "unsupported-platform-premise", "provided",
            field(evidence, "contract_hash")?, evidence,
        )?);
    }
    for evidence in report["unsupported"].as_array().into_iter().flatten() {
        let kind = match evidence["kind"].as_str() {
            Some("primitive_conformance") => "primitive-conformance",
            Some("syscall_conformance") => "syscall-conformance",
            Some("platform_premise") => "unsupported-platform-premise",
            Some("state_contract" | "managed_region_update") if evidence["struct_impl_hash"].is_string() => {
                let structure = field(evidence, "struct_impl_hash")?;
                let hash = field(evidence, "implementation_hash")?;
                let contract_hash = field(evidence, "contract_hash")?;
                failures.push(json!({
                    "kind": if evidence["kind"] == "managed_region_update" {
                        "unsupported-managed-publication"
                    } else {
                        "unsupported-state-contract"
                    },
                    "function": function(package, report, evidence)?,
                    "structure": row(package, "structures", structure)?,
                    "contract": contract(package, report, hash, contract_hash)?,
                    "evidence": evidence,
                }));
                continue;
            }
            _ => continue,
        };
        failures.push(resolved_failure(
            package,
            report,
            evidence,
            kind,
            "provided",
            field(evidence, "contract_hash")?,
            evidence,
        )?);
    }
    for check in report["checks"].as_array().into_iter().flatten() {
        let alias = field(check, "function")?;
        let identity = &report["identities"][alias];
        for (role, pin) in [
            ("public_or_required", "required_or_public_contract_hash"),
            ("provided", "provided_contract_hash"),
        ] {
            let domain = if role == "provided" {
                "provided"
            } else {
                "public"
            };
            let evidence = &check["domains"][domain];
            if evidence["status"] == "empty" {
                failures.push(resolved_failure(
                    package,
                    report,
                    identity,
                    "empty-domain",
                    role,
                    field(identity, pin)?,
                    evidence,
                )?);
            }
        }
        for obligation in ["body_counterexamples", "refinement_counterexamples"] {
            for evidence in check[obligation].as_array().into_iter().flatten() {
                if !matches!(
                    evidence["status"].as_str(),
                    Some("confirmed-source" | "confirmed-contract")
                ) {
                    continue;
                }
                let kind = field(evidence, "kind")?;
                let (role, failed_contract, comparison, callee) = match kind {
                    "body-postcondition" | "narrowing-range" | "array-bounds" => (
                        "provided",
                        field(identity, "provided_contract_hash")?,
                        None,
                        None,
                    ),
                    "provider-precondition" => (
                        "provided",
                        field(identity, "provided_contract_hash")?,
                        Some(field(identity, "required_or_public_contract_hash")?),
                        None,
                    ),
                    "provider-guarantee" => (
                        "public_or_required",
                        field(identity, "required_or_public_contract_hash")?,
                        Some(field(identity, "provided_contract_hash")?),
                        None,
                    ),
                    "callee-precondition" => {
                        let alias = field(&evidence["invalid_call"], "callee")?;
                        // Bodyless package calls have only a retained interface,
                        // never a local implementation identity.
                        if let Some(key) = evidence["invalid_call"]["interface_hash"].as_str() {
                            let interface = row(package, "interfaces", key)?;
                            let required = field(&evidence["invalid_call"], "required_contract_hash")?;
                            if interface["public_contract_hash"] != required || evidence["status"] != "confirmed-contract" {
                                return Err(super::validation("stale public call witness"));
                            }
                            let mut failure = resolved_failure(package, report, identity, kind, "required", required, evidence)?;
                            failure["required_interface"] = interface.clone();
                            failures.push(failure);
                            continue;
                        }
                        let callee = &report["identities"][alias];
                        (
                            "required",
                            field(callee, "required_or_public_contract_hash")?,
                            None,
                            Some(callee),
                        )
                    }
                    _ => continue,
                };
                let mut failure = resolved_failure(
                    package,
                    report,
                    identity,
                    kind,
                    role,
                    failed_contract,
                    evidence,
                )?;
                if let Some(hash) = comparison {
                    failure["comparison_contract"] = contract(
                        package,
                        report,
                        field(identity, "implementation_hash")?,
                        hash,
                    )?;
                }
                if let Some(callee) = callee {
                    failure["callee"] = function(package, report, callee)?;
                    failure["contract"] = contract(
                        package,
                        report,
                        field(callee, "implementation_hash")?,
                        failed_contract,
                    )?;
                }
                failures.push(failure);
            }
        }
    }
    for row in report["process_cases"].as_array().into_iter().flatten() {
        if row["status"] == "FAILED" || row["status"] == "TIMEOUT" {
            failures.push(resolved_failure(
                package,
                report,
                row,
                "process-case",
                field(row, "contract_role")?,
                field(row, "contract_hash")?,
                row,
            )?);
        }
    }
    Ok(failures)
}

fn resolved_failure(
    package: &Package,
    report: &Value,
    identity: &Value,
    kind: &str,
    role: &str,
    failed_contract: &str,
    evidence: &Value,
) -> Result<Value> {
    Ok(json!({
        "kind": kind, "contract_role": role,
        "function": function(package, report, identity)?,
        "contract": contract(package, report, field(identity, "implementation_hash")?, failed_contract)?,
        "evidence": evidence,
    }))
}

fn field<'a>(row: &'a Value, name: &str) -> Result<&'a str> {
    row[name]
        .as_str()
        .ok_or_else(|| ServerError::new("ToolError", format!("verification report lacks {name}")))
}

fn row<'a>(package: &'a Package, table: &str, hash: &str) -> Result<&'a Value> {
    package.tables[table].get(hash).ok_or_else(|| {
        ServerError::new(
            "ToolError",
            format!("verification refers to absent {table}/{hash}"),
        )
    })
}

fn function(package: &Package, report: &Value, identity: &Value) -> Result<Value> {
    let hash = field(identity, "implementation_hash")?;
    let mut resolved = row(package, "functions", hash)?.clone();
    let signature = field(&resolved, "function_signature_hash")?;
    let mut signature = row(package, "function_signatures", signature)?.clone();
    signature["typed_signature"] = package
        .function_signature(&resolved)
        .map_err(super::validation)?
        .typed;
    let provided = field(&resolved, "provided_contract_hash")?;
    resolved["provided_contract"] = contract(package, report, hash, provided)?;
    resolved["function_signature"] = signature;
    Ok(resolved)
}

fn contract(package: &Package, report: &Value, implementation: &str, hash: &str) -> Result<Value> {
    let mut resolved = row(package, "contracts", hash)?.clone();
    resolved["rules"] = json!(package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == hash)
        .collect::<Vec<_>>());
    if let Some(ir) = report["contract_ir"][implementation].get(hash) {
        resolved["ir"] = ir.clone();
    }
    Ok(resolved)
}

/// Join a modular counterexample to this request's independently checked target
/// selections. Never add a concrete implementation to the caller proof input.
pub(super) fn bind_forwarded_failures(
    program: &super::Program, upgrade: Option<&Value>, failures: &mut [Value],
) -> Result<()> {
    for failure in failures {
        let evidence = &failure["evidence"];
        let Some(slots) = evidence.get("forwarded_slots") else { continue };
        let call = evidence.get("public_call").unwrap_or(&evidence["invalid_call"]);
        let function = &failure["function"];
        let source = &function["canonical_body"]["body"]["statements"][0]["value"];
        let reference = &source["reference"];
        let parameters = &function["function_signature"]["typed_signature"]["parameters"];
        let expected = source["arguments"].as_array().ok_or_else(|| super::validation("missing forwarded operands"))?
            .iter().map(|a| {
                let id = a["id"].as_u64().filter(|_| a["kind"] == "binding")
                    .ok_or_else(|| super::validation("invalid forwarded binding"))?;
                Ok(json!(["var", field(&parameters[id as usize], "name")?]))
            }).collect::<Result<Vec<_>>>()?;
        if evidence["status"] != "confirmed-contract" || source["kind"] != "package_call"
            || reference["required_interface_hash"] != call["interface_hash"]
            || reference["required_contract_hash"] != call["required_contract_hash"]
            || slots.as_array() != Some(&expected)
        {
            return Err(super::validation("changed forwarded counterexample site"));
        }
        let selections = upgrade.filter(|gate| gate["ok"] == true)
            .and_then(|gate| gate["checks"].as_array()).into_iter().flatten()
            .filter(|check| check["caller_package"] == program.name
                && check["caller_impl_hash"] == function["impl_hash"]
                && check["call_site"] == "/canonical_body/body/statements/0/value"
                && check["package_slot"] == reference["package_slot"]
                && check["qualified_interface"] == reference["qualified_interface"]
                && check["required_interface_hash"] == call["interface_hash"]
                && check["required_contract_hash"] == call["required_contract_hash"]
                && check["function_signature_hash"] == reference["function_signature_hash"])
            .map(|check| check["verification_context_hash"].as_str()
                .ok_or_else(|| super::validation("missing provider context")))
            .collect::<Result<BTreeSet<_>>>()?;
        if selections.is_empty() {
            return Err(super::validation("missing selected forwarded counterexample provider"));
        }
        failure["provider_contexts"] = json!(selections);
    }
    Ok(())
}

#[test]
fn read_failure_keeps_the_selected_predicate_and_role() -> Result<()> {
    use super::{read_prefix, syscall_contracts};

    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let id = "ac".repeat(32);
    let pin = "db".repeat(32);
    let typed = json!({"safety":"safe","parameters":[
        {"name":"stream","type":{"borrow":"exclusive","type":{"struct_impl_hash":"12".repeat(32)}}},
        {"name":"payload","type":"&mut [U8]"}],
        "result":{"result":[{"constant_hash":"23".repeat(32)},{"constant_hash":"34".repeat(32)}]}});
    let signature = package.stage_function_signature(&typed).map_err(super::validation)?;
    package.tables.get_mut("functions").unwrap().insert(id.clone(), json!({
        "function_signature_hash":signature,"provided_contract_hash":pin,
    }));
    package.tables.get_mut("contracts").unwrap().insert(pin.clone(), json!({"contract_hash":pin}));
    let rule = json!({"kind":"ensures","predicate":"read_writes_prefix(payload)","contract_hash":pin});
    package.tables.get_mut("contract_rules").unwrap().insert("ef".repeat(32), rule.clone());
    assert_eq!(read_prefix::destination([&rule, &rule].into_iter()), Some("payload"));
    assert_eq!(read_prefix::destination(std::iter::empty()), None);
    for other in [
        json!({"kind":"ensures","predicate":"read_writes_prefix(stream)"}),
        json!({"kind":"requires","predicate":"read_writes_prefix(payload)"}),
        json!({"kind":"ensures","predicate":"read_writes_prefix(payload[0])"}),
    ] {
        assert_eq!(read_prefix::destination([&rule, &other].into_iter()), None);
    }

    let rejected = json!({"status":"REJECTED", "kind":"call_refinement",
        "implementation_hash":id, "contract_hash":pin, "predicate":rule["predicate"]});
    let mut reply = json!({"ok":true,"report":{"status":"VERIFIED"}});
    syscall_contracts::attach(&[], &mut reply, std::slice::from_ref(&rejected));
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["message"], "a read writes outside its returned prefix");
    let resolved = failures(&package, &reply["report"])?;
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["kind"], "read-writes-outside-prefix");
    assert_eq!(resolved[0]["contract_role"], "required");
    assert_eq!(resolved[0]["contract"]["rules"][0], rule);
    assert_eq!(resolved[0]["evidence"], rejected);

    let mut accepted = rejected.clone();
    accepted["status"] = json!("PROVED_UNDER_ASSUMPTION");
    for predicate in [json!("abi_result_range(0,1)"), json!("read_writes_prefix()"), Value::Null] {
        let mut other = rejected.clone();
        other["predicate"] = predicate;
        syscall_contracts::attach(&[], &mut reply, &[accepted.clone(), other]);
        assert_eq!(reply["message"], "a syscall outcome domain violates a required contract");
        let resolved = failures(&package, &reply["report"])?;
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0]["kind"], "syscall-result-domain");
    }
    Ok(())
}
