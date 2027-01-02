//! Check selectors that forward raw pointer values from typed parameters.
//!
//! The abstraction retains each parameter's origin and nullness. The
//! supplying context remains responsible for slot validity and lifetime.

use super::{
    native, primitive_contracts::Boundaries, syscall_contracts::records_call_from, validation, Package,
    Result,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;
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

fn named_parameter(expression: &Expr, name: &str) -> bool {
    matches!(expression, Expr::Path(path)
        if path.qself.is_none() && path.attrs.is_empty() && path.path.is_ident(name))
}

fn parameter(expression: &Expr, names: [&str; 2]) -> Option<usize> {
    names
        .iter()
        .position(|name| named_parameter(expression, name))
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
const READ_ERRNO: &str = "reads_current_errno()";
const WRITE_ERRNO: &str = "writes_current_errno(value)";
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
    let name = native::call_spelling(&path.path);
    let slot = llmlang_spg::primitive::operation_path(&name)?;
    let operation = if slot == TASK_SLOT {
        TASK_SLOT
    } else if slot == THREAD_SLOT {
        THREAD_SLOT
    } else {
        return None;
    };
    Some((&binding.ident, operation))
}

// The reference alone says nothing about whether the loader has already
// materialized TLS. Only accept the registered slot model, with its exact
// target and runtime identity. A stronger effect cannot ride on this proof.
fn slot_identity(row: &Value, name: &str, language: &str, registry: &str) -> Option<String> {
    let model = llmlang_spg::primitive::errno_evidence(name)?;
    let runtime = super::primitive_contracts::runtime_digest().ok()?;
    let pin = row["implementation_hash"].as_str()?;
    if row["kind"] != "primitive_conformance"
        || row["status"] != "ASSUMED"
        || row["primitive"] != name
        || row["primitive_contract"] != model
        || row["target"] != json!({"arch":"x86_64", "os":"linux"})
        || row["primitive_runtime_digest"] != runtime
    {
        return None;
    }
    let digest = super::hash(&(
        "llmlang-libc-io-primitive/v1",
        &row["target"],
        pin,
        runtime,
        language,
        registry,
        model,
    ))
    .ok()?;
    let identity = format!("sha256:{digest}");
    (row["primitive_contract_hash"] == identity).then_some(identity)
}

pub(super) fn current_errno(
    package: &Package,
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
    let assumptions = [TASK_SLOT, THREAD_SLOT]
        .iter()
        .map(|operation| {
            let name = format!("builtin__{operation}");
            let mut selected = boundaries
                .rows
                .iter()
                .filter(|row| row["primitive"] == name && records_call_from(row, implementation));
            let row = selected.next()?;
            if selected.next().is_some() {
                return None;
            }
            let function = package.tables["functions"].get(row["implementation_hash"].as_str()?)?;
            let primitive =
                super::builtin::errno::primitive(package, function, super::native::LINUX_X86_64)
                    .ok()??;
            if primitive.name() != *operation
                || row["contract_hash"] != function["provided_contract_hash"]
            {
                return None;
            }
            slot_identity(
                row,
                &name,
                &package.manifest.language_version,
                &package.manifest.language_component_registry_digest,
            )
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

fn access_predicate(predicate: &str) -> bool {
    matches!(predicate, READ_ERRNO | WRITE_ERRNO)
}

fn requires_current_errno_proof(rule: &Value) -> bool {
    rule["kind"] == "ensures"
        && rule["predicate"]
            .as_str()
            .is_some_and(|predicate| predicate == CURRENT_ERRNO || access_predicate(predicate))
}

pub(super) fn current_errno_contracts(package: &Package) -> BTreeSet<&str> {
    package.tables["contract_rules"]
        .values()
        .filter(|rule| requires_current_errno_proof(rule))
        .filter_map(|rule| rule["contract_hash"].as_str())
        .collect()
}

fn sole_ensures<'a>(package: &'a Package, contract: &str) -> Option<&'a str> {
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == contract);
    let primary = rules.next()?;
    if rules.next().is_some()
        || primary["kind"] != "ensures"
        || !primary["check_boundary"].is_null()
    {
        return None;
    }
    primary["predicate"].as_str()
}

pub(super) fn scoped_access_contract(package: &Package, contract: &str) -> bool {
    sole_ensures(package, contract).is_some_and(access_predicate)
}

fn location_deref(expr: &Expr) -> Option<String> {
    let Expr::Unary(deref) = expr else {
        return None;
    };
    let Expr::Call(call) = deref.expr.as_ref() else {
        return None;
    };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if !deref.attrs.is_empty()
        || !matches!(deref.op, UnOp::Deref(_))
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
    (path.path.segments.len() >= 2).then(|| native::call_spelling(&path.path))
}

fn checked_location<'a>(
    package: &'a Package,
    caller: &str,
    name: &str,
    bindings: &native::CallBindings,
    boundaries: &Boundaries<'_>,
) -> Result<Option<(&'a str, Value)>> {
    let targets = package.tables["verification_obligations"]
        .values()
        .filter(|row| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller)
        .filter_map(|row| {
            Some((
                row["callee_impl_hash"].as_str()?,
                row["caller_required_contract_hash"].as_str()?,
            ))
        })
        .collect::<BTreeSet<_>>();
    let Some(&(target, required)) = targets.first().filter(|_| targets.len() == 1) else {
        return Ok(None);
    };
    // Match the source path to this caller's selected binding. A different
    // location with the same type and contract cannot justify the dereference.
    let Some(catalog) = bindings.interfaces.get(caller) else { return Ok(None) };
    let binding = native::interface_call(name, catalog)?;
    let (_, selected) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
    if selected != target || binding.pin.required_contract_hash != required {
        return Ok(None);
    }
    let row = &package.tables["functions"][target];
    if row["provided_contract_hash"] != required
        || sole_ensures(package, required) != Some(CURRENT_ERRNO)
        || llmlang_spg::is_c_import(row)
    {
        return Ok(None);
    }
    let typed = package.function_signature(row).map_err(validation)?.typed;
    if typed["parameters"] != json!([])
        || typed["result"] != "CMutPtr<I32>"
        || typed.get("callable_kind").is_some()
        || typed.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let Some(source) = row["canonical_body"].as_str() else {
        return Ok(None);
    };
    let mut origin = json!({});
    if current_errno(package, source, target, boundaries, &mut origin).is_none() {
        return Ok(None);
    }
    if origin["status"] != "VERIFIED" {
        return Ok(None);
    }
    Ok(Some((target, origin["primitive_assumptions"].clone())))
}

