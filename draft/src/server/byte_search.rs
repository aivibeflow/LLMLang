//! Check the canonical shared byte search used by stdlib.first_byte.
use super::{changes, unified_source, validation, Package, Result};
use llmlang_spg::canonical_ast::ScalarBody;
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "Option<USize>"
        && signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                matches!(parameters.as_slice(), [bytes, needle]
                if bytes["type"] == "ByteSlice" && needle["type"] == "U8")
            })
}

pub(super) fn matches_rule(signature: &Value, rule: &Value) -> bool {
    let bytes = signature["parameters"][0]["name"].as_str();
    let needle = signature["parameters"][1]["name"].as_str();
    matches!((bytes, needle), (Some(bytes), Some(needle))
        if rule["kind"] == "ensures" && rule["check_boundary"].is_null()
            && rule["predicate"] == format!("first_byte({bytes}, {needle})"))
}

pub(super) fn check(
    package: &Package,
    signature: &Value,
    body: &ScalarBody,
    provided: &str,
) -> Result<()> {
    changes::check_exact_function_contract(package, provided)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == provided);
    if !matches!((rules.next(), rules.next()), (Some(rule), None) if matches_rule(signature, rule))
    {
        return Err(validation("byte search requires the exact first_byte rule"));
    }

    if signature["result"] != body.result.unified_annotation().map_err(validation)?
        || body != &llmlang_spg::named_function_text::byte_search_body()
    {
        return Err(validation(
            "byte search requires the exact unit-step scan and first-match exit",
        ));
    }
    Ok(())
}

pub(super) fn check_row(package: &Package, row: &Value, signature: &Value) -> Result<()> {
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte search contract"))?;
    check(
        package,
        signature,
        &unified_source::decode_row(package, row)?.body,
        provided,
    )
}

pub(super) fn lower(signature: &Value) -> Result<syn::Block> {
    let parse = |index: usize| -> Result<syn::Ident> {
        syn::parse_str(
            signature["parameters"][index]["name"]
                .as_str()
                .ok_or_else(|| validation("missing byte search parameter"))?,
        )
        .map_err(validation)
    };
    let bytes = parse(0)?;
    let needle = parse(1)?;
    Ok(syn::parse_quote!({
        let (__bytes, __needle) = (#bytes, #needle);
        Ok(__bytes.iter().position(|&byte| byte == __needle).map(|index| index as u64))
    }))
}
