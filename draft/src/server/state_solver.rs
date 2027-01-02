//! Lower checked state obligations to SMT-LIB and record exact successful receipts.

mod region_protocol;
pub(crate) use region_protocol::{bind_protocol,verified_protocol};
mod components;
mod state_models;
pub(super) use components::values as component_values;
use super::{
    z3_solver::{Outcome, Solver},
    Result, ServerError,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

mod generation;
use super::record_result::Material;
pub(super) use generation::{Compatibility, Construction};

const BATCH_LIMIT: Duration = Duration::from_secs(30);

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("ValidationFailed", message)
}

fn text(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| invalid("invalid state obligation string"))
}

fn list(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("invalid state obligation list"))
}

fn obj(value: &Value) -> Result<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| invalid("invalid state obligation object"))
}

pub(super) fn constant(value: &Value) -> Result<String> {
    if let Some(value) = value.as_bool() {
        return Ok(value.to_string());
    }
    if let Some(value) = value.as_i64() {
        return Ok(if value < 0 {
            format!("(- {})", value.unsigned_abs())
        } else {
            value.to_string()
        });
    }
    value
        .as_u64()
        .map(|value| value.to_string())
        .ok_or_else(|| invalid("state rule has an invalid literal"))
}

pub(super) fn integer_bounds(kind: &str) -> Result<(String,u128)> {
    let signed = kind.starts_with('I');
    let width = match kind {
        "I8" | "U8" => 8,
        "I16" | "U16" => 16,
        "I32" | "U32" => 32,
        "I64" | "U64" => 64,
        _ => return Err(invalid(format!("unsupported state scalar type {kind}"))),
    };
    let maximum = (1_u128 << (width - u32::from(signed))) - 1;
    let minimum = if signed {
        format!("(- {})", maximum + 1)
    } else {
        "0".into()
    };
    Ok((minimum, maximum))
}

fn variable(script: &mut String, name: String, kind: &str) -> Result<String> {
    if kind == "Bool" {
        writeln!(script, "(declare-const {name} Bool)").unwrap();
    } else {
        let (minimum, maximum) = integer_bounds(kind)?;
        write!(script, "(declare-const {name} Int)\n(assert (>= {name} {minimum}))\n(assert (<= {name} {maximum}))\n").unwrap();
    }
    Ok(name)
}

pub(super) fn arguments(script: &mut String, parameters: &Value) -> Result<BTreeMap<String, String>> {
    obj(parameters)?
        .iter()
        .enumerate()
        .map(|(index, (name, kind))| {
            Ok((
                name.clone(),
                variable(script, format!("arg_{index}"), text(kind)?)?,
            ))
        })
        .collect()
}

pub(super) fn term(
    predicate: &Value,
    read_field: &mut impl FnMut(&Value) -> Result<String>,
) -> Result<String> {
    match text(&predicate["op"])? {
        "bool" | "int" => constant(&predicate["value"]),
        "field" => read_field(predicate),
        "not" => Ok(format!(
            "(not {})",
            term(&predicate["operand"], read_field)?
        )),
        "binary" => {
            let operator = match text(&predicate["operator"])? {
                "and" => "and",
                "or" => "or",
                "eq" => "=",
                "ne" => "distinct",
                "lt" => "<",
                "le" => "<=",
                "gt" => ">",
                "ge" => ">=",
                "add" => "+",
                "sub" => "-",
                _ => return Err(invalid("unsupported state rule operator")),
            };
            let left = term(&predicate["left"], read_field)?;
            let right = term(&predicate["right"], read_field)?;
            Ok(format!("({operator} {left} {right})"))
        }
        _ => Err(invalid("unsupported state rule predicate")),
    }
}

fn first_field(operand: &Value) -> Result<&str> {
    let parts = list(&operand["path"])?;
    match parts {
        [field] => text(field),
        _ => Err(invalid("record operation requires a direct scalar field")),
    }
}

fn field_kind(ty: &Value) -> Result<&str> {
    text(ty.get("constant_hash").unwrap_or(ty))
}

fn field_type<'a>(shape: &'a Value, path: &[String], structures: &'a Value) -> Result<&'a str> {
    if let Some(fields) = shape["fields"].as_array() {
        let entry = fields
            .iter()
            .find(|field| {
                field["path"].as_array().is_some_and(|segments| {
                    segments.len() == path.len()
                        && segments.iter().zip(path).all(|(item, part)| item == part)
                })
            })
            .ok_or_else(|| invalid("state role field is missing from its shape"))?;
        return field_kind(&entry["type"]);
    }
    let mut revision = text(&shape["struct_impl_hash"])?;
    for (index, member) in path.iter().enumerate() {
        let declaration = &structures[revision]["canonical_declaration"];
        if let Some(parent) = list(&declaration["parents"])?
            .iter()
            .find(|row| row["name"] == *member)
        {
            revision = text(&parent["struct_impl_hash"])?;
        } else {
            let field = list(&declaration["fields"])?
                .iter()
                .find(|row| row["name"] == *member)
                .ok_or_else(|| invalid("state role field is missing from its declaration"))?;
            if index + 1 == path.len() {
                return field_kind(&field["type"]);
            }
            revision = text(&field["type"]["struct_impl_hash"])?;
        }
    }
    Err(invalid("state predicate requires a scalar field"))
}

fn storage_kind<'a>(job: &Value, kind: &'a str) -> Result<&'a str> {
    if !matches!(kind,"IWord"|"UWord") { return Ok(kind); }
    let scope = &job["record_words"];
    let abi: llmlang_spg::structure_layout::TargetAbiProfile =
        serde_json::from_value(scope["target_abi_profile"].clone())
            .map_err(|_| invalid("word state requires an exact record ABI"))?;
    let word = abi.word_layout().map_err(super::validation)?;
    if scope["word_bits"] != word.width.bits() || scope["size_bytes"] != word.size_bytes()
        || scope["alignment_bytes"] != word.alignment_bytes || obj(&scope["layouts"])?.is_empty()
    {
        return Err(invalid("record word inputs differ from ABI"));
    }
    llmlang_spg::target_word::record_scalar(&abi,kind).map_err(super::validation)
}

fn record_variable(job: &Value, script: &mut String, name: String, kind: &str) -> Result<String> {
    if let Some(decl) = job["record_enums"].get(kind) {
        let variants = list(&decl["variants"])?;
        if variants.is_empty() || decl["copy_policy"] != "copyable"
            || variants.iter().any(|v| v["payload"] != json!([])) {
            return Err(invalid("expected exact copyable unit enum"));
        }
        writeln!(script,"(declare-const {name} Int)\n(assert (and (<= 0 {name}) (< {name} {})))",variants.len()).unwrap();
        return Ok(name);
    }
    variable(script,name,storage_kind(job,kind)?)
}

fn evaluate_compatibility(
    inputs: &generation::Inputs,
    job: &Value,
    structures: &Value,
    solver: &mut Solver,
    deadline: Instant,
) -> Result<Vec<Value>> {
    let rules = list(&job["rules"])?;
    let mode = text(&job["signature"]["compatibility"])?;
    let mut result = json!({
        "kind": "state_compatibility", "contract_hash": job["contract_hash"], "mode": mode,
        "rule_hashes": rules.iter().map(|rule| &rule["rule_hash"]).collect::<Vec<_>>(),
    });
    match mode {
        "disabled" => result["status"] = json!("DISABLED"),
        "runtime" => result["status"] = json!("DEFERRED"),
        "static" => {
            let query = generation::get(inputs, "compatibility", job, || {
                generation::compatibility(job, structures, rules).map(Material::Compatibility)
            })?;
            let Material::Compatibility(Compatibility { script, fields }) = query.as_ref() else {
                return Err(invalid("wrong state compatibility material"));
            };
            let values = fields.iter().map(|(_, symbol)| symbol.as_str()).collect::<Vec<_>>();
            match solver.check(script, &values, true, deadline)? {
                Outcome::Sat(model) => {
                    let witness = fields
                        .iter().map(|(key, _)| key)
                        .zip(model)
                        .map(|((role, path), value)| {
                            let value = match value.as_bool() {
                                Some(true) => "True".into(),
                                Some(false) => "False".into(),
                                None => value.to_string(),
                            };
                            json!({"role": role, "path": path, "value": value})
                        })
                        .collect::<Vec<_>>();
                    result["status"] = json!("VERIFIED");
                    result["witness"] = json!(witness);
                }
                Outcome::Unsat(core) => {
                    let conflict = rules
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| core.contains(&format!("rule_{index}")))
                        .map(|(_, rule)| &rule["rule_hash"])
                        .collect::<Vec<_>>();
                    if conflict.is_empty() {
                        return Err(invalid("Z3 returned a conflict without state rules"));
                    }
                    result["status"] = json!("REJECTED");
                    result["conflicting_rule_hashes"] = json!(conflict);
                }
                Outcome::Unknown(reason) => unknown(&mut result, reason),
            }
        }
        _ => return Err(invalid("unknown state compatibility mode")),
    }
    Ok(vec![result])
}

fn base_result(job: &Value, rule: &Value, kind: &str) -> Value {
    json!({
        "kind": kind, "implementation_hash": job["implementation_hash"],
        "struct_impl_hash": job["struct_impl_hash"], "contract_hash": job["contract_hash"],
        "rule_hash": rule["rule_hash"], "check_boundary": rule["check_boundary"],
    })
}

fn unknown(result: &mut Value, reason: impl Into<String>) {
    result["status"] = json!("UNKNOWN");
    result["reason"] = json!(reason.into());
}

fn value_at(values: &BTreeMap<String, String>, field: &str) -> Result<String> {
    values
        .get(field)
        .cloned()
        .ok_or_else(|| invalid(format!("unknown state field or parameter {field}")))
}

fn prove(
    solver: &mut Solver,
    script: &str,
    guarantee: String,
    models: &[(&str, &BTreeMap<String, String>)],
    result: &mut Value,
    deadline: Instant,
    history: Option<&super::verification_runs::History<'_>>,
) -> Result<()> {
    if let Some(history) = history {
        if let Some(run) = history.trusted_state(result, false) {
            history.accept(result, run);
            return Ok(());
        }
    }
    prove_with_certificate(solver, script, guarantee, models, result, deadline, None, None, false)
}

