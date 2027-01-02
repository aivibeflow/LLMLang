//! Prepare canonical scalar programs and assemble reports from the native verifier.

use super::{boogie_verify, contract_frontend, scalar_frontend, Result, ServerError};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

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

pub(super) fn valid_identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !matches!(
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
}

pub(super) fn identifier(value: &Value) -> Result<&str> {
    let name = string(value)?;
    if !valid_identifier(name) || name.starts_with("builtin__") {
        return Err(invalid(format!("invalid scalar identifier {name:?}")));
    }
    Ok(name)
}

pub(super) fn integer_type(kind: &str) -> Option<(i128, i128)> {
    let width = match kind {
        "i8" | "u8" => 8,
        "i16" | "u16" => 16,
        "i32" | "u32" => 32,
        "i64" | "u64" | "usize" => 64,
        _ => return None,
    };
    if kind.starts_with('i') {
        let limit = 1_i128 << (width - 1);
        Some((-limit, limit - 1))
    } else {
        Some((0, (1_i128 << width) - 1))
    }
}

pub(super) fn contract_type(kind: &str) -> Result<String> {
    if kind == "bool" {
        Ok("Bool".into())
    } else if kind == "usize" {
        Ok("USize".into())
    } else {
        integer_type(kind)
            .map(|_| kind.to_ascii_uppercase())
            .ok_or_else(|| invalid("expected a scalar signature with params and result"))
    }
}

