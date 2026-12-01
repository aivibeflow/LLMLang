//! Resolve failed obligations against the exact SPG used for verification.

use super::{Package, Result, ServerError};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn behavioral_checks<'a>(
    package: &'a Package,
    reachable: &BTreeSet<&'a str>,
) -> BTreeMap<&'a str, Vec<Value>> {
    let mut ruled = BTreeSet::new();
    let mut preconditions = BTreeSet::new();
    for rule in package.tables["contract_rules"].values() {
        if rule["kind"] == super::process_contract::KIND {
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
        if let Some(contract) = row["provided_contract_hash"]
            .as_str()
            .filter(|id| ruled.contains(id))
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
    // C09: the slot-contract refinement duties of protocol providers. The
    // check carries the protocol and implementation identities so the
    // refinement job and its evidence are scoped to the exact conformance
    // selection.
    if let Some(implementations) = package.tables.get("protocol_implementations") {
        for row in implementations.values() {
            let (Some(protocol_impl_hash), Some(protocol_hash)) = (
                row["protocol_impl_hash"].as_str(),
                row["protocol_hash"].as_str(),
            ) else {
                continue;
            };
            let Some(protocol) =
                package.tables.get("protocols").and_then(|rows| rows.get(protocol_hash))
            else {
                continue;
            };
            let Some(providers) = row["providers"].as_array() else {
                continue;
            };
            for (slot, provider) in protocol["slots"]
                .as_array()
                .into_iter()
                .flatten()
                .zip(providers)
            {
                let (Some(slot_name), Some(implementation), Some(public)) = (
                    slot["name"].as_str(),
                    provider["impl_hash"].as_str(),
                    slot["public_contract_hash"].as_str(),
                ) else {
                    continue;
                };
                if provider["slot"].as_str() != Some(slot_name)
                    || !reachable.contains(implementation)
                    || !needs_refinement(implementation, public)
                {
                    continue;
                }
                checks.entry(implementation).or_default().push(json!({
                    "kind": "public_refinement", "contract_hash": public,
                    "protocol_hash": protocol_hash,
                    "protocol_impl_hash": protocol_impl_hash,
                    "protocol_slot": slot_name,
                    "struct_impl_hash": row["struct_impl_hash"],
                }));
            }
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
            let mut check = json!({
                "kind": "callee_precondition", "contract_hash": contract, "callee_impl_hash": callee,
            });
            // C10: a dynamic slot call's caller-side precondition is the
            // slot contract's requires clause, asserted at the dispatch
            // site by the state verifier (the caller is in the state
            // scope); the scalar contour never walks the record body.
            if call.get("protocol_impl_hash").is_some() {
                check["dispatch"] = json!(true);
            }
            checks.entry(caller).or_default().push(check);
        }
        // C10: a dynamic slot call's required contract is the slot's
        // public contract, whose refinement per provider the C09
        // protocol-conformance duty already proves as a public_refinement
        // check over the same (implementation, contract) pair; the
        // call_refinement duplicate is suppressed.
        if call.get("protocol_impl_hash").is_none() && needs_refinement(callee, contract) {
            checks.entry(callee).or_default().push(json!({
                "kind": "call_refinement", "contract_hash": contract, "caller_impl_hash": caller,
            }));
        }
    }
    checks
}

pub(super) fn failures(package: &Package, report: &Value) -> Result<Vec<Value>> {
    let mut failures = Vec::new();
    for evidence in report["syscall_checks"].as_array().into_iter().flatten() {
        if evidence["status"] == "REJECTED" {
            let role = match field(evidence, "kind")? {
                "public_refinement" => "public",
                "call_refinement" => "required",
                _ => "provided",
            };
            failures.push(resolved_failure(
                package, report, evidence, "syscall-result-domain", role,
                field(evidence, "contract_hash")?, evidence,
            )?);
        }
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
    for evidence in report["unsupported"].as_array().into_iter().flatten() {
        let kind = match evidence["kind"].as_str() {
            Some("primitive_conformance") => "primitive-conformance",
            Some("syscall_conformance") => "syscall-conformance",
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
                    "body-postcondition" | "narrowing-range" => (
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
    failures.extend(state_failures(package, report)?);
    Ok(failures)
}

/// Resolve the state-contract verification failures (C05): every confirmed
/// witness names the exact function, structure revision, violated contract
/// and rule, the boundary, and the affected fields or roles; a proven
/// contradiction names the contract and its rules; an unknown static
/// compatibility result is a failure, not a silent success.
fn state_failures(package: &Package, report: &Value) -> Result<Vec<Value>> {
    let mut failures = Vec::new();
    let Some(state) = report["state_checks"].as_object() else {
        return Ok(failures);
    };
    let empty = Vec::new();
    for check in state.get("functions").and_then(Value::as_array).unwrap_or(&empty) {
        for witness in check
            .get("witnesses")
            .and_then(Value::as_array)
            .unwrap_or(&empty)
        {
            if witness["status"] != "confirmed-contract" {
                continue;
            }
            let kind = match witness["kind"].as_str() {
                Some("invariant") => "state-invariant",
                Some("transition") => "state-transition",
                Some("arithmetic") => "state-arithmetic",
                _ => continue,
            };
            let identity = json!({
                "implementation_hash": check["impl_hash"],
            });
            if kind == "state-arithmetic" {
                let provided = field(&identity, "implementation_hash")?;
                let provided = package.tables["functions"][provided]["provided_contract_hash"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                failures.push(json!({
                    "kind": kind, "contract_role": "provided",
                    "function": function(package, report, &identity)?,
                    "contract": contract(package, report,
                                         field(&identity, "implementation_hash")?, &provided)?,
                    "evidence": witness,
                }));
                continue;
            }
            let contract = field(witness, "contract_hash")?;
            failures.push(json!({
                "kind": kind, "contract_role": "state",
                "function": function(package, report, &identity)?,
                "contract": state_contract(package, contract)?,
                "structure": state_structure(package, report, contract)?,
                "rule": rule(package, contract, field(witness, "rule_hash")?)?,
                "boundary": witness["boundary"].clone(),
                "affected": witness["paths"].clone(),
                "before": witness["before"].clone(),
                "after": witness["after"].clone(),
                "evidence": witness,
            }));
        }
    }
    for probe in state
        .get("compatibility")
        .and_then(Value::as_array)
        .unwrap_or(&empty)
    {
        let mode = probe["mode"].as_str().unwrap_or("static");
        match probe["status"].as_str() {
            Some("contradiction") => {
                let contract = field(probe, "compatibility")?;
                failures.push(json!({
                    "kind": "state-contradiction", "contract_role": "state",
                    "contract": state_contract(package, contract)?,
                    "compatibility_mode": mode,
                    "evidence": probe,
                }));
            }
            Some("unknown") | Some("unreported") | None if mode == "static" => {
                let contract = field(probe, "compatibility")?;
                failures.push(json!({
                    "kind": "state-compatibility-unknown", "contract_role": "state",
                    "contract": state_contract(package, contract)?,
                    "compatibility_mode": mode,
                    "evidence": probe,
                }));
            }
            _ => {}
        }
    }
    Ok(failures)
}

/// The stored state contract row with its rules.
fn state_contract(package: &Package, hash: &str) -> Result<Value> {
    let mut resolved = row(package, "contracts", hash)?.clone();
    resolved["rules"] = json!(package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == hash)
        .collect::<Vec<_>>());
    Ok(resolved)
}

/// The structure revision a state contract violation affected: the revision
/// whose declaration attaches the contract, or — for a domain contract,
/// which no declaration attaches — the admitted region aggregate (C07).
fn state_structure(package: &Package, report: &Value, contract: &str) -> Result<Value> {
    if let Some(row) = package
        .tables["structures"]
        .values()
        .find(|row| row["contract_hash"].as_str() == Some(contract))
    {
        return Ok(row.clone());
    }
    let region = report["state_checks"]["region_contracts"]
        .get(contract)
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ServerError::new(
                "ToolError",
                format!("verification refers to no structure for {contract}"),
            )
        })?;
    package
        .tables["structures"]
        .get(region)
        .cloned()
        .ok_or_else(|| {
            ServerError::new(
                "ToolError",
                format!("verification refers to absent structures/{region}"),
            )
        })
}

fn rule(package: &Package, contract: &str, rule: &str) -> Result<Value> {
    package
        .tables["contract_rules"]
        .values()
        .find(|row| {
            row["contract_hash"].as_str() == Some(contract)
                && row["rule_hash"].as_str() == Some(rule)
        })
        .cloned()
        .ok_or_else(|| {
            ServerError::new(
                "ToolError",
                format!("verification refers to absent contract_rules/{rule}"),
            )
        })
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