fn prove_with_certificate(
    solver: &mut Solver,
    script: &str,
    guarantee: String,
    models: &[(&str, &BTreeMap<String, String>)],
    result: &mut Value,
    deadline: Instant,
    certificates: Option<&super::proof_certificates::Certificates>,
    history: Option<&super::verification_runs::History<'_>>,
    record_result: bool,
) -> Result<()> {
    let query = format!("{script}(assert (not {guarantee}))\n");
    let values = models
        .iter()
        .flat_map(|(_, fields)| fields.values().map(String::as_str))
        .collect::<Vec<_>>();
    let candidate = certificates.and_then(|route| route.candidate(&query));
    if let Some(candidate) = &candidate {
        result["certificate_query_digest"] = json!(candidate.key());
        let mut saw_candidate = false;
        let hit = history.is_some_and(|history| history.state(result).any(|run| {
            saw_candidate = true;
            if candidate.replay_run(run, result) {
                history.certificate_hit(result, run);
                return true;
            }
            false
        }));
        let discharged = hit || history.is_none_or(|h| h.policy.is_none()) && candidate.replay(result);
        if let Some(history) = history {
            super::cache_stats::history_lookup(hit, saw_candidate, discharged);
            super::ci_trace::record(|| {
                use super::ci_trace::{digest, Event};
                let decision = if hit {
                    if result["verification_run_reuse"]["source"] == "package" { "package" } else { "local" }
                } else if discharged { "receipt" } else if saw_candidate { "unadmitted" } else { "absent" };
                Some(Event::new("alethe_certificate", history.trace_identity(result, None)?,
                    digest(candidate.checker_identity())?, decision,
                    if discharged { "verified" } else { "fallback" }))
            });
        }
        if discharged {
            result["status"] = json!("VERIFIED");
            result["solver_check"] = json!(false);
            return Ok(());
        }
    }
    let deadline = deadline + certificates.map_or(Duration::ZERO, |route| route.elapsed());
    if candidate.is_some() {
        result["solver_check"] = json!(true);
    }
    let outcome = if record_result {
        solver.check_record_result(&query, &values, deadline)?
    } else {
        solver.check(&query, &values, false, deadline)?
    };
    // Alethe, closed and decimal proof routes mark actual solver attempts.
    // Replayed certificates return above, and bare receipts stay deterministic.
    if result["solver_check"] == true {
        crate::proof_metrics::solver(result, solver.last_cpu_ns());
    }
    match outcome {
        Outcome::Unsat(_) => {
            result["status"] = json!("VERIFIED");
            if let Some(candidate) = candidate {
                candidate.issue(result);
            }
        }
        Outcome::Sat(model) => {
            result["status"] = json!("REJECTED");
            let mut model = model.into_iter();
            for (label, fields) in models {
                result[*label] = json!(fields.keys().zip(&mut model).collect::<BTreeMap<_, _>>());
            }
        }
        Outcome::Unknown(reason) => unknown(result, reason),
    }
    Ok(())
}

fn managed_value(value: &Value, arguments: &BTreeMap<String, String>) -> Result<String> {
    let Some(parameter) = value.get("parameter") else { return constant(value) };
    let argument = value_at(arguments, text(parameter)?)?;
    let Some(operator) = value.get("operator") else { return Ok(argument) };
    let operator = match text(operator)? {
        "add" => "+",
        "sub" => "-",
        _ => return Err(invalid("unsupported managed checked arithmetic")),
    };
    Ok(format!("({operator} {} {argument})", managed_value(&value["base"], arguments)?))
}

fn managed_counterexample(value: &Value, arguments: &Value) -> Result<Value> {
    let Some(parameter) = value.get("parameter") else { return Ok(value.clone()) };
    let argument = &arguments[text(parameter)?];
    let Some(operator) = value.get("operator") else { return Ok(argument.clone()) };
    let base = managed_counterexample(&value["base"], arguments)?
        .as_i64().ok_or_else(|| invalid("invalid managed arithmetic base"))?;
    let input = argument.as_i64().ok_or_else(|| invalid("invalid managed arithmetic witness"))?;
    match text(operator)? {
        "add" => base.checked_add(input),
        "sub" => base.checked_sub(input),
        _ => None,
    }.map(|result| json!(result)).ok_or_else(|| invalid("managed publication witness is outside I64"))
}

fn managed_witness(snapshot: &Value, arguments: &Value) -> Result<Value> {
    let fields = obj(snapshot)?.iter().map(|(field, value)| {
        Ok((field.clone(), managed_counterexample(value, arguments)?))
    }).collect::<Result<Map<_, _>>>()?;
    Ok(Value::Object(fields))
}

fn evaluate_managed_update(
    job: &Value, solver: &mut Solver, deadline: Instant,
    history: Option<&super::verification_runs::History<'_>>,
) -> Result<Vec<Value>> {
    let mut script = String::new();
    let mut arguments = BTreeMap::new();
    let ranges = match job.get("input_ranges") {
        Some(ranges) => list(ranges)?,
        None => job.get("input_range").map_or(&[][..], std::slice::from_ref),
    };
    let range_key = if job.get("input_ranges").is_some() { "input_ranges" } else { "input_range" };
    for (index, range) in ranges.iter().enumerate() {
        let name = if ranges.len() == 1 { "managed_input".into() } else { format!("managed_input_{index}") };
        let input = variable(&mut script, name, "I64")?;
        let low = constant(&range["minimum"])?;
        let high = constant(&range["maximum"])?;
        writeln!(script, "(assert (<= {low} {input} {high}))").unwrap();
        arguments.insert(text(&range["parameter"])?.to_owned(), input);
    }
    let models = if arguments.is_empty() { &[][..] } else { &[("arguments", &arguments)] };
    let mut evidence = Vec::new();
    let low = constant(&json!(i64::MIN))?;
    let high = constant(&json!(i64::MAX))?;
    let mut arithmetic_script = script.clone();
    for arithmetic in job["arithmetic"].as_array().into_iter().flatten() {
        let expression = managed_value(&arithmetic["value"], &arguments)?;
        let guarantee = format!("(<= {low} {expression} {high})");
        let field = text(&arithmetic["field"])?;
        let mut row = json!({
            "kind": "managed_region_update", "phase": "arithmetic",
            "implementation_hash": job["implementation_hash"],
            "struct_impl_hash": job["struct_impl_hash"], "contract_hash": job["contract_hash"],
            "check_boundary": "transaction_commit", "role_mapping": job["role_mapping"],
            "step": arithmetic["step"],
            "writes": [field.split('.').collect::<Vec<_>>()], "arithmetic": arithmetic["value"],
        });
        row[range_key] = job[range_key].clone();
        for key in ["type_hash", "layout_hash"] {
            if let Some(value) = job.get(key) {
                row[key] = value.clone();
            }
        }
        prove(solver, &arithmetic_script, guarantee.clone(), models, &mut row, deadline, history)?;
        if row["status"] == "REJECTED" {
            row["before"] = managed_witness(&job["before"], &row["arguments"])?;
            let operation = &arithmetic["value"];
            row["operands"] = json!({
                "base": managed_counterexample(&operation["base"], &row["arguments"])?,
                "request": row["arguments"][text(&operation["parameter"])?],
            });
        }
        evidence.push(row);
        // Checked arithmetic can reach the next step only if this one fit in I64.
        writeln!(arithmetic_script, "(assert {guarantee})").unwrap();
    }
    let publication_safe = evidence.iter().all(|row| row["status"] == "VERIFIED");
    let domain_rules = list(&job["rules"])?.iter().map(|rule| (rule, None));
    let mut component_rules = Vec::new();
    if let Some(components) = job.get("components") {
        for component in list(components)? {
            for rule in list(&component["rules"])? {
                component_rules.push((rule, Some(component)));
            }
        }
    }
    for (rule, component) in domain_rules.chain(component_rules) {
        for phase in ["admission", "publication"] {
            if (phase == "admission" && rule["kind"] != "invariant")
                || (phase == "publication" && !publication_safe)
            {
                continue;
            }
            let guarantee = term(&rule["predicate"], &mut |operand| {
                let role = text(&operand["role"])?;
                let member = if let Some(component) = component {
                    if role != "self" {
                        return Err(invalid("managed component invariant requires its self role"));
                    }
                    text(&component["component_path"][0])?
                } else {
                    text(&job["role_mapping"][role])?
                };
                let mut path = member.to_owned();
                for part in list(&operand["path"])? {
                    path.push('.');
                    path.push_str(text(part)?);
                }
                let state = if phase == "admission" || operand["state"] == "before" {
                    "before"
                } else {
                    "after"
                };
                managed_value(&job[state][path], &arguments)
            })?;
            let mut row = base_result(job, rule, "managed_region_update");
            row["phase"] = json!(phase);
            row["role_mapping"] = job["role_mapping"].clone();
            for key in [range_key, "type_hash", "layout_hash"] {
                if let Some(value) = job.get(key) {
                    row[key] = value.clone();
                }
            }
            if let Some(component) = component {
                for (root, local) in [
                    ("root_struct_impl_hash", "struct_impl_hash"),
                    ("root_type_hash", "type_hash"),
                    ("root_layout_hash", "layout_hash"),
                ] {
                    row[root] = job[local].clone();
                    row[local] = component[local].clone();
                }
                row["contract_hash"] = component["contract_hash"].clone();
                row["component_path"] = component["component_path"].clone();
            }
            prove(solver, &script, guarantee, models, &mut row, deadline, history)?;
            if row["status"] == "REJECTED" {
                row["before"] = managed_witness(&job["before"], &row["arguments"])?;
                if publication_safe {
                    row["after"] = managed_witness(&job["after"], &row["arguments"])?;
                }
            }
            evidence.push(row);
        }
    }
    Ok(evidence)
}

// Restrict width evidence to the physical declarations involved in this
// obligation. A constructor component also depends on its enclosing layout.
// An abstract view can consume a word only through a matching declaration.
pub(super) fn bind_record_words(job: &mut Value, structures: &Value, scope: &Value) -> Result<()> {
    let mut selected = scope.clone();
    let mut root = job.clone();
    if let Some(pin) = job["construction"].get("root_struct_impl_hash") {
        root["struct_impl_hash"] = pin.clone();
    }
    let dependencies = structure_dependencies(&root, structures)?;
    let view = list(&job["signature"]["roles"])?.iter().any(|role| {
        role["shape"]["fields"].as_array().is_some_and(|fields| {
            fields.iter().any(|field| matches!(field["type"].as_str(), Some("IWord" | "UWord")))
        })
    });
    let layouts = selected["layouts"].as_object_mut().ok_or_else(|| invalid("missing record word layouts"))?;
    layouts.retain(|_, revision| revision.as_str().is_some_and(|pin| {
        dependencies.contains_key(pin) || (view && !job["contract_hash"].is_null()
            && structures[pin]["canonical_declaration"]["contract_hash"] == job["contract_hash"])
    }));
    if !layouts.is_empty() {
        job["record_words"] = selected;
    }
    Ok(())
}

