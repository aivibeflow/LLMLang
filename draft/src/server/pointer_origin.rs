//! Check selectors that forward raw pointer values from typed parameters.
//!
//! The abstraction retains each parameter's origin and nullness. The
//! supplying context remains responsible for slot validity and lifetime.

use super::{
    primitive_contracts::Boundaries, syscall_contracts::records_call_from, validation, Package,
    Result,
};
use serde_json::{json, Value};
use syn::{Block, Expr, Pat, Stmt, UnOp};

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

const CURRENT_ERRNO: &str = "current_errno_origin()";
const TASK_SLOT: &str = "libc_task_errno_slot";
const THREAD_SLOT: &str = "libc_thread_errno_slot";

fn acquired_slot(statement: &Stmt) -> Option<(&syn::Ident, &'static str)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let Pat::Ident(binding) = &local.pat else {
        return None;
    };
    let init = local.init.as_ref()?;
    let Expr::Call(call) = init.expr.as_ref() else {
        return None;
    };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if !local.attrs.is_empty()
        || !binding.attrs.is_empty()
        || binding.by_ref.is_some()
        || binding.mutability.is_some()
        || binding.subpat.is_some()
        || init.diverge.is_some()
        || !call.attrs.is_empty()
        || !call.args.is_empty()
        || !path.attrs.is_empty()
        || path.qself.is_some()
        || path.path.leading_colon.is_some()
        || path
            .path
            .segments
            .iter()
            .any(|segment| !segment.arguments.is_empty())
    {
        return None;
    }
    let mut segments = path.path.segments.iter();
    if segments.next()?.ident != "builtin" {
        return None;
    }
    let slot = &segments.next()?.ident;
    if segments.next().is_some() {
        return None;
    }
    let operation = if slot == TASK_SLOT {
        TASK_SLOT
    } else if slot == THREAD_SLOT {
        THREAD_SLOT
    } else {
        return None;
    };
    Some((&binding.ident, operation))
}

fn current_errno(
    source: &str,
    implementation: &str,
    boundaries: &Boundaries<'_>,
    evidence: &mut Value,
) -> Option<()> {
    if source.len() > 8192 {
        return None;
    }
    let body = syn::parse_str::<Block>(source).ok()?;
    let Expr::Unsafe(unsafe_block) = tail(&body)? else {
        return None;
    };
    if !unsafe_block.attrs.is_empty() {
        return None;
    }
    let [first, second, Stmt::Expr(result, None)] = unsafe_block.block.stmts.as_slice() else {
        return None;
    };
    let (a, operation_a) = acquired_slot(first)?;
    let (b, operation_b) = acquired_slot(second)?;
    if a == b || a == "c_is_null" || b == "c_is_null" || operation_a == operation_b {
        return None;
    }

    let bindings = [a.to_string(), b.to_string()];
    let names = [bindings[0].as_str(), bindings[1].as_str()];
    let selector = selector(result, names, 0)?;
    let task = usize::from(operation_a != TASK_SLOT);
    let thread = 1 - task;
    let assumptions = [
        (TASK_SLOT, true, "task", "active task execution interval"),
        (THREAD_SLOT, false, "thread", "current OS thread"),
    ]
    .iter()
    .map(|(operation, nullable, origin, lifetime)| {
        boundaries.rows.iter().find(|row| {
            row["status"] == "ASSUMED"
                && row["primitive"] == format!("builtin__{operation}")
                && row["primitive_contract"]["operation"] == *operation
                && row["primitive_contract"]["origin"] == *origin
                && row["primitive_contract"]["nullable"] == *nullable
                && row["primitive_contract"]["slot_type"] == "C int"
                && row["primitive_contract"]["lifetime"] == *lifetime
                && row["primitive_contract"]["storage"] == "initialized and address-stable"
                && records_call_from(row, implementation)
        })?["primitive_contract_hash"]
            .as_str()
    })
    .collect::<Option<Vec<_>>>()?;
    evidence["primitive_assumptions"] = json!(assumptions);
    let mut absent = [false; 2];
    absent[task] = true;
    compare_origins(
        evidence,
        names,
        &selector,
        task,
        [([false, false], task), (absent, thread)],
    );
    Some(())
}

fn compare_origins(
    evidence: &mut Value,
    names: [&str; 2],
    selector: &Selector,
    primary: usize,
    cases: impl IntoIterator<Item = ([bool; 2], usize)>,
) {
    evidence["status"] = json!("VERIFIED");
    evidence["primary"] = json!(names[primary]);
    for (nulls, expected) in cases {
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
}

pub(super) fn check(
    package: &Package,
    implementation: &str,
    obligation: &Value,
    rules: &[&Value],
    boundaries: &Boundaries<'_>,
) -> Result<Option<Value>> {
    let version = &package.manifest.language_version;
    let row = &package.tables["functions"][implementation];
    let [rule] = rules else {
        return Ok(None);
    };
    let Some(pred) = rule["predicate"].as_str().filter(|predicate| {
        *predicate == CURRENT_ERRNO || predicate.starts_with("first_pointer_origin(")
    }) else {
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
    let mut evidence = obligation.clone();
    evidence["implementation_hash"] = json!(implementation);
    evidence["rule_hash"] = rule["rule_hash"].clone();
    evidence["predicate"] = rule["predicate"].clone();
    evidence["profile"] = json!("c-pointer-origin/v1");
    if pred == CURRENT_ERRNO {
        if signature["result"] != "CMutPtr<I32>" || signature["parameters"] != json!([]) {
            return Ok(None);
        }
        let Some(source) = row["canonical_body"].as_str() else {
            return Ok(None);
        };
        return Ok(
            current_errno(source, implementation, boundaries, &mut evidence).map(|()| evidence),
        );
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
    let nulls = [[false, false], [false, true], [true, false], [true, true]];
    compare_origins(
        &mut evidence,
        names,
        &selector,
        primary,
        nulls.into_iter().map(|state| {
            let expected = if state[primary] { 1 - primary } else { primary };
            (state, expected)
        }),
    );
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
