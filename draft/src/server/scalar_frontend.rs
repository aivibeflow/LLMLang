//! Type-check canonical scalar actions and pin exact calls for verification.

use super::{
    scalar_backend::{identifier, integer_type, signature},
    Result, ServerError,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

type Pin<'a> = (&'a str, &'a str);
#[derive(Clone, Default)]
struct Bindings {
    scalars: BTreeMap<String, String>,
    arrays: BTreeMap<String, (String, usize)>,
}

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("ValidationFailed", message)
}

fn list(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("invalid scalar action list"))
}

fn string(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| invalid("expected scalar string"))
}

struct Lowerer<'a, 'b> {
    functions: &'b BTreeMap<&'a str, &'a Value>,
    aliases: &'b BTreeMap<Pin<'a>, String>,
    contract_hashes: &'b BTreeMap<String, String>,
    declarations: &'a Value,
    completed: Map<String, Value>,
    active: BTreeSet<Pin<'a>>,
}

pub(super) fn compile<'a>(
    functions: &BTreeMap<&'a str, &'a Value>,
    aliases: &BTreeMap<Pin<'a>, String>,
    contract_hashes: &BTreeMap<String, String>,
    declarations: &'a Value,
) -> Result<Value> {
    let mut lowerer = Lowerer {
        functions,
        aliases,
        contract_hashes,
        declarations,
        completed: Map::new(),
        active: BTreeSet::new(),
    };
    for &pin in aliases.keys() {
        lowerer.function(pin)?;
    }
    Ok(json!({"schema":"llmlang-spg/v1", "functions":lowerer.completed}))
}

