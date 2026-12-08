//! Emit proof obligations for the bounded scalar profile.

use super::{scalar_backend::integer_type, Result, ServerError};
use num_bigint::BigInt;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

const SUPPORT: &str = r#"function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}
"#;

pub(super) const NARROW_REQUIREMENT: &str = "integer conversion range: ";
pub(super) const CALL_REQUIREMENT: &str = "callee public precondition: ";
pub(super) const PROVIDER_REQUIREMENT: &str = "provider strengthens public preconditions";
pub(super) const PROVIDER_GUARANTEE: &str = "provider weakens public guarantees";

type Bindings = BTreeMap<String, (String, String)>;
type ErrorTags = BTreeMap<String, usize>;

fn unsupported(message: impl Into<String>) -> ServerError {
    ServerError::new("UnsupportedProfile", message)
}

fn list(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| unsupported("invalid scalar list"))
}

fn object(value: &Value) -> Result<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| unsupported("invalid scalar object"))
}

fn text(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| unsupported("expected text in scalar obligation"))
}

fn bpl_type(kind: &str) -> &'static str {
    if kind == "bool" {
        "bool"
    } else {
        "int"
    }
}

fn bounded(value: &str, kind: &str) -> Result<String> {
    let (low, high) = integer_type(kind)
        .ok_or_else(|| unsupported(format!("expected fixed-width integer, got {kind}")))?;
    Ok(format!("({low} <= {value} && {value} <= {high})"))
}

fn conjunction(clauses: &[String]) -> String {
    if clauses.is_empty() {
        "true".into()
    } else {
        format!("({})", clauses.join(" && "))
    }
}

fn contract_term(expr: &Value, symbols: &BTreeMap<String, String>) -> Result<String> {
    let op = text(&expr["op"])?;
    if op == "literal" {
        return Ok(if expr["type"] == "Bool" {
            expr["value"].to_string()
        } else {
            text(&expr["value"])?.into()
        });
    }
    if op == "variable" {
        return symbols
            .get(text(&expr["name"])?)
            .cloned()
            .ok_or_else(|| unsupported("unknown contract operand"));
    }
    let args = list(&expr["args"])?
        .iter()
        .map(|operand| contract_term(operand, symbols))
        .collect::<Result<Vec<_>>>()?;
    match (op, args.as_slice()) {
        ("not" | "negate", [value]) => {
            Ok(format!("({}{value})", if op == "not" { "!" } else { "-" }))
        }
        ("and" | "or", _) => Ok(format!(
            "({})",
            args.join(if op == "and" { " && " } else { " || " })
        )),
        ("+" | "-" | "*" | "==" | "!=" | "<" | "<=" | ">" | ">=", [left, right]) => {
            Ok(format!("({left} {op} {right})"))
        }
        ("quotient", [left, right]) => Ok(format!("quotient({left}, {right})")),
        _ => Err(unsupported(format!(
            "unsupported Contract IR operator {op:?}"
        ))),
    }
}

fn contract_symbols(ir: &Value, args: &[String]) -> Result<BTreeMap<String, String>> {
    let parameters = list(&ir["parameters"])?;
    if parameters.len() != args.len() {
        return Err(unsupported("contract argument count mismatch"));
    }
    parameters
        .iter()
        .zip(args)
        .map(|(parameter, value)| Ok((text(&parameter["name"])?.to_owned(), value.clone())))
        .collect()
}

fn condition(clauses: &Value, symbols: &BTreeMap<String, String>) -> Result<String> {
    Ok(conjunction(
        &list(clauses)?
            .iter()
            .map(|clause| contract_term(clause, symbols))
            .collect::<Result<Vec<_>>>()?,
    ))
}

fn precondition(ir: &Value, args: &[String]) -> Result<String> {
    condition(&ir["requires"], &contract_symbols(ir, args)?)
}

fn outcome(ir: &Value, args: &[String], errors: &ErrorTags) -> Result<String> {
    let symbols = contract_symbols(ir, args)?;
    let mut result_symbols = symbols.clone();
    result_symbols.insert("result".into(), "result_value".into());
    let ensures = condition(&ir["ensures"], &result_symbols)?;
    let mut alternatives = vec![format!("(result_error == 0 && {ensures})")];
    for (name, guards) in object(&ir["errors"])? {
        let tag = errors
            .get(name)
            .ok_or_else(|| unsupported("unknown scalar error"))?;
        alternatives.push(format!(
            "(result_error == {tag} && {})",
            condition(guards, &symbols)?
        ));
    }
    Ok(format!("({})", alternatives.join(" || ")))
}

