//! Translate Boogie output to proof dispositions and independently replay models.

use super::{boogie_lower, scalar_backend::integer_type, scalar_replay};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

mod forwarded;

type WitnessResult<T> = Result<T, String>;
type Model<'a> = BTreeMap<&'a str, &'a str>;

static PROCEDURE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^Verifying ([A-Za-z0-9_]+) \.\.\.\r?$").unwrap());
static MODEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?ms)^\*\*\* MODEL\r?\n(.*?)^\*\*\* END_MODEL\r?\n?").unwrap());
static DISPOSITION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^  \[[^\n]*\]  ([A-Za-z0-9_]+)\r?$").unwrap());
static BINDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^  ([a-zA-Z0-9_]+) ->[ \t]*(.*)$").unwrap());
static NARROWING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]+):([0-9]+):(tmp_[0-9]+):([ui0-9]+|usize):([ui0-9]+|usize)$").unwrap()
});

fn state<'a>(model: &'a str, name: &str) -> WitnessResult<Model<'a>> {
    let beginning = format!("*** STATE {name}\n");
    let Some((_, body)) = model.split_once(&beginning) else {
        return Ok(Model::new());
    };
    let (state, _) = body
        .split_once("*** END_STATE\n")
        .ok_or_else(|| format!("incomplete model state {name}"))?;
    let mut assignments = Model::new();
    for line in state.lines() {
        let binding = BINDING
            .captures(line)
            .ok_or_else(|| format!("invalid model state {name}"))?;
        let key = binding.get(1).unwrap().as_str();
        let value = binding.get(2).unwrap().as_str().trim();
        if assignments.insert(key, value).is_some() {
            return Err(format!("invalid model state {name}"));
        }
    }
    Ok(assignments)
}

fn scalar(
    state: &Model<'_>,
    name: &str,
    kind: &str,
    completed: &mut Vec<String>,
) -> WitnessResult<Value> {
    let value = state.get(name).copied();
    if value == Some("") {
        completed.push(name.into());
        return Ok(if kind == "bool" {
            json!(false)
        } else {
            json!(0)
        });
    }
    if kind == "bool" {
        if let Some("true" | "false") = value {
            return Ok(json!(value == Some("true")));
        }
    } else if let Some(value) = value {
        let number = if let Some(negative) = value
            .strip_prefix("(- ")
            .and_then(|value| value.strip_suffix(')'))
        {
            negative
                .bytes()
                .all(|value| value.is_ascii_digit())
                .then(|| negative.parse::<i128>().ok().map(|value| -value))
                .flatten()
        } else if value
            .strip_prefix('-')
            .unwrap_or(value)
            .bytes()
            .all(|value| value.is_ascii_digit())
        {
            value.parse::<i128>().ok()
        } else {
            None
        };
        if let (Some(value), Some((low, high))) = (number, integer_type(kind)) {
            if (low..=high).contains(&value) {
                return Ok(if value < 0 {
                    json!(value as i64)
                } else {
                    json!(value as u64)
                });
            }
        }
    }
    Err(format!("missing or invalid {kind} model value for {name}"))
}

fn number(value: &Value) -> Option<i128> {
    value
        .as_i64()
        .map(i128::from)
        .or_else(|| value.as_u64().map(i128::from))
}

fn arguments(
    model: &str,
    function: &Value,
    completed: &mut Vec<String>,
) -> WitnessResult<Map<String, Value>> {
    let initial = state(model, "<initial>")?;
    let parameters = function["params"]
        .as_array()
        .ok_or("invalid SPG parameters")?;
    let mut inputs = Map::new();
    for (index, parameter) in parameters.iter().enumerate() {
        let name = parameter[0].as_str().ok_or("invalid SPG parameter name")?;
        let kind = parameter[1].as_str().ok_or("invalid SPG parameter type")?;
        inputs.insert(
            name.into(),
            scalar(&initial, &format!("arg_{index}"), kind, completed)?,
        );
    }
    Ok(inputs)
}

