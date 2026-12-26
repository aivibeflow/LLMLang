//! Check stdlib.append_byte and its synchronous complete-slice reborrow.
use super::{changes, unified_source, validation, Package, Result};
use super::obligations::ResolvedCall;
use llmlang_spg::canonical_ast::{Expression, ScalarBody, Statement};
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
    let leaf = llmlang_spg::named_function_text::byte_update_body();
    if body == &leaf { return Ok(None); }
    let Some(Statement::Let { initializer: Expression::DirectCall { reference, .. }, .. }) =
        body.statements.first() else {
        return Err(validation("expected an exclusive initialized-byte update"));
    };
    if body != &llmlang_spg::named_function_text::borrowed_update_body(reference.clone()) {
        return Err(validation("expected a complete byte reborrow followed by its guarded checked sum"));
    }
    let row = package.tables["functions"].get(&reference.impl_hash)
        .ok_or_else(|| validation("missing local byte update provider"))?;
    let target = llmlang_spg::semantic_identity::SemanticFunction::from_row(&reference.impl_hash, row)
        .map_err(validation)?;
    let declaration = package.function_signature(row).map_err(validation)?;
    super::native::check_direct_target(row)?;
    if target.named_text.is_none() || target.provided_contract_hash != reference.required_contract_hash
        || declaration.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || declaration.typed.get("safety").is_some() || declaration.typed.get("type_parameters").is_some()
        || !covers(&declaration.typed) || unified_source::decode_row(package, row)?.body != leaf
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
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte update contract"))?;
    check(
        package,
        signature,
        &unified_source::decode_row(package, row)?.body,
        provided,
    )
}

pub(super) fn lower(signature: &Value, provider: Option<&ResolvedCall>) -> Result<syn::Block> {
    let parse = |index: usize| -> Result<syn::Ident> {
        syn::parse_str(
            signature["parameters"][index]["name"]
                .as_str()
                .ok_or_else(|| validation("missing byte update parameter"))?,
        )
        .map_err(validation)
    };
    let bytes = parse(0)?;
    let index = parse(1)?;
    let value = parse(2)?;
    if let Some(provider) = provider {
        let writer = super::native::source_symbol(&provider.callee_impl_hash);
        return Ok(syn::parse_quote!({
            let (__bytes, __index, __byte) = (#bytes, #index, #value);
            let __next = #writer(&mut __bytes[..], __index, 0u8)?;
            if __next != __index {
                let __slot = __bytes.get_mut(__index as usize).ok_or(LlmlangError::InvalidInput)?;
                *__slot = (*__slot).checked_add(__byte).ok_or(LlmlangError::ArithmeticOverflow)?;
            }
            Ok(__next)
        }));
    }
    Ok(syn::parse_quote!({
        let (__bytes, __index, __value) = (#bytes, #index, #value);
        if __index < __bytes.len() as u64 {
            __bytes[__index as usize] = __value;
            Ok(__index + 1)
        } else {
            Ok(__index)
        }
    }))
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