enum AccessEffect {
    Read,
    Write,
    Constant(i32),
}

fn access_effect(source: &str, predicate: &str) -> Option<(String, AccessEffect)> {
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
    if predicate == READ_ERRNO {
        return Some((location_deref(tail(&unsafe_block.block)?)?, AccessEffect::Read));
    }
    let [Stmt::Expr(Expr::Assign(write), Some(_))] = unsafe_block.block.stmts.as_slice() else {
        return None;
    };
    if !write.attrs.is_empty() {
        return None;
    }
    let name = location_deref(&write.left)?;
    if named_parameter(&write.right, "value") {
        return Some((name, AccessEffect::Write));
    }
    let Expr::Lit(literal) = write.right.as_ref() else {
        return None;
    };
    let syn::Lit::Int(value) = &literal.lit else {
        return None;
    };
    if !literal.attrs.is_empty() || !matches!(value.suffix(), "" | "i32") {
        return None;
    }
    Some((name, AccessEffect::Constant(value.base10_parse().ok()?)))
}

#[test]
fn scoped_errno_access_keeps_the_exact_location_call() {
    for (source, effect) in [
        ("{ unsafe { *ports::tls::current() } }", READ_ERRNO),
        ("{ unsafe { *ports::tls::current() = value; } }", WRITE_ERRNO),
    ] {
        let (name, _) = access_effect(source, effect).unwrap();
        assert_eq!(name, "ports::tls::current");
        assert!(access_effect(&source.replace("current()", "current(1)"), effect).is_none());
        assert!(access_effect(&source.replace("ports::tls::", ""), effect).is_none());
    }
}

