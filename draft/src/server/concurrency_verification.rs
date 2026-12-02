//! Extract a bounded execution from a scoped thread and its calling thread.

use super::{native, primitive_contracts::Boundaries, Package};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{ext::IdentExt, BinOp, Block, Expr, ExprCall, Lit, Pat, Stmt, UnOp};

fn name(expression: &Expr) -> Option<String> {
    let Expr::Path(path) = expression else {
        return None;
    };
    Some(
        path.path
            .get_ident()
            .filter(|_| path.qself.is_none())?
            .unraw()
            .to_string(),
    )
}

fn identifier(pattern: &Pat) -> Option<String> {
    let Pat::Ident(binding) = pattern else {
        return None;
    };
    if binding.by_ref.is_some() || binding.mutability.is_some() || binding.subpat.is_some() {
        return None;
    }
    Some(binding.ident.unraw().to_string())
}

fn integer(expression: &Expr) -> Option<i64> {
    match expression {
        Expr::Lit(literal) => {
            let Lit::Int(value) = &literal.lit else {
                return None;
            };
            if !matches!(value.suffix(), "" | "i64") {
                return None;
            }
            value.base10_parse().ok()
        }
        Expr::Unary(value) if matches!(value.op, UnOp::Neg(_)) => {
            if let Expr::Lit(literal) = value.expr.as_ref() {
                if let Lit::Int(magnitude) = &literal.lit {
                    if matches!(magnitude.suffix(), "" | "i64")
                        && magnitude.base10_parse::<u64>().ok() == Some(1 << 63)
                    {
                        return Some(i64::MIN);
                    }
                }
            }
            integer(&value.expr)?.checked_neg()
        }
        Expr::Paren(wrapped) => integer(&wrapped.expr),
        _ => None,
    }
}

fn builtin<'a>(expression: &'a Expr, operation: &str) -> Option<&'a ExprCall> {
    let Expr::Call(call) = expression else {
        return None;
    };
    let Expr::Path(callee) = call.func.as_ref() else {
        return None;
    };
    let path = &callee.path;
    (callee.qself.is_none()
        && path.leading_colon.is_none()
        && path.segments.len() == 2
        && path.segments[0].ident == "builtin"
        && path.segments[1].ident == operation
        && path
            .segments
            .iter()
            .all(|segment| segment.arguments.is_empty()))
    .then_some(call)
}

fn order(expression: &Expr) -> Option<&'static str> {
    match name(expression)?.as_str() {
        "Relaxed" => Some("relaxed"),
        "Acquire" => Some("acquire"),
        "Release" => Some("release"),
        "AcqRel" => Some("acq_rel"),
        "SeqCst" => Some("seq_cst"),
        _ => None,
    }
}

fn location(expression: &Expr, cells: &BTreeMap<String, i64>) -> Option<String> {
    let Expr::Reference(reference) = expression else {
        return None;
    };
    let key = name(&reference.expr)?;
    (reference.mutability.is_none() && cells.contains_key(&key)).then_some(key)
}

fn result_expr(expression: &Expr, reads: &BTreeSet<String>) -> Option<Value> {
    if let Some(value) = integer(expression) {
        return Some(json!({"constant": value}));
    }
    match expression {
        Expr::Path(_) => {
            Some(json!({"read": format!("worker:{}", reads.get(&name(expression)?)?)}))
        }
        Expr::Paren(wrapped) => result_expr(&wrapped.expr, reads),
        Expr::Binary(binary) => {
            let op = match binary.op {
                BinOp::Add(_) => "add",
                BinOp::Mul(_) => "multiply",
                _ => return None,
            };
            Some(json!({"op": op, "left": result_expr(&binary.left, reads)?,
                "right": result_expr(&binary.right, reads)?}))
        }
        _ => None,
    }
}

fn closure(expression: &Expr) -> Option<&Block> {
    let Expr::Closure(closure) = expression else {
        return None;
    };
    let Expr::Block(block) = closure.body.as_ref() else {
        return None;
    };
    (closure.inputs.is_empty()
        && closure.capture.is_none()
        && closure.asyncness.is_none()
        && closure.attrs.is_empty()
        && matches!(closure.output, syn::ReturnType::Default))
    .then_some(&block.block)
}