fn holds(clauses: &Value, arguments: &Map<String, Value>) -> WitnessResult<bool> {
    boogie_lower::holds(clauses, arguments).map_err(|error| error.message)
}

fn admits(
    contract: &Value,
    arguments: &Map<String, Value>,
    outcome: &Value,
) -> WitnessResult<bool> {
    if let Some(error) = outcome["error"].as_str() {
        if contract["errors"][error].is_null() {
            return Ok(false);
        }
        holds(&contract["errors"][error], arguments)
    } else {
        let mut arguments = arguments.clone();
        arguments.insert("result".into(), outcome["value"].clone());
        holds(&contract["ensures"], &arguments)
    }
}

struct Replayer<'a> {
    package: &'a Value,
    program: &'a Value,
    contracts: &'a Value,
    error_tags: BTreeMap<i64, String>,
}

impl Replayer<'_> {
    fn witness(&self, name: &str, obligation: &str, messages: &str, model: &str) -> Value {
        let mut row = json!({"status": "unconfirmed"});
        let mut completed = Vec::new();
        if let Err(diagnostic) =
            self.replay(name, obligation, messages, model, &mut row, &mut completed)
        {
            row["status"] = json!("unconfirmed");
            row["diagnostic"] = json!(diagnostic);
        }
        if !completed.is_empty() {
            row["completed_model_symbols"] = json!(completed);
        }
        row
    }

    fn replay(
        &self,
        name: &str,
        obligation: &str,
        messages: &str,
        model: &str,
        row: &mut Value,
        completed: &mut Vec<String>,
    ) -> WitnessResult<()> {
        let function = &self.program["functions"][name];
        let public = &self.contracts[name]["public"]["ir"];
        let provided = &self.contracts[name]["provided"]["ir"];
        let arguments = arguments(model, function, completed)?;
        row["arguments"] = json!(arguments);
        if obligation == "refinement" {
            if !holds(&public["requires"], &arguments)? {
                return Err("model inputs violate the public precondition".into());
            }
            if messages
                .lines()
                .any(|message| message == boogie_lower::PROVIDER_REQUIREMENT)
            {
                row["kind"] = json!("provider-precondition");
                if !holds(&provided["requires"], &arguments)? {
                    row["status"] = json!("confirmed-contract");
                }
            } else if messages
                .lines()
                .any(|message| message == boogie_lower::PROVIDER_GUARANTEE)
            {
                row["kind"] = json!("provider-guarantee");
                if !holds(&provided["requires"], &arguments)? {
                    return Err("model inputs violate the provided precondition".into());
                }
                let state = state(model, "refinement_outcome")?;
                let tag = scalar(&state, "result_error", "i64", completed)?
                    .as_i64()
                    .ok_or("invalid result error tag")?;
                let candidate = if tag == 0 {
                    let result = function["result"]
                        .as_str()
                        .ok_or("invalid SPG result type")?;
                    json!({"value": scalar(&state, "result_value", result, completed)?, "error": null})
                } else {
                    let error = self
                        .error_tags
                        .get(&tag)
                        .ok_or("unknown model outcome tag")?;
                    json!({"value": null, "error":error})
                };
                row["model_outcome"] = candidate.clone();
                if admits(provided, &arguments, &candidate)?
                    && !admits(public, &arguments, &candidate)?
                {
                    row["status"] = json!("confirmed-contract");
                    let observed =
                        scalar_replay::evaluate(self.program, name, &arguments, |_, _, _| Ok(()))
                            .map_err(|error| error.diagnostic())?;
                    row["observed_outcome"] = observed.clone();
                    if admits(provided, &arguments, &observed)?
                        && !admits(public, &arguments, &observed)?
                    {
                        row["status"] = json!("confirmed-source");
                    }
                }
            }
            return Ok(());
        }
        if !holds(&provided["requires"], &arguments)? {
            return Err("model inputs violate the provided precondition".into());
        }
        if let Some(bound) = messages.lines().find_map(|line| line.strip_prefix(boogie_lower::ARRAY_BOUND)) {
            row["kind"] = json!("array-bounds");
            if let Err(scalar_replay::ReplayError::Bounds { function, array, index, length }) =
                scalar_replay::evaluate(self.program, name, &arguments, |_, _, _| Ok(()))
            {
                if function == name && bound == format!("{array}:{length}") {
                    row["status"] = json!("confirmed-source");
                    row["array"] = json!(array);
                    row["index"] = json!(index);
                    row["length"] = json!(length);
                }
            }
            return Ok(());
        }
        let narrowing = messages
            .lines()
            .find_map(|message| message.strip_prefix(boogie_lower::NARROW_REQUIREMENT))
            .and_then(|message| NARROWING.captures(message));
        if let Some(narrowing) = narrowing {
            let (_, [line, column, symbol, source, target]) = narrowing.extract();
            let state = state(model, &format!("narrow_{line}_{column}"))?;
            let line = line.parse::<u64>().map_err(|_| "invalid narrow line")?;
            let column = column.parse::<u64>().map_err(|_| "invalid narrow column")?;
            row["kind"] = json!("narrowing-range");
            row["line"] = json!(line);
            row["column"] = json!(column);
            let value = scalar(&state, symbol, source, completed)?;
            let (low, high) = integer_type(target).ok_or("invalid narrowing target type")?;
            if !number(&value).is_some_and(|value| (low..=high).contains(&value)) {
                row["status"] = json!("confirmed-contract");
                row["value"] = value;
                row["source_type"] = json!(super::scalar_backend::contract_type(source)
                    .map_err(|error| error.to_string())?);
                row["target"] = json!(super::scalar_backend::contract_type(target)
                    .map_err(|error| error.to_string())?);
                match scalar_replay::evaluate(self.program, name, &arguments, |_, _, _| Ok(())) {
                    Err(scalar_replay::ReplayError::Narrowing {
                        function,
                        line: observed_line,
                        column: observed_column,
                        value,
                    }) if (function.as_str(), observed_line, observed_column)
                        == (name, line, column) =>
                    {
                        row["status"] = json!("confirmed-source");
                        row["observed_value"] = value;
                    }
                    Err(scalar_replay::ReplayError::Narrowing { .. }) | Ok(_) => {}
                    Err(error) => return Err(error.diagnostic()),
                }
            }
            return Ok(());
        }
        let expected = messages
            .lines()
            .find_map(|message| message.strip_prefix(boogie_lower::CALL_REQUIREMENT));
        if forwarded::replay(self, name, expected, &arguments, completed, row)? {
            return Ok(());
        }
        // A bodyless observer can witness a modular postcondition
        // failure only for an exact tail call. Never execute its provider.
        let tail = function["body"].as_array().and_then(|body| {
            let [stmt] = body.as_slice() else { return None };
            let call = &stmt[1];
            let callee = call[1].as_str()?;
            let decl = &self.contracts[callee];
            (stmt[0] == "return" && call[0] == "call"
                && decl["observer_interface"].is_string()
                && decl["observer_interface"] == decl["interface_hash"]
                && call[2].as_array()?.iter().all(|arg| arg[0] == "var"))
                .then_some(callee)
        });
        if let Some(callee) = expected.or(tail) {
            let declaration = &self.contracts[callee];
            if let Some(identity) = declaration["declaration_identity"].as_str() {
                if !self.program["functions"][callee].is_null() {
                    return Err("public call replay needs an explicit input and a bodyless declaration".into());
                }
                if declaration.get("observer_interface").is_some() {
                    forwarded::authenticate(self.package, declaration)?;
                }
                let public = &declaration["public"]["ir"];
                let scalar_projection = ["nominal_interface", "observer_interface"].iter().any(|key|
                    declaration[*key].is_string() && declaration[*key] == declaration["interface_hash"]);
                if callee == format!("interface_{identity}") && function["body"].as_array()
                    .is_some_and(|body| body.iter().any(|statement| statement[0] == "if")
                        || scalar_projection && body.len() == 1 && body[0][0] == "return" && body[0][1][0] == "call")
                {
                    // Boogie can omit payloads discarded by propagation.
                    // Never rely on a completed value for a guard, argument,
                    // or entry assumption. Check the whole typed IR, even
                    // paths the witness will not take.
                    for symbol in completed.iter() {
                        let index = symbol.strip_prefix("arg_").and_then(|s| s.parse::<usize>().ok())
                            .ok_or("unknown completed public call input")?;
                        let slot = function["params"][index][0].as_str().ok_or("missing input slot")?;
                        if mentions(&function["body"], slot) || mentions(&provided["requires"], slot)
                            || expected.is_none() && mentions(&provided["ensures"], slot)
                        {
                            return Err("public call replay needs explicit referenced inputs".into());
                        }
                    }
                    let values = scalar_replay::first_public_call(self.program, name, &arguments, callee, identity)?;
                    let params = public["parameters"].as_array().ok_or("missing public parameters")?;
                    if params.len() != values.len() { return Err("public arity mismatch".into()); }
                    let mut inputs = Map::new();
                    for (param, (value, ty)) in params.iter().zip(values) {
                        let key = param["name"].as_str().ok_or("missing public parameter")?;
                        if llmlang_spg::named_function_text::nominal::scalar(&param["type"]) != Some(ty.as_str())
                            || inputs.insert(key.into(), value).is_some()
                        {
                            return Err("invalid forwarded public parameter".into());
                        }
                    }
                    if expected.is_none() {
                        row["kind"] = json!("body-postcondition");
                        if public["returns"] != provided["returns"] || !holds(&public["requires"], &inputs)? {
                            return Err("no admissible observer result at this call".into());
                        }
                        // Try only already replayed scalar values. The
                        // witness is a permitted contract outcome, never
                        // an observation or an inferred return guarantee.
                        for param in params {
                            if param["type"] != public["returns"] { continue; }
                            let value = &inputs[param["name"].as_str().ok_or("missing parameter")?];
                            let outcome = json!({"value":value, "error":null});
                            if admits(public, &inputs, &outcome)? && !admits(provided, &arguments, &outcome)? {
                                row["status"] = json!("confirmed-contract");
                                row["permitted_call"] = json!({
                                    "callee":callee, "arguments":inputs, "outcome":outcome,
                                    "interface_hash":declaration["interface_hash"],
                                    "required_contract_hash":declaration["required_contract_hash"],
                                });
                                break;
                            }
                        }
                        return Ok(());
                    }
                    row["kind"] = json!("callee-precondition");
                    if !holds(&public["requires"], &inputs)? {
                        row["invalid_call"] = json!({
                            "callee":callee, "arguments":inputs,
                            "interface_hash":declaration["interface_hash"],
                            "required_contract_hash":declaration["required_contract_hash"],
                        });
                        row["status"] = json!("confirmed-contract");
                    }
                    return Ok(());
                }
                if !completed.is_empty() { return Err("missing explicit forwarded input".into()); }
                return replay_forwarded_precondition(function, callee, identity, declaration, &arguments, row);
            }
        }
        let observed =
            scalar_replay::evaluate(self.program, name, &arguments, |caller, callee, values| {
                if caller == name && Some(callee) == expected {
                    let public = &self.contracts[callee]["public"]["ir"];
                    let parameters = public["parameters"]
                        .as_array()
                        .ok_or_else(|| witness_issue("invalid callee parameters"))?;
                    if parameters.len() != values.len() {
                        return Err(witness_issue("wrong number of call arguments"));
                    }
                    let mut inputs = Map::new();
                    for (parameter, value) in parameters.iter().zip(values) {
                        let parameter = parameter["name"]
                            .as_str()
                            .ok_or_else(|| witness_issue("invalid callee parameter name"))?;
                        inputs.insert(parameter.into(), value.clone());
                    }
                    if !holds(&public["requires"], &inputs)
                        .map_err(scalar_replay::ReplayError::Diagnostic)?
                    {
                        row["invalid_call"] = json!({"callee":callee, "arguments":inputs});
                    }
                }
                Ok(())
            })
            .map_err(|error| error.diagnostic())?;
        row["observed_outcome"] = observed.clone();
        if expected.is_some() {
            row["kind"] = json!("callee-precondition");
            if row.get("invalid_call").is_some() {
                row["status"] = json!("confirmed-source");
            }
        } else {
            row["kind"] = json!("body-postcondition");
            if !admits(provided, &arguments, &observed)? {
                row["status"] = json!("confirmed-source");
            }
        }
        Ok(())
    }
}

