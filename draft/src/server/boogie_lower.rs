//! Emit proof obligations for the bounded scalar profile.

use super::{scalar_backend::integer_type, Result, ServerError};
use num_bigint::BigInt;
use serde_json::{json, Map, Value};
use std::{borrow::Cow, collections::{BTreeMap, BTreeSet}};

const SUPPORT: &str = r#"function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}
"#;

pub(super) const ARRAY_BOUND: &str = "local array bound: ";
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
    error_tags_with_public_declarations(functions, contracts, &declarations(contracts)?)
}

fn error_tags_with_public_declarations(
    functions: &Map<String, Value>, contracts: &Value, public_declarations: &[PublicDeclaration<'_>],
) -> Result<ErrorTags> {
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
    for declaration in public_declarations {
        names.extend(object(&declaration.public["errors"])?.keys().cloned());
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
    arrays: BTreeMap<String, (String, String, usize)>,
}

impl Procedure<'_> {
    fn local(&mut self, kind: &str) -> String {
        let name = format!("tmp_{}", self.locals.len());
        self.locals
            .push(format!("  var {name}: {};", bpl_type(kind)));
        name
    }

    // Materialize the place before emitting the RHS. The same local map
    // is used on both sides of every branch and across successive stores.
    fn place(&mut self, name: &Value, index: &Value, names: &Bindings, out: &mut Vec<String>)
        -> Result<(String, String)>
    {
        let name = text(name)?;
        let (array, kind, length) = self.arrays.get(name).cloned()
            .ok_or_else(|| unsupported("missing verified array binding"))?;
        let (index, width) = self.emit(index, names, out)?;
        if width != "usize" { return Err(unsupported("expected USize index")); }
        let position = self.local("usize");
        out.push(format!("{position} := {index};"));
        out.push(format!(
            "assert {{:msg \"{ARRAY_BOUND}{name}:{length}\"}} 0 <= {position} && {position} < {length};"
        ));
        Ok((format!("{array}[{position}]"), kind))
    }

    fn emit(
        &mut self,
        expr: &Value,
        names: &Bindings,
        out: &mut Vec<String>,
    ) -> Result<(String, String)> {
        if expr.get("package_call").is_some() {
            return Err(unsupported(
                "package calls require resolved provider compatibility",
            ));
        }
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
            [_, name, index] if kind == "index" => self.place(name, index, names, out),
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
                // Keep every RHS operation (including calls, proof narrowing,
                // and semantic errors) on its evaluating edge. The left
                // value already supplies the result on the skipping edge.
                if matches!(operator, "&&" | "||") {
                    if kind != "bool" { return Err(unsupported("expected Bool guard")); }
                    let result = self.local("bool");
                    out.push(format!("{result} := {left};"));
                    let negate = if operator == "||" { "!" } else { "" };
                    out.push(format!("if ({negate}{result}) {{"));
                    let (right, right_type) = self.emit(right, names, out)?;
                    if right_type != "bool" { return Err(unsupported("expected Bool operand")); }
                    out.push(format!("{result} := {right};"));
                    out.push("}".into());
                    return Ok((result, kind));
                }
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
                [tag, name, kind, entries] if tag == "array" => {
                    let kind = text(kind)?;
                    let entries = list(entries)?;
                    let target = format!("tmp_{}", self.locals.len());
                    self.locals.push(format!("  var {target}: [int]{};", bpl_type(kind)));
                    for (i, entry) in entries.iter().enumerate() {
                        let (value, ty) = self.emit(entry, &names, out)?;
                        if ty != kind { return Err(unsupported("unexpected element type")); }
                        out.push(format!("{target}[{i}] := {value};"));
                    }
                    self.arrays.insert(text(name)?.into(), (target, kind.into(), entries.len()));
                }
                [tag, name, index, expr] if tag == "store" => {
                    let (place, ty) = self.place(name, index, &names, out)?;
                    let (value, kind) = self.emit(expr, &names, out)?;
                    if ty != kind { return Err(unsupported("array store type mismatch")); }
                    out.push(format!("{place} := {value};"));
                }
                [tag, name, expr] if tag == "let" => {
                    let (value, kind) = self.emit(expr, &names, out)?;
                    let target = self.local(&kind);
                    out.push(format!("{target} := {value};"));
                    names.insert(text(name)?.into(), (target, kind));
                }
                [tag, name, expr] if tag == "assign" => {
                    // Branch maps share the outer local's Boogie storage.
                    // Complete all RHS checks before updating that storage.
                    let (target, ty) = names.get(text(name)?)
                        .ok_or_else(|| unsupported("missing assignment local"))?;
                    let (value, kind) = self.emit(expr, &names, out)?;
                    if *ty != kind { return Err(unsupported("assignment type mismatch")); }
                    out.push(format!("{target} := {value};"));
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

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Chunk {
    declarations: Vec<String>,
    check: Value,
    required: String,
}

// A conditional premise used only by the Boogie emitter. It cannot create a
// body or a refinement check, and it carries no provider admission evidence.
struct PublicDeclaration<'a> {
    interface_hash: &'a str,
    required_contract_hash: &'a str,
    params: &'a Value,
    result: &'a Value,
    public: &'a Value,
}

impl PublicDeclaration<'_> {
    fn identity(&self, manifest: &Value) -> Result<String> {
        super::hash(&(
            "llmlang-boogie-public-declaration/v1",
            &manifest["language_version"], &manifest["language_component_registry_digest"],
            self.interface_hash, self.required_contract_hash, self.params, self.result,
        ))
    }
}

pub(super) fn public_declaration(
    manifest: &Value, interface_hash: &str, required_contract_hash: &str,
    signature: &Value, public: &Value,
) -> Result<Value> {
    let declaration = PublicDeclaration {
        interface_hash, required_contract_hash,
        params: &signature["params"], result: &signature["result"], public,
    };
    Ok(json!({
        "interface_hash": interface_hash, "required_contract_hash": required_contract_hash,
        "declaration_identity": declaration.identity(manifest)?,
        "typed_signature": signature, "public": {"ir": public},
    }))
}

fn declarations(contracts: &Value) -> Result<Vec<PublicDeclaration<'_>>> {
    object(contracts)?.values().filter(|row| row.get("declaration_identity").is_some())
        .map(|row| Ok(PublicDeclaration {
            interface_hash: text(&row["interface_hash"])?,
            required_contract_hash: text(&row["required_contract_hash"])?,
            params: &row["typed_signature"]["params"], result: &row["typed_signature"]["result"],
            public: &row["public"]["ir"],
        })).collect()
}

struct ProcedureSignature {
    arguments: Vec<String>,
    signature: String,
    ranges: String,
    result_type: &'static str,
    result_range: String,
}

impl ProcedureSignature {
    fn new(parameters: &[Value], result_kind: &str) -> Result<Self> {
        let mut arguments = Vec::new();
        let mut signature = Vec::new();
        let mut ranges = Vec::new();
        for (index, pair) in parameters.iter().enumerate() {
            let [_, kind] = list(pair)? else {
                return Err(unsupported("invalid scalar parameter"));
            };
            let kind = text(kind)?;
            let argument = format!("arg_{index}");
            signature.push(format!("{argument}: {}", bpl_type(kind)));
            if kind != "bool" {
                ranges.push(bounded(&argument, kind)?);
            }
            arguments.push(argument);
        }
        let result_type = bpl_type(result_kind);
        let result_range = if result_type == "int" {
            bounded("result_value", result_kind)?
        } else {
            "true".into()
        };
        Ok(Self {
            arguments, signature: signature.join(", "), ranges: conjunction(&ranges),
            result_type, result_range,
        })
    }

    // The same universal implication checks apply both to implementation
    // contracts refining public ones and public ones refining caller requirements.
    fn refinement(
        &self, refinement: &str, pre_public: &str, pre_provided: &str,
        post_provided: &str, post_public: &str,
    ) -> String {
        let Self { signature, ranges, result_type, result_range, .. } = self;
        format!(
            "procedure {refinement}({signature})\n  requires {ranges};\n  requires {pre_public};\n{{\n  var result_value: {result_type};\n  var result_error: int;\n  assert {{:msg \"{PROVIDER_REQUIREMENT}\"}} {pre_provided};\n  havoc result_value, result_error;\n  assume {result_range};\n  assume {post_provided};\n  assume {{:captureState \"refinement_outcome\"}} true;\n  assert {{:msg \"{PROVIDER_GUARANTEE}\"}} {post_public};\n}}"
        )
    }

    fn required(&self, alias: &str, public: &Value, errors: &ErrorTags) -> Result<String> {
        let Self { arguments, signature, ranges, result_type, result_range } = self;
        let pre = precondition(public, arguments)?;
        let mut post = outcome(public, arguments, errors)?;
        // Only the call declaration consumes case guarantees. Provider
        // conformance and refinement remain independent of the examples.
        for case in public["function_cases"].as_array().into_iter().flatten() {
            let matches = arguments.iter().zip(list(&case["args"])?)
                .map(|(name, value)| format!("({name} == {value})")).collect::<Vec<_>>();
            let fact = if let Some(value) = case["expect"].get("ok") {
                format!("(result_error == 0 && result_value == {value})")
            } else {
                let tag = errors.get(text(&case["expect"]["error"])?)
                    .ok_or_else(|| unsupported("undeclared function_case error"))?;
                format!("(result_error == {tag})")
            };
            post.push_str(&format!(" && ({} ==> {fact})", conjunction(&matches)));
        }
        Ok(format!(
            "procedure required_body_{alias}({signature}) returns (result_value: {result_type}, result_error: int);\n  requires {ranges};\n  requires {pre};\n  ensures {result_range};\n  ensures {post};",
        ))
    }
}

/// A contract-only VC. No implementation can discharge it by exhibiting
/// just a subset of the outcomes the candidate public contract permits.
pub(super) fn dependency_refinement(signature: &Value, required: &Value, public: &Value) -> Result<String> {
    let shape = ProcedureSignature::new(list(&signature["params"])?, text(&signature["result"])?)?;
    let args = &shape.arguments;
    let labels = object(&required["errors"])?.keys()
        .chain(object(&public["errors"])?.keys()).collect::<BTreeSet<_>>();
    let errors = labels.into_iter().enumerate().map(|(i, name)| (name.clone(), i + 1)).collect();
    let procedure = shape.refinement(
        "dependency_refinement",
        &precondition(required, args)?, &precondition(public, args)?,
        &outcome(public, args, &errors)?, &outcome(required, args, &errors)?,
    );
    Ok(format!("{SUPPORT}\n{procedure}\n"))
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
    let shape = ProcedureSignature::new(parameters, text(&function["result"])?)?;
    let ProcedureSignature { arguments, signature, ranges, result_type, result_range } = &shape;
    let mut names_in_body = Bindings::new();
    let mut defaults = Map::new();
    for (pair, argument) in parameters.iter().zip(arguments) {
        let [parameter, kind] = list(pair)? else {
            return Err(unsupported("invalid scalar parameter"));
        };
        let parameter = text(parameter)?.to_owned();
        let kind = text(kind)?;
        names_in_body.insert(parameter.clone(), (argument.clone(), kind.into()));
        defaults.insert(parameter, if kind == "bool" { json!(false) } else { json!(0) });
    }
    let default = if *result_type == "int" { "0" } else { "false" };
    let pre_provided = precondition(provided, arguments)?;
    let pre_public = precondition(public, arguments)?;
    let post_provided = outcome(provided, arguments, errors)?;
    let post_public = outcome(public, arguments, errors)?;

    let mut emitter = Procedure {
        functions,
        contracts,
        errors,
        locals: Vec::new(),
        arrays: BTreeMap::new(),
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

    let required = shape.required(name, public, errors)?;
    declarations.push(required.clone());

    declarations.push(shape.refinement(
        &refinement, &pre_public, &pre_provided, &post_provided, &post_public,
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
    lower_with_public_declarations(program, contracts, manifest, cache, &declarations(contracts)?)
}

fn lower_with_public_declarations(
    program: &Value, contracts: &Value, manifest: &Value,
    cache: &super::proof_derivations::Derivations<Chunk>,
    public_declarations: &[PublicDeclaration<'_>],
) -> Result<Value> {
    let functions = object(&program["functions"])?;
    let errors = error_tags_with_public_declarations(functions, contracts, public_declarations)?;
    let mut declarations = vec![SUPPORT.to_owned()];
    let mut calls = Cow::Borrowed(functions);
    let mut call_contracts = Cow::Borrowed(contracts);
    let mut required_declarations = BTreeMap::new();
    for public in public_declarations {
        let identity = public.identity(manifest)?;
        let alias = format!("interface_{identity}");
        if calls.contains_key(&alias) || (!call_contracts[&alias].is_null()
            && call_contracts[&alias]["declaration_identity"] != identity)
        {
            return Err(unsupported("duplicate scalar public declaration"));
        }
        let shape = ProcedureSignature::new(list(public.params)?, text(public.result)?)?;
        let required = shape.required(&alias, public.public, &errors)?;
        declarations.push(required.clone());
        required_declarations.insert(alias.clone(), required);
        calls.to_mut().insert(alias.clone(), json!({
            "impl_hash": identity, "params": public.params, "result": public.result,
        }));
        call_contracts.to_mut()[&alias] = json!({"public": {"ir": public.public}});
    }

    let mut checks = Vec::new();
    let mut chunks = BTreeMap::new();
    let mut callees = BTreeMap::new();
    for (name, function) in functions {
        let mut direct = BTreeSet::new();
        collect_callees(&function["body"], &mut direct);
        let premises = direct.iter().map(|callee| {
            let target = calls.get(callee)
                .ok_or_else(|| unsupported(format!("missing scalar call declaration for {callee}")))?;
            Ok((&target["impl_hash"], &target["params"], &target["result"], &call_contracts[callee]["public"]))
        }).collect::<Result<Vec<_>>>()?;
        // The shared encoding of error labels is an input to this emitter.
        // An edit that changes that encoding conservatively regenerates the chunks.
        let key = super::hash(&(
            "llmlang-boogie-generator-input/v1",
            &manifest["language_version"], &manifest["language_component_registry_digest"],
            name, function, &contracts[name], premises, &errors,
        ))?;
        let chunk = cache.get_or_restore(key, || {
            super::run_timing::measure("generator", "Boogie function obligations", || {
                lower_function(name, function, &calls, &call_contracts, &errors)
            })
        })?;
        checks.push(chunk.check.clone());
        declarations.extend(chunk.declarations.iter().cloned());
        chunks.insert(name.as_str(), chunk);
        callees.insert(name.as_str(), direct);
    }
    let mut proof_inputs = Map::new();
    let mut contract_only = Map::new();
    for check in &checks {
        let name = text(&check["function"])?;
        let platform = &functions[name]["platform_premises"];
        if !callees[name].is_empty()
            && callees[name].iter().all(|alias| required_declarations.contains_key(alias))
            && (platform.is_null() || platform.as_array().is_some_and(Vec::is_empty))
        {
            contract_only.insert(name.into(), json!(true));
        }
        let required = callees[name]
            .iter()
            .map(|callee| {
                required_declarations.get(callee).unwrap_or_else(|| &chunks[callee.as_str()].required)
            })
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
    Ok(json!({
        "source":source, "checks":checks, "proof_inputs":proof_inputs, "contract_only":contract_only,
    }))
}

pub(super) fn prepare_portable_call(
    implementation: &str, manifest: &Value, pin: &super::native::InterfacePin,
    argument: Option<&str>, public: &super::contract_frontend::Contract,
    goal: &super::contract_frontend::Contract, cache: &super::proof_derivations::Derivations<Chunk>,
) -> Result<(Value, Value, Value)> {
    let params = json!(argument.map(|name| [name, "i32"]).into_iter().collect::<Vec<_>>());
    let arguments = argument.map(|name| ["var", name]).into_iter().collect::<Vec<_>>();
    let result = json!("i32");
    let declaration = PublicDeclaration {
        interface_hash: &pin.interface_hash,
        required_contract_hash: &pin.required_contract_hash,
        params: &params,
        result: &result,
        public: &public.ir,
    };
    let identity = declaration.identity(manifest)?;
    let alias = format!("interface_{identity}");
    let program = json!({"functions": {"portable_caller": {
        "impl_hash": implementation, "provided_contract_hash": goal.hash,
        "params": params, "result": result, "body": [["return", ["call", alias, arguments, identity]]],
    }}});
    let contract = json!({"ir": goal.ir, "hash": goal.hash});
    let mut contracts = json!({"portable_caller": {"provided": contract, "public": contract}});
    let prepared = lower_with_public_declarations(&program, &contracts, manifest, cache, &[declaration])?;
    // Carry only the declaration used for this proof into diagnostic replay.
    // It is not an executable function or part of the proof cache input.
    contracts[&alias] = public_declaration(manifest, &pin.interface_hash, &pin.required_contract_hash,
        &json!({"params": params, "result": result}), &public.ir)?;
    Ok((program, contracts, prepared))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_declaration_is_a_caller_premise_without_provider_checks() {
        let manifest = json!({
            "language_version": "2.5.8.1.1", "language_component_registry_digest": "test-registry",
        });
        let params = json!([]);
        let result = json!("i32");
        let guarantee = json!({
            "parameters": [], "requires": [],
            "ensures": [{"op": ">=", "args": [
                {"op": "variable", "name": "result", "type": "Int"},
                {"op": "literal", "value": "0", "type": "Int"},
            ]}],
            "errors": {},
        });
        let declaration = PublicDeclaration {
            interface_hash: "test-interface",
            required_contract_hash: "test-public-contract",
            params: &params,
            result: &result,
            public: &guarantee,
        };
        let identity = declaration.identity(&manifest).unwrap();
        let alias = format!("interface_{identity}");
        let program = json!({"functions": {"caller": {
            "impl_hash": "caller-implementation", "provided_contract_hash": "caller-contract",
            "params": params, "result": result, "body": [["return", ["call", alias, [], identity]]],
        }}});
        let contract = json!({"ir": guarantee, "hash": "caller-contract"});
        let contracts = json!({"caller": {"provided": contract, "public": contract}});
        let cache = Default::default();

        assert!(lower(&program, &contracts, &manifest, &cache).is_err());
        let declarations = [declaration];
        let prepared = lower_with_public_declarations(
            &program, &contracts, &manifest, &cache, &declarations,
        ).unwrap();
        let checks = prepared["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 1);
        assert_eq!(prepared["contract_only"]["caller"], true);
        assert_eq!(checks[0]["impl_hash"], "caller-implementation");
        let source = prepared["source"].as_str().unwrap();
        assert_eq!(source.matches(&format!("procedure required_body_{alias}(")).count(), 1);
        assert!(source.contains(&format!("call tmp_0, tmp_1 := required_body_{alias}();")));
        assert!(!source.contains(&format!("procedure body_{alias}(")));
        assert!(!source.contains(&format!("procedure refinement_{alias}(")));
        let premises = prepared["proof_inputs"]["caller"].as_array().unwrap().last().unwrap();
        let premises = premises.as_array().unwrap();
        assert_eq!(premises.len(), 1);
        let premise = premises[0].as_str().unwrap();
        assert!(premise.contains(&format!("procedure required_body_{alias}(")));
        assert!(premise.contains("result_value >= 0"));

        // Platform assumptions and direct implementation edges both require
        // concrete evidence, even in a package with public declarations.
        let mut program = program;
        let mut contracts = contracts;
        program["functions"]["caller"]["platform_premises"] = json!(["linux-x86_64"]);
        program["functions"]["direct"] = json!({
            "impl_hash": "direct-implementation", "provided_contract_hash": "caller-contract",
            "params": params, "result": result,
            "body": [["return", ["call", "caller", [], "caller-implementation"]]],
        });
        contracts["direct"] = contracts["caller"].clone();
        let exact = lower_with_public_declarations(
            &program, &contracts, &manifest, &cache, &declarations,
        ).unwrap();
        assert_eq!(exact["contract_only"], json!({}));
        assert_ne!(prepared["proof_inputs"]["caller"], exact["proof_inputs"]["caller"]);

        // A platform-only edit retains the same Boogie text, but cannot
        // discharge the new premise using the prior proof receipt.
        let receipt = |lowered: &Value| super::super::proof_receipts::receipt_key("same-tools", &json!([
            "llmlang-boogie-query/v2", manifest["language_version"],
            manifest["language_component_registry_digest"], lowered["proof_inputs"]["caller"],
        ])).unwrap();
        program["functions"]["caller"]["platform_premises"] = json!(["linux-aarch64"]);
        let changed = lower_with_public_declarations(
            &program, &contracts, &manifest, &cache, &declarations,
        ).unwrap();
        assert_eq!(exact["source"], changed["source"]);
        assert_ne!(receipt(&exact), receipt(&changed));
        assert_eq!(changed["contract_only"], json!({}));
    }
}
