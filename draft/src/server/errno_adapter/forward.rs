//! Identity elimination for an ordinary scalar return of an exact public call.
//! No arithmetic interpretation of the opaque errno predicate is needed.
use super::*;

// Close, dup and fsync all take and return an I32. Only the exact
// postcondition distinguishes their roles, regardless of export spelling.
fn operation(package: &Package, contract: &str) -> Option<Op> {
    [
        Op::Close,
        Op::Seek,
        Op::Dup,
        Op::Dup3,
        Op::Fsync,
        Op::Ftruncate,
        Op::Fchmod,
    ]
    .into_iter()
    .find(|op| {
        package.tables["contract_rules"].values().any(|r| {
            r["contract_hash"] == contract
                && r["kind"] == "ensures"
                && r["predicate"] == op.predicate()
        })
    })
}

/// The entire typed body must forward the incoming arguments and both
/// outcomes. Its public proof depends on no concrete implementation.
pub(crate) fn proof(package: &Package, row: &Value) -> Result<Option<Value>> {
    let tail = &row["canonical_body"]["body"]["statements"][0]["value"];
    let reference = &tail["reference"];
    if tail["kind"] != "package_call"
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
    {
        return Ok(None);
    }
    let Some(op) = reference["required_contract_hash"]
        .as_str()
        .and_then(|hash| operation(package, hash))
    else {
        return Ok(None);
    };
    let call: PackageCall = serde_json::from_value(reference.clone())?;
    call.validate().map_err(validation)?;
    changes::exact_package_requirement_admission(package)(&call).map_err(validation)?;
    let provided = &call.required_contract_hash;
    if row["function_signature_hash"] != call.function_signature_hash
        || row["provided_contract_hash"] != *provided
    {
        return Err(validation(
            "errno forwarding requires the identical public signature and contract",
        ));
    }
    let sig = llmlang_spg::resolve_function_signature(
        &package.manifest,
        &call.function_signature_hash,
        op.signature(),
    )
    .map_err(validation)?;
    let rule = public_rule(package, op, provided)?;
    let args: Vec<_> = sig.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing errno parameters"))?
        .iter()
        .map(|p| json!(["var", p["name"]]))
        .collect();
    let ir = unified_source::proof_ir(package, row)?;
    if ir != json!([["return", {"package_call":call, "arguments":args}]]) {
        return Err(validation(
            "errno forwarding requires one unchanged return and ordered parameters",
        ));
    }
    let mut certificate = json!({"caller_impl_hash":row["impl_hash"],"required":call,
        "rule_hash":rule,"predicate":op.predicate(),"projection":ir});
    certificate["query_hash"] = json!(hash(&(
        "llmlang-public-errno-forward/v1",
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &certificate
    ))?);
    Ok(Some(certificate))
}

/// Replay the actual adapter and slot checks independently of the caller.
pub(crate) fn selected(
    server: &Server,
    provider: &Program,
    implementation: &str,
    call: &PackageCall,
    interface: &str,
    public: &str,
    target: native::Target<'_>,
) -> Result<Value> {
    call.validate().map_err(validation)?;
    let binding =
        publication::select_package_binding(provider, call, &call.qualified_interface, target)?;
    let function = &provider.tables["functions"][binding.implementation_hash];
    let package = provider.package();
    if target != TARGET
        || provider.name != call.package_slot
        || binding.interface_hash != interface
        || binding.implementation_hash != implementation
        || !covers(function)
        || interface != call.required_interface_hash
        || public != call.required_contract_hash
        || function["provided_contract_hash"] != public
        || function["function_signature_hash"] != call.function_signature_hash
        || Some(
            Op::decode(&function["canonical_body"])
                .map_err(validation)?
                .0,
        ) != operation(&package, public)
    {
        return Err(validation("changed public errno provider or signature"));
    }
    let roots = BTreeSet::from([implementation]);
    let members = publication::verification_members(server, provider, target, &roots)?;
    let deps = server.selected_providers(&members)?;
    let package = server.combine_selected(provider, &deps)?;
    let plan = server.prepare_selected_backend(
        "verify",
        provider,
        &package,
        Some(&roots),
        &deps,
        false,
    )?;
    let unsupported = plan.unsupported.iter().collect::<Vec<_>>();
    let response = server.check_plan("verify", &plan, &package, provider, &unsupported)?;
    if response["ok"] != true {
        return Err(validation("selected errno verification failed"));
    }
    let report = &response["report"];
    let mut evidence = Value::Null;
    for (section, status) in [
        ("syscall_checks", "PROVED_UNDER_ASSUMPTION"),
        ("pointer_origin_checks", "VERIFIED"),
    ] {
        for kind in ["body_conformance", "public_refinement"] {
            let mut rows = report[section]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| {
                    r["implementation_hash"] == implementation
                        && r["kind"] == kind
                        && r["contract_hash"] == public
                        && (kind != "public_refinement" || r["interface_hash"] == interface)
                });
            let check = rows
                .next()
                .ok_or_else(|| validation(format!("missing errno {section} {kind}")))?;
            if rows.next().is_some()
                || check["status"] != status
                || check["errno_adapter"]["status"] != "CHECKED_CONDITIONAL"
                || (!evidence.is_null() && evidence != check["errno_adapter"])
            {
                return Err(validation("inconsistent selected errno proof"));
            }
            evidence = check["errno_adapter"].clone();
        }
    }
    Ok(evidence)
}