fn mentions(term: &Value, slot: &str) -> bool {
    match term {
        Value::String(name) => name == slot,
        Value::Array(items) => items.iter().any(|item| mentions(item, slot)),
        Value::Object(fields) => fields.contains_key(slot) || fields.values().any(|item| mentions(item, slot)),
        _ => false,
    }
}

// The entry assumptions and the typed input were checked by Replayer. This
// shape reaches the call immediately, so there is no provider execution to replay.
fn replay_forwarded_precondition(
    function: &Value, callee: &str, identity: &str, declaration: &Value,
    arguments: &Map<String, Value>, row: &mut Value,
) -> WitnessResult<()> {
    let public = &declaration["public"]["ir"];
    let Some(name) = arguments.keys().next() else {
        return Err("missing forwarded argument".into());
    };
    if callee != format!("interface_{identity}")
        || function["params"] != json!([[name, "i32"]])
        || function["result"] != "i32"
        || function["body"] != json!([["return", ["call", callee, [["var", name]], identity]]])
        || public["parameters"] != json!([{"name": name, "type": "I32"}])
        || public["returns"] != "I32"
    {
        return Err("public call replay requires an exact directly forwarded I32 argument".into());
    }
    row["kind"] = json!("callee-precondition");
    if !holds(&public["requires"], arguments)? {
        // Like branch replay, identify the retained bodyless interface.
        // There is no local callee implementation in the caller's report.
        row["invalid_call"] = json!({
            "callee": callee, "arguments": arguments,
            "interface_hash": declaration["interface_hash"],
            "required_contract_hash": declaration["required_contract_hash"],
        });
        row["status"] = json!("confirmed-contract");
    }
    Ok(())
}

