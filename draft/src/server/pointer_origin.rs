//! Check selectors that forward raw pointer values from typed parameters.
//!
//! The abstraction retains each parameter's origin and nullness. The
//! supplying context remains responsible for slot validity and lifetime.

use super::{validation, Package, Result};
use serde_json::{json, Value};
use syn::{Block, Expr, Stmt, UnOp};

enum Selector {
    Parameter(usize),
    IfNull {
        parameter: usize,
        null: Box<Selector>,
        nonnull: Box<Selector>,
    },
}

impl Selector {
    fn origin(&self, nulls: [bool; 2]) -> usize {
        match self {
            Self::Parameter(parameter) => *parameter,
            Self::IfNull {
                parameter,
                null,
                nonnull,
            } => {
                let branch = if nulls[*parameter] { null } else { nonnull };
                branch.origin(nulls)
            }
        }
    }
}

fn parameter(expression: &Expr, names: [&str; 2]) -> Option<usize> {
    let Expr::Path(path) = expression else {
        return None;
    };
    if path.qself.is_some() || !path.attrs.is_empty() {
        return None;
    }
    names.iter().position(|name| path.path.is_ident(name))
}

fn tail(block: &Block) -> Option<&Expr> {
    match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(expression), Some(_))] if expression.attrs.is_empty() => {
            expression.expr.as_deref()
        }
        [Stmt::Expr(expression, None)] => Some(expression),
        _ => None,
    }
}

fn selector(expression: &Expr, names: [&str; 2], depth: usize) -> Option<Selector> {
    if depth > 16 {
        return None;
    }
    if let Some(parameter) = parameter(expression, names) {
        return Some(Selector::Parameter(parameter));
    }
    match expression {
        Expr::Paren(expression) if expression.attrs.is_empty() => {
            selector(&expression.expr, names, depth + 1)
        }
        Expr::Block(expression) if expression.attrs.is_empty() && expression.label.is_none() => {
            selector(tail(&expression.block)?, names, depth + 1)
        }
        Expr::If(expression) if expression.attrs.is_empty() => {
            let (test, inverted) = match expression.cond.as_ref() {
                Expr::Unary(test) if test.attrs.is_empty() && matches!(test.op, UnOp::Not(_)) => {
                    (test.expr.as_ref(), true)
                }
                test => (test, false),
            };
            let Expr::Call(call) = test else {
                return None;
            };
            let Expr::Path(callee) = call.func.as_ref() else {
                return None;
            };
            if !call.attrs.is_empty()
                || !callee.attrs.is_empty()
                || callee.qself.is_some()
                || !callee.path.is_ident("c_is_null")
                || call.args.len() != 1
            {
                return None;
            }
            let parameter = parameter(&call.args[0], names)?;
            let yes = selector(tail(&expression.then_branch)?, names, depth + 1)?;
            let no = selector(&expression.else_branch.as_ref()?.1, names, depth + 1)?;
            let (null, nonnull) = if inverted { (no, yes) } else { (yes, no) };
            Some(Selector::IfNull {
                parameter,
                null: Box::new(null),
                nonnull: Box::new(nonnull),
            })
        }
        _ => None,
    }
}

fn select_origin(source: &str, names: [&str; 2]) -> Option<Selector> {
    if source.len() > 8192 || names[0] == names[1] || names.contains(&"c_is_null") {
        return None;
    }
    let body = syn::parse_str::<Block>(source).ok()?;
    selector(tail(&body)?, names, 0)
}

pub(super) fn check(
    package: &Package,
    implementation: &str,
    obligation: &Value,
    rules: &[&Value],
) -> Result<Option<Value>> {
    let version = &package.manifest.language_version;
    let row = &package.tables["functions"][implementation];
    let [rule] = rules else {
        return Ok(None);
    };
    let Some(pred) = rule["predicate"]
        .as_str()
        .filter(|predicate| predicate.starts_with("first_pointer_origin("))
    else {
        return Ok(None);
    };
    if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || row.get("c_import").is_some()
        || obligation["contract_hash"] != row["provided_contract_hash"]
        || !matches!(
            obligation["kind"].as_str(),
            Some("body_conformance" | "public_refinement" | "call_refinement")
        )
        || rule["kind"] != "ensures"
        || !rule["check_boundary"].is_null()
    {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if signature.get("callable_kind").is_some()
        || signature.get("safety").is_some()
        || signature.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let Some([first, second]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Ok(None);
    };
    let Some(result) = signature["result"].as_str() else {
        return Ok(None);
    };
    if llmlang_spg::c_pointer_type(version, result).is_none()
        || first["type"] != result
        || second["type"] != result
    {
        return Ok(None);
    }
    let (Some(first), Some(second)) = (first["name"].as_str(), second["name"].as_str()) else {
        return Ok(None);
    };
    let primary = if pred == format!("first_pointer_origin({first}, {second})") {
        0
    } else if pred == format!("first_pointer_origin({second}, {first})") {
        1
    } else {
        return Ok(None);
    };
    let names = [first, second];
    let Some(selector) = row["canonical_body"]
        .as_str()
        .and_then(|source| select_origin(source, names))
    else {
        return Ok(None);
    };
    let mut evidence = obligation.clone();
    evidence["implementation_hash"] = json!(implementation);
    evidence["rule_hash"] = rule["rule_hash"].clone();
    evidence["predicate"] = rule["predicate"].clone();
    evidence["profile"] = json!("c-pointer-origin/v1");
    evidence["status"] = json!("VERIFIED");
    // All inputs having these nullness bits follow the same branch and
    // return exactly the same origin. Non-null addresses need no abstraction
    // for arithmetic or equality, because neither operation is admitted.
    for nulls in [[false, false], [false, true], [true, false], [true, true]] {
        let expected = if nulls[primary] { 1 - primary } else { primary };
        let observed = selector.origin(nulls);
        if observed != expected {
            evidence["status"] = json!("REJECTED");
            evidence["counterexample"] = json!({
                "null_parameters": names.iter().zip(nulls).filter_map(|(name, null)| null.then_some(name)).collect::<Vec<_>>(),
                "expected_origin": names[expected],
                "actual_origin": names[observed],
            });
            break;
        }
    }
    Ok(Some(evidence))
}

pub(super) fn attach(reply: &mut Value, checks: Vec<Value>) {
    if checks.is_empty() {
        return;
    }
    if checks.iter().any(|check| check["status"] == "REJECTED") {
        reply["ok"] = json!(false);
        reply["report"]["status"] = json!("REJECTED");
        reply["message"] = json!("a C pointer selector returned the wrong parameter origin");
    } else if reply["ok"] == true {
        match reply["report"]["status"].as_str() {
            Some("NO_OBLIGATIONS") => reply["report"]["status"] = json!("VERIFIED"),
            Some("ASSUMPTIONS_RECORDED") => reply["report"]["status"] = json!("PARTIALLY_VERIFIED"),
            _ => {}
        }
    }
    reply["report"]["pointer_origin_checks"] = json!(checks);
}
