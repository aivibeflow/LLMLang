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
    integer_with_suffix(expression, "i64")
}

fn integer_with_suffix(expression: &Expr, suffix: &str) -> Option<i64> {
    match expression {
        Expr::Lit(literal) => {
            let Lit::Int(value) = &literal.lit else {
                return None;
            };
            if !(value.suffix().is_empty() || value.suffix() == suffix) {
                return None;
            }
            value.base10_parse().ok()
        }
        Expr::Unary(value) if matches!(value.op, UnOp::Neg(_)) => {
            if let Expr::Lit(literal) = value.expr.as_ref() {
                if let Lit::Int(magnitude) = &literal.lit {
                    if (magnitude.suffix().is_empty() || magnitude.suffix() == suffix)
                        && magnitude.base10_parse::<u64>().ok() == Some(1 << 63)
                    {
                        return Some(i64::MIN);
                    }
                }
            }
            integer_with_suffix(&value.expr, suffix)?.checked_neg()
        }
        Expr::Paren(wrapped) => integer_with_suffix(&wrapped.expr, suffix),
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

#[derive(Clone)]
enum ThreadBinding {
    Read(String),
    Comparison(String),
    Success(String),
}

fn comparison_projection(
    expression: &Expr,
    bindings: &BTreeMap<String, ThreadBinding>,
) -> Option<ThreadBinding> {
    if let Expr::Paren(wrapped) = expression {
        return comparison_projection(&wrapped.expr, bindings);
    }
    let Expr::Field(field) = expression else {
        return None;
    };
    let ThreadBinding::Comparison(event) = bindings.get(&name(&field.base)?)? else {
        return None;
    };
    let syn::Member::Named(member) = &field.member else {
        return None;
    };
    match member.unraw().to_string().as_str() {
        "observed" => Some(ThreadBinding::Read(event.clone())),
        "success" => Some(ThreadBinding::Success(event.clone())),
        _ => None,
    }
}

fn comparison_condition(
    expression: &Expr,
    bindings: &BTreeMap<String, ThreadBinding>,
) -> Option<Value> {
    let value = match expression {
        Expr::Paren(wrapped) => return comparison_condition(&wrapped.expr, bindings),
        Expr::Unary(unary) if matches!(unary.op, UnOp::Not(_)) => {
            return Some(json!({"not": comparison_condition(&unary.expr, bindings)?}));
        }
        Expr::Path(_) => bindings.get(&name(expression)?)?.clone(),
        Expr::Field(_) => comparison_projection(expression, bindings)?,
        _ => return None,
    };
    let ThreadBinding::Success(event) = value else {
        return None;
    };
    Some(json!({"comparison": event}))
}

fn scalar_read(expression: &Expr, bindings: &BTreeMap<String, ThreadBinding>) -> Option<Value> {
    let value = match expression {
        Expr::Paren(wrapped) => return scalar_read(&wrapped.expr, bindings),
        Expr::Path(_) => bindings.get(&name(expression)?)?.clone(),
        Expr::Field(_) => comparison_projection(expression, bindings)?,
        _ => return None,
    };
    let ThreadBinding::Read(event) = value else {
        return None;
    };
    Some(json!({"read": event}))
}

fn comparison_result(
    branch: &syn::ExprIf,
    bindings: &BTreeMap<String, ThreadBinding>,
    lower: impl Fn(&Expr, &BTreeMap<String, ThreadBinding>) -> Option<Value>,
) -> Option<Value> {
    // Both arms describe values in an already extracted execution.
    let [Stmt::Expr(then_value, None)] = branch.then_branch.stmts.as_slice() else {
        return None;
    };
    let (_, alternate) = branch.else_branch.as_ref()?;
    let Expr::Block(alternate) = alternate.as_ref() else {
        return None;
    };
    let [Stmt::Expr(else_value, None)] = alternate.block.stmts.as_slice() else {
        return None;
    };
    if alternate.label.is_some() {
        return None;
    }
    Some(json!({
        "condition": comparison_condition(&branch.cond, bindings)?,
        "then": lower(then_value, bindings)?,
        "else": lower(else_value, bindings)?,
    }))
}

fn result_expr(expression: &Expr, bindings: &BTreeMap<String, ThreadBinding>) -> Option<Value> {
    if let Some(value) = integer(expression) {
        return Some(json!({"constant": value}));
    }
    match expression {
        Expr::Path(_) | Expr::Field(_) => scalar_read(expression, bindings),
        Expr::Paren(wrapped) => result_expr(&wrapped.expr, bindings),
        Expr::If(branch) => comparison_result(branch, bindings, result_expr),
        Expr::Binary(binary) => {
            let op = match binary.op {
                BinOp::Add(_) => "add",
                BinOp::Mul(_) => "multiply",
                _ => return None,
            };
            Some(json!({"op": op, "left": result_expr(&binary.left, bindings)?,
                "right": result_expr(&binary.right, bindings)?}))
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

fn fence(call: &ExprCall, name: String, required: &mut BTreeSet<&'static str>) -> Option<Value> {
    let ordering = order(call.args.first()?)?;
    if call.args.len() != 1 || !matches!(ordering, "release" | "acquire" | "acq_rel" | "seq_cst") {
        return None;
    }
    required.insert("builtin__atomic_fence");
    Some(json!({"kind": "fence", "name": name, "order": ordering}))
}

fn fetch_add(name: String, call: &ExprCall, cells: &BTreeMap<String, i64>) -> Option<Value> {
    let [target, value, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
    Some(json!({"kind": "fetch_add", "name": name, "location": location(target, cells)?,
        "value": integer(value)?, "order": order(ordering)?}))
}

fn compare_exchange(
    expression: &Expr,
    name: &str,
    cells: &BTreeMap<String, i64>,
    required: &mut BTreeSet<&'static str>,
    narrow: Option<NarrowCell>,
) -> Option<Value> {
    let (strong, weak, suffix) = match narrow {
        None => (
            "builtin__atomic_compare_exchange_i64",
            "builtin__atomic_compare_exchange_weak_i64",
            "i64",
        ),
        Some(NarrowCell::I32) => (
            "builtin__atomic_compare_exchange_i32",
            "builtin__atomic_compare_exchange_weak_i32",
            "i32",
        ),
        Some(NarrowCell::U32) => (
            "builtin__atomic_compare_exchange_u32",
            "builtin__atomic_compare_exchange_weak_u32",
            "u32",
        ),
    };
    let (primitive, call, weak) = [(strong, false), (weak, true)]
        .into_iter()
        .find_map(|(primitive, weak)| {
            builtin(expression, primitive.strip_prefix("builtin__")?)
                .map(|call| (primitive, call, weak))
        })?;
    let [target, expected, desired, success, failure] =
        call.args.iter().collect::<Vec<_>>().try_into().ok()?;
    let expected = integer_with_suffix(expected, suffix)?;
    let desired = integer_with_suffix(desired, suffix)?;
    if narrow.is_some_and(|cell| !cell.accepts(expected) || !cell.accepts(desired)) {
        return None;
    }
    let event = json!({
        "kind": "compare_exchange", "name": name, "location": location(target, cells)?,
        "expected": expected, "desired": desired,
        "success": order(success)?, "failure": order(failure)?, "weak": weak,
    });
    required.insert(primitive);
    Some(event)
}

fn thread_events(
    statements: &[Stmt],
    cells: &BTreeMap<String, i64>,
    bindings: &mut BTreeMap<String, ThreadBinding>,
    worker: bool,
    required: &mut BTreeSet<&'static str>,
) -> Option<Vec<Value>> {
    let thread = if worker { "worker" } else { "parent" };
    let mut events = Vec::new();
    for (index, statement) in statements.iter().enumerate() {
        let event = if let Some((binding, initializer)) = local(statement) {
            if cells.contains_key(&binding) || bindings.contains_key(&binding) {
                return None;
            }
            if let Some(projection) = comparison_projection(initializer, bindings) {
                bindings.insert(binding, projection);
                continue;
            }
            let name = format!("{thread}:{binding}");
            if let Some(event) = compare_exchange(initializer, &name, cells, required, None) {
                bindings.insert(binding, ThreadBinding::Comparison(name));
                event
            } else if let Some(call) = builtin(initializer, "atomic_fetch_add_i64") {
                required.insert("builtin__atomic_fetch_add_i64");
                bindings.insert(binding, ThreadBinding::Read(name.clone()));
                fetch_add(name, call, cells)?
            } else {
                let call = builtin(initializer, "atomic_load_i64")?;
                let [target, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                required.insert("builtin__atomic_load_i64");
                let ordering = order(ordering)?;
                if !matches!(ordering, "relaxed" | "acquire" | "seq_cst") {
                    return None;
                }
                bindings.insert(binding, ThreadBinding::Read(name.clone()));
                json!({"kind": "load", "name": name,
                    "location": location(target, cells)?, "order": ordering})
            }
        } else {
            let Stmt::Expr(expression, Some(_)) = statement else {
                return None;
            };
            let event_name = format!("{thread}:{index}");
            if let Some(call) = builtin(expression, "atomic_fetch_add_i64") {
                required.insert("builtin__atomic_fetch_add_i64");
                fetch_add(event_name, call, cells)?
            } else if let Some(call) = builtin(expression, "atomic_fence") {
                fence(call, event_name, required)?
            } else if let Some(event) = compare_exchange(expression, &event_name, cells, required, None)
            {
                event
            } else {
                let call = builtin(expression, "atomic_store_i64")?;
                let [target, value, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                required.insert("builtin__atomic_store_i64");
                let ordering = order(ordering)?;
                if !matches!(ordering, "relaxed" | "release" | "seq_cst") {
                    return None;
                }
                let operand = if let Some(value) = integer(value) {
                    json!(value)
                } else {
                    let (source, operation, delta) = match value {
                        Expr::Binary(binary) => {
                            let left = binary.left.as_ref();
                            let right = binary.right.as_ref();
                            match binary.op {
                                BinOp::Add(_) => match integer(right) {
                                    Some(delta) => (left, "add", delta),
                                    None => (right, "add", integer(left)?),
                                },
                                BinOp::Sub(_) => (left, "subtract", integer(right)?),
                                _ => return None,
                            }
                        }
                        value => (value, "add", 0),
                    };
                    let ThreadBinding::Read(read) = bindings.get(&name(source)?)? else {
                        return None;
                    };
                    if !events.iter().any(|event: &Value| event["name"] == *read && event["kind"] == "load") {
                        return None;
                    }
                    json!({"read": read, (operation): delta})
                };
                json!({"kind": "store", "name": event_name,
                    "location": location(target, cells)?, "value": operand, "order": ordering})
            }
        };
        events.push(event);
    }
    Some(events)
}

#[derive(Clone, Copy)]
enum NarrowCell {
    I32,
    U32,
}

impl NarrowCell {
    fn accepts(self, value: i64) -> bool {
        match self {
            Self::I32 => i32::try_from(value).is_ok(),
            Self::U32 => u32::try_from(value).is_ok(),
        }
    }
}

fn thread_narrow(
    statements: &[Stmt],
    cells: &BTreeMap<String, i64>,
    bindings: &mut BTreeMap<String, ThreadBinding>,
    thread: &str,
    cell: NarrowCell,
    required: &mut BTreeSet<&'static str>,
) -> Option<Vec<Value>> {
    let (load, load_primitive, store, store_primitive, fetch_add, fetch_add_primitive, suffix) = match cell {
        NarrowCell::I32 => (
            "atomic_load_i32",
            "builtin__atomic_load_i32",
            "atomic_store_i32",
            "builtin__atomic_store_i32",
            "atomic_fetch_add_i32",
            "builtin__atomic_fetch_add_i32",
            "i32",
        ),
        NarrowCell::U32 => (
            "atomic_load_u32",
            "builtin__atomic_load_u32",
            "atomic_store_u32",
            "builtin__atomic_store_u32",
            "atomic_fetch_add_u32",
            "builtin__atomic_fetch_add_u32",
            "u32",
        ),
    };
    let mut events = Vec::new();
    for (index, statement) in statements.iter().enumerate() {
        let event = if let Some((binding, initializer)) = local(statement) {
            if cells.contains_key(&binding) || bindings.contains_key(&binding) {
                return None;
            }
            if let Some(projection) = comparison_projection(initializer, bindings) {
                bindings.insert(binding, projection);
                continue;
            }
            let event_name = format!("{thread}:{binding}");
            let comparison = compare_exchange(initializer, &event_name, cells, required, Some(cell));
            let binding_value = if comparison.is_some() {
                ThreadBinding::Comparison(event_name.clone())
            } else {
                ThreadBinding::Read(event_name.clone())
            };
            bindings.insert(binding, binding_value);
            if let Some(event) = comparison {
                event
            } else if let Some(call) = builtin(initializer, fetch_add) {
                let [target, delta, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                let ordering = order(ordering)?;
                let delta = integer_with_suffix(delta, suffix)?;
                if !cell.accepts(delta) {
                    return None;
                }
                required.insert(fetch_add_primitive);
                json!({"kind": "fetch_add", "name": event_name, "location": location(target, cells)?,
                    "value": delta, "order": ordering})
            } else {
                let call = builtin(initializer, load)?;
                let [target, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                let ordering = order(ordering)?;
                if !matches!(ordering, "relaxed" | "acquire" | "seq_cst") {
                    return None;
                }
                required.insert(load_primitive);
                json!({"kind": "load", "name": event_name, "location": location(target, cells)?,
                    "order": ordering})
            }
        } else {
            let Stmt::Expr(expression, Some(_)) = statement else {
                return None;
            };
            let event_name = format!("{thread}:{index}");
            if let Some(call) = builtin(expression, "atomic_fence") {
                fence(call, event_name, required)?
            } else if let Some(event) = compare_exchange(expression, &event_name, cells, required, Some(cell))
            {
                event
            } else {
                let call = builtin(expression, store)?;
                let [target, value, ordering] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
                let ordering = order(ordering)?;
                if !matches!(ordering, "relaxed" | "release" | "seq_cst") {
                    return None;
                }
                let literal = integer_with_suffix(value, suffix)?;
                if !cell.accepts(literal) {
                    return None;
                }
                required.insert(store_primitive);
                json!({"kind": "store", "name": event_name, "location": location(target, cells)?,
                    "value": literal, "order": ordering})
            }
        };
        events.push(event);
    }
    Some(events)
}

fn widened_read(expression: &Expr, bindings: &BTreeMap<String, ThreadBinding>) -> Option<Value> {
    if let Expr::Paren(wrapped) = expression {
        return widened_read(&wrapped.expr, bindings);
    }
    let Expr::Cast(cast) = expression else {
        return None;
    };
    let syn::Type::Path(target) = cast.ty.as_ref() else {
        return None;
    };
    if target.qself.is_some() || !target.path.is_ident("I64") {
        return None;
    }
    scalar_read(&cast.expr, bindings)
}

fn narrow_value(expression: &Expr, bindings: &BTreeMap<String, ThreadBinding>) -> Option<Value> {
    match expression {
        Expr::Paren(wrapped) => narrow_value(&wrapped.expr, bindings),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => Some(json!({
            "op": "add",
            "left": widened_read(&binary.left, bindings)?,
            "right": widened_read(&binary.right, bindings)?,
        })),
        _ => widened_read(expression, bindings),
    }
}

fn narrow_result(expression: &Expr, bindings: &BTreeMap<String, ThreadBinding>) -> Option<Value> {
    match expression {
        Expr::Paren(wrapped) => narrow_result(&wrapped.expr, bindings),
        Expr::If(branch) => comparison_result(branch, bindings, narrow_value),
        _ => narrow_value(expression, bindings),
    }
}

fn parent_result_slot(statement: &Stmt) -> Option<String> {
    let Stmt::Local(local) = statement else { return None };
    let Pat::Ident(binding) = &local.pat else { return None };
    let initializer = local.init.as_ref()?;
    if binding.mutability.is_none() || binding.by_ref.is_some() || binding.subpat.is_some()
        || !binding.attrs.is_empty() || !local.attrs.is_empty() || initializer.diverge.is_some()
    {
        return None;
    }
    integer(&initializer.expr)?;
    Some(binding.ident.unraw().to_string())
}

fn parent_result_copy<'a>(statements: &'a [Stmt], target: &str) -> Option<(&'a [Stmt], String)> {
    let (Stmt::Expr(Expr::Assign(copy), Some(_)), events) = statements.split_last()? else {
        return None;
    };
    if !copy.attrs.is_empty() || name(&copy.left).as_deref() != Some(target) {
        return None;
    }
    Some((events, name(&copy.right)?))
}

fn execution(body: Block) -> Option<(Value, BTreeSet<&'static str>)> {
    let (Stmt::Expr(Expr::Match(exit), None), initializers) = body.stmts.split_last()? else {
        return None;
    };
    let [success, failure] = exit.arms.as_slice() else {
        return None;
    };
    let child_result = identifier(variant(success, "Ok")?)?;
    if !matches!(variant(failure, "Err")?, Pat::Wild(_)) {
        return None;
    }
    let (initializers, parent_slot) = if name(&success.body).as_deref() == Some(child_result.as_str()) {
        (initializers, None)
    } else {
        let (slot, initializers) = initializers.split_last()?;
        let slot = parent_result_slot(slot)?;
        if slot == child_result {
            return None;
        }
        (initializers, Some(slot))
    };
    let fallback = integer(&failure.body)?;
    let first = local(initializers.first()?)?.1;
    let (initializer_name, initializer_primitive, suffix, narrow) =
        if builtin(first, "atomic_new_i32").is_some() {
            (
                "atomic_new_i32", "builtin__atomic_new_i32", "i32", Some(NarrowCell::I32),
            )
        } else if builtin(first, "atomic_new_u32").is_some() {
            (
                "atomic_new_u32", "builtin__atomic_new_u32", "u32", Some(NarrowCell::U32),
            )
        } else {
            ("atomic_new_i64", "builtin__atomic_new_i64", "i64", None)
        };
    let mut cells = BTreeMap::new();
    for statement in initializers {
        let (key, initializer) = local(statement)?;
        let call = builtin(initializer, initializer_name)?;
        let [value] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
        let value = integer_with_suffix(value, suffix)?;
        if narrow.is_some_and(|cell| !cell.accepts(value)) || cells.insert(key, value).is_some() {
            return None;
        }
    }
    if parent_slot.as_ref().is_some_and(|slot| narrow.is_some() || cells.contains_key(slot)) {
        return None;
    }
    let call = builtin(&exit.expr, "thread_run_scoped_i64")?;
    let [child, parent] = call.args.iter().collect::<Vec<_>>().try_into().ok()?;
    let (Stmt::Expr(result, None), child) = closure(child)?.stmts.split_last()? else {
        return None;
    };
    let mut required = BTreeSet::from([initializer_primitive, "builtin__thread_run_scoped_i64"]);
    let mut bindings = BTreeMap::new();
    if let Some(cell) = narrow {
        let worker = thread_narrow(child, &cells, &mut bindings, "worker", cell, &mut required)?;
        let parent = thread_narrow(
            &closure(parent)?.stmts,
            &cells,
            &mut BTreeMap::new(),
            "parent",
            cell,
            &mut required,
        )?;
        if parent.is_empty() {
            return None;
        }
        let result = narrow_result(result, &bindings)?;
        let mut execution = json!({"cell_bits": 32, "locations": cells, "threads": [worker, parent],
            "result": result, "start_failure_result": fallback});
        if matches!(cell, NarrowCell::U32) {
            execution["cell_unsigned"] = json!(true);
        }
        return Some((execution, required));
    }
    let worker = thread_events(child, &cells, &mut bindings, true, &mut required)?;
    let mut parent_bindings = BTreeMap::new();
    let statements = &closure(parent)?.stmts;
    // The only non-atomic effect admitted in the parent closure is its final
    // copy to the caller's own scalar, which is read in the success arm.
    let (statements, captured_read) = if let Some(slot) = &parent_slot {
        let (events, read) = parent_result_copy(statements, slot)?;
        (events, Some(read))
    } else {
        (statements.as_slice(), None)
    };
    let parent = thread_events(statements, &cells, &mut parent_bindings, false, &mut required)?;
    if cells.is_empty() || bindings.is_empty() || parent.is_empty() {
        return None;
    }
    let result = if let (Some(slot), Some(read)) = (parent_slot, captured_read) {
        if parent_bindings.contains_key(&slot) {
            return None;
        }
        let worker @ ThreadBinding::Read(_) = bindings.get(&name(result)?)? else { return None };
        let caller @ ThreadBinding::Read(_) = parent_bindings.get(&read)? else { return None };
        result_expr(&success.body, &BTreeMap::from([(child_result, worker.clone()), (slot, caller.clone())]))?
    } else {
        result_expr(result, &bindings)?
    };
    let execution = json!({"locations": cells, "threads": [worker, parent],
        "result": result, "start_failure_result": fallback});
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
    let projected;
    let source = if super::hosted::covers(row) {
        projected = super::hosted::projected(row).ok()?;
        projected["canonical_body"].as_str()?
    } else {
        row["canonical_body"].as_str()?
    };
    let (execution, required) = execution(syn::parse_str(source).ok()?)?;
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
