//! Check initialized-prefix writes and synchronous complete-slice loans.
use super::{changes, unified_source, validation, Package, Result};
use super::obligations::ResolvedCall;
use llmlang_spg::canonical_ast::{byte_scan, ScalarBody};
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "USize"
        && signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                matches!(parameters.as_slice(), [bytes, index, value]
                    if bytes["type"] == "&mut [U8]" && index["type"] == "USize" && value["type"] == "U8")
            })
}

pub(super) fn matches_rule(signature: &Value, rule: &Value) -> bool {
    let parameters = &signature["parameters"];
    let names = (
        parameters[0]["name"].as_str(),
        parameters[1]["name"].as_str(),
        parameters[2]["name"].as_str(),
    );
    matches!(names, (Some(bytes), Some(index), Some(value))
        if rule["kind"] == "ensures" && rule["check_boundary"].is_null()
            && rule["predicate"] == format!("append_initialized_byte({bytes}, {index}, {value})"))
}

pub(super) fn check(
    package: &Package,
    signature: &Value,
    body: &ScalarBody,
    provided: &str,
) -> Result<Option<ResolvedCall>> {
    changes::check_exact_function_contract(package, provided)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == provided);
    if !matches!((rules.next(), rules.next()), (Some(rule), None) if matches_rule(signature, rule))
    {
        return Err(validation(
            "exclusive byte update requires the exact append_initialized_byte rule",
        ));
    }
    if byte_scan::guarded_write(body) { return Ok(None); }
    let (reference, _) = byte_scan::post_call_write(body)
        .ok_or_else(|| validation("expected a complete byte reborrow followed by its guarded checked sum"))?;
    let row = package.tables["functions"].get(&reference.impl_hash)
        .ok_or_else(|| validation("missing local byte update provider"))?;
    let target = llmlang_spg::semantic_identity::SemanticFunction::from_row(&reference.impl_hash, row)
        .map_err(validation)?;
    let declaration = package.function_signature(row).map_err(validation)?;
    super::native::check_direct_target(row)?;
    let leaf = unified_source::decode_row(package, row)?.body;
    if target.named_text.is_none() || target.provided_contract_hash != reference.required_contract_hash
        || declaration.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || declaration.typed.get("safety").is_some() || declaration.typed.get("type_parameters").is_some()
        || !covers(&declaration.typed) || !byte_scan::guarded_write(&leaf)
    {
        return Err(validation("byte reborrow requires the exact named synchronous update leaf"));
    }
    // No recursion or hidden loans: the leaf has one write, no calls,
    // no reference result and no way to retain its exclusive parameter.
    check(package, &declaration.typed, &leaf, &reference.required_contract_hash)?;
    Ok(Some(ResolvedCall {
        callee_impl_hash: reference.impl_hash.clone(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: None,
    }))
}

pub(super) fn check_row(package: &Package, row: &Value, signature: &Value) -> Result<Option<ResolvedCall>> {
    checked_body(package, row, signature).map(|(_, provider)| provider)
}

pub(super) fn checked_body(
    package: &Package,
    row: &Value,
    signature: &Value,
) -> Result<(ScalarBody, Option<ResolvedCall>)> {
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte update contract"))?;
    let body = unified_source::decode_row(package, row)?.body;
    let provider = check(package, signature, &body, provided)?;
    Ok((body, provider))
}

pub(super) fn verified(check: &Value, implementation: &Value, contract: &Value, rule: &Value) -> bool {
    check["status"] == "VERIFIED" && check["kind"] == "body_conformance"
        && implementation.is_string() && check["implementation_hash"] == *implementation
        && contract.is_string() && check["contract_hash"] == *contract
        && rule.is_string() && check["rule_hash"] == *rule
}

pub(super) fn missing_proof<'a>(
    package: &Package, selected: impl Iterator<Item = &'a str>, report: &Value,
) -> Result<bool> {
    let checks = report["sequence_checks"].as_array().map(Vec::as_slice).unwrap_or_default();
    for implementation in selected {
        let row = &package.tables["functions"][implementation];
        if !unified_source::is_unified_row(package, row)
            || row["canonical_body"]["body"]["parameters"][0] != "MutSequence<U8>"
        {
            continue;
        }
        let signature = package.function_signature(row).map_err(validation)?;
        if !covers(&signature.typed) { continue; }
        let provider = check_row(package, row, &signature.typed)?;
        let contract = &row["provided_contract_hash"];
        let rule = package.tables["contract_rules"].values().find(|r| r["contract_hash"] == *contract)
            .ok_or_else(|| validation("missing append rule"))?;
        let pin = Value::String(implementation.to_owned());
        if !checks.iter().any(|receipt| verified(receipt, &pin, contract, &rule["rule_hash"])
            && match &provider {
                None => receipt.get("byte_update_provider").is_none(),
                Some(call) => {
                    let target = &receipt["byte_update_provider"];
                    target["implementation_hash"] == call.callee_impl_hash
                        && target["contract_hash"] == call.required_contract_hash
                        && package.tables["contract_rules"].values().any(|r|
                            r["contract_hash"] == target["contract_hash"] && r["rule_hash"] == target["rule_hash"])
                        && checks.iter().any(|leaf| leaf.get("byte_update_provider").is_none()
                            && verified(leaf, &target["implementation_hash"], &target["contract_hash"], &target["rule_hash"]))
                }
            })
        {
            return Ok(true);
        }
    }
    Ok(false)
}