fn witness_issue(message: &str) -> scalar_replay::ReplayError {
    scalar_replay::ReplayError::Diagnostic(message.into())
}

fn disposition(section: &str) -> Option<&str> {
    DISPOSITION
        .captures(section)
        .and_then(|matched| matched.get(1))
        .map(|matched| matched.as_str())
}

fn record_domain(domain: &mut Value, section: &str, function: &Value, contract: &Value) -> usize {
    match disposition(section) {
        Some("verified") => {
            domain["status"] = json!("empty");
            domain["diagnostic"] = json!("typed preconditions admit no input");
            0
        }
        Some("error") => {
            let replay = || -> WitnessResult<(Map<String, Value>, Vec<String>)> {
                let matched = MODEL
                    .captures(section)
                    .ok_or("Boogie did not report a complete input-domain model")?;
                let mut completed = Vec::new();
                let arguments = arguments(&matched[1], function, &mut completed)?;
                if !holds(&contract["requires"], &arguments)? {
                    return Err("model inputs do not satisfy the precondition".into());
                }
                Ok((arguments, completed))
            };
            match replay() {
                Ok((arguments, completed)) => {
                    domain["status"] = json!("inhabited");
                    domain["arguments"] = json!(arguments);
                    if !completed.is_empty() {
                        domain["completed_model_symbols"] = json!(completed);
                    }
                }
                Err(error) => domain["diagnostic"] = json!(error),
            }
            1
        }
        _ => {
            domain["diagnostic"] = json!("Boogie did not resolve the input-domain probe");
            0
        }
    }
}