pub(super) fn bind_record_enums(job: &mut Value, structures: &Value, scope: &Value) -> Result<()> {
    let mut root = job.clone();
    if let Some(pin) = job["construction"].get("root_struct_impl_hash") {
        root["struct_impl_hash"] = pin.clone();
    }
    let dependencies = structure_dependencies(&root, structures)?;
    let mut enums = Map::new();
    let views = list(&job["signature"]["roles"])?.iter().map(|role| &role["shape"]);
    for shape in views.chain(dependencies.values().copied()) {
        for field in shape["fields"].as_array().into_iter().flatten() {
            if let Some(pin) = field["type"]["constant_hash"].as_str() {
                let decl = scope.get(pin).ok_or_else(|| invalid("missing state enum pin"))?;
                enums.insert(pin.to_string(),decl.clone());
            }
        }
    }
    if !enums.is_empty() { job["record_enums"] = Value::Object(enums); }
    Ok(())
}

fn composition_jobs(request: &Value, structures: &Value) -> Result<Value> {
    let composition = &request["state_composition"];
    let mut jobs = Vec::new();
    if !composition.is_null() {
        for root in list(&composition["roots"])? {
            let mut job = json!({"struct_impl_hash": root, "signature": {"roles": []}});
            let declarations = structure_dependencies(&job, structures)?;
            let contracts: Map<String, Value> = declarations.keys()
                .filter_map(|&revision| composition["contracts"].get(revision)
                    .map(|contract| (revision.to_owned(), contract.clone())))
                .collect();
            if !contracts.is_empty() {
                job["contracts"] = Value::Object(contracts);
                if let Some(scope) = composition.get("record_words") {
                    bind_record_words(&mut job, structures, scope)?;
                }
                if let Some(scope) = composition.get("record_enums") {
                    bind_record_enums(&mut job, structures, scope)?;
                }
                jobs.push(job);
            }
        }
    }
    Ok(Value::Array(jobs))
}

type Scope<'a> = (Vec<String>, &'a str, &'a Value);

fn composition_scopes<'a>(
    job: &'a Value,
    structures: &'a Value,
    deadline: Instant,
) -> Result<Option<Vec<Scope<'a>>>> {
    let root = text(&job["struct_impl_hash"])?;
    let mut scopes = Vec::new();
    let mut pending = vec![(Vec::<String>::new(), root)];
    while let Some((path, revision)) = pending.pop() {
        if Instant::now() >= deadline {
            return Ok(None);
        }
        if let Some(contract) = job["contracts"].get(revision) {
            scopes.push((path.clone(), revision, contract));
        }
        let declaration = &structures[revision]["canonical_declaration"];
        let children = list(&declaration["parents"])?.iter()
            .map(|parent| (&parent["name"], &parent["struct_impl_hash"]))
            .chain(list(&declaration["fields"])?.iter()
                .filter_map(|field| field["type"].get("struct_impl_hash")
                    .map(|pin| (&field["name"], pin))));
        for (name, pin) in children.rev() {
            let mut child_path = path.clone();
            child_path.push(text(name)?.to_owned());
            pending.push((child_path, text(pin)?));
        }
    }
    Ok(Some(scopes))
}

fn evaluate_composition(
    job: &Value,
    structures: &Value,
    solver: &mut Solver,
    deadline: Instant,
) -> Result<Vec<Value>> {
    let root = text(&job["struct_impl_hash"])?;
    let mut result = json!({"struct_impl_hash": root});
    let Some(scopes) = composition_scopes(job, structures, deadline)? else {
        result["status"] = json!("UNKNOWN");
        result["reason"] = json!("verification time limit");
        return Ok(vec![result]);
    };
    if scopes.len() < 2 {
        return Ok(Vec::new());
    }

    let shape = json!({"struct_impl_hash": root});
    let mut fields = BTreeMap::<Vec<String>, String>::new();
    let mut script = String::new();
    let mut provenance = Vec::new();
    for (prefix, revision, contract) in scopes {
        for rule in list(&contract["rules"])? {
            if Instant::now() >= deadline {
                result["status"] = json!("UNKNOWN");
                result["reason"] = json!("verification time limit");
                return Ok(vec![result]);
            }
            let predicate = term(&rule["predicate"], &mut |operand| {
                let mut path = prefix.clone();
                for part in list(&operand["path"])? {
                    path.push(text(part)?.to_owned());
                }
                if let Some(name) = fields.get(&path) {
                    return Ok(name.clone());
                }
                let kind = field_type(&shape, &path, structures)?;
                let name = record_variable(job,&mut script, format!("field_{}", fields.len()), kind)?;
                fields.insert(path, name.clone());
                Ok(name)
            })?;
            let index = provenance.len();
            writeln!(script, "(assert (! {predicate} :named rule_{index}))").unwrap();
            provenance.push(json!({
                "component_path": prefix, "struct_impl_hash": revision,
                "contract_hash": contract["contract_hash"], "rule_hash": rule["rule_hash"],
            }));
        }
    }
    let names = fields.values().map(String::as_str).collect::<Vec<_>>();
    match solver.check(&script, &names, true, deadline)? {
        Outcome::Sat(model) => {
            let mut witness = json!({});
            for (path, value) in fields.keys().zip(model) {
                let mut slot = &mut witness;
                for member in path {
                    slot = &mut slot[member];
                }
                *slot = value;
            }
            result["status"] = json!("VERIFIED");
            result["witness"] = witness;
        }
        Outcome::Unsat(core) => {
            let conflicts = provenance.iter().enumerate()
                .filter(|(index, _)| core.contains(&format!("rule_{index}")))
                .map(|(_, rule)| rule)
                .collect::<Vec<_>>();
            if conflicts.is_empty() {
                return Err(invalid("Z3 returned a conflict without composed state rules"));
            }
            result["status"] = json!("REJECTED");
            result["conflicts"] = json!(conflicts);
        }
        Outcome::Unknown(reason) => {
            result["status"] = json!("UNKNOWN");
            result["reason"] = json!(reason);
        }
    }
    result["rules"] = json!(provenance);
    Ok(vec![result])
}

fn can_certify_construction(job: &Value) -> bool {
    job.get("staged_write").is_none() && job.get("observation").is_none()
}

fn construction_rules(job: &Value) -> Result<impl Iterator<Item = &Value>> {
    let mutation = job.get("staged_write").is_some() && job.get("observation").is_none();
    Ok(list(&job["rules"])?.iter().filter(move |rule| {
        rule["kind"] == "invariant" || mutation && rule["kind"] == "transition"
    }))
}

// Derive the same ordered subjects for a solver run and a local verdict hit.
// Solver diagnostics, certificates and reuse metadata are never premises.
fn construction_subject(job: &Value, rule: &Value, sites_empty: bool) -> Result<Value> {
    let construction = &job["construction"];
    let staged_write = job.get("staged_write");
    let observation = job.get("observation");
    let mutation = staged_write.filter(|_| observation.is_none());

    let kind = if mutation.is_some() { "structure_mutation" } else { "structure_construction" };
    let mut result = base_result(job, rule, kind);
    if let Some(write) = staged_write {
        for key in ["before", "writes", "callee_impl_hash", "required_contract_hash"] {
            result[key] = write[key].clone();
        }
        if rule["check_boundary"] == "write" {
            result["step"] = write["step"].clone();
        }
        if mutation.is_some() {
            result["rule_kind"] = rule["kind"].clone();
        }
    }
    if let Some(observation) = observation {
        result["declared_boundary"] = rule["check_boundary"].clone();
        result["check_boundary"] = json!("observation");
        for key in ["callee_impl_hash", "required_contract_hash", "reads", "step"] {
            result[key] = observation[key].clone();
        }
    }
    for key in [
        "record_enums", "record_words", "type_hash", "layout_hash", "root_type_hash",
        "root_layout_hash", "observation_call_chain", "initializer_call",
        "partial_initialization", "cleanup_sequence", "owned_moves",
    ] {
        if let Some(pin) = job.get(key) {
            result[key] = pin.clone();
        }
    }
    if let Some(source) = job.get("projected_input") {
        result["projected_input_digest"] = json!(digest(source.clone())?);
    }
    let scoped = construction.get("component_path");
    if let Some(path) = scoped {
        result["component_path"] = path.clone();
        result["root_struct_impl_hash"] = construction["root_struct_impl_hash"].clone();
    }
    if let Some(calls) = job["projected_input"].get("calls") {
        result["projected_calls"] = calls.clone();
    }
    let field_arguments = obj(&construction["field_arguments"])?;
    if rule["kind"] == "transition" {
        result["after"] = construction["fields"].clone();
    } else if construction.get("component_inputs").is_none() && field_arguments.is_empty() && sites_empty {
        result["state"] = construction["fields"].clone();
    }
    Ok(result)
}

fn construction_receipt(job: &Value, rows: &[Value], sites_empty: bool) -> Result<bool> {
    let mut remaining = rows.iter();
    for rule in construction_rules(job)? {
        let mut expected = construction_subject(job, rule, sites_empty)?;
        expected["status"] = json!("VERIFIED");
        if remaining.next() != Some(&expected) {
            return Ok(false);
        }
    }
    Ok(!rows.is_empty() && remaining.next().is_none())
}

