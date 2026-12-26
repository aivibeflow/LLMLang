//! Prove both boundaries of a closed leaf in the exact selected backend.
use super::*;

pub(in crate::dependency_upgrade::effects) fn prove(
    server: &Server,
    owner: &Program,
    root: &str,
    public: &str,
    interface: &str,
    deps: &BTreeMap<String, &Program>,
    subject: &Subject,
) -> Result<Value> {
    if !deps.is_empty() || owner.tables["functions"][root]["provided_contract_hash"] != public {
        return Err(unsupported());
    }
    let package = owner.package();
    let plan = server.prepare_selected_backend(
        "verify",
        owner,
        &package,
        Some(&BTreeSet::from([root])),
        deps,
        matches!(subject, Subject::CheckedInteger),
    )?;
    if !plan.unsupported.is_empty() {
        return Err(unsupported());
    }
    let result = server.check_plan("verify", &plan, &package, None, &[])?;
    let report = &result["report"];
    let family = match subject {
        Subject::ByteSearch => "sequence_checks",
        Subject::CheckedInteger => "floating_checks",
        _ => return Err(unsupported()),
    };
    let checks = report[family].as_array().ok_or_else(unsupported)?;
    if result["ok"] != true
        || report["status"] != "VERIFIED"
        || report["primitive_boundaries"]
            .as_array()
            .is_none_or(|a| !a.is_empty())
        || checks.len() != 2
        || !["body_conformance", "public_refinement"]
            .iter()
            .all(|kind| {
                checks.iter().any(|c| {
                    c["kind"] == *kind
                        && c["implementation_hash"] == root
                        && c["contract_hash"] == public
                        && c["status"] == "VERIFIED"
                        && c.get("primitive_assumptions").is_none()
                })
            })
    {
        return Err(unsupported());
    }
    // Receipt reuse is a property of this run, not the proof context.
    let mut evidence = checks.clone();
    for check in &mut evidence {
        check
            .as_object_mut()
            .ok_or_else(unsupported)?
            .remove("reused");
    }
    match subject {
        Subject::ByteSearch => {
            let rule = package.tables["contract_rules"]
                .values()
                .find(|r| r["contract_hash"] == public)
                .ok_or_else(unsupported)?;
            if evidence.iter().any(|c| {
                c["rule_hash"] != rule["rule_hash"]
                    || (c["kind"] == "body_conformance" && !c["history_query_digest"].is_string())
                    || (c["kind"] == "public_refinement" && c["interface_hash"] != interface)
                    || !c["solver"]["fingerprint"].is_object()
            }) {
                return Err(unsupported());
            }
            // The same verified query can run once for both boundaries.
            // Preserve the query digest and solver identity across receipts.
            let selected: Vec<_> = evidence
                .iter()
                .map(|c| {
                    json!({
                        "kind": c["kind"], "rule": c["rule_hash"], "solver": c["solver"],
                        "query": c["history_query_digest"], "interface": c["interface_hash"]
                    })
                })
                .collect();
            Ok(json!({"sequence_checks": selected}))
        }
        _ => Ok(json!({"floating_checks": evidence, "solver": report["floating_solver"]})),
    }
}