impl<'a> Lowerer<'a, '_> {
    fn function(&mut self, pin: Pin<'a>) -> Result<String> {
        let identity = self
            .aliases
            .get(&pin)
            .ok_or_else(|| invalid("unresolved exact scalar call"))?;
        if let Some(function) = self.completed.get(identity) {
            return Ok(string(&function["impl_hash"])?.to_owned());
        }
        let identity = identity.clone();
        if !self.active.insert(pin) {
            return Err(invalid(format!(
                "recursive call to {identity:?} is outside the scalar profile"
            )));
        }
        let function = self
            .functions
            .get(pin.0)
            .copied()
            .ok_or_else(|| invalid(format!("missing scalar implementation {}", pin.0)))?;
        let (parameters, result) = signature(&function["typed_signature"])?;
        let mut bindings = Bindings::default();
        bindings.scalars = parameters
            .iter()
            .map(|(name, kind)| (name.to_string(), kind.to_string()))
            .collect();
        let (body, complete) =
            self.block(list(&function["canonical_body"])?, &mut bindings, BTreeSet::new(), result)?;
        if !complete {
            return Err(invalid(format!(
                "function {identity:?} must return or fail on every path"
            )));
        }
        let provided = self
            .contract_hashes
            .get(&identity)
            .ok_or_else(|| invalid("missing scalar provided contract"))?;
        let mut function = json!({
            "params":parameters, "result":result, "body":body, "provided_contract_hash":provided,
        });
        let mut digest = Sha256::new();
        digest.update(b"llmlang-mvp/implementation/v1\0");
        digest.update(serde_json::to_vec(&function)?);
        let hash = format!("sha256:{:x}", digest.finalize());
        function["impl_hash"] = json!(hash);
        if let Some(premises) = self.functions[pin.0].get("platform_premises") {
            function["platform_premises"] = premises.clone();
        }
        if let Some(schema) = self.functions[pin.0].get("record_case") {
            function["record_case"] = schema.clone();
        }
        // Keep the equality goal separate from the ordinary tag body.
        // Type check it with the same call pins, bindings and totality rules.
        if let Some(source) = self.functions[pin.0].get("sum_source_signature") {
            function["sum_signature"] = source.clone();
        }
        if let Some(check) = self.functions[pin.0].get("sum_comparison") {
            let (params, kind) = signature(&check["signature"])?;
            let mut scope = Bindings::default();
            scope.scalars = params.iter().map(|(n, k)| (n.to_string(), k.to_string())).collect();
            let (body, complete) = self.block(list(&check["body"])?, &mut scope, BTreeSet::new(), kind)?;
            if !complete || kind != "bool" {
                return Err(invalid("incomplete function_case sum comparison"));
            }
            function["sum_comparison"] = json!({"params":params,"result":kind,"body":body});
        }
        self.completed.insert(identity, function);
        self.active.remove(&pin);
        Ok(hash)
    }

    fn block(
        &mut self,
        statements: &'a [Value],
        bindings: &mut Bindings,
        mut writable: BTreeSet<String>,
        result: &str,
    ) -> Result<(Vec<Value>, bool)> {
        let mut compiled = Vec::new();
        let mut complete = false;
        for statement in statements {
            if complete {
                return Err(invalid("unreachable statement"));
            }
            match list(statement)? {
                [tag, name, index, value] if tag == "store" => {
                    let name = identifier(name)?;
                    let (element, _) = bindings.arrays.get(name)
                        .ok_or_else(|| invalid("unknown local array"))?;
                    let (index, width) = self.expression(index, bindings)?;
                    let (value, kind) = self.expression(value, bindings)?;
                    if !writable.contains(name) || width != "usize" || *element != kind {
                        return Err(invalid("invalid array store"));
                    }
                    compiled.push(json!(["store", name, index, value]));
                }
                [tag, name, value] if tag == "assign" => {
                    let name = identifier(name)?;
                    let (term, kind) = self.expression(value, bindings)?;
                    if !writable.contains(name) || bindings.scalars.get(name) != Some(&kind) {
                        return Err(invalid("expected an exact writable scalar binding"));
                    }
                    compiled.push(json!(["assign", name, term]));
                }
                [tag, name, value] if tag == "let" || tag == "let_mut" => {
                    let name = identifier(name)?;
                    if bindings.scalars.contains_key(name) || bindings.arrays.contains_key(name) {
                        return Err(invalid(format!("binding {name:?} already exists")));
                    }
                    if let Some([array, entries]) = value.as_array().map(Vec::as_slice) {
                        if array == "array" {
                            let entries = list(entries)?;
                            if !(1..=256).contains(&entries.len()) { return Err(invalid("invalid array extent")); }
                            let mut kind = None;
                            let mut values = Vec::new();
                            for item in entries {
                                let (term, ty) = self.expression(item, bindings)?;
                                if kind.as_ref().is_some_and(|old| old != &ty) {
                                    return Err(invalid("inconsistent array element type"));
                                }
                                kind = Some(ty);
                                values.push(term);
                            }
                            let kind = kind.ok_or_else(|| invalid("empty array"))?;
                            if tag == "let_mut" { writable.insert(name.to_owned()); }
                            bindings.arrays.insert(name.to_owned(), (kind.clone(), values.len()));
                            compiled.push(json!(["array", name, kind, values]));
                            continue;
                        }
                    }
                    let (term, kind) = self.expression(value, bindings)?;
                    if tag == "let_mut" { writable.insert(name.to_owned()); }
                    bindings.scalars.insert(name.to_owned(), kind);
                    compiled.push(json!(["let", name, term]));
                }
                [tag, condition, yes, no] if tag == "if" => {
                    let (term, kind) = self.expression(condition, bindings)?;
                    if kind != "bool" {
                        return Err(invalid("if condition must have type bool"));
                    }
                    let yes = list(yes)?;
                    if yes.is_empty() {
                        return Err(invalid("expected a nonempty scalar then branch"));
                    }
                    let (then_body, then_complete) =
                        self.block(yes, &mut bindings.clone(), writable.clone(), result)?;
                    let (else_body, else_complete) =
                        self.block(list(no)?, &mut bindings.clone(), writable.clone(), result)?;
                    compiled.push(json!(["if", term, then_body, else_body]));
                    complete = then_complete && else_complete;
                }
                [tag, value] if tag == "return" => {
                    let (term, kind) = self.expression(value, bindings)?;
                    if kind != result {
                        return Err(invalid(format!(
                            "expected return type {result}, got {kind}"
                        )));
                    }
                    compiled.push(json!(["return", term]));
                    complete = true;
                }
                [tag, name]
                    if tag == "fail"
                        && matches!(
                            name.as_str(),
                            Some("ArithmeticOverflow" | "DivisionByZero" | "InvalidInput")
                        ) =>
                {
                    compiled.push(statement.clone());
                    complete = true;
                }
                _ => return Err(invalid(format!("invalid scalar statement {statement}"))),
            }
        }
        Ok((compiled, complete))
    }

    fn expression(
        &mut self,
        expression: &'a Value,
        bindings: &Bindings,
    ) -> Result<(Value, String)> {
        if expression.is_object() {
            let (callee, alias, pin) = if let Some(call) = expression.get("package_call") {
                let key = string(&call["required_interface_hash"])?;
                let declaration = &self.declarations[key];
                let identity = declaration["declaration_identity"].as_str()
                    .ok_or_else(|| invalid("package calls require resolved provider compatibility"))?;
                if declaration["required_contract_hash"] != call["required_contract_hash"]
                    || declaration["interface_hash"] != key {
                    return Err(invalid("wrong package proof declaration"));
                }
                (declaration, format!("interface_{identity}"), None)
            } else {
                let pin = (
                    string(&expression["callee_impl_hash"])?,
                    string(&expression["required_contract_hash"])?,
                );
                let callee = self.functions.get(pin.0).copied()
                    .ok_or_else(|| invalid(format!("missing scalar implementation {}", pin.0)))?;
                let alias = self.aliases.get(&pin)
                    .ok_or_else(|| invalid("unresolved exact scalar call"))?.clone();
                (callee, alias, Some(pin))
            };
            if callee["scalar_total"] == true {
                return Err(invalid("use a native package binding to call a total scalar function"));
            }
            if callee["scalar_overflow_option"] == true {
                return Err(invalid("checked scalar calls cannot consume an Option result"));
            }
            let (params, result) = signature(&callee["typed_signature"])?;
            let arguments = list(&expression["arguments"])?;
            if arguments.len() != params.len() {
                return Err(invalid(format!(
                    "argument count mismatch in call to {alias:?}"
                )));
            }
            let mut lowered = Vec::new();
            for ((_, expected), argument) in params.into_iter().zip(arguments) {
                let (term, actual) = self.expression(argument, bindings)?;
                if actual != expected {
                    return Err(invalid(format!(
                        "expected argument type {expected}, got {actual}"
                    )));
                }
                lowered.push(term);
            }
            let hash = match pin {
                Some(pin) => self.function(pin)?,
                None => string(&callee["declaration_identity"])?.to_owned(),
            };
            return Ok((json!(["call", alias, lowered, hash]), result.into()));
        }
        match list(expression)? {
            [tag, target, mode, line, column, value] if tag == "integer_conversion" => {
                let target = string(target)?;
                let mode = string(mode)?;
                if integer_type(target).is_none()
                    || !matches!(mode, "proof" | "runtime" | "disable")
                    || line.as_u64().unwrap_or(0) == 0
                    || column.as_u64().unwrap_or(0) == 0
                {
                    return Err(invalid("invalid integer conversion"));
                }
                let (term, source) = self.expression(value, bindings)?;
                if integer_type(&source).is_none() {
                    return Err(invalid("integer conversion requires an integer value"));
                }
                if source == target && mode == "proof" {
                    Ok((term, source))
                } else {
                    Ok((
                        json!(["integer_conversion", target, mode, line, column, term]),
                        target.into(),
                    ))
                }
            }
            [tag, name] if tag == "len" => {
                let (_, length) = bindings.arrays.get(identifier(name)?)
                    .ok_or_else(|| invalid("unknown length target"))?;
                Ok((json!(["usize", length]), "usize".into()))
            }
            [tag, name, index] if tag == "index" => {
                let (ty, _) = bindings.arrays.get(identifier(name)?)
                    .ok_or_else(|| invalid("unknown array read target"))?;
                let (index, width) = self.expression(index, bindings)?;
                if width != "usize" { return Err(invalid("array index requires USize")); }
                Ok((json!(["index", name, index]), ty.clone()))
            }
            [tag, value] if tag == "bool" && value.is_boolean() => {
                Ok((expression.clone(), "bool".into()))
            }
            [tag, name] if tag == "var" => {
                let name = identifier(name)?;
                let kind = bindings.scalars
                    .get(name)
                    .ok_or_else(|| invalid(format!("unknown variable {name:?}")))?;
                Ok((expression.clone(), kind.clone()))
            }
            [tag, operator, left, right] if tag == "bin" => {
                let operator = string(operator)?;
                let (left, lhs) = self.expression(left, bindings)?;
                let (right, rhs) = self.expression(right, bindings)?;
                let kind = match operator {
                    "&&" | "||" if lhs == "bool" && rhs == "bool" => "bool".into(),
                    "+" | "-" | "*" | "/" => {
                        if lhs != rhs || integer_type(&lhs).is_none() {
                            return Err(invalid(
                                "arithmetic operands must have the same integer type",
                            ));
                        }
                        lhs
                    }
                    "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                        if lhs != rhs
                            || (!matches!(operator, "==" | "!=") && integer_type(&lhs).is_none())
                        {
                            return Err(invalid("incompatible comparison operands"));
                        }
                        "bool".into()
                    }
                    _ => return Err(invalid(format!("invalid scalar operator {operator:?}"))),
                };
                Ok((json!(["bin", operator, left, right]), kind))
            }
            [tag, value] => {
                let kind = string(tag)?;
                let (low, high) = integer_type(kind)
                    .ok_or_else(|| invalid(format!("invalid scalar expression {expression}")))?;
                let number = value
                    .as_i64()
                    .map(i128::from)
                    .or_else(|| value.as_u64().map(i128::from));
                if !number.is_some_and(|number| (low..=high).contains(&number)) {
                    return Err(invalid(format!("integer literal outside {kind} range")));
                }
                Ok((expression.clone(), kind.into()))
            }
            _ => Err(invalid(format!("invalid scalar expression {expression}"))),
        }
    }
}