#[test]
fn construction_receipts_require_exact_effects_and_ordered_rule_coverage() {
    let mut job = json!({
        "implementation_hash":"caller", "struct_impl_hash":"record", "contract_hash":"contract",
        "construction":{"fields":{"n":2},"field_arguments":{}},
        "staged_write":{"before":{"n":1},"writes":[["n"]],"step":3,
            "callee_impl_hash":"setter","required_contract_hash":"write-contract"},
        "rules":[{"kind":"invariant","rule_hash":"range","check_boundary":"write"},
                 {"kind":"transition","rule_hash":"increase","check_boundary":"operation_exit"}]
    });
    let mut first = json!({
        "kind":"structure_mutation","implementation_hash":"caller","struct_impl_hash":"record",
        "contract_hash":"contract","before":{"n":1},"writes":[["n"]],"step":3,
        "callee_impl_hash":"setter","required_contract_hash":"write-contract",
        "rule_hash":"range","rule_kind":"invariant","check_boundary":"write",
        "state":{"n":2},"status":"VERIFIED"
    });
    let mut second = first.clone();
    second.as_object_mut().unwrap().remove("step");
    second.as_object_mut().unwrap().remove("state");
    second["after"] = json!({"n":2});
    second["rule_hash"] = json!("increase");
    second["rule_kind"] = json!("transition");
    second["check_boundary"] = json!("operation_exit");
    let rows = [first.clone(), second.clone()];
    assert!(construction_receipt(&job, &rows, true).unwrap());
    assert!(!construction_receipt(&job, &rows[..1], true).unwrap());
    assert!(!construction_receipt(&job, &[second, first.clone()], true).unwrap());
    for field in ["before", "writes", "callee_impl_hash", "required_contract_hash", "step", "checked_certificate"] {
        let mut stale = rows.clone();
        stale[0][field] = json!("stale");
        assert!(!construction_receipt(&job, &stale, true).unwrap());
    }

    job["observation"] = json!({"reads":[["n"]],"step":4,"callee_impl_hash":"reader",
        "required_contract_hash":"read-contract"});
    job["observation_call_chain"] = json!([{"callee_impl_hash":"inner"}]);
    first.as_object_mut().unwrap().remove("rule_kind");
    first["kind"] = json!("structure_construction");
    first["declared_boundary"] = json!("write");
    first["check_boundary"] = json!("observation");
    for key in ["callee_impl_hash", "required_contract_hash", "reads", "step"] {
        first[key] = job["observation"][key].clone();
    }
    first["observation_call_chain"] = job["observation_call_chain"].clone();
    let observed = std::slice::from_ref(&first);
    assert!(construction_receipt(&job, observed, true).unwrap());
    assert!(!construction_receipt(&job, observed, false).unwrap());
    job["observation_call_chain"][0]["callee_impl_hash"] = json!("replacement");
    assert!(!construction_receipt(&job, observed, true).unwrap());
}

fn evaluate_construction(
    inputs: &generation::Inputs,
    job: &Value,
    input_sat: &mut state_models::InputSat,
    solver: &mut Solver,
    deadline: Instant,
    certificates: Option<&super::proof_certificates::Certificates>,
    history: Option<&super::verification_runs::History<'_>>,
) -> Result<Vec<Value>> {
    let query = generation::get(inputs, "construction", job, || {
        generation::construction(job).map(Material::Construction)
    })?;
    let Material::Construction(Construction { script, arguments, values, before, predicates, input_premise, sites, arithmetic, boolean_fields }) = query.as_ref() else {
        return Err(invalid("wrong state construction material"));
    };
    let construction = &job["construction"];
    // A cached formula does not establish a satisfiable input domain.
    if let Some(premise) = input_premise {
        if !input_sat.check(job, premise, arguments, solver, deadline)? {
            return Err(invalid("cannot establish a satisfiable projected record input"));
        }
    }
    let mut predicates = predicates.iter();
    let mut reports = Vec::new();
    for rule in construction_rules(job)? {
        let mut result = construction_subject(job, rule, sites.is_empty())?;
        let transition_before = before.as_ref().filter(|_| rule["kind"] == "transition");
        let predicate = predicates.next().ok_or_else(|| invalid("missing construction condition"))?;
        // Each literal establishes its own invariant, even when dead after
        // initialization. Only the selected branch constructs its value.
        // Report the first executed invalid literal, not a later valid return.
        // Keep each rule's witness symbols local to its own query.
        let mut query = script.clone();
        let mut witness = values.clone();
        let mut predicate = predicate.clone();
        for (index, (guard, site)) in sites.iter().enumerate().rev() {
            let required = term(&rule["predicate"], &mut |operand| value_at(site, first_field(operand)?))?;
            let failed = format!("invalid_site_{index}");
            writeln!(query, "(define-fun {failed} () Bool (and {guard} (not {required})))").unwrap();
            predicate = format!("(and (not {failed}) {predicate})");
            for (slot, (name, current)) in witness.iter_mut().enumerate() {
                let actual = value_at(site, name)?;
                let selected = format!("observed_{index}_{slot}");
                let sort = if boolean_fields.contains(name) { "Bool" } else { "Int" };
                writeln!(query, "(define-fun {selected} () {sort} (ite {failed} {actual} {current}))").unwrap();
                *current = selected;
            }
        }
        let models = if let Some(before) = transition_before {
            vec![("before", before), ("after", &witness)]
        } else if result.get("state").is_some() {
            vec![("state", &witness)]
        } else {
            vec![("state", &witness), ("arguments", arguments)]
        };
        if let Some(calls) = job["projected_input"].get("calls") {
            predicate = components::call_conditions(construction,calls,&arguments,predicate)?;
        }
        // Definedness is a goal, never an assumption. Retain evaluated
        // intermediates even when discarded before constructing the record.
        if !arithmetic.is_empty() {
            predicate = format!("(and {} {predicate})", arithmetic.join(" "));
        }
        let certificate_route = certificates.filter(|_| can_certify_construction(job));
        if let Some(history) = history.filter(|h| h.policy.is_some()) {
            let wire = format!("{query}(assert (not {predicate}))\n");
            if let Some(candidate) = certificate_route.and_then(|route| route.candidate(&wire)) {
                result["certificate_query_digest"] = json!(candidate.key());
            }
            if let Some(run) = history.trusted_state(&result, can_certify_construction(job)) {
                history.accept(&mut result, run);
                reports.push(result);
                continue;
            }
        }
        prove_with_certificate(solver, &query, predicate, &models, &mut result, deadline,
            certificate_route, history, false)?;
        reports.push(result);
    }
    if predicates.next().is_some() { return Err(invalid("extra construction condition")); }
    Ok(reports)
}

fn assignment_value(
    value: &Value,
    state: &BTreeMap<String, String>,
    locals: &BTreeMap<String, String>,
    arguments: &BTreeMap<String, String>,
) -> Result<String> {
    if let Some(literal) = value.get("literal") {
        constant(literal)
    } else if let Some(field) = value.get("field") {
        value_at(state, text(field)?)
    } else if let Some(local) = value.get("local") {
        value_at(locals, text(local)?)
    } else {
        value_at(arguments, text(&value["parameter"])?)
    }
}

fn assign_field(
    state: &mut BTreeMap<String, String>,
    write: &Value,
    assigned: String,
) -> Result<BTreeMap<String, String>> {
    let [field] = list(write)? else {
        return Err(invalid("state assignment requires one scalar field"));
    };
    let old = state.clone();
    state.insert(text(field)?.into(), assigned);
    Ok(old)
}

#[derive(Clone, Copy)]
enum ComposedBoundary {
    Observation,
    StagedObservation(usize),
    Write(usize),
    CallExit,
    OperationExit,
}

// A discriminant and independent scalar payload slots represent every
// value of this exact closed enum. Only the selected arm observes its slots.
// Repeated projections of the same occurrence share the same entry symbols.
fn enum_selection(
    job: &Value, calc: &Value, writes: &[Value], script: &mut String,
    before: &mut BTreeMap<String,String>,
) -> Result<String> {
    let path = &calc["source"];
    let key = list(path)?.iter().map(text).collect::<Result<Vec<_>>>()?.join(".");
    let pin = text(&calc["constant_hash"])?;
    let variants = list(&job["record_enums"][pin]["variants"])?;
    let cases = list(&calc["cases"])?;
    if variants.len() != cases.len() || cases.is_empty() { return Err(invalid("incomplete enum selection")); }
    let at = calc["at"].as_u64().and_then(|n| writes.get(..n as usize))
        .ok_or_else(|| invalid("missing enum snapshot"))?;
    if let Some(write) = at.iter().rev().find(|w| w["path"] == *path) {
        let v = &write["enum_value"];
        let case = v["tag"].as_u64().and_then(|n| cases.get(n as usize))
            .ok_or_else(|| invalid("missing enum constructor"))?;
        let case = if let Some(n) = case["guard"].as_u64() {
            match v["args"][n as usize].as_bool().ok_or_else(|| invalid("missing Boolean payload"))? {
                true => &case["hit"],
                false => &case["miss"],
            }
        } else { case };
        return match case["slot"].as_u64() {
            Some(i) => constant(&v["args"][i as usize]),
            None => constant(&case["literal"]),
        };
    }
    let mut symbol = |suffix:String,ty:&str| -> Result<String> {
        let id = format!("{key}#{suffix}");
        if let Some(name) = before.get(&id) { return Ok(name.clone()); }
        let name = variable(script,format!("before_{}",before.len()),ty)?;
        before.insert(id,name.clone());
        Ok(name)
    };
    let tag = symbol("tag".into(),"U32")?;
    let mut result = None;
    for (i,case) in cases.iter().enumerate().rev() {
        let mut project = |arm: &Value| match arm["slot"].as_u64() {
            Some(n) => symbol(format!("{i}_{n}"),text(&variants[i]["payload"][n as usize])?),
            None => constant(&arm["literal"]),
        };
        let value = if let Some(n) = case["guard"].as_u64() {
            let hit = project(&case["hit"])?;
            let miss = project(&case["miss"])?;
            let guard = symbol(format!("{i}_{n}"),"Bool")?;
            format!("(ite {guard} {hit} {miss})")
        } else { project(case)? };
        result = Some(match result {
            None => value,
            Some(other) => format!("(ite (= {tag} {i}) {value} {other})"),
        });
    }
    writeln!(script,"(assert (< {tag} {}))",variants.len()).unwrap();
    result.ok_or_else(|| invalid("empty enum projection"))
}

fn quotient(left: &str, right: &str, signed: bool) -> String {
    if !signed { return format!("(div {left} {right})"); }
    // SMT-LIB div rounds differently for negative dividends. Divide
    // magnitudes and apply the quotient sign after integer division.
    format!("(let ((x {left}) (y {right})) (let ((q (div (abs x) (abs y)))) (ite (= (< x 0) (< y 0)) q (- q))))")
}