pub(super) fn record(
    package: &Value,
    output: &str,
    checks: &mut [Value],
    program: &Value,
    contracts: &Value,
    reused: &BTreeSet<String>,
) -> super::Result<usize> {
    let begins = PROCEDURE.captures_iter(output).collect::<Vec<_>>();
    let mut sections = BTreeMap::new();
    for (index, matched) in begins.iter().enumerate() {
        let begin = matched.get(0).expect("procedure header").end();
        let end = begins.get(index + 1).map_or(output.len(), |matched| {
            matched.get(0).expect("procedure header").start()
        });
        sections.insert(
            matched.get(1).expect("procedure name").as_str(),
            &output[begin..end],
        );
    }
    let functions = program["functions"]
        .as_object()
        .ok_or_else(|| super::ServerError::new("ToolError", "missing typed scalar functions"))?;
    let tags = boogie_lower::error_tags(functions, contracts)?;
    let replayer = Replayer {
        package,
        program,
        contracts,
        error_tags: tags
            .into_iter()
            .map(|(name, tag)| (tag as i64, name))
            .collect(),
    };
    let mut errors = 0;
    for check in checks {
        let function = check["function"]
            .as_str()
            .expect("typed function check")
            .to_owned();
        for role in ["provided", "public"] {
            let domain = &mut check["domains"][role];
            if let Some(procedure) = domain["procedure"].as_str() {
                if !reused.contains(procedure) {
                    let section = sections.get(procedure).copied().unwrap_or("");
                    errors += record_domain(
                        domain,
                        section,
                        &functions[&function],
                        &contracts[&function][role]["ir"],
                    );
                }
            }
        }
        for obligation in ["body", "refinement"] {
            let procedure = check[format!("{obligation}_procedure")]
                .as_str()
                .expect("body and refinement procedures");
            if reused.contains(procedure) {
                continue;
            }
            let section = sections.get(procedure).copied().unwrap_or("");
            let status = disposition(section).unwrap_or("unreported");
            check[obligation] = json!(status);
            // Boogie uses the plural for several failed assertions in
            // one procedure. Replay each model with its own diagnostics.
            if !matches!(status, "error" | "errors") {
                continue;
            }
            let mut witnesses = Vec::new();
            let mut previous = 0;
            for matched in MODEL.captures_iter(section) {
                let span = matched.get(0).expect("full model match");
                witnesses.push(replayer.witness(
                    &function,
                    obligation,
                    &section[previous..span.start()],
                    &matched[1],
                ));
                previous = span.end();
            }
            if witnesses.is_empty() {
                witnesses.push(json!({"status":"unconfirmed", "diagnostic":"Boogie did not report a complete model"}));
            }
            check[format!("{obligation}_counterexamples")] = json!(witnesses);
        }
    }
    Ok(errors)
}