fn local(statement: &Stmt) -> Option<(String, &Expr)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let initializer = local.init.as_ref()?;
    if initializer.diverge.is_some() || !local.attrs.is_empty() {
        return None;
    }
    Some((identifier(&local.pat)?, &initializer.expr))
}

fn variant<'a>(arm: &'a syn::Arm, variant: &str) -> Option<&'a Pat> {
    let Pat::TupleStruct(pattern) = &arm.pat else {
        return None;
    };
    if pattern.qself.is_some()
        || !pattern.path.is_ident(variant)
        || pattern.elems.len() != 1
        || arm.guard.is_some()
        || !arm.attrs.is_empty()
    {
        return None;
    }
    pattern.elems.first()
}

fn fetch_add(name: String, call: &ExprCall, cells: &BTreeMap<String, i64>) -> Option<Value> {
    let [target, value, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
    if order(ordering)? != "relaxed" {
        return None;
    }
    Some(json!({"kind": "fetch_add", "name": name, "location": location(target, cells)?,
        "value": integer(value)?, "order": "relaxed"}))
}

fn thread_events(
    statements: &[Stmt],
    cells: &BTreeMap<String, i64>,
    reads: &mut BTreeSet<String>,
    worker: bool,
    required: &mut BTreeSet<&'static str>,
) -> Option<Vec<Value>> {
    let thread = if worker { "worker" } else { "parent" };
    let mut events = Vec::new();
    for (index, statement) in statements.iter().enumerate() {
        let event = if let Some((binding, initializer)) = local(statement) {
            if cells.contains_key(&binding) || !reads.insert(binding.clone()) {
                return None;
            }
            let name = format!("{thread}:{binding}");
            if let Some(call) = builtin(initializer, "atomic_fetch_add_i64") {
                required.insert("builtin__atomic_fetch_add_i64");
                fetch_add(name, call, cells)?
            } else {
                let call = builtin(initializer, "atomic_load_i64")?;
                let [target, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                required.insert("builtin__atomic_load_i64");
                let ordering = order(ordering)?;
                if !matches!(ordering, "relaxed" | "acquire" | "seq_cst") {
                    return None;
                }
                json!({"kind": "load", "name": name,
                    "location": location(target, cells)?, "order": ordering})
            }
        } else {
            let Stmt::Expr(expression, Some(_)) = statement else {
                return None;
            };
            let name = format!("{thread}:{index}");
            if let Some(call) = builtin(expression, "atomic_fetch_add_i64") {
                required.insert("builtin__atomic_fetch_add_i64");
                fetch_add(name, call, cells)?
            } else if let Some(call) = builtin(expression, "atomic_fence") {
                let [ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                let ordering = order(ordering)?;
                if !matches!(ordering, "release" | "acquire") {
                    return None;
                }
                required.insert("builtin__atomic_fence");
                json!({"kind": "fence", "name": name, "order": ordering})
            } else if let Some((primitive, call, weak)) = [
                ("builtin__atomic_compare_exchange_i64", false),
                ("builtin__atomic_compare_exchange_weak_i64", true),
            ]
            .into_iter()
            .find_map(|(primitive, weak)| {
                builtin(expression, primitive.strip_prefix("builtin__")?)
                    .map(|call| (primitive, call, weak))
            }) {
                let [target, expected, desired, success, failure] =
                    call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                required.insert(primitive);
                json!({
                    "kind": "compare_exchange", "name": name, "location": location(target, cells)?,
                    "expected": integer(expected)?, "desired": integer(desired)?,
                    "success": order(success)?, "failure": order(failure)?, "weak": weak,
                })
            } else {
                let call = builtin(expression, "atomic_store_i64")?;
                let [target, value, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                required.insert("builtin__atomic_store_i64");
                let ordering = order(ordering)?;
                if !matches!(ordering, "relaxed" | "release" | "seq_cst") {
                    return None;
                }
                json!({"kind": "store", "name": name,
                    "location": location(target, cells)?, "value": integer(value)?, "order": ordering})
            }
        };
        events.push(event);
    }
    Some(events)
}

fn execution(body: Block) -> Option<(Value, BTreeSet<&'static str>)> {
    let (Stmt::Expr(Expr::Match(exit), None), initializers) = body.stmts.split_last()? else {
        return None;
    };
    let [success, failure] = exit.arms.as_slice() else {
        return None;
    };
    if name(&success.body)? != identifier(variant(success, "Ok")?)?
        || !matches!(variant(failure, "Err")?, Pat::Wild(_))
    {
        return None;
    }
    let fallback = integer(&failure.body)?;
    let mut cells = BTreeMap::new();
    for statement in initializers {
        let (key, initializer) = local(statement)?;
        let call = builtin(initializer, "atomic_new_i64")?;
        let [value] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
        let value = integer(value)?;
        if cells.insert(key, value).is_some() {
            return None;
        }
    }
    let call = builtin(&exit.expr, "thread_run_scoped_i64")?;
    let [child, parent] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
    let (Stmt::Expr(result, None), child) = closure(child)?.stmts.split_last()? else {
        return None;
    };
    let mut required =
        BTreeSet::from(["builtin__atomic_new_i64", "builtin__thread_run_scoped_i64"]);
    let mut bindings = BTreeSet::new();
    let worker = thread_events(child, &cells, &mut bindings, true, &mut required)?;
    let parent = thread_events(
        &closure(parent)?.stmts,
        &cells,
        &mut BTreeSet::new(),
        false,
        &mut required,
    )?;
    if cells.is_empty() || bindings.is_empty() || parent.is_empty() {
        return None;
    }
    let execution = json!({"locations": cells, "threads": [worker, parent],
        "result": result_expr(result, &bindings)?, "start_failure_result": fallback});
    Some((execution, required))
}

fn guarantee(row: &Value) -> Option<Value> {
    if row["kind"] != "ensures" {
        return None;
    }
    Some(json!({"rule_hash": row["rule_hash"], "predicate": row["predicate"].as_str()?}))
}

pub(super) fn job(
    package: &Package,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    boundaries: &Boundaries<'_>,
    catalog: &native::Catalog,
) -> Option<Value> {
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).ok()?;
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || signature.typed["result"] != "I64"
        || !signature.typed["parameters"]
            .as_array()
            .is_some_and(Vec::is_empty)
        || signature.typed.get("type_parameters").is_some()
        || rules.is_empty()
        || !matches!(
            check["kind"].as_str(),
            Some("body_conformance" | "public_refinement" | "call_refinement")
        )
    {
        return None;
    }
    let rules = rules
        .iter()
        .map(|rule| guarantee(rule))
        .collect::<Option<Vec<_>>>()?;
    let (execution, required) = execution(syn::parse_str(row["canonical_body"].as_str()?).ok()?)?;
    let pins = boundaries.dependencies.get(implementation)?;
    let assumptions = boundaries
        .rows
        .iter()
        .filter(|boundary| {
            boundary["implementation_hash"]
                .as_str()
                .is_some_and(|pin| pins.contains(pin))
        })
        .collect::<Vec<_>>();
    if assumptions.len() != pins.len()
        || assumptions.len() != required.len()
        || assumptions
            .iter()
            .any(|boundary| boundary["status"] != "ASSUMED")
        || assumptions
            .iter()
            .filter_map(|boundary| boundary["primitive"].as_str())
            .collect::<BTreeSet<_>>()
            != required
    {
        return None;
    }
    for boundary in &assumptions {
        let operation = boundary["primitive"].as_str()?.strip_prefix("builtin__")?;
        let binding = native::interface_call(&format!("builtin::{operation}"), catalog).ok()?;
        let (_, selected) = binding
            .select(native::LINUX_X86_64, &package.tables["functions"])
            .ok()?;
        if boundary["implementation_hash"] != selected {
            return None;
        }
    }
    let mut job = check.clone();
    job["implementation_hash"] = json!(implementation);
    job["language_version"] = json!(package.manifest.language_version);
    job["target"] = json!({"arch": native::LINUX_X86_64.0, "os": native::LINUX_X86_64.1});
    job["execution"] = execution;
    job["rules"] = json!(rules);
    job["primitive_assumptions"] = json!(assumptions.iter().map(|boundary| json!({
        "primitive": boundary["primitive"], "implementation_hash": boundary["implementation_hash"],
        "contract_hash": boundary["primitive_contract_hash"], "runtime_digest": boundary["primitive_runtime_digest"],
    })).collect::<Vec<_>>());
    Some(job)
}