fn evaluate_composed_mutation(
    job: &Value,
    structures: &Value,
    solver: &mut Solver,
    deadline: Instant,
    history: Option<&super::verification_runs::History<'_>>,
) -> Result<Vec<Value>> {
    // A single independent Boolean selects the prefix exit. Prove both
    // operation boundaries from the same entry, including transitions.
    if let Some(at) = job.get("early_exit_after") {
        let mut path = job.clone();
        path.as_object_mut().unwrap().remove("early_exit_after");
        path["exit"] = json!("normal");
        let mut reports = evaluate_composed_mutation(&path, structures, solver, deadline, history)?;
        let writes = path["composed_mutation"]["writes"].as_array_mut().ok_or_else(|| invalid("missing record writes"))?;
        let count = at.as_u64().and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n > 0 && *n <= writes.len()).ok_or_else(|| invalid("invalid early return boundary"))?;
        writes.truncate(count);
        path["exit"] = json!("early");
        if let Some(code) = job.get("early_error") {
            path["error_code"] = code.clone();
            if path.get("selected_cleanups").is_some() {
                path["owner_exit"] = json!("destroy");
            }
        }
        reports.extend(evaluate_composed_mutation(&path, structures, solver, deadline, history)?);
        return Ok(reports);
    }
    let mutation = &job["composed_mutation"];
    let observation = mutation.get("observe");
    let exclusive_call = mutation.get("exclusive_call");
    let writes = if observation.is_some() { &[] } else { list(&mutation["writes"])? };
    let mut staged = Vec::new();
    if let Some(observations) = mutation.get("observations") {
        for call in list(observations)? {
            let at = call["after_write"].as_u64().and_then(|value| usize::try_from(value).ok())
                .filter(|at| *at > 0 && *at < writes.len())
                .filter(|at| staged.last().is_none_or(|(_, prior)| prior <= at))
                .ok_or_else(|| invalid("shared observations require ordered positions between writes"))?;
            staged.push((call, at));
        }
    }
    let observation_step = |index: usize| staged[index].1 + index + 1;
    let write_step = |ordinal: usize| ordinal + staged.partition_point(|(_, at)| *at < ordinal);
    let write_range = exclusive_call.and_then(|call| call.get("write_range"));
    let (call_start, call_end) = if let Some(range) = write_range {
        let index = |key: &str| range[key].as_u64().and_then(|value| usize::try_from(value).ok());
        let (Some(start), Some(end)) = (index("start"), index("end")) else {
            return Err(invalid("exclusive call requires exact write boundaries"));
        };
        if start >= end || end > writes.len() {
            return Err(invalid("exclusive call writes exceed the enclosing operation"));
        }
        (start, end)
    } else {
        (0, writes.len())
    };
    let paths = writes.iter().map(|write| &write["path"]).collect::<Vec<_>>();
    let disjoint_parent_writes = mutation["disjoint_parent_writes"] == true;
    let write_paths = paths.iter().map(|path| list(path)?.iter().map(text).collect::<Result<Vec<_>>>())
        .collect::<Result<Vec<_>>>()?;
    let shape = json!({"struct_impl_hash": job["struct_impl_hash"]});
    let mut script = String::new();
    let mut before = BTreeMap::new();
    let mut changes = vec![BTreeMap::new()];
    let calculations = job["calculations"].as_array().into_iter().flatten()
        .filter(|calc| calc["branch"] == "both" || calc["branch"] == job["exit"])
        .collect::<Vec<_>>();
    let mut temps = BTreeMap::new();
    for calc in &calculations {
        let index = calc["temp"].as_u64().ok_or_else(|| invalid("missing expression slot"))?;
        let name = format!("calc_{index}");
        let sort = if calc["kind"] == "Bool" { "Bool" } else { "Int" };
        writeln!(script,"(declare-const {name} {sort})").unwrap();
        temps.insert(index,name);
    }
    for (write, path) in writes.iter().zip(&write_paths) {
        let field = path.join(".");
        let leaf = |path: &[&str]| field_type(&shape, &path.iter().map(|s| s.to_string()).collect::<Vec<_>>(), structures);
        let kind = leaf(path)?;
        if write.get("kind").is_some_and(|ty| ty != kind) { return Err(invalid("wrong record write type")); }
        if write.get("enum_value").is_some() {
            // Enum projections use the last concrete write in this prefix.
            changes.push(changes.last().expect("entry state").clone());
            continue;
        }
        if !before.contains_key(&field) {
            let name = record_variable(job,&mut script, format!("before_{}", before.len()), kind)?;
            before.insert(field.clone(), name);
        }
        let mut updated = changes.last().expect("entry state present").clone();
        let value = if let Some(temp) = write["temp"].as_u64() {
            temps.get(&temp).cloned().ok_or_else(|| invalid("missing arithmetic result"))?
        } else if let Some(source) = write.get("source") {
            let source = list(source)?.iter().map(text).collect::<Result<Vec<_>>>()?;
            if leaf(&source)? != kind { return Err(invalid("record field types differ")); }
            let key = source.join(".");
            let snapshot = match write.get("source_at") {
                Some(at) => at.as_u64().and_then(|n| usize::try_from(n).ok())
                    .and_then(|n| changes.get(n)).ok_or_else(|| invalid("missing scalar snapshot state"))?,
                None => &updated,
            };
            if let Some(value) = snapshot.get(&key).or_else(|| before.get(&key)) {
                value.clone()
            } else {
                let value = record_variable(job,&mut script, format!("before_{}", before.len()), kind)?;
                before.insert(key, value.clone());
                value
            }
        } else {
            constant(&write["value"])?
        };
        updated.insert(field, value);
        changes.push(updated);
    }
    // Define mathematical results without assuming they fit. Every intermediate
    // range is a proof goal, including unused bindings and exit expressions.
    let mut bounds = Vec::new();
    for calc in &calculations {
        let temp = &temps[&calc["temp"].as_u64().unwrap()];
        if calc["op"] == "select" {
            let expression = enum_selection(job,calc,writes,&mut script,&mut before)?;
            writeln!(script,"(assert (= {temp} {expression}))").unwrap();
            // The exact arm types and their source ranges were checked.
            bounds.push("true".to_owned());
            continue;
        }
        let mut operand = |input: &Value| -> Result<String> {
            if let Some(temp) = input["temp"].as_u64() {
                return temps.get(&temp).cloned().ok_or_else(|| invalid("inactive expression input"));
            }
            if let Some(source) = input.get("source") {
                let path = list(source)?.iter().map(|s| Ok(text(s)?.to_owned())).collect::<Result<Vec<_>>>()?;
                let kind = field_type(&shape,&path,structures)?;
                if input["kind"] != kind { return Err(invalid("wrong expression field kind")); }
                let key = path.join(".");
                let state = input["source_at"].as_u64().and_then(|n| changes.get(n as usize))
                    .ok_or_else(|| invalid("invalid expression snapshot"))?;
                if let Some(v) = state.get(&key).or_else(|| before.get(&key)) { return Ok(v.clone()); }
                let name = record_variable(job,&mut script,format!("before_{}",before.len()),kind)?;
                before.insert(key,name.clone());
                return Ok(name);
            }
            constant(&input["value"])
        };
        let left = operand(&calc["left"])?;
        let kind = storage_kind(job,text(&calc["kind"])?)?;
        let (lo,hi) = integer_bounds(kind)?;
        let mut defined = "true".to_owned();
        let expression = match text(&calc["op"])? {
            "convert" => left,
            op @ ("div" | "rem") => {
                let right = operand(&calc["right"])?;
                let signed = kind.starts_with('I');
                defined = if signed {
                    format!("(and (distinct {right} 0) (not (and (= {left} {lo}) (= {right} (- 1)))))")
                } else { format!("(distinct {right} 0)") };
                let q = quotient(&left,&right,signed);
                if op == "div" { q } else { format!("(- {left} (* {q} {right}))") }
            }
            op => {
                let op = match op {
                    "add" => "+", "sub" => "-", "mul" => "*",
                    _ => return Err(invalid("unsupported field arithmetic")),
                };
                format!("({op} {left} {})",operand(&calc["right"])?)
            }
        };
        writeln!(script,"(assert (= {temp} {expression}))").unwrap();
        bounds.push(format!("(and {defined} (<= {lo} {temp}) (<= {temp} {hi}))"));
    }
    let mut guarantees = Vec::new();
    for scope in list(&mutation["scopes"])? {
        let prefix = list(&scope["component_path"])?.iter().map(text).collect::<Result<Vec<_>>>()?;
        let mut resolve = |operand: &Value, state: usize| {
            let mut path = prefix.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
            for part in list(&operand["path"])? {
                path.push(text(part)?.to_owned());
            }
            let key = path.join(".");
            if let Some(value) = changes[state].get(&key) {
                return Ok(value.clone());
            }
            if let Some(name) = before.get(&key) {
                return Ok(name.clone());
            }
            let kind = field_type(&shape, &path, structures)?;
            let name = record_variable(job,&mut script, format!("before_{}", before.len()), kind)?;
            before.insert(key, name.clone());
            Ok(name)
        };
        let mut invariants = Vec::new();
        for rule in list(&scope["rules"])? {
            if rule["kind"] == "invariant" {
                invariants.push(term(&rule["predicate"], &mut |operand| resolve(operand, 0))?);
            }
            let mut add_goal = |before, after, boundary| -> Result<()> {
                let guarantee = term(&rule["predicate"], &mut |operand| {
                    resolve(operand, if operand["state"] == "before" { before } else { after })
                })?;
                guarantees.push((scope, rule, guarantee, before, after, boundary));
                Ok(())
            };
            if rule["kind"] == "invariant" {
                if observation.is_some() || exclusive_call.is_some() {
                    add_goal(call_start, call_start, ComposedBoundary::Observation)?;
                }
                for (index, (_, at)) in staged.iter().enumerate() {
                    add_goal(*at, *at, ComposedBoundary::StagedObservation(index))?;
                }
            }
            // Unwritten sibling invariants constrain entry. No write or
            // transition on a sibling is implied by this parent projection.
            if mutation["explicit_parent"] == true && !write_paths.iter().any(|path| path.starts_with(&prefix)) {
                continue;
            }
            if observation.is_some() {
                continue;
            } else if rule["check_boundary"] == "write" {
                for (index, path) in write_paths.iter().enumerate() {
                    if !disjoint_parent_writes || path.starts_with(&prefix) {
                        add_goal(index, index + 1, ComposedBoundary::Write(index + 1))?;
                    }
                }
            } else {
                if write_range.is_some_and(|range| scope["component_path"] == range["component_path"]) {
                    add_goal(call_start, call_end, ComposedBoundary::CallExit)?;
                }
                add_goal(0, writes.len(), ComposedBoundary::OperationExit)?;
            }
        }
        for invariant in invariants {
            writeln!(script, "(assert {invariant})").unwrap();
        }
    }
    if disjoint_parent_writes || !staged.is_empty() {
        guarantees.sort_by_key(|(_, _, _, _, _, boundary)| match *boundary {
            ComposedBoundary::StagedObservation(index) => observation_step(index),
            ComposedBoundary::Write(ordinal) => write_step(ordinal),
            _ => usize::MAX,
        });
    }
    let states = changes.into_iter().map(|changes| {
        let mut state = before.clone();
        state.extend(changes);
        state
    }).collect::<Vec<_>>();
    let entry = solver.check(&script, &[], false, deadline)?;
    // Prove ranges before asking for any post-state model. An overflowing
    // U64 product, for instance, is not a representable field value.
    let mut ranges = json!({});
    if !bounds.is_empty() && matches!(entry, Outcome::Sat(_)) {
        let flags: BTreeMap<_,_> = calculations.iter().zip(&bounds)
            .map(|(calc,bound)| (calc["temp"].to_string(),bound.clone())).collect();
        prove(solver, &script, format!("(and {})",bounds.join(" ")),
            &[("before",&states[0]), ("in_range",&flags)], &mut ranges, deadline, None)?;
        if ranges["status"] == "REJECTED" {
            let failed = calculations.iter().find(|calc| ranges["in_range"][calc["temp"].to_string()] == false)
                .ok_or_else(|| invalid("missing overflow counterexample"))?;
            if matches!(failed["op"].as_str(),Some("div"|"rem")) {
                ranges["invalid_division"] = json!(failed);
                ranges["reason"] = json!("record divisor may be zero or signed quotient may overflow");
            } else {
                ranges["overflow"] = json!(failed);
                ranges["reason"] = json!("record arithmetic exceeds the selected integer range");
            }
        }
    }
    let mut reports = Vec::new();
    for (scope, rule, guarantee, before, after, boundary) in guarantees {
        let mut result = base_result(job, rule, "structure_mutation");
        if !bounds.is_empty() { result["checked_expressions"] = json!(calculations); }
        result["struct_impl_hash"] = scope["struct_impl_hash"].clone();
        result["contract_hash"] = scope["contract_hash"].clone();
        result["component_path"] = scope["component_path"].clone();
        result["root_struct_impl_hash"] = job["struct_impl_hash"].clone();
        for key in ["exit","error_code","owner_exit","selected_cleanups","record_words","record_enums"] {
            if let Some(value) = job.get(key) { result[key] = value.clone(); }
        }
        if job["owner_exit"] == "destroy" { result["cleanup_sequence"] = job["selected_cleanups"].clone(); }
        result["rule_kind"] = rule["kind"].clone();
        if mutation["explicit_parent"] == true {
            for key in ["type_hash", "layout_hash"] { result[key] = scope[key].clone(); }
            for key in ["root_type_hash", "root_layout_hash"] { result[key] = job[key].clone(); }
            if let Some(call) = job.get("record_call") {
                for key in ["callee_impl_hash", "required_contract_hash", "argument_slots", "argument_paths", "shared_arguments", "guard_value"] {
                    if call.get(key).is_none() { continue; }
                    result[key] = call[key].clone();
                }
            }
        }
        let footprint = &paths[before..after];
        result["writes"] = json!(footprint);
        result["write"] = if let [path] = footprint { (*path).clone() } else { Value::Null };
        result["reads"] = json!(writes[before..after].iter().filter_map(|write| write.get("source")).collect::<Vec<_>>());
        let call = match boundary {
            ComposedBoundary::Observation => {
                result["declared_boundary"] = rule["check_boundary"].clone();
                result["check_boundary"] = json!("observation");
                observation.or(exclusive_call).map(|call| (call, call_start + 1))
            }
            ComposedBoundary::StagedObservation(index) => {
                result["declared_boundary"] = rule["check_boundary"].clone();
                result["check_boundary"] = json!("observation");
                Some((staged[index].0, observation_step(index)))
            }
            ComposedBoundary::Write(ordinal) if exclusive_call.is_some() && (call_start < ordinal && ordinal <= call_end) => {
                result["callee_step"] = json!(ordinal - call_start);
                exclusive_call.map(|call| (call, call_start + 1))
            }
            ComposedBoundary::Write(ordinal) => {
                let ordinal = if exclusive_call.is_some() && ordinal > call_end {
                    ordinal - (call_end - call_start) + 1
                } else {
                    write_step(ordinal)
                };
                result["step"] = json!(ordinal);
                None
            }
            ComposedBoundary::CallExit => exclusive_call.map(|call| (call, call_start + 1)),
            ComposedBoundary::OperationExit => exclusive_call.filter(|_| write_range.is_none())
                .map(|call| (call, call_start + 1)),
        };
        if let Some((call, step)) = call {
            for key in ["reads", "parent_projection", "component_projection", "callee_impl_hash", "required_contract_hash"] {
                if let Some(value) = call.get(key) {
                    result[key] = value.clone();
                }
            }
            result["step"] = json!(step);
        }
        match &entry {
            Outcome::Unknown(reason) => unknown(&mut result, reason.clone()),
            Outcome::Unsat(_) => {
                result["status"] = json!("REJECTED");
                result["reason"] = json!("entry invariants admit no state");
            }
            Outcome::Sat(_) if !bounds.is_empty() && ranges["status"] != "VERIFIED" => {
                result.as_object_mut().unwrap().extend(obj(&ranges)?.clone());
            }
            Outcome::Sat(_) => prove(solver, &script, guarantee,
                &[("before", &states[before]), ("after", &states[after])], &mut result, deadline, history)?,
        }
        reports.push(result);
    }
    Ok(reports)
}

