//! Prepare canonical scalar programs and assemble reports from the solver worker.

use super::{Result, ServerError};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

type Pair<'a> = (&'a str, &'a str);
type Aliases<'a> = BTreeMap<Pair<'a>, String>;

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("ValidationFailed", message)
}

fn string(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| invalid("expected scalar string"))
}

fn list(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("expected scalar list"))
}

fn rows<'a>(tables: &'a Value, table: &str) -> Result<impl Iterator<Item = &'a Value>> {
    Ok(tables[table]
        .as_object()
        .ok_or_else(|| invalid(format!("missing scalar table {table}")))?
        .values())
}

fn index<'a>(tables: &'a Value, table: &str, field: &str) -> Result<BTreeMap<&'a str, &'a Value>> {
    let mut result = BTreeMap::new();
    for row in rows(tables, table)? {
        let key = string(&row[field])?;
        if result.insert(key, row).is_some() {
            return Err(invalid(format!("duplicate {field} in {table}")));
        }
    }
    Ok(result)
}

fn identifier(value: &Value) -> Result<&str> {
    let name = string(value)?;
    let mut bytes = name.bytes();
    if !bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        || !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || name.starts_with("builtin__")
        || matches!(
            name,
            "False"
                | "None"
                | "True"
                | "and"
                | "as"
                | "assert"
                | "async"
                | "await"
                | "break"
                | "class"
                | "continue"
                | "def"
                | "del"
                | "elif"
                | "else"
                | "except"
                | "finally"
                | "for"
                | "from"
                | "global"
                | "if"
                | "import"
                | "in"
                | "is"
                | "lambda"
                | "nonlocal"
                | "not"
                | "or"
                | "pass"
                | "raise"
                | "return"
                | "try"
                | "while"
                | "with"
                | "yield"
        )
    {
        return Err(invalid(format!("invalid scalar identifier {name:?}")));
    }
    Ok(name)
}

fn integer_type(kind: &str) -> Option<(i128, i128)> {
    let width = match kind {
        "i8" | "u8" => 8,
        "i16" | "u16" => 16,
        "i32" | "u32" => 32,
        "i64" | "u64" => 64,
        _ => return None,
    };
    if kind.starts_with('i') {
        let limit = 1_i128 << (width - 1);
        Some((-limit, limit - 1))
    } else {
        Some((0, (1_i128 << width) - 1))
    }
}

fn contract_type(kind: &str) -> Result<String> {
    if kind == "bool" {
        Ok("Bool".into())
    } else {
        integer_type(kind)
            .map(|_| kind.to_ascii_uppercase())
            .ok_or_else(|| invalid("expected a scalar signature with params and result"))
    }
}

fn signature(value: &Value) -> Result<(Vec<Pair<'_>>, &str)> {
    let result = string(&value["result"])?;
    contract_type(result)?;
    let mut params = Vec::new();
    let mut seen = BTreeSet::new();
    for pair in list(&value["params"])? {
        let [name, kind] = list(pair)? else {
            return Err(invalid("expected [name, scalar_type] in signature"));
        };
        let name = identifier(name)?;
        let kind = string(kind)?;
        contract_type(kind)?;
        if !seen.insert(name) {
            return Err(invalid(format!("duplicate parameter {name:?}")));
        }
        params.push((name, kind));
    }
    Ok((params, result))
}