pub(super) fn diagnostic(output: &str) -> String {
    MODEL
        .replace_all(output, "")
        .lines()
        .filter(|line| {
            !["  [", "[TRACE]", "Parsing "]
                .iter()
                .any(|prefix| line.starts_with(prefix))
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_precondition_replay_confirms_only_exact_forwarded_inputs() {
        let compile = |predicate| super::super::contract_frontend::compile(&json!({
            "parameters": [["value", "I32"]], "returns": "I32",
            "requires": [predicate], "ensures": ["result >= value"], "errors": {},
        })).unwrap();
        let pin = super::super::native::InterfacePin {
            name: "read".into(), version_hash: "version".into(),
            interface_hash: "interface".into(), required_contract_hash: "required".into(),
        };
        let manifest = json!({"language_version": "2.5.8.1.1", "language_component_registry_digest": "registry"});
        let (mut program, contracts, _) = boogie_lower::prepare_portable_call(
            "caller", &manifest, &pin, Some("value"), &compile("value > 0"), &compile("value >= 0"),
            &Default::default(),
        ).unwrap();
        let body = &program["functions"]["portable_caller"]["body"];
        let callee = body[0][1][1].as_str().unwrap().to_owned();
        let message = format!("{}{callee}", boogie_lower::CALL_REQUIREMENT);
        let witness = |program: &Value, obligation, message, arg: &str| Replayer {
            package: &Value::Null, program, contracts: &contracts, error_tags: BTreeMap::new(),
        }.witness("portable_caller", obligation, message,
            &format!("*** STATE <initial>\n  arg_0 -> {arg}\n*** END_STATE\n"));
        let checked = witness(&program, "body", &message, "0");
        assert_eq!(checked["status"], "confirmed-contract", "{checked}");
        assert_eq!(checked["kind"], "callee-precondition");
        assert_eq!(checked["invalid_call"]["arguments"], json!({"value": 0}));
        assert_eq!(checked["invalid_call"]["interface_hash"], "interface");
        assert_eq!(checked["invalid_call"]["required_contract_hash"], "required");
        assert!(checked.get("observed_outcome").is_none());

        // A plural disposition must keep diagnostics local to each
        // model. The first message cannot authenticate a second model.
        let replay_errors = |output: &str| {
            let mut checks = [json!({"function":"portable_caller", "domains":{"provided":{},"public":{}},
                "body_procedure":"p","refinement_procedure":"r"})];
            record(&Value::Null, output, &mut checks, &program, &contracts, &BTreeSet::new()).unwrap();
            checks[0]["body_counterexamples"].clone()
        };
        let model = "*** MODEL\n*** STATE <initial>\n  arg_0 -> 0\n*** END_STATE\n*** END_MODEL\n";
        let output = format!("Verifying p ...\n{message}\n{model}postcondition failed\n{model}  [1]  errors\n");
        let witnesses = replay_errors(&output);
        assert_eq!(witnesses[0]["status"], "confirmed-contract");
        assert_eq!(witnesses[1]["status"], "unconfirmed");
        let malformed = replay_errors(&output.replace("*** END_MODEL", "*** TRUNCATED"));
        assert_eq!(malformed[0]["status"], "unconfirmed");

        for arg in ["", "1", "-1", "2147483648"] {
            assert_eq!(witness(&program, "body", &message, arg)["status"], "unconfirmed", "{arg:?}");
        }
        assert_eq!(witness(&program, "refinement", &message, "0")["status"], "unconfirmed");
        assert_eq!(witness(&program, "body", "postcondition failed", "0")["status"], "unconfirmed");
        let mut branch = program.clone();
        branch["schema"] = json!("llmlang-spg/v1");
        branch["functions"]["portable_caller"]["body"] = json!([["if",
            ["bin","==",["var","value"],["i32",0]], body, [["return",["var","value"]]]]]);
        assert_eq!(witness(&branch, "body", &message, "0")["status"], "confirmed-contract");
        assert_eq!(witness(&branch, "body", &message, "1")["status"], "unconfirmed");
        assert_eq!(witness(&branch, "body", &message, "")["status"], "unconfirmed");
        branch["functions"]["portable_caller"]["body"][0][2][0][1][3] = json!("stale");
        assert_eq!(witness(&branch, "body", &message, "0")["status"], "unconfirmed");
        program["functions"]["portable_caller"]["body"][0][1][2][0] = json!(["i32", 0]);
        assert_eq!(witness(&program, "body", &message, "0")["status"], "unconfirmed");
    }
}