fn evaluate_mutation(
    job: &Value,
    structures: &Value,
    solver: &mut Solver,
    deadline: Instant,
    history: Option<&super::verification_runs::History<'_>>,
) -> Result<Vec<Value>> {
    let mutation = &job["mutation"];
    let fields = match mutation.get("record_fields") {
        Some(fields) => fields,
        None => &structures[text(&job["struct_impl_hash"])?]["canonical_declaration"]["fields"],
    };
    let lookup = |values: &BTreeMap<String, String>, rule: &Value, operand: &Value| {
        if let Some(prefix) = rule.get("component_path") {
            let parts = list(prefix)?.iter().chain(list(&operand["path"])?)
                .map(text).collect::<Result<Vec<_>>>()?;
            let slot = rule["parameter_index"].as_u64().ok_or_else(|| invalid("missing component argument index"))?;
            return value_at(values, &format!("p{slot}_{}", parts.join(".")));
        }
        let field = first_field(operand)?;
        match rule["parameter_index"].as_u64() {
            Some(i) => value_at(values, &format!("p{i}_{field}")),
            None => value_at(values, field),
        }
    };
    let mut script = String::new();
    let before = list(fields)?
        .iter()
        .enumerate()
        .map(|(index, field)| {
            Ok((
                text(&field["name"])?.to_owned(),
                variable(
                    &mut script,
                    format!("before_{index}"),
                    text(&field["type"])?,
                )?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let arguments = arguments(&mut script, &mutation["parameters"])?;
    let rules = list(&job["rules"])?;
    for rule in rules.iter().filter(|rule| rule["kind"] == "invariant") {
        let invariant = term(&rule["predicate"], &mut |operand| {
            lookup(&before, rule, operand)
        })?;
        writeln!(script, "(assert {invariant})").unwrap();
    }
    // An identity body returns its input. An opaque call instead returns
    // an independent value subject only to the selected public invariants.
    let whole = mutation["whole_value"] == true;
    let mut returned = before.clone();
    let result_slot = mutation["result_slot"].as_u64();
    // Multi-value calls already allocated a separate public result role.
    // No input is assumed to be the value returned by the callee.
    if whole && result_slot.is_none() && job.get("record_call").is_some() {
        for (i, field) in list(fields)?.iter().enumerate() {
            returned.insert(text(&field["name"])?.to_owned(),
                variable(&mut script, format!("result_{i}"), text(&field["type"])?)?);
        }
        for rule in rules {
            let invariant = term(&rule["predicate"], &mut |operand| lookup(&returned, rule, operand))?;
            writeln!(script, "(assert {invariant})").unwrap();
        }
    }
    let entry = if job["signature"]["compatibility"] == "static" {
        solver.check(&script, &[], false, deadline)?
    } else {
        Outcome::Sat(Vec::new())
    };
    let mut reports = Vec::new();
    let mut boundary = |boundary: &str,
                        old: &BTreeMap<String, String>,
                        new: &BTreeMap<String, String>,
                        writes: &[Value],
                        reads: &[Value],
                        step: Option<usize>,
                        call: Option<(&Value, Option<usize>)>|
     -> Result<()> {
        let value_phase = matches!(boundary, "whole_input" | "whole_result");
        for rule in rules.iter().filter(|rule| {
            if let Some(slot) = result_slot {
                if boundary == "whole_input" && rule["parameter_index"].as_u64() >= mutation["input_count"].as_u64() {
                    return false;
                }
                if boundary == "whole_result" && rule["parameter_index"] != slot {
                    return false;
                }
            }
            if value_phase || boundary == "observation" {
                rule["kind"] == "invariant"
            } else {
                rule["check_boundary"] == boundary
            }
        }) {
            let mut result = base_result(job, rule, "structure_mutation");
            if let Some(flow) = job.get("loan_update") {
                if !value_phase && !super::record_mutation::affected(rule,writes)? { continue; }
                result["loan_update"] = flow.clone();
            }
            if let Some(edge)=job.get("transfer_release") {result["transfer_release"]=edge.clone();}
            if let Some(flow)=job.get("immutable_exits") {result["immutable_exits"]=flow.clone();}
            if let Some(i) = rule["parameter_index"].as_u64() {
                // Shared inputs contribute entry facts. Only writes to this
                // argument trigger its write and operation-exit obligations.
                if let Some(call) = job.get("record_call") {
                    for key in ["callee_impl_hash", "required_contract_hash", "argument_slots", "guard_value"] {
                        if call.get(key).is_none() { continue; }
                        result[key] = call[key].clone();
                    }
                }
                let prefix = format!("p{i}_");
                if !value_phase && !writes.iter().any(|w| w[0].as_str().is_some_and(|f| f.starts_with(&prefix))) {
                    continue;
                }
                for key in ["parameter_index", "struct_impl_hash", "type_hash", "layout_hash", "contract_hash"] {
                    result[key] = rule[key].clone();
                }
            }
            result["rule_kind"] = rule["kind"].clone();
            result["write"] = if let [write] = writes {
                write.clone()
            } else {
                Value::Null
            };
            result["writes"] = json!(writes);
            result["reads"] = json!(reads);
            if let Some(step) = step {
                result["step"] = json!(step);
            }
            if rule.get("component_path").is_some() {
                for key in ["component_path", "root_struct_impl_hash", "root_type_hash", "root_layout_hash"] {
                    result[key] = rule[key].clone();
                }
            }
            if value_phase || boundary == "observation" {
                result["declared_boundary"] = rule["check_boundary"].clone();
                result["check_boundary"] = json!(boundary);
            }
            if let Some((call, ordinal)) = call {
                for pin in ["callee_impl_hash", "required_contract_hash"] {
                    if let Some(value) = call.get(pin) {
                        result[pin] = value.clone();
                    }
                }
                if let Some(ordinal) = ordinal {
                    result["callee_step"] = json!(ordinal);
                }
            }
            match &entry {
                Outcome::Unknown(reason) => unknown(&mut result, reason.clone()),
                Outcome::Unsat(_) => {
                    result["status"] = json!("REJECTED");
                    result["reason"] = json!("entry invariants admit no state");
                }
                Outcome::Sat(_) => {
                    let guarantee = term(&rule["predicate"], &mut |operand| {
                        let values = if operand["state"] == "before" {
                            old
                        } else {
                            new
                        };
                        lookup(values, rule, operand)
                    })?;
                    prove(
                        solver,
                        &script,
                        guarantee,
                        &[("before", old), ("after", new), ("arguments", &arguments)],
                        &mut result,
                        deadline,
                        history,
                    )?;
                }
            }
            reports.push(result);
        }
        Ok(())
    };
    if whole || result_slot.is_some() {
        let fields = before.keys().map(|name| json!([name])).collect::<Vec<_>>();
        let inputs = super::record_mutation::phase_reads(mutation, &fields, false)?;
        boundary("whole_input", &before, &before, &[], &inputs, None, None)?;
        if whole {
            let outputs = super::record_mutation::phase_reads(mutation, &fields, true)?;
            boundary("whole_result", &before, &returned, &[], &outputs, None, None)?;
            return Ok(reports);
        }
    }
    let mut after = before.clone();
    let mut locals = BTreeMap::new();
    let mut writes = Vec::new();
    let mut reads = Vec::new();
    for (index, assignment) in list(&mutation["steps"])?.iter().enumerate() {
        let step = Some(index + 1);
        if assignment.get("early_return").is_some() {
            let mut path_reads = reads.clone();
            path_reads.extend_from_slice(list(&assignment["reads"])?);
            boundary("operation_exit",&before,&after,&writes,&path_reads,step,None)?;
            continue;
        }
        if let Some(observation) = assignment.get("observe") {
            let footprint = list(&observation["reads"])?;
            reads.extend_from_slice(footprint);
            boundary(
                "observation",
                &after,
                &after,
                &[],
                footprint,
                step,
                Some((observation, None)),
            )?;
            continue;
        }
        if let Some(call) = assignment.get("exclusive_call") {
            let call_entry = after.clone();
            let call_boundary = Some((call, None));
            boundary("observation", &call_entry, &call_entry, &[], &[], step, call_boundary)?;
            let leaf_scope = BTreeMap::new();
            let mut call_writes = Vec::new();
            let mut call_reads = Vec::new();
            for (ordinal, nested) in list(&call["steps"])?.iter().enumerate() {
                let assigned = assignment_value(&nested["value"], &after, &leaf_scope, &leaf_scope)?;
                let write = &nested["write"];
                let footprint = list(&nested["reads"])?;
                let old = assign_field(&mut after, write, assigned)?;
                call_writes.push(write.clone());
                call_reads.extend_from_slice(footprint);
                boundary(
                    "write",
                    &old,
                    &after,
                    std::slice::from_ref(write),
                    footprint,
                    step,
                    Some((call, Some(ordinal + 1))),
                )?;
            }
            boundary(
                "operation_exit",
                &call_entry,
                &after,
                &call_writes,
                &call_reads,
                step,
                call_boundary,
            )?;
            writes.extend(call_writes);
            reads.extend(call_reads);
            continue;
        }

        let assigned = assignment_value(&assignment["value"], &after, &locals, &arguments)?;
        let footprint = list(&assignment["reads"])?;
        reads.extend_from_slice(footprint);
        if let Some(local) = assignment.get("bind_local") {
            locals.insert(text(local)?.to_owned(), assigned);
            continue;
        }
        let write = &assignment["write"];
        let old = assign_field(&mut after, write, assigned)?;
        writes.push(write.clone());
        boundary(
            "write",
            &old,
            &after,
            std::slice::from_ref(write),
            footprint,
            step,
            None,
        )?;
    }
    if let Some(returned) = mutation.get("return_reads") {
        reads.extend_from_slice(list(returned)?);
    }
    if !writes.is_empty() {
        boundary(
            "operation_exit",
            &before,
            &after,
            &writes,
            &reads,
            None,
            None,
        )?;
    }
    Ok(reports)
}

fn structure_dependencies<'a>(
    job: &'a Value,
    structures: &'a Value,
) -> Result<BTreeMap<&'a str, &'a Value>> {
    let mut pending = Vec::new();
    if let Some(source) = job.get("projected_input") {
        if let Some(inputs) = source.get("sources") {
            for input in list(inputs)? { pending.push(text(&input["struct_impl_hash"])?); }
        } else {
            pending.push(text(&source["struct_impl_hash"])?);
        }
    }
    for role in list(&job["signature"]["roles"])? {
        if let Some(revision) = role["shape"]["struct_impl_hash"].as_str() {
            pending.push(revision);
        }
    }
    if let Some(revision) = job["struct_impl_hash"].as_str() {
        pending.push(revision);
    }
    let mut declarations = BTreeMap::new();
    let mut seen = BTreeSet::new();
    while let Some(revision) = pending.pop() {
        if !seen.insert(revision) {
            continue;
        }
        let declaration = &structures[revision]["canonical_declaration"];
        declarations.insert(revision, declaration);
        for parent in list(&declaration["parents"])? {
            pending.push(text(&parent["struct_impl_hash"])?);
        }
        for field in list(&declaration["fields"])? {
            if let Some(revision) = field["type"]["struct_impl_hash"].as_str() {
                pending.push(revision);
            }
        }
    }
    Ok(declarations)
}

fn digest(value: Value) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(&value)?)))
}