pub(super) fn signature(value: &Value) -> Result<(Vec<Pair<'_>>, &str)> {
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

pub(super) fn clauses(rules: &[&Value], params: &[Pair<'_>], result: &str) -> Result<Value> {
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
        // Static bounds are checked over selected executable roots by
        // dependency_upgrade, independently of the value-level VC.
        if matches!(kind, "function_case" | "conversion_check" | "only_features" | "scheduling_effects") {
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
            // Only direct calls add an implementation to the proof
            // program. A package call has a separately typed declaration.
            if object.contains_key("package_call") {
                return call_pins(&node["arguments"], pins);
            }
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
    conversions: &mut BTreeMap<&'a str, (&'a str, &'a str)>,
) -> Result<()> {
    for statement in body {
        match list(statement)? {
            [tag, binding, value] if tag == "let" || tag == "let_mut" => {
                if let Some([tag, target, level, _, _, _]) = value.as_array().map(Vec::as_slice) {
                    if tag == "integer_conversion"
                        && matches!(level.as_str(), Some("runtime" | "disable"))
                    {
                        if target == "u8" && level == "disable" {
                            return Err(invalid("narrow_u8 requires a range check"));
                        }
                        let binding = string(binding)?;
                        if conversions.insert(binding, (string(target)?, string(level)?)).is_some() {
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
    let explicit: BTreeMap<_, _> = explicit.into_iter().map(|(binding, (target, level))| {
        if target == "u8" {
            declared.entry(binding).or_insert("runtime");
        }
        (binding, level)
    }).collect();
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
        // Mixed calls have already been checked against their source
        // signatures. Register their required jobs without treating the
        // private comparison function as a callable scalar implementation.
        if let Some(edges) = row["record_case"].get("calls") {
            for edge in list(edges)? {
                let callee = string(&edge[0])?;
                let required = string(&edge[1])?;
                pairs.insert((callee, required));
                calls.push(json!({"caller_impl_hash":caller, "callee_impl_hash":callee,
                    "required_contract_hash":required}));
            }
        }
        for (callee, required) in pins {
            if functions.get(callee).is_some_and(|target| target.get("record_case").is_some()) {
                return Err(invalid("private record case parameters cannot form a scalar call boundary"));
            }
            if functions.get(callee).is_some_and(|target| target.get("sum_source_signature").is_some()) {
                // The observer projection passes private constructor bits
                // only along the independently rechecked positional edge.
                let observer = &row["checked_observer_call"];
                let nominal = &row["checked_nominal_call"];
                let matches = |reference: &Value, supports: fn(&Value) -> bool| {
                    reference["impl_hash"] == callee && reference["required_contract_hash"] == required
                        && supports(&row["sum_source_signature"])
                        && supports(&functions[callee]["sum_source_signature"])
                };
                if !matches(observer, llmlang_spg::named_function_text::parametric_sum::observer)
                    && !matches(nominal, llmlang_spg::named_function_text::nominal::covers)
                {
                    return Err(invalid("private sum proof components cannot form a scalar call boundary"));
                }
            }
            pairs.insert((callee, required));
            calls.push(json!({
                "caller_impl_hash": caller, "callee_impl_hash": callee,
                "required_contract_hash": required,
            }));
        }
    }
    let declared_calls = calls.iter().map(|call| (
        call["caller_impl_hash"].as_str(), call["callee_impl_hash"].as_str(),
        call["required_contract_hash"].as_str(),
    )).collect::<BTreeSet<_>>();
    for row in rows(tables, "verification_obligations")? {
        if row["kind"] == "call_compatibility" {
            let callee = string(&row["callee_impl_hash"])?;
            let pin = string(&row["caller_required_contract_hash"])?;
            if contracts.get(pin).is_some_and(|rules| rules.iter().any(|r| r["kind"] == "function_case"))
                && !declared_calls.contains(&(row["caller_impl_hash"].as_str(), Some(callee), Some(pin)))
            {
                return Err(invalid("function_case requires a checked scalar call edge"));
            }
            if functions.contains_key(callee) {
                pairs.insert((callee, pin));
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
    let mut instances = BTreeMap::<&str, BTreeMap<&str, contract_frontend::Contract>>::new();
    let mut provided_hashes = BTreeMap::new();
    let mut boogie_contracts = Map::new();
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
                let case_rules;
                let rules = if row.get("record_case").is_some() {
                    if rules.iter().any(|r| r["kind"] != "function_case" && !crate::record_result::is_record_result(r)) {
                        return Err(invalid("unsupported record case clause"));
                    }
                    case_rules = rules.iter().copied().filter(|r| r["kind"] == "function_case").collect::<Vec<_>>();
                    &case_rules
                } else { rules };
                if let Some(source) = row.get("sum_source_signature") {
                    super::structural_result::proof::check_clauses(source, rules)?;
                } else if let Some(schema) = row.get("record_case") {
                    for r in rules { crate::record_case::expand(schema, &r["predicate"])?; }
                } else {
                    super::changes::validate_function_cases(rules, &row["typed_signature"])?;
                }
                if row["scalar_total"] == true && rules.iter().any(|rule| {
                    matches!(rule["kind"].as_str(), Some("requires" | "error_declaration"))
                }) {
                    return Err(invalid("total scalar contracts cannot declare preconditions or errors"));
                }
                slot.insert(
                    clauses(rules, &parameters, result)
                        .and_then(|raw| contract_frontend::compile(&raw))
                        .map_err(|error| {
                            invalid(format!(
                                "contract {pin} on implementation {implementation}: {}",
                                error.message
                            ))
                        })?,
                );
            }
        }
        provided_hashes.insert(alias.clone(), typed[provided].hash.clone());
        let provider = &typed[provided];
        let public = &typed[required];
        boogie_contracts.insert(
            alias.clone(),
            json!({
                "provided": {"hash": provider.hash, "ir": provider.ir},
                "public": {"hash": public.hash, "ir": public.ir},
            }),
        );
        let cases = contracts[required].iter().filter(|r| r["kind"] == "function_case")
            .map(|r| &r["predicate"]).collect::<Vec<_>>();
        // Sum components are private. Never expose the internal tag
        // result as a scalar call summary for a source-level sum.
        if !cases.is_empty() && row.get("sum_source_signature").is_none() && row.get("record_case").is_none() {
            boogie_contracts[alias]["public"]["ir"]["function_cases"] = json!(cases);
        }
        identities.insert(
            alias.clone(),
            json!({
                "implementation_hash": implementation, "required_or_public_contract_hash": required,
                "provided_contract_hash": provided,
            }),
        );
    }
    let declarations = &tables["package_declarations"];
    for declaration in declarations.as_object().into_iter().flat_map(|rows| rows.values()) {
        let identity = string(&declaration["declaration_identity"])?;
        boogie_contracts.insert(format!("interface_{identity}"), declaration.clone());
    }
    let program = scalar_frontend::compile(&functions, &aliases, &provided_hashes, declarations)?;
    let instances_json = |project: fn(&contract_frontend::Contract) -> &Value| {
        json!(instances
            .iter()
            .map(|(implementation, contracts)| {
                (
                    implementation,
                    contracts
                        .iter()
                        .map(|(pin, contract)| (pin, project(contract)))
                        .collect::<BTreeMap<_, _>>(),
                )
            })
            .collect::<BTreeMap<_, _>>())
    };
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
    let mut jobs = Vec::new();
    let mut add = |implementation: &str, pin: &str, role: &str, context: Value| -> Result<()> {
        for rule in contracts[pin].iter().filter(|row| row["kind"] == "function_case") {
            let alias = aliases
                .get(&(implementation, pin))
                .ok_or_else(|| invalid("missing function_case subject"))?;
            jobs.push(json!({"alias":alias,"role":role,"implementation_hash":implementation,
                "contract_hash":pin,"rule_hash":rule["rule_hash"],"predicate":rule["predicate"],"context":context}));
        }
        Ok(())
    };
    for (&implementation, row) in &functions {
        add(
            implementation,
            string(&row["provided_contract_hash"])?,
            "provided",
            Value::Null,
        )?;
    }
    for binding in rows(tables, "bindings")? {
        let interface = interfaces[string(&binding["interface_hash"])?];
        add(
            string(&binding["impl_hash"])?,
            string(&interface["public_contract_hash"])?,
            "public",
            binding.clone(),
        )?;
    }
    for call in &calls {
        add(
            string(&call["callee_impl_hash"])?,
            string(&call["required_contract_hash"])?,
            "required",
            call.clone(),
        )?;
    }
    Ok(Projection {
        jobs,
        program,
        boogie_contracts: Value::Object(boogie_contracts),
        boogie_prepared: Default::default(),
        contract_ir: instances_json(|contract| &contract.ir),
        identities,
        calls,
    })
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Projection {
    jobs: Vec<Value>,
    program: Value,
    boogie_contracts: Value,
    #[serde(skip)]
    boogie_prepared: std::sync::OnceLock<boogie_verify::Prepared>,
    contract_ir: Value,
    identities: Map<String, Value>,
    calls: Vec<Value>,
}

fn failed(status: &Value, message: impl Into<String>) -> Value {
    json!({"ok": false, "code": "VerificationFailed", "message": message.into(), "report": status})
}

fn no_obligations() -> Value {
    json!({"status": "NO_OBLIGATIONS", "checks": []})
}

fn required_list<'a>(value: &'a Value, name: &str) -> Result<&'a [Value]> {
    value[name]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| ServerError::new("ToolError", format!("verification omitted {name}")))
}

pub(super) fn handle(
    server: &super::Server,
    history: Option<super::function_case::History<'_>>,
    policy: Option<&super::verification_runs::History<'_>>,
    generic: &crate::generic_arithmetic::Projection,
    request: &Value,
    projections: &super::proof_derivations::Derivations<Projection>,
    boogie_queries: &super::proof_derivations::Derivations<super::boogie_lower::Chunk>,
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
    let projection_key = super::hash(&(
        "llmlang-scalar-projection-input/v4", &package["manifest"]["language_version"],
        &package["manifest"]["language_component_registry_digest"],
        &request["version_hash"], &request["entry_impl_hash"],
        ["functions", "interfaces", "contracts", "contract_rules", "bindings", "verification_obligations", "package_declarations"]
            .map(|table| &tables[table]),
    ))?;
    let projection = projections.get_or_restore(projection_key, || {
        super::run_timing::measure("generator", "scalar obligations", || {
            project(tables, &request["version_hash"], &request["entry_impl_hash"])
        })
    })?;
    let has_functions = !projection.identities.is_empty();
    let has_float = !list(&request["floating_jobs"])?.is_empty();
    let mut has_state = !request["state_composition"].is_null();
    for name in [
        "state_compatibility_jobs",
        "state_construction_jobs",
        "record_result_jobs",
        "state_mutation_jobs",
        "managed_region_jobs",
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
    if action == "validate" && !has_float {
        return Ok(json!({"ok": true}));
    }
    let cases = if action == "verify" && !projection.jobs.is_empty() {
        let rows = server.with_z3_solver(|solver| {
            super::function_case::verify(
                &projection.jobs,
                &projection.program,
                &projection.boogie_contracts,
                solver,
                history,
                policy,
            )
        })?;
        if rows.iter().any(|row| row["status"] != "VERIFIED") {
            let verdict = if rows.iter().any(|row| row["status"] == "REFUTED") {
                "REJECTED"
            } else {
                "UNKNOWN"
            };
            return Ok(failed(
                &json!({"status":verdict,"checks":[],"function_cases":rows,
                "contract_ir":projection.contract_ir,"identities":projection.identities}),
                "function_case proof failed or inconclusive",
            ));
        }
        Some(rows)
    } else {
        None
    };
    let mut report = if has_functions && action == "verify" {
        boogie_verify::verify(
            request, &projection.program, &projection.boogie_contracts,
            &projection.boogie_prepared, boogie_queries,
            policy.map(|history| boogie_verify::Journal::Projected {
                history, identities: &projection.identities, generic,
            }),
        )?
    } else {
        no_obligations()
    };
    if let Some(mut rows) = cases {
        if report["status"] != "VERIFIED" {
            super::function_case::withhold_conditional(&mut rows);
        }
        report["function_cases"] = Value::Array(rows);
    }
    let manifest = &package["manifest"];
    let floating = if has_float {
        solve(json!({
            "action": action,
            "floating_jobs": request["floating_jobs"],
            "proof_cache": request["proof_cache"],
            "language_version": manifest["language_version"],
            "language_component_registry_digest": manifest["language_component_registry_digest"],
        }))?
    } else {
        json!({"ok": true})
    };
    if floating["ok"] != true || action == "validate" {
        return Ok(floating);
    }

    if has_functions {
        if !report["status"].is_string() {
            return Err(ServerError::new(
                "ToolError",
                "Boogie omitted the scalar report",
            ));
        }
        report["scalar_status"] = report["status"].clone();
        report["contract_ir"] = projection.contract_ir.clone();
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
    }

    let mut message = has_functions.then(|| {
        format!(
            "scalar verification returned {}",
            report["status"].as_str().unwrap()
        )
    });
    if has_float {
        let checks = required_list(&floating, "floating_checks")?;
        let statuses = checks
            .iter()
            .filter_map(|row| row["status"].as_str())
            .chain(report["status"].as_str())
            .collect::<BTreeSet<_>>();
        let status = ["REJECTED", "ERROR", "UNKNOWN", "UNSUPPORTED", "VERIFIED"]
            .into_iter()
            .find(|status| statuses.contains(status))
            .unwrap_or("ERROR");
        report["floating_checks"] = floating["floating_checks"].clone();
        report["floating_solver"] = floating["floating_solver"].clone();
        report["status"] = json!(status);
        message = Some(format!("verification returned {status}"));
    }
    let mut ok = matches!(
        report["status"].as_str(),
        Some("VERIFIED" | "NO_OBLIGATIONS")
    );
    if has_state {
        let state = check_state()?;
        super::record_mutation::check_evidence(
            list(&request["state_mutation_jobs"])?, required_list(&state, "state_mutation_checks")?,
        )?;
        let sections = [
            (
                "state_construction_checks",
                "record construction violates a state invariant",
            ),
            (
                "record_result_checks",
                "record result violates its function postcondition",
            ),
            (
                "state_mutation_checks",
                "record mutation does not satisfy its state contract",
            ),
            (
                "managed_region_checks",
                "managed publication violates its domain contract",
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
            let checks = required_list(&state, section)?;
            if checks.iter().any(|row| row["status"] == "REJECTED") {
                rejected.get_or_insert(rejection_message);
            }
            unknown |= checks.iter().any(|row| row["status"] == "UNKNOWN");
            verified |= checks.iter().any(|row| row["status"] == "VERIFIED");
            report[section] = state[section].clone();
        }
        if let Some(checks) = report["checks"].as_array_mut() {
            for job in list(&request["managed_region_jobs"])? {
                if job.get("type_hash").is_none() {
                    continue;
                }
                let implementation = &job["implementation_hash"];
                let proved = required_list(&state, "managed_region_checks")?.iter()
                    .filter(|row| row["implementation_hash"] == *implementation && row["status"] == "VERIFIED")
                    .count() == super::managed_boundary_count(job);
                for check in checks.iter_mut().filter(|row| {
                    row["function"].as_str().and_then(|alias| projection.identities.get(alias))
                        .is_some_and(|identity| identity["implementation_hash"] == *implementation)
                }) {
                    check["managed_publication"] = json!({
                        "contract_hash": job["contract_hash"], "type_hash": job["type_hash"],
                        "layout_hash": job["layout_hash"], "verified": proved,
                    });
                    if proved {
                        continue;
                    }
                    check["body"] = json!("conditional");
                    if let Some(witnesses) = check["body_counterexamples"].as_array_mut() {
                        for witness in witnesses.iter_mut().filter(|row| row["status"] == "confirmed-source") {
                            witness["status"] = json!("conditional-managed-publication");
                        }
                    }
                }
            }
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
    if has_functions {
        report["identities"] = Value::Object(projection.identities.clone());
        report["calls"] = Value::Array(projection.calls.clone());
    }
    if has_concurrency {
        let (checks, reused) = super::concurrency_checks::run(request, policy)?;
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
        if checks.iter().any(|check| check["model"] == super::completion::MODEL) {
            report["completion_protocol"] = super::completion_protocol::evidence()?.clone();
        }
        report["concurrency_checks"] = json!(checks);
        report["reused_concurrency_checks"] = json!(reused);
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