fn checked_access(
    package: &Package,
    implementation: &str,
    predicate: &str,
    typed: &Value,
    body: &Value,
    bindings: &native::CallBindings,
    boundaries: &Boundaries<'_>,
    mut evidence: Value,
) -> Result<Option<Value>> {
    let signature = if predicate == READ_ERRNO {
        typed["parameters"] == json!([]) && typed["result"] == "I32"
    } else {
        typed["parameters"] == json!([{"name":"value","type":"I32"}]) && typed["result"] == "Unit"
    };
    if !signature || typed["safety"] != "safe" {
        return Ok(None);
    }
    let Some((name, effect)) = body
        .as_str()
        .and_then(|source| access_effect(source, predicate))
    else {
        return Ok(None);
    };
    let Some((location, assumptions)) = checked_location(package, implementation, &name, bindings, boundaries)?
    else {
        return Ok(None);
    };
    evidence["location_implementation_hash"] = json!(location);
    evidence["primitive_assumptions"] = assumptions;
    evidence["status"] = json!("VERIFIED");
    evidence["access"] = match effect {
        AccessEffect::Read => json!("read"),
        AccessEffect::Write => json!("write"),
        AccessEffect::Constant(value) => {
            evidence["status"] = json!("REJECTED");
            evidence["counterexample"] = json!({
                "value": i32::from(value == 0),
                "actual_stored_value": value,
            });
            json!("write")
        }
    };
    Ok(Some(evidence))
}

