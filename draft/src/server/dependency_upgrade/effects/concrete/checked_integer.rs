//! ADR-047 checked integral providers. This classifies the integral leaf,
//! never an implicit truncation or permission to call it on a raw F80.
use super::*;
use crate::float_verification::{integral_conversion, IntegralConversion};

pub(super) fn covers(package: &Package, row: &Value) -> Result<bool> {
    let body = &row["canonical_body"]["body"];
    if body["parameters"] != json!(["f80"])
        || !body["result"]
            .as_str()
            .is_some_and(|s| s.starts_with("Option<"))
        || !body["statements"].is_array()
    {
        return Ok(false);
    }
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(unsupported)?;
    Ok(
        integral_conversion(package, row, contract)? == Some(IntegralConversion::Checked)
            && package.tables["contract_rules"]
                .values()
                .filter(|rule| rule["contract_hash"] == contract)
                .count()
                == 1,
    )
}

// Include intermediates even when they are wider than the returned payload.
// The canonical reader validates node shape. Close the operation vocabulary
// independently so a new call or instruction cannot inherit this profile.
pub(super) fn effects(body: &Value, features: &mut Features) -> Result<()> {
    fn walk(value: &Value, features: &mut Features) -> Result<()> {
        if let Some(nodes) = value.as_array() {
            for node in nodes {
                walk(node, features)?;
            }
        } else if let Some(node) = value.as_object() {
            match value["kind"].as_str().ok_or_else(unsupported)? {
                "i64" => scalar("I64", features)?,
                "f80_significand" => scalar("U64", features)?,
                "let" | "binding" | "if" | "return" | "some_integer" | "option_none"
                | "integer" | "compare" | "logical_or" | "logical_and" | "word_cast"
                | "bitwise_and" | "bitwise_xor" | "dynamic_word_shift" | "checked_arithmetic"
                | "f80_sign_exponent" => (),
                _ => return Err(unsupported()),
            }
            for (key, child) in node {
                if matches!(key.as_str(), "source" | "target" | "payload" | "ty") {
                    let ty = child.as_str().ok_or_else(unsupported)?;
                    if ty != "bool" {
                        scalar(&ty.to_ascii_uppercase(), features)?;
                    }
                }
                walk(child, features)?;
            }
        }
        Ok(())
    }
    let payload = body["result"]
        .as_str()
        .and_then(|s| s.strip_prefix("Option<"))
        .and_then(|s| s.strip_suffix('>'))
        .ok_or_else(unsupported)?;
    features.insert("lang.type.f80");
    scalar(payload, features)?;
    walk(&body["statements"], features)
}

pub(super) fn prove(
    server: &Server,
    owner: &Program,
    root: &str,
    public: &str,
    deps: &BTreeMap<String, &Program>,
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
        true,
    )?;
    if !plan.unsupported.is_empty() {
        return Err(unsupported());
    }
    let result = server.check_plan("verify", &plan, &package, None, &[])?;
    let report = &result["report"];
    let checks = report["floating_checks"]
        .as_array()
        .ok_or_else(unsupported)?;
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
    Ok(json!({"floating_checks": evidence, "solver": report["floating_solver"]}))
}