fn collect_callees(value: &Value, callees: &mut BTreeSet<String>) {
    if let Some(items) = value.as_array() {
        if let [tag, callee, ..] = items.as_slice() {
            if tag == "call" {
                if let Some(callee) = callee.as_str() {
                    callees.insert(callee.to_owned());
                }
            }
        }
        for item in items {
            collect_callees(item, callees);
        }
    }
}

fn collect_errors(body: &[Value], errors: &mut BTreeSet<String>) -> Result<()> {
    for statement in body {
        match list(statement)? {
            [tag, name] if tag == "fail" => {
                errors.insert(text(name)?.into());
            }
            [tag, _, yes, no] if tag == "if" => {
                collect_errors(list(yes)?, errors)?;
                collect_errors(list(no)?, errors)?;
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn error_tags(functions: &Map<String, Value>, contracts: &Value) -> Result<ErrorTags> {
    let mut names =
        BTreeSet::<String>::from(["ArithmeticOverflow".into(), "DivisionByZero".into()]);
    for (name, function) in functions {
        collect_errors(list(&function["body"])?, &mut names)?;
        for role in ["provided", "public"] {
            names.extend(
                object(&contracts[name][role]["ir"]["errors"])?
                    .keys()
                    .cloned(),
            );
        }
    }
    Ok(names
        .into_iter()
        .enumerate()
        .map(|(i, name)| (name, i + 1))
        .collect())
}

struct Procedure<'a> {
    functions: &'a Map<String, Value>,
    contracts: &'a Value,
    errors: &'a ErrorTags,
    locals: Vec<String>,
}

impl Procedure<'_> {
    fn local(&mut self, kind: &str) -> String {
        let name = format!("tmp_{}", self.locals.len());
        self.locals
            .push(format!("  var {name}: {};", bpl_type(kind)));
        name
    }

    fn emit(
        &mut self,
        expr: &Value,
        names: &Bindings,
        out: &mut Vec<String>,
    ) -> Result<(String, String)> {
        let pieces = list(expr)?;
        let kind = text(
            pieces
                .first()
                .ok_or_else(|| unsupported("empty scalar expression"))?,
        )?;
        match pieces {
            [_, value] if integer_type(kind).is_some() || kind == "bool" => {
                Ok((value.to_string(), kind.into()))
            }
            [_, name] if kind == "var" => names
                .get(text(name)?)
                .cloned()
                .ok_or_else(|| unsupported("missing scalar binding")),
            [_, callee, arguments, pin] if kind == "call" => {
                let callee = text(callee)?;
                let target = &self.functions[callee];
                if *pin != target["impl_hash"] {
                    return Err(unsupported(format!(
                        "mismatched implementation pin for {callee}"
                    )));
                }
                let arguments = list(arguments)?
                    .iter()
                    .map(|operand| Ok(self.emit(operand, names, out)?.0))
                    .collect::<Result<Vec<_>>>()?;
                let kind = text(&target["result"])?.to_owned();
                let value = self.local(&kind);
                let error = self.local("i64");
                let requirement =
                    precondition(&self.contracts[callee]["public"]["ir"], &arguments)?;
                out.push(format!(
                    "assert {{:msg \"{CALL_REQUIREMENT}{callee}\"}} {requirement};"
                ));
                out.push(format!(
                    "call {value}, {error} := required_body_{callee}({});",
                    arguments.join(", ")
                ));
                out.push(format!(
                    "if ({error} != 0) {{ result_error := {error}; return; }}"
                ));
                Ok((value, kind))
            }
            [_, target, mode, line, column, operand] if kind == "integer_conversion" => {
                let target = text(target)?;
                let (value, source) = self.emit(operand, names, out)?;
                let (low, high) = integer_type(target)
                    .ok_or_else(|| unsupported("expected fixed-width integers at conversion"))?;
                let result = match text(mode)? {
                    "proof" => {
                        let (source_low, source_high) = integer_type(&source).ok_or_else(|| {
                            unsupported("expected fixed-width integers at conversion")
                        })?;
                        if low <= source_low && source_high <= high {
                            value
                        } else {
                            let temporary = self.local(&source);
                            out.push(format!("{temporary} := {value};"));
                            out.push(format!(
                                "assume {{:captureState \"narrow_{line}_{column}\"}} true;"
                            ));
                            out.push(format!(
                                "assert {{:msg \"{NARROW_REQUIREMENT}{line}:{column}:{temporary}:{source}:{target}\"}} {};",
                                bounded(&temporary, target)?
                            ));
                            temporary
                        }
                    }
                    "runtime" => {
                        self.fail_if(
                            format!("!{}", bounded(&value, target)?),
                            "ArithmeticOverflow",
                            out,
                        );
                        value
                    }
                    "disable" => {
                        format!("((({value} - ({low})) mod {}) + ({low}))", high - low + 1)
                    }
                    _ => return Err(unsupported("unknown integer conversion mode")),
                };
                Ok((result, target.into()))
            }
            [_, operator, left, right] if kind == "bin" => {
                let operator = text(operator)?;
                let (left, kind) = self.emit(left, names, out)?;
                let (right, right_type) = self.emit(right, names, out)?;
                if kind != right_type {
                    return Err(unsupported("inconsistent operand types"));
                }
                if matches!(operator, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                    return Ok((format!("({left} {operator} {right})"), "bool".into()));
                }
                let term = match operator {
                    "/" => {
                        self.fail_if(format!("{right} == 0"), "DivisionByZero", out);
                        format!("quotient({left}, {right})")
                    }
                    "+" | "-" | "*" => format!("({left} {operator} {right})"),
                    _ => return Err(unsupported(format!("unsupported operator {operator}"))),
                };
                let value = self.local(&kind);
                out.push(format!("{value} := {term};"));
                self.fail_if(
                    format!("!{}", bounded(&value, &kind)?),
                    "ArithmeticOverflow",
                    out,
                );
                Ok((value, kind))
            }
            _ => Err(unsupported(format!(
                "unsupported program expression {kind}"
            ))),
        }
    }

    fn fail_if(&self, requirement: String, error: &str, out: &mut Vec<String>) {
        out.push(format!(
            "if ({requirement}) {{ result_error := {}; return; }}",
            self.errors[error]
        ));
    }

    fn block(&mut self, body: &[Value], mut names: Bindings, out: &mut Vec<String>) -> Result<()> {
        for statement in body {
            match list(statement)? {
                [tag, name, expr] if tag == "let" => {
                    let (value, kind) = self.emit(expr, &names, out)?;
                    let target = self.local(&kind);
                    out.push(format!("{target} := {value};"));
                    names.insert(text(name)?.into(), (target, kind));
                }
                [tag, expr] if tag == "return" => {
                    let (result, _) = self.emit(expr, &names, out)?;
                    out.push(format!("result_value := {result};"));
                    out.push("return;".into());
                }
                [tag, error] if tag == "fail" => {
                    out.push(format!("result_error := {};", self.errors[text(error)?]));
                    out.push("return;".into());
                }
                [tag, expr, yes, no] if tag == "if" => {
                    let (condition, _) = self.emit(expr, &names, out)?;
                    out.push(format!("if ({condition}) {{"));
                    for (index, branch) in [yes, no].into_iter().enumerate() {
                        let mut items = Vec::new();
                        self.block(list(branch)?, names.clone(), &mut items)?;
                        out.extend(items.into_iter().map(|line| format!("  {line}")));
                        if index == 0 {
                            out.push("} else {".into());
                        }
                    }
                    out.push("}".into());
                }
                _ => return Err(unsupported("unsupported program statement")),
            }
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Math {
    Bool(bool),
    Int(BigInt),
}

impl Math {
    fn bool(self) -> Result<bool> {
        match self {
            Self::Bool(value) => Ok(value),
            _ => Err(unsupported("expected Bool in Contract IR")),
        }
    }

    fn int(self) -> Result<BigInt> {
        match self {
            Self::Int(value) => Ok(value),
            _ => Err(unsupported("expected Int in Contract IR")),
        }
    }
}

fn eval_contract(expr: &Value, names: &Map<String, Value>) -> Result<Math> {
    let op = text(&expr["op"])?;
    match op {
        "literal" | "variable" => {
            let value = if op == "literal" {
                &expr["value"]
            } else {
                names
                    .get(text(&expr["name"])?)
                    .ok_or_else(|| unsupported("missing contract operand"))?
            };
            if let Some(value) = value.as_bool() {
                Ok(Math::Bool(value))
            } else {
                let decimal = value
                    .as_str()
                    .map_or_else(|| value.to_string(), ToOwned::to_owned);
                decimal
                    .parse::<BigInt>()
                    .map(Math::Int)
                    .map_err(|_| unsupported("invalid contract integer"))
            }
        }
        "and" | "or" => {
            let universal = op == "and";
            for arg in list(&expr["args"])? {
                if eval_contract(arg, names)?.bool()? != universal {
                    return Ok(Math::Bool(!universal));
                }
            }
            Ok(Math::Bool(universal))
        }
        "not" | "negate" => {
            let [arg] = list(&expr["args"])? else {
                return Err(unsupported("unary contract argument count"));
            };
            let value = eval_contract(arg, names)?;
            if op == "not" {
                Ok(Math::Bool(!value.bool()?))
            } else {
                Ok(Math::Int(-value.int()?))
            }
        }
        op => {
            let [left, right] = list(&expr["args"])? else {
                return Err(unsupported("binary contract argument count"));
            };
            let left = eval_contract(left, names)?;
            let right = eval_contract(right, names)?;
            if op == "==" {
                return Ok(Math::Bool(left == right));
            }
            if op == "!=" {
                return Ok(Math::Bool(left != right));
            }
            let (left, right) = (left.int()?, right.int()?);
            Ok(match op {
                "+" => Math::Int(left + right),
                "-" => Math::Int(left - right),
                "*" => Math::Int(left * right),
                "<" => Math::Bool(left < right),
                "<=" => Math::Bool(left <= right),
                ">" => Math::Bool(left > right),
                ">=" => Math::Bool(left >= right),
                "quotient" if right == BigInt::from(0) => Math::Int(BigInt::from(0)),
                "quotient" => Math::Int(left / right),
                _ => {
                    return Err(unsupported(format!(
                        "unsupported Contract IR operator {op:?}"
                    )))
                }
            })
        }
    }
}

pub(super) fn holds(clauses: &Value, names: &Map<String, Value>) -> Result<bool> {
    for clause in list(clauses)? {
        if !eval_contract(clause, names)?.bool()? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) struct Chunk {
    declarations: Vec<String>,
    check: Value,
    required: String,
}

fn lower_function(
    name: &str, function: &Value, functions: &Map<String, Value>,
    contracts: &Value, errors: &ErrorTags,
) -> Result<Chunk> {
    let mut declarations = Vec::new();
    let body_name = format!("body_{name}");
    let refinement = format!("refinement_{name}");
    let pair = &contracts[name];
    let provided = &pair["provided"]["ir"];
    let public = &pair["public"]["ir"];
    if function["provided_contract_hash"] != pair["provided"]["hash"] {
        return Err(unsupported(format!(
            "{name}: provided contract hash does not match SPG"
        )));
    }
    let parameters = list(&function["params"])?;
    let mut arguments = Vec::new();
    let mut signature = Vec::new();
    let mut ranges = Vec::new();
    let mut names_in_body = Bindings::new();
    let mut defaults = Map::new();
    for (index, pair) in parameters.iter().enumerate() {
        let [parameter, kind] = list(pair)? else {
            return Err(unsupported("invalid scalar parameter"));
        };
        let parameter = text(parameter)?.to_owned();
        let kind = text(kind)?;
        let argument = format!("arg_{index}");
        signature.push(format!("{argument}: {}", bpl_type(kind)));
        if integer_type(kind).is_some() {
            ranges.push(bounded(&argument, kind)?);
        }
        names_in_body.insert(parameter.clone(), (argument.clone(), kind.into()));
        defaults.insert(
            parameter,
            if kind == "bool" {
                json!(false)
            } else {
                json!(0)
            },
        );
        arguments.push(argument);
    }
    let signature = signature.join(", ");
    let ranges = conjunction(&ranges);
    let result_kind = text(&function["result"])?;
    let result_type = bpl_type(result_kind);
    let result_range = if result_type == "int" {
        bounded("result_value", result_kind)?
    } else {
        "true".into()
    };
    let default = if result_type == "int" { "0" } else { "false" };
    let pre_provided = precondition(provided, &arguments)?;
    let pre_public = precondition(public, &arguments)?;
    let post_provided = outcome(provided, &arguments, errors)?;
    let post_public = outcome(public, &arguments, errors)?;

    let mut emitter = Procedure {
        functions,
        contracts,
        errors,
        locals: Vec::new(),
    };
    let mut statements = vec![
        format!("result_value := {default};"),
        "result_error := 0;".into(),
    ];
    emitter.block(list(&function["body"])?, names_in_body, &mut statements)?;
    statements.push("assert false;".into());
    let mut body = vec![
        format!("procedure {body_name}({signature}) returns (result_value: {result_type}, result_error: int)"),
        format!("  requires {ranges};"),
        format!("  requires {pre_provided};"),
        format!("  ensures {result_range};"),
        format!("  ensures {post_provided};"),
        "{".into(),
    ];
    body.extend(emitter.locals);
    body.extend(statements.into_iter().map(|line| format!("  {line}")));
    body.push("}".into());
    declarations.push(body.join("\n"));

    let required = format!(
        "procedure required_{body_name}({signature}) returns (result_value: {result_type}, result_error: int);\n  requires {ranges};\n  requires {pre_public};\n  ensures {result_range};\n  ensures {post_public};",
    );
    declarations.push(required.clone());

    declarations.push(format!(
        "procedure {refinement}({signature})\n  requires {ranges};\n  requires {pre_public};\n{{\n  var result_value: {result_type};\n  var result_error: int;\n  assert {{:msg \"{PROVIDER_REQUIREMENT}\"}} {pre_provided};\n  havoc result_value, result_error;\n  assume {result_range};\n  assume {post_provided};\n  assume {{:captureState \"refinement_outcome\"}} true;\n  assert {{:msg \"{PROVIDER_GUARANTEE}\"}} {post_public};\n}}"
    ));
    let mut domains = Map::new();
    for (role, ir, pre) in [
        ("public", public, pre_public),
        ("provided", provided, pre_provided),
    ] {
        if holds(&ir["requires"], &defaults)? {
            domains.insert(
                role.into(),
                json!({"status":"inhabited", "arguments":defaults}),
            );
        } else {
            let probe = format!("domain_{role}_{name}");
            declarations.push(format!(
                "procedure {probe}({signature})\n  requires {ranges};\n  requires {pre};\n{{\n  assert {{:msg \"input-domain witness requested\"}} false;\n}}"
            ));
            domains.insert(
                role.into(),
                json!({"status":"unconfirmed", "procedure":probe}),
            );
        }
    }
    let check = json!({
        "function":name, "impl_hash":function["impl_hash"], "public_contract_hash":pair["public"]["hash"],
        "provided_contract_hash":pair["provided"]["hash"], "body_procedure":body_name,
        "refinement_procedure":refinement, "domains":domains,
    });
    Ok(Chunk { declarations, check, required })
}

pub(super) fn lower(
    program: &Value,
    contracts: &Value,
    manifest: &Value,
    cache: &super::proof_derivations::Derivations<Chunk>,
) -> Result<Value> {
    let functions = object(&program["functions"])?;
    let errors = error_tags(functions, contracts)?;
    let mut declarations = vec![SUPPORT.to_owned()];
    let mut checks = Vec::new();
    let mut chunks = BTreeMap::new();
    let mut callees = BTreeMap::new();
    for (name, function) in functions {
        let mut direct = BTreeSet::new();
        collect_callees(&function["body"], &mut direct);
        let premises = direct.iter().map(|callee| {
            let target = &functions[callee];
            (&target["impl_hash"], &target["params"], &target["result"], &contracts[callee]["public"])
        }).collect::<Vec<_>>();
        // The shared encoding of error labels is an input to this emitter.
        // An edit that changes that encoding conservatively regenerates the chunks.
        let key = super::hash(&(
            "llmlang-boogie-generator-input/v1",
            &manifest["language_version"], &manifest["language_component_registry_digest"],
            name, function, &contracts[name], premises, &errors,
        ))?;
        let chunk = cache.get_or_generate(key, || {
            super::run_timing::measure("generator", "Boogie function obligations", || {
                lower_function(name, function, functions, contracts, &errors)
            })
        })?;
        checks.push(chunk.check.clone());
        declarations.extend(chunk.declarations.iter().cloned());
        chunks.insert(name.as_str(), chunk);
        callees.insert(name.as_str(), direct);
    }
    let mut proof_inputs = Map::new();
    for check in &checks {
        let name = text(&check["function"])?;
        let required = callees[name]
            .iter()
            .map(|callee| &chunks[callee.as_str()].required)
            .collect::<Vec<_>>();
        proof_inputs.insert(
            name.into(),
            json!([
                SUPPORT,
                functions[name]["params"],
                functions[name]["result"],
                functions[name]["body"],
                functions[name]["platform_premises"],
                contracts[name],
                chunks[name].declarations.iter().map(|declaration| declaration.replace(name, "subject"))
                    .collect::<Vec<_>>(),
                required
            ]),
        );
    }
    let source = declarations.join("\n\n") + "\n";
    Ok(json!({"source":source, "checks":checks, "proof_inputs":proof_inputs}))
}