pub(super) fn check(
    package: &Package,
    implementation: &str,
    obligation: &Value,
    rules: &[&Value],
    bindings: &native::CallBindings,
    boundaries: &Boundaries<'_>,
) -> Result<Option<Value>> {
    let version = &package.manifest.language_version;
    let row = &package.tables["functions"][implementation];
    let [rule] = rules else {
        return Ok(None);
    };
    let Some(pred) = rule["predicate"].as_str().filter(|predicate| {
        *predicate == CURRENT_ERRNO
            || access_predicate(predicate)
            || predicate.starts_with("first_pointer_origin(")
    }) else {
        return Ok(None);
    };
    if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::is_c_import(row)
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
    if signature.get("callable_kind").is_some() || signature.get("type_parameters").is_some() {
        return Ok(None);
    }
    let mut evidence = obligation.clone();
    evidence["implementation_hash"] = json!(implementation);
    evidence["rule_hash"] = rule["rule_hash"].clone();
    evidence["predicate"] = rule["predicate"].clone();
    evidence["profile"] = json!("c-pointer-origin/v1");
    if access_predicate(pred) {
        return checked_access(
            package,
            implementation,
            pred,
            &signature,
            &row["canonical_body"],
            bindings,
            boundaries,
            evidence,
        );
    }
    if signature.get("safety").is_some() {
        return Ok(None);
    }
    if pred == CURRENT_ERRNO {
        if signature["result"] != "CMutPtr<I32>" || signature["parameters"] != json!([]) {
            return Ok(None);
        }
        let Some(source) = row["canonical_body"].as_str() else {
            return Ok(None);
        };
        return Ok(
            current_errno(package, source, implementation, boundaries, &mut evidence)
                .map(|()| evidence),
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

#[test]
fn errno_slot_evidence_rejects_extra_effects_and_stale_context() {
    let language = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    let registry = llmlang_spg::language_component_registry_digest();
    let runtime = super::primitive_contracts::runtime_digest().unwrap();
    let target = json!({"arch": "x86_64", "os": "linux"});
    let pin = "b".repeat(64);
    for operation in [TASK_SLOT, THREAD_SLOT] {
        let name = format!("builtin__{operation}");
        let model = llmlang_spg::primitive::errno_evidence(&name).unwrap();
        let digest = |model: &Value| {
            let hash = super::hash(&(
                "llmlang-libc-io-primitive/v1",
                &target,
                &pin,
                runtime,
                language,
                &registry,
                model,
            ))
            .unwrap();
            json!(format!("sha256:{hash}"))
        };
        let row = json!({
            "kind": "primitive_conformance", "primitive": name, "implementation_hash": pin,
            "status": "ASSUMED", "target": target, "primitive_runtime_digest": runtime,
            "primitive_contract": model, "primitive_contract_hash": digest(&model),
        });
        let check = |row: &Value| slot_identity(row, &name, language, &registry);
        assert_eq!(json!(check(&row)), digest(&model));
        for key in [
            "primitive_runtime_digest",
            "primitive_contract_hash",
            "implementation_hash",
        ] {
            let mut changed = row.clone();
            changed[key] = json!("0".repeat(64));
            assert!(check(&changed).is_none());
        }
        for (field, value) in [
            ("storage", json!("lazy")),
            ("lifetime", json!("process")),
            ("nullable", json!(operation == THREAD_SLOT)),
            ("preinitialized", json!(true)),
            ("allocation_free", json!(true)),
            ("nonblocking", json!(true)),
        ] {
            let mut changed = row.clone();
            changed["primitive_contract"][field] = value;
            changed["primitive_contract_hash"] = digest(&changed["primitive_contract"]);
            assert!(check(&changed).is_none(), "{field}");
        }
        let mut wrong = row.clone();
        wrong["target"]["arch"] = json!("aarch64");
        assert!(check(&wrong).is_none());
        wrong = row.clone();
        wrong["status"] = json!("VERIFIED");
        assert!(check(&wrong).is_none());
    }
}

// Match the entire freshly reconstructed body check. A verified selector
// alone entails no allocation, scheduling or loader guarantee.
fn exact_body(report: &Value, section: &str, id: &str, expected: &Value) -> bool {
    let mut rows = report[section]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["kind"] == "body_conformance" && row["implementation_hash"] == id);
    rows.next() == Some(expected) && rows.next().is_none()
}

pub(super) fn native_errno_evidence(
    package: &Package,
    required: &BTreeSet<&str>,
    bindings: &native::CallBindings,
    report: &Value,
) -> Result<bool> {
    if required.is_empty() {
        return Ok(true);
    }
    let Some(rows) = report["primitive_boundaries"].as_array() else {
        return Ok(false);
    };
    let boundaries = Boundaries {
        rows: rows
            .iter()
            .filter(|r| {
                matches!(
                    r["primitive"].as_str(),
                    Some("builtin__libc_task_errno_slot" | "builtin__libc_thread_errno_slot")
                )
            })
            .cloned()
            .collect(),
        ..Default::default()
    };
    for &id in required {
        let row = &package.tables["functions"][id];
        let contract = &row["provided_contract_hash"];
        let obligation = json!({"kind":"body_conformance","contract_hash":contract});
        let expected = if super::errno_adapter::covers(row) {
            let Some(plan) = bindings.errno_adapters.get(id) else {
                return Ok(false);
            };
            let mut conditional = obligation;
            plan.annotate(id, &mut conditional);
            let origin = super::errno_adapter::origin(
                package,
                row,
                id,
                plan,
                &boundaries,
                conditional.clone(),
            )?;
            conditional["status"] = json!("PROVED_UNDER_ASSUMPTION");
            if !exact_body(report, "syscall_checks", id, &conditional) {
                return Ok(false);
            }
            origin
        } else {
            let rules = package.tables["contract_rules"]
                .values()
                .filter(|r| r["contract_hash"] == *contract)
                .collect::<Vec<_>>();
            let Some(origin) = check(package, id, &obligation, &rules, bindings, &boundaries)? else {
                return Ok(false);
            };
            origin
        };
        if expected["status"] != "VERIFIED"
            || !exact_body(report, "pointer_origin_checks", id, &expected)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

#[test]
fn native_errno_requires_exact_body_even_with_verified_status() {
    let expected = json!({"kind":"body_conformance","implementation_hash":"entry",
        "status":"VERIFIED","contract_hash":"required","primitive_assumptions":["task","thread"]});
    let accepts = |rows: Value| exact_body(&json!({"checks":rows}), "checks", "entry", &expected);
    assert!(accepts(json!([expected])));
    assert!(!accepts(json!([])));
    assert!(!accepts(json!([expected, expected])));
    for (key, value) in [
        ("contract_hash", json!("stale")),
        ("kind", json!("public_refinement")),
        ("primitive_assumptions", json!(["thread", "task"])),
        ("primitive_assumptions", json!(null)),
        ("allocation_free", json!(true)),
        ("nonblocking", json!(true)),
    ] {
        let mut changed = expected.clone();
        changed[key] = value;
        assert!(!accepts(json!([changed])), "{key}");
    }
}