struct Cache {
    directory: PathBuf,
    scope: String,
    semantics: Value,
}

fn verified_rows(rows: &[Value]) -> bool {
    !rows.is_empty() && rows.iter().all(|row| row["status"] == "VERIFIED")
}

// The receipt key binds the complete query. Also check that the returned
// rows cover the same destination and every expected invariant exactly once.
fn projected_rows(job: &Value, rows: &[Value]) -> bool {
    if job.get("protocol").is_some() { return verified_protocol(job, rows); }
    let Some(source) = job.get("projected_input") else { return true };
    let Ok(pin) = digest(source.clone()) else { return false };
    let Some(rules) = job["rules"].as_array() else { return false };
    rows.len() == rules.len() && rows.iter().zip(rules).all(|(row, rule)| {
        row["kind"] == "structure_construction" && row["projected_input_digest"] == pin
            && row.get("projected_calls") == source.get("calls")
            && ["owned_moves","cleanup_sequence","partial_initialization"].iter().all(|key| row.get(*key)==job.get(*key))
            && row["rule_hash"] == rule["rule_hash"] && row["check_boundary"] == rule["check_boundary"]
            && row["component_path"] == job["construction"]["component_path"]
            && row["root_struct_impl_hash"] == job["construction"]["root_struct_impl_hash"]
            && ["implementation_hash","struct_impl_hash","contract_hash","type_hash","layout_hash",
                "root_type_hash","root_layout_hash"].iter().all(|key| row[*key] == job[*key])
    })
}

#[test]
fn projected_receipts_bind_source_path_layout_and_destination() {
    let source = json!({"struct_impl_hash":"child","rules":[{"component_path":["left"],"layout_hash":"selected"}]});
    let job = json!({"projected_input":source,"implementation_hash":"copy","layout_hash":"parent",
        "construction":{"component_path":["base"]},"rules":[{"rule_hash":"rule","check_boundary":"write"}]});
    let row = json!({"kind":"structure_construction","implementation_hash":"copy","layout_hash":"parent",
        "component_path":["base"],"rule_hash":"rule","check_boundary":"write",
        "projected_input_digest":digest(source.clone()).unwrap()});
    let rows = std::slice::from_ref(&row);
    assert!(projected_rows(&job, rows));
    assert!(!projected_rows(&job, &[]));
    // Two staged locals followed by two remaining parameters. Reordering
    // either partition or moving a parameter ahead of a local is observable.
    let mut expected = job.clone();
    expected["partial_initialization"] = json!({"cleanup_sequence":[
        {"component_path":["second"]},{"component_path":["first"]},
        {"parameter_index":3},{"parameter_index":2}]});
    let mut matched = row.clone();
    matched["partial_initialization"] = expected["partial_initialization"].clone();
    assert!(projected_rows(&expected, std::slice::from_ref(&matched)));
    for i in 0..3 {
        let mut stale = matched.clone();
        stale["partial_initialization"]["cleanup_sequence"].as_array_mut().unwrap().swap(i,i+1);
        assert!(!projected_rows(&expected, &[stale]));
    }
    for field in ["owned_moves","cleanup_sequence","partial_initialization"] {
        let mut selected = job.clone();
        selected[field] = json!([{"parameter_index":1,"component_path":["right"]}]);
        assert!(!projected_rows(&selected, rows));
        let mut evidence = row.clone();
        evidence[field] = selected[field].clone();
        assert!(projected_rows(&selected, std::slice::from_ref(&evidence)));
        evidence[field][0]["parameter_index"] = json!(0);
        assert!(!projected_rows(&selected, &[evidence]));
    }
    for (path, changed) in [
        ("/projected_input/rules/0/component_path/0","other"),
        ("/projected_input/rules/0/layout_hash","stale"),
        ("/construction/component_path/0","other"),
        ("/layout_hash","other"),
        ("/rules/0/check_boundary","operation_exit"),
    ] {
        let mut altered = job.clone();
        *altered.pointer_mut(path).unwrap() = json!(changed);
        assert!(!projected_rows(&altered, rows));
    }
}

