//! Closed, Copy enum leaf operations with scalar-only contracts.
use super::{
    changes, native, native_constant, validation, FunctionSignature, NamedFunctionText, Package,
    Result,
};
use llmlang_spg::{
    constant::{Declaration, Variant},
    named_function_text::nominal::{self, Body, Leaf, Operation},
    structure::CopyPolicy,
};
use serde_json::{json, Value};

pub(crate) fn project(
    package: &Package,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: (&str, &str),
) -> Result<(NamedFunctionText, Body, Vec<Variant>)> {
    if target != native::LINUX_X86_64
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation("unsupported nominal enum edition or target"));
    }
    changes::check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == provided)
        .collect::<Vec<_>>();
    super::proof::check_clauses(&sig.typed, &rules)?;
    let (text, body) = nominal::project(&sig.typed, source).map_err(validation)?;
    let Declaration::Enum {
        variants,
        copy_policy: CopyPolicy::Copyable,
    } = native_constant::declaration(package, &body.constant_hash)?
    else {
        return Err(validation("expected a Copyable closed enum"));
    };
    llmlang_spg::structure::variant_layout(&variants).map_err(validation)?;
    body.check(&variants).map_err(validation)?;
    Ok((text, body, variants))
}

pub(crate) fn checked(package: &Package, row: &Value) -> Result<(Body, Vec<Variant>)> {
    let sig = package.function_signature(row).map_err(validation)?;
    let (text, body, variants) = project(
        package,
        &sig,
        row["provided_contract_hash"].as_str().ok_or_else(bad)?,
        row["named_text"]["text"].as_str().ok_or_else(bad)?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if serde_json::to_value(text)? != row["named_text"]
        || body.ast().map_err(validation)? != row["canonical_body"]
    {
        return Err(bad());
    }
    Ok((body, variants))
}
fn bad() -> crate::ServerError {
    validation("invalid nominal enum projection")
}

// Universal Boolean choices span precisely the declared variants. A private
// payload tuple is shared only by guards and fallback of the same variant.
// Constructor completion is unobservable to source predicates.
pub(super) fn proof(package: &Package, row: &Value, sig: &Value) -> Result<(Value, Value)> {
    let (body, variants) = checked(package, row)?;
    let inputs = sig["parameters"].as_array().ok_or_else(bad)?;
    let mut prefix = "enum_".to_owned();
    while inputs
        .iter()
        .any(|p| p["name"].as_str().is_some_and(|s| s.starts_with(&prefix)))
    {
        prefix.push('_')
    }
    let mut params = inputs
        .iter()
        .filter_map(|p| nominal::scalar(&p["type"]).map(|t| json!([p["name"], t])))
        .collect::<Vec<_>>();
    let mut path = json!([["return", ["bool", true]]]);
    if let Operation::Match { arms, .. } = body.operation {
        for (i, v) in variants.iter().enumerate().rev() {
            let name = |k: usize| format!("{prefix}{i}_{k}");
            for (k, t) in v.payload.iter().enumerate() {
                params.push(json!([
                    name(k),
                    nominal::scalar(&json!(t)).ok_or_else(bad)?
                ]));
            }
            let mut branch = Value::Null;
            for a in arms.iter().rev().filter(|a| a.variant == v.name) {
                let value = match a.value {
                    Leaf::Parameter(j) => json!(["var", inputs[j]["name"]]),
                    Leaf::Payload(j) => json!(["var", name(j)]),
                    Leaf::Bool(b) => json!(["bool", b]),
                    Leaf::I32(n) => json!(["i32", n]),
                    Leaf::I64(n) => json!(["i64", n]),
                };
                let ret = json!([["return", value]]);
                branch = if let Some(k) = a.guard {
                    json!([["if", ["var", name(k)], ret, branch]])
                } else {
                    ret
                };
            }
            path = if i + 1 == variants.len() {
                branch
            } else {
                let choice = format!("{prefix}choose_{i}");
                params.push(json!([choice, "bool"]));
                json!([["if", ["var", choice], branch, path]])
            };
        }
    }
    Ok((
        json!({"params":params,"result":nominal::scalar(&body.result).unwrap_or("bool")}),
        path,
    ))
}