fn clauses(rules: &[&Value], params: &[Pair<'_>], result: &str) -> Result<Value> {
    let mut declarations = BTreeSet::new();
    let (mut requires, mut ensures) = (Vec::new(), Vec::new());
    let mut errors = BTreeMap::<&str, Vec<&str>>::new();
    for rule in rules {
        let kind = string(&rule["kind"])?;
        let label = &rule["error_label"];
        let predicate = &rule["predicate"];
        if !rule["check_boundary"].is_null() {
            return Err(invalid(
                "state contract check boundaries are outside the scalar profile",
            ));
        }
        if kind == "conversion_check" {
            continue;
        }
        if let ("error_declaration", Some(label), true) =
            (kind, label.as_str(), predicate.is_null())
        {
            if !declarations.insert(label) {
                return Err(invalid(format!("duplicate error declaration {label:?}")));
            }
            continue;
        }
        let predicate = match predicate {
            Value::String(predicate) => predicate,
            Value::Bool(true) => "True",
            Value::Bool(false) => "False",
            _ => {
                return Err(invalid(
                    "a scalar contract predicate must be a string or Bool",
                ))
            }
        };
        match (kind, label) {
            ("requires", Value::Null) => requires.push(predicate),
            ("ensures", Value::Null) => ensures.push(predicate),
            ("error_guard", Value::String(label)) => {
                errors.entry(label).or_default().push(predicate)
            }
            _ => return Err(invalid(format!("invalid scalar contract rule {kind:?}"))),
        }
    }
    if errors.keys().any(|label| !declarations.contains(label)) {
        return Err(invalid("error guard references an undeclared error"));
    }
    for label in declarations {
        errors.entry(label).or_default().sort_unstable();
    }
    requires.sort_unstable();
    ensures.sort_unstable();
    let parameters = params
        .iter()
        .map(|&(name, kind)| Ok((name, contract_type(kind)?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({
        "parameters": parameters, "returns": contract_type(result)?,
        "requires": requires, "ensures": ensures, "errors": errors,
    }))
}

fn call_pins<'a>(node: &'a Value, pins: &mut BTreeSet<Pair<'a>>) -> Result<()> {
    match node {
        Value::Object(object) => {
            if object.len() != 3 || !object.contains_key("arguments") {
                return Err(invalid(
                    "a scalar call requires exact callee and contract pins and arguments",
                ));
            }
            pins.insert((
                string(&node["callee_impl_hash"])?,
                string(&node["required_contract_hash"])?,
            ));
            call_pins(&node["arguments"], pins)?;
        }
        Value::Array(children) => {
            for child in children {
                call_pins(child, pins)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn explicit_conversions<'a>(
    body: &'a [Value],
    conversions: &mut BTreeMap<&'a str, &'a str>,
) -> Result<()> {
    for statement in body {
        match list(statement)? {
            [tag, binding, value] if tag == "let" => {
                if let Some([tag, _, level, _, _, _]) = value.as_array().map(Vec::as_slice) {
                    if tag == "integer_conversion"
                        && matches!(level.as_str(), Some("runtime" | "disable"))
                    {
                        let binding = string(binding)?;
                        if conversions.insert(binding, string(level)?).is_some() {
                            return Err(invalid(format!(
                                "explicit conversion binding {binding:?} must be unique"
                            )));
                        }
                    }
                }
            }
            [tag, _, yes, no] if tag == "if" => {
                explicit_conversions(list(yes)?, conversions)?;
                explicit_conversions(list(no)?, conversions)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_conversion_modes(body: &Value, rules: &[&Value]) -> Result<()> {
    let mut declared = BTreeMap::new();
    for rule in rules
        .iter()
        .filter(|rule| rule["kind"] == "conversion_check")
    {
        let data = &rule["predicate"];
        let binding = string(&data["binding"])?;
        if declared.insert(binding, string(&data["level"])?).is_some() {
            return Err(invalid(format!(
                "duplicate conversion_check for {binding:?}"
            )));
        }
    }
    let mut explicit = BTreeMap::new();
    explicit_conversions(list(body)?, &mut explicit)?;
    if explicit != declared {
        return Err(invalid(format!(
            "explicit integer conversions must match provided conversion_check rules (code: {explicit:?}, contract: {declared:?})"
        )));
    }
    if explicit.values().any(|level| *level == "runtime")
        && !rules.iter().any(|rule| {
            rule["kind"] == "error_declaration" && rule["error_label"] == "ArithmeticOverflow"
        })
    {
        return Err(invalid(
            "a runtime integer conversion must declare ArithmeticOverflow in its provided contract",
        ));
    }
    Ok(())
}

fn expression(node: &Value, aliases: &Aliases<'_>) -> Result<String> {
    if node.is_object() {
        let pair = (
            string(&node["callee_impl_hash"])?,
            string(&node["required_contract_hash"])?,
        );
        let name = aliases
            .get(&pair)
            .ok_or_else(|| invalid("unresolved scalar call"))?;
        let args = list(&node["arguments"])?
            .iter()
            .map(|child| expression(child, aliases))
            .collect::<Result<Vec<_>>>()?;
        return Ok(format!("{name}({})", args.join(", ")));
    }
    match list(node)? {
        [tag, target, mode, line, column, value] if tag == "integer_conversion" => Ok(format!(
            "integer_conversion({}, {}, {}, {line}, {column})",
            expression(value, aliases)?,
            serde_json::to_string(string(target)?)?,
            serde_json::to_string(string(mode)?)?,
        )),
        [tag, value] if tag == "bool" && value.is_boolean() => {
            Ok(if value == true { "True" } else { "False" }.into())
        }
        [tag, name] if tag == "var" => Ok(identifier(name)?.into()),
        [tag, operator, left, right]
            if tag == "bin"
                && matches!(
                    operator.as_str(),
                    Some("+" | "-" | "*" | "/" | "==" | "!=" | "<" | "<=" | ">" | ">=")
                ) =>
        {
            Ok(format!(
                "({} {} {})",
                expression(left, aliases)?,
                string(operator)?,
                expression(right, aliases)?,
            ))
        }
        [tag, value] => {
            let kind = string(tag)?;
            let (low, high) = integer_type(kind)
                .ok_or_else(|| invalid(format!("invalid scalar expression {node}")))?;
            let number = value
                .as_i64()
                .map(i128::from)
                .or_else(|| value.as_u64().map(i128::from))
                .filter(|value| (low..=high).contains(value))
                .ok_or_else(|| invalid(format!("integer literal outside {kind} range")))?;
            Ok(if kind == "i64" {
                number.to_string()
            } else {
                format!("{kind}({number})")
            })
        }
        _ => Err(invalid(format!("invalid scalar expression {node}"))),
    }
}

fn block(
    source: &mut String,
    statements: &[Value],
    aliases: &Aliases<'_>,
    depth: usize,
) -> Result<()> {
    if statements.is_empty() {
        return Err(invalid("expected a nonempty scalar body or then branch"));
    }
    let indent = "    ".repeat(depth);
    for statement in statements {
        match list(statement)? {
            [tag, name, value] if tag == "let" => {
                writeln!(
                    source,
                    "{indent}{} = {}",
                    identifier(name)?,
                    expression(value, aliases)?
                )
                .unwrap();
            }
            [tag, value] if tag == "return" => {
                writeln!(source, "{indent}return {}", expression(value, aliases)?).unwrap();
            }
            [tag, name]
                if tag == "fail"
                    && matches!(
                        name.as_str(),
                        Some("ArithmeticOverflow" | "DivisionByZero" | "InvalidInput")
                    ) =>
            {
                writeln!(source, "{indent}return builtin__fail({name})").unwrap()
            }
            [tag, condition, yes, no] if tag == "if" => {
                writeln!(source, "{indent}if {}:", expression(condition, aliases)?).unwrap();
                block(source, list(yes)?, aliases, depth + 1)?;
                let no = list(no)?;
                if !no.is_empty() {
                    writeln!(source, "{indent}else:").unwrap();
                    block(source, no, aliases, depth + 1)?;
                }
            }
            _ => return Err(invalid(format!("invalid scalar statement {statement}"))),
        }
    }
    Ok(())
}

fn project(tables: &Value, version: &Value, entry: &Value) -> Result<Projection> {
    let functions = index(tables, "functions", "impl_hash")?;
    let interfaces = index(tables, "interfaces", "interface_hash")?;
    let mut contracts: BTreeMap<_, Vec<_>> = index(tables, "contracts", "contract_hash")?
        .into_keys()
        .map(|hash| (hash, Vec::new()))
        .collect();
    for rule in rows(tables, "contract_rules")? {
        contracts
            .get_mut(string(&rule["contract_hash"])?)
            .ok_or_else(|| invalid("contract rule references a missing function contract"))?
            .push(rule);
    }

    let mut pairs = BTreeSet::new();
    let mut calls = Vec::new();
    for (&caller, row) in &functions {
        let provided = string(&row["provided_contract_hash"])?;
        pairs.insert((caller, provided));
        check_conversion_modes(
            &row["canonical_body"],
            contracts.get(provided).map_or(&[], Vec::as_slice),
        )?;
        let mut pins = BTreeSet::new();
        call_pins(&row["canonical_body"], &mut pins)?;
        for (callee, required) in pins {
            pairs.insert((callee, required));
            calls.push(json!({
                "caller_impl_hash": caller, "callee_impl_hash": callee,
                "required_contract_hash": required,
            }));
        }
    }
    for row in rows(tables, "verification_obligations")? {
        if row["kind"] == "call_compatibility" {
            let callee = string(&row["callee_impl_hash"])?;
            if functions.contains_key(callee) {
                pairs.insert((callee, string(&row["caller_required_contract_hash"])?));
            }
        }
    }
    let mut names = BTreeMap::new();
    for row in rows(tables, "bindings")? {
        let hash = string(&row["interface_hash"])?;
        let interface = interfaces
            .get(hash)
            .ok_or_else(|| invalid("missing scalar interface"))?;
        pairs.insert((
            string(&row["impl_hash"])?,
            string(&interface["public_contract_hash"])?,
        ));
        if row["version_hash"] == *version {
            let name = string(&interface["name"])?;
            if *names.entry(name).or_insert(hash) != hash {
                return Err(invalid(format!(
                    "multiple revisions of export {name:?} in selected version"
                )));
            }
        }
    }

    let aliases: Aliases<'_> = pairs
        .into_iter()
        .map(|pair @ (implementation, required)| {
            let hash = Sha256::digest(format!("{implementation}:{required}").as_bytes());
            (pair, format!("function_{hash:x}"))
        })
        .collect();
    let mut identities = Map::new();
    let mut instances = BTreeMap::<&str, BTreeMap<&str, Value>>::new();
    let mut source = String::new();
    for (&(implementation, required), alias) in &aliases {
        let row = functions
            .get(implementation)
            .ok_or_else(|| invalid(format!("missing scalar implementation {implementation}")))?;
        let provided = string(&row["provided_contract_hash"])?;
        let (parameters, result) = signature(&row["typed_signature"])?;
        let typed = instances.entry(implementation).or_default();
        for pin in [required, provided] {
            if let std::collections::btree_map::Entry::Vacant(slot) = typed.entry(pin) {
                let rules = contracts
                    .get(pin)
                    .ok_or_else(|| invalid(format!("missing function contract {pin}")))?;
                slot.insert(clauses(rules, &parameters, result).map_err(|error| {
                    invalid(format!(
                        "contract {pin} on implementation {implementation}: {}",
                        error.message
                    ))
                })?);
            }
        }
        identities.insert(
            alias.clone(),
            json!({
                "implementation_hash": implementation, "required_or_public_contract_hash": required,
                "provided_contract_hash": provided,
            }),
        );
        let formals = parameters
            .iter()
            .map(|(name, kind)| format!("{name}: {}", if *kind == "i64" { "int" } else { kind }))
            .collect::<Vec<_>>()
            .join(", ");
        let result = if result == "i64" { "int" } else { result };
        writeln!(source, "def {alias}({formals}) -> {result}:").unwrap();
        block(&mut source, list(&row["canonical_body"])?, &aliases, 1)?;
    }
    if let Some(entry) = entry.as_str() {
        if !functions.get(entry).is_some_and(|target| {
            target["typed_signature"]["params"]
                .as_array()
                .is_some_and(Vec::is_empty)
        }) {
            return Err(invalid(
                "an executable entry point must be a parameterless scalar implementation",
            ));
        }
    }
    Ok(Projection {
        source,
        instances: json!(instances),
        identities,
        calls,
    })
}

struct Projection {
    source: String,
    instances: Value,
    identities: Map<String, Value>,
    calls: Vec<Value>,
}

fn failed(status: &Value, message: impl Into<String>) -> Value {
    json!({"ok": false, "code": "VerificationFailed", "message": message.into(), "report": status})
}

fn no_obligations() -> Value {
    json!({"status": "NO_OBLIGATIONS", "checks": []})
}

fn worker_list<'a>(value: &'a Value, name: &str) -> Result<&'a [Value]> {
    value[name]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| ServerError::new("ToolError", format!("solver worker omitted {name}")))
}

pub(super) fn handle(
    request: &Value,
    solve: impl FnOnce(Value) -> Result<Value>,
    check_state: impl FnOnce() -> Result<Value>,
) -> Result<Value> {
    let action = string(&request["action"])?;
    if !matches!(action, "validate" | "verify") {
        return Ok(json!({
            "ok": false, "code": "InvalidArguments", "message": "unknown scalar action",
        }));
    }
    let package = &request["package"];
    let tables = &package["tables"];
    let projection = super::run_timing::measure("backend-detail", "scalar projection", || {
        project(
            tables,
            &request["version_hash"],
            &request["entry_impl_hash"],
        )
    })?;
    let has_functions = !projection.source.is_empty();
    let has_float = !list(&request["floating_jobs"])?.is_empty();
    let mut has_state = !request["state_composition"].is_null();
    for name in [
        "state_compatibility_jobs",
        "state_construction_jobs",
        "state_mutation_jobs",
    ] {
        has_state |= !list(&request[name])?.is_empty();
    }
    has_state &= action == "verify";
    let has_concurrency = action == "verify" && !list(&request["concurrency_jobs"])?.is_empty();
    if action == "verify" && !has_functions && !has_float && !has_state && !has_concurrency {
        return Ok(json!({
            "ok": false, "code": "ValidationFailed", "message": "package contains no functions",
        }));
    }
    if action == "validate" && !has_functions && !has_float {
        return Ok(json!({"ok": true}));
    }
    let manifest = &package["manifest"];
    let worker = if has_functions || has_float || has_concurrency {
        solve(json!({
            "action": action,
            "source": projection.source, "contracts": projection.instances,
            "identities": projection.identities,
            "floating_jobs": request["floating_jobs"],
            "concurrency_jobs": request["concurrency_jobs"],
            "proof_cache": request["proof_cache"],
            "language_version": manifest["language_version"],
            "language_component_registry_digest": manifest["language_component_registry_digest"],
        }))?
    } else {
        json!({"ok": true})
    };
    if worker["ok"] != true || action == "validate" {
        return Ok(worker);
    }

    let mut report = if has_functions {
        let mut report = worker["scalar_report"].clone();
        if !report["status"].is_string() {
            return Err(ServerError::new(
                "ToolError",
                "solver worker omitted the scalar report",
            ));
        }
        report["scalar_status"] = report["status"].clone();
        report["contract_ir"] = worker["contract_ir"].clone();
        if let Some(checks) = report["checks"].as_array_mut() {
            for check in checks {
                let implementation = check["function"]
                    .as_str()
                    .and_then(|alias| projection.identities.get(alias))
                    .map(|identity| &identity["implementation_hash"]);
                let failures = check
                    .get_mut("body_counterexamples")
                    .and_then(Value::as_array_mut);
                for failure in failures.into_iter().flatten() {
                    if failure["kind"] == "narrowing-range" {
                        failure["caller_requirements"] = json!(projection
                            .calls
                            .iter()
                            .filter(|call| Some(&call["caller_impl_hash"]) == implementation)
                            .collect::<Vec<_>>());
                    }
                }
            }
        }
        report["identities"] = Value::Object(projection.identities);
        report["calls"] = Value::Array(projection.calls);
        report
    } else {
        no_obligations()
    };

    let mut message = has_functions.then(|| {
        format!(
            "scalar verification returned {}",
            report["status"].as_str().unwrap()
        )
    });
    if has_float {
        let checks = worker_list(&worker, "floating_checks")?;
        let statuses = checks
            .iter()
            .filter_map(|row| row["status"].as_str())
            .chain(report["status"].as_str())
            .collect::<BTreeSet<_>>();
        let status = ["REJECTED", "ERROR", "UNKNOWN", "UNSUPPORTED", "VERIFIED"]
            .into_iter()
            .find(|status| statuses.contains(status))
            .unwrap_or("ERROR");
        report["floating_checks"] = worker["floating_checks"].clone();
        report["floating_solver"] = worker["floating_solver"].clone();
        report["status"] = json!(status);
        message = Some(format!("verification returned {status}"));
    }
    let mut ok = matches!(
        report["status"].as_str(),
        Some("VERIFIED" | "NO_OBLIGATIONS")
    );
    if has_state {
        let state = check_state()?;
        let sections = [
            (
                "state_construction_checks",
                "record construction violates a state invariant",
            ),
            (
                "state_mutation_checks",
                "record mutation does not satisfy its state contract",
            ),
            (
                "state_composition_checks",
                "composed structure invariants are incompatible",
            ),
            (
                "state_compatibility_checks",
                "state contract invariants are incompatible",
            ),
        ];
        let mut rejected = None;
        let mut unknown = false;
        let mut verified = false;
        for (section, rejection_message) in sections {
            let checks = worker_list(&state, section)?;
            if checks.iter().any(|row| row["status"] == "REJECTED") {
                rejected.get_or_insert(rejection_message);
            }
            unknown |= checks.iter().any(|row| row["status"] == "UNKNOWN");
            verified |= checks.iter().any(|row| row["status"] == "VERIFIED");
            report[section] = state[section].clone();
        }
        report["state_solver"] = state["state_solver"].clone();
        report["reused_state_checks"] = state["reused_state_checks"].clone();
        if let Some(reason) = rejected {
            report["status"] = json!("REJECTED");
            message = Some(reason.into());
            ok = false;
        } else if unknown && ok {
            report["status"] = json!("UNKNOWN");
            message = Some("required state verification was inconclusive".into());
            ok = false;
        } else if verified && report["status"] == "NO_OBLIGATIONS" {
            report["status"] = json!("VERIFIED");
        }
    }
    if has_concurrency {
        let checks = worker_list(&worker, "concurrency_checks")?;
        if checks.iter().any(|row| row["status"] == "REJECTED") {
            report["status"] = json!("REJECTED");
            message = Some("a concurrent execution violates the function contract".into());
            ok = false;
        } else if ok && checks.iter().any(|row| row["status"] != "VERIFIED") {
            report["status"] = json!("UNSUPPORTED");
            message = Some("required concurrency verification is unsupported".into());
            ok = false;
        } else if report["status"] == "NO_OBLIGATIONS" {
            report["status"] = json!("VERIFIED");
        }
        report["concurrency_checks"] = worker["concurrency_checks"].clone();
        report["reused_concurrency_checks"] = worker["reused_concurrency_checks"].clone();
    }
    if ok {
        Ok(json!({"ok": true, "report": report}))
    } else {
        Ok(failed(
            &report,
            message.unwrap_or_else(|| "required verification failed".into()),
        ))
    }
}
