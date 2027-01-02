//! Prove both boundaries of a closed leaf in the exact selected backend.
use super::*;

pub(in crate::dependency_upgrade) fn prove_sequence_leaf(
    server: &Server,
    owner: &Program,
    root: &str,
    public: &str,
    interface: &str,
) -> Result<Value> {
    prove(
        server,
        owner,
        root,
        public,
        interface,
        &BTreeMap::new(),
        &Subject::ByteSearch,
    )
}

// One implementation can back several public names and targets. Match
// every binding with its own refinement before selecting the caller's.
// Multiple targets for one interface must have identical proof rows.
fn sequence_refinement<'a>(
    package: &Package,
    root: &str,
    public: &str,
    interface: &str,
    checks: &'a [Value],
) -> Result<&'a Value> {
    let mut expected = BTreeMap::<&str, (usize, Option<&Value>)>::new();
    for binding in package.tables["bindings"]
        .values()
        .filter(|b| b["impl_hash"] == root)
    {
        let id = binding["interface_hash"].as_str().ok_or_else(unsupported)?;
        let api = package.tables["interfaces"]
            .get(id)
            .ok_or_else(unsupported)?;
        if api["public_contract_hash"] != public
            || api["function_signature_hash"]
                != package.tables["functions"][root]["function_signature_hash"]
        {
            return Err(unsupported());
        }
        expected.entry(id).or_default().0 += 1;
    }
    for check in checks {
        let id = check["interface_hash"].as_str().ok_or_else(unsupported)?;
        let (remaining, first) = expected.get_mut(id).ok_or_else(unsupported)?;
        if *remaining == 0
            || check["kind"] != "public_refinement"
            || first.replace(check).is_some_and(|prior| prior != check)
        {
            return Err(unsupported());
        }
        *remaining -= 1;
    }
    if expected.values().any(|(remaining, _)| *remaining != 0) {
        return Err(unsupported());
    }
    expected
        .get(interface)
        .and_then(|(_, proof)| *proof)
        .ok_or_else(unsupported)
}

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
    let result = server.check_plan("verify", &plan, &package, owner, &[])?;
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
        || checks.iter().any(|c| {
            c["implementation_hash"] != root
                || c["contract_hash"] != public
                || c["status"] != "VERIFIED"
                || c.get("primitive_assumptions").is_some()
        })
    {
        return Err(unsupported());
    }
    // Receipt reuse is a property of this run, not the proof context.
    let mut evidence = checks.to_vec();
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
            let [body, refinements @ ..] = evidence.as_slice() else {
                return Err(unsupported());
            };
            if body["kind"] != "body_conformance"
                || !body["history_query_digest"].is_string()
                || evidence.iter().any(|c| {
                    c["rule_hash"] != rule["rule_hash"] || !c["solver"]["fingerprint"].is_object()
                })
            {
                return Err(unsupported());
            }
            let selected = sequence_refinement(&package, root, public, interface, refinements)?;
            // The same verified query can run once for both boundaries.
            // Preserve the query digest and solver identity across receipts.
            let selected: Vec<_> = [body, selected]
                .into_iter()
                .map(|c| {
                    json!({
                        "kind": c["kind"], "rule": c["rule_hash"], "solver": c["solver"],
                        "query": c["history_query_digest"], "interface": c["interface_hash"]
                    })
                })
                .collect();
            Ok(json!({"sequence_checks": selected}))
        }
        _ => {
            if evidence.len() != 2
                || !["body_conformance", "public_refinement"]
                    .iter()
                    .all(|kind| evidence.iter().any(|c| c["kind"] == *kind))
            {
                return Err(unsupported());
            }
            Ok(json!({"floating_checks": evidence, "solver": report["floating_solver"]}))
        }
    }
}