impl Cache {
    fn open(request: &Value, solver: &Solver) -> Result<Option<Self>> {
        let (Some(tool), Some(directory)) = (
            solver.fingerprint.as_ref(),
            request["proof_cache"]["directory"].as_str(),
        ) else {
            return Ok(None);
        };
        let mut environment: Vec<_> = std::env::vars_os()
            .map(|(key, value)| (key.as_bytes().to_vec(), value.as_bytes().to_vec()))
            .collect();
        environment.sort_unstable();
        let manifest = &request["package"]["manifest"];
        let scope = digest(json!([
            "llmlang-rust-state-proof/v2",
            request["proof_cache"]["server_digest"],
            std::env::consts::ARCH,
            std::env::consts::OS,
            tool,
            environment,
        ]))?;
        Ok(Some(Self {
            directory: directory.into(),
            scope,
            semantics: json!([manifest["language_version"], manifest["language_component_registry_digest"]]),
        }))
    }

    fn key(&self, section: &str, job: &Value, structures: &Value) -> Result<String> {
        let query = json!([
            "llmlang-state-query/v1", self.semantics, section, job,
            structure_dependencies(job, structures)?,
        ]);
        super::proof_receipts::receipt_key(&self.scope, &query)
            .ok_or_else(|| invalid("cannot encode state proof query"))
    }

    fn read(
        &self,
        key: &str,
        section: &str,
        job: &Value,
        inputs: &generation::Inputs,
        deadline: Instant,
    ) -> Option<Vec<Value>> {
        let structures = inputs.structures;
        let Value::Array(rows) = super::proof_receipts::read_receipt(&self.directory, key, "rows")? else {
            return None;
        };
        if matches!(section, "state_compatibility_jobs" | "state_composition") {
            state_models::validate(section, job, structures, &rows, deadline)?;
        }
        if section == "state_construction_jobs" {
            // Only an expression can introduce guarded literal sites. Recover
            // their presence from the current typed model, never the receipt.
            let sites_empty = if job["construction"].get("record_expression").is_some() {
                let query = generation::get(inputs, "construction", job, || {
                    generation::construction(job).map(Material::Construction)
                }).ok()?;
                let Material::Construction(model) = query.as_ref() else { return None };
                model.sites.is_empty()
            } else {
                true
            };
            if !construction_receipt(job, &rows, sites_empty).ok()? {
                return None;
            }
        }
        if job.get("type_hash").is_some() && job.get("construction").is_some()
            && job["construction"]["parameters"] == json!({}) && can_certify_construction(job)
        {
            let rules = job["rules"].as_array()?.iter().filter(|r| r["kind"] == "invariant").collect::<Vec<_>>();
            if rows.len() != rules.len() || !rows.iter().zip(rules).all(|(row, rule)| {
                row["kind"] == "structure_construction"
                    && row["state"] == job["construction"]["fields"]
                    && row.get("component_path") == job["construction"].get("component_path")
                    && row.get("root_struct_impl_hash") == job["construction"].get("root_struct_impl_hash")
                    && row.get("root_layout_hash") == job.get("root_layout_hash")
                    && row.get("root_type_hash") == job.get("root_type_hash")
                    && ["implementation_hash", "struct_impl_hash", "contract_hash", "type_hash", "layout_hash"]
                        .iter().all(|k| row[*k] == job[*k])
                    && row["rule_hash"] == rule["rule_hash"]
                    && row["check_boundary"] == rule["check_boundary"]
            }) {
                return None;
            }
        }
        if job.get("record_result").is_some()
            && !matches!(rows.as_slice(), [row] if super::record_result::verified(job, row))
        {
            return None;
        }
        (verified_rows(&rows) && projected_rows(job, &rows)).then_some(rows)
    }

    fn save(&self, key: &str, rows: &[Value]) {
        if verified_rows(rows) {
            super::proof_receipts::save_receipt(&self.directory, key, "rows", &json!(rows));
        }
    }
}

mod decimal;
pub(crate) use decimal::verified as verified_record_result;

fn evaluate_record_result(
    job: &Value, solver: &mut Solver, deadline: Instant,
    closed: Option<(&crate::sequence_certificates::closed::Candidate, &super::verification_runs::History<'_>)>,
    candidate: Option<(&decimal::Candidate, &super::verification_runs::History<'_>)>,
) -> Result<Vec<Value>> {
    let mut result = job.clone();
    let inputs = result.as_object_mut().expect("record result job").remove("record_result")
        .expect("record result proof input");
    let models = ["inputs", "result", "expected"].map(|key| {
        serde_json::from_value::<BTreeMap<String, String>>(inputs[key].clone()).map_err(|error| invalid(error.to_string()))
    });
    let [arguments, fields, expected] = models;
    if closed.is_some_and(|(cert, history)| cert.replay(&mut result, history))
        || candidate.is_some_and(|(cert, history)| cert.replay(&mut result, history)) {
        return Ok(vec![result]);
    }
    prove_with_certificate(solver, text(&inputs["script"])?, text(&inputs["guarantee"])?.into(),
          &[("arguments", &arguments?), ("result", &fields?), ("expected", &expected?)],
          &mut result, deadline, None, None, true)?;
    if let Some((cert, _)) = closed { cert.issue(&mut result); }
    if let Some((cert, _)) = candidate {
        cert.issue(&mut result);
    }
    Ok(vec![result])
}

pub(super) fn evaluate(
    request: &Value, solver: &mut Solver,
    compositions: &super::proof_derivations::Derivations<Value>,
    queries: &super::record_result::Cache,
    history: Option<&super::verification_runs::History<'_>>,
    scoped: Option<&super::verification_runs::History<'_>>,
) -> Result<Value> {
    let structures = &request["package"]["tables"]["structures"];
    let certificates = list(&request["state_construction_jobs"])?
        .iter().any(can_certify_construction)
        .then(|| super::proof_certificates::Certificates::from_request(request))
        .flatten();
    let cache =
        super::run_timing::measure("backend-detail", "initialize state proof cache", || {
            Cache::open(request, solver)
        })?;
    let inputs = generation::Inputs { queries, structures, manifest: &request["package"]["manifest"] };
    let mut input_sat = state_models::InputSat::default();
    let mut reused = 0;
    let mut report = json!({});
    let composition_key = super::hash(&(
        "llmlang-state-composition-input/v1", &request["package"]["manifest"]["language_version"],
        &request["package"]["manifest"]["language_component_registry_digest"],
        &request["state_composition"], structures,
    ))?;
    let composition = compositions.get_or_restore(composition_key, || {
        super::run_timing::measure("generator", "state composition obligations", || composition_jobs(request, structures))
    })?;
    for (section, output, jobs) in [
        ("state_compatibility_jobs", "state_compatibility_checks", &request["state_compatibility_jobs"]),
        ("state_construction_jobs", "state_construction_checks", &request["state_construction_jobs"]),
        ("record_result_jobs", "record_result_checks", &request["record_result_jobs"]),
        ("state_mutation_jobs", "state_mutation_checks", &request["state_mutation_jobs"]),
        ("managed_region_jobs", "managed_region_checks", &request["managed_region_jobs"]),
        ("state_composition", "state_composition_checks", &composition),
    ] {
        let deadline = Instant::now() + BATCH_LIMIT;
        let mut rows = Vec::new();
        for job in list(jobs)? {
            // With this route enabled, rebuild the exact query before replay.
            // A whole-job verdict receipt cannot stand in for certificate checking.
            let decimal = history.filter(|owner| section == "record_result_jobs" && owner.decimal_owner(job))
                .and_then(|_| decimal::Candidate::new(job, &request["package"]["manifest"]));
            let closed = history.filter(|owner| section == "record_result_jobs" && owner.closed_result_owner(job))
                .and_then(|_| crate::sequence_certificates::closed::Candidate::new(job, request));
            if section == "record_result_jobs" && closed.is_none() && decimal.is_none() {
                if let Some(row) = history.filter(|h| h.policy.is_some()).and_then(|h| h.ordinary_record(job)) {
                    rows.push(row);
                    reused += 1;
                    continue;
                }
            }
            let certified = closed.is_some() || decimal.is_some() || section == "state_construction_jobs" && certificates.is_some()
                && can_certify_construction(job);
            let key = cache
                .as_ref()
                .filter(|_| !certified)
                .map(|cache| cache.key(section, job, structures))
                .transpose()?;
            // A portable verdict row or an ordinary state-cache entry cannot
            // replace the ten independently bound local protocol runs.
            if section == "managed_region_jobs" && job.get("protocol").is_some() {
                let checked = region_protocol::resolve(job, solver, deadline, key.as_deref(), scoped.or(history))?;
                if checked.iter().all(|r| r.get("verification_run_reuse").is_some()) {
                    reused += checked.len();
                }
                rows.extend(checked);
                continue;
            }
            if let (Some(cache), Some(key)) = (&cache, &key) {
                let receipt = cache.read(key, section, job, &inputs, deadline);
                if let Some(hit) = super::cache_stats::verdict(receipt) {
                    reused += hit.len();
                    rows.extend(hit);
                    continue;
                }
            }
            let checked = match section {
                "state_compatibility_jobs" => {
                    evaluate_compatibility(&inputs, job, structures, solver, deadline)?
                }
                "state_construction_jobs" => evaluate_construction(&inputs, job, &mut input_sat, solver, deadline, certificates.as_ref(), history)?,
                "record_result_jobs" => evaluate_record_result(job, solver, deadline, closed.as_ref().zip(history), decimal.as_ref().zip(history))?,
                "state_composition" => evaluate_composition(job, structures, solver, deadline)?,
                "managed_region_jobs" => evaluate_managed_update(job, solver, deadline, history)?,
                _ if job.get("composed_mutation").is_some() => {
                    evaluate_composed_mutation(job, structures, solver, deadline, history)?
                }
                _ => evaluate_mutation(job, structures, solver, deadline, history)?,
            };
            if let (Some(cache), Some(key)) = (&cache, &key) {
                cache.save(key, &checked);
            }
            rows.extend(checked);
        }
        report[output] = json!(rows);
    }
    report["state_solver"] = json!({"name": "Z3", "version": solver.version});
    report["reused_state_checks"] = json!(reused);
    Ok(report)
}
