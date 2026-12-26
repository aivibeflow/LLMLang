//! Independently replay Boogie witnesses in the scalar semantic graph.

use super::scalar_backend::integer_type;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const MAX_STACK_DEPTH: usize = 256;
const MAX_STEPS: usize = 1_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    Boolean(bool),
    Integer(i128),
}

impl Scalar {
    fn parse(value: &Value, kind: &str) -> Option<Self> {
        if kind == "bool" {
            value.as_bool().map(Self::Boolean)
        } else {
            let number = value
                .as_i64()
                .map(i128::from)
                .or_else(|| value.as_u64().map(i128::from))?;
            Self::fits(number, kind).then_some(Self::Integer(number))
        }
    }

    fn fits(number: i128, kind: &str) -> bool {
        integer_type(kind).is_some_and(|(low, high)| (low..=high).contains(&number))
    }

    fn as_json(self) -> Value {
        match self {
            Self::Boolean(value) => json!(value),
            Self::Integer(value) if value < 0 => json!(value as i64),
            Self::Integer(value) => json!(value as u64),
        }
    }
}

pub(super) enum ReplayError {
    Diagnostic(String),
    Bounds { function: String, array: String, index: u64, length: usize },
    Narrowing {
        function: String,
        line: u64,
        column: u64,
        value: Value,
    },
    Semantic(String),
    PublicCall(Vec<(Value, String)>),
}

impl ReplayError {
    pub(super) fn diagnostic(&self) -> String {
        match self {
            Self::Diagnostic(diagnostic) | Self::Semantic(diagnostic) => diagnostic.clone(),
            Self::PublicCall(_) => "stopped at public call".into(),
            Self::Bounds { array, index, length, .. } =>
                format!("array {array} index {index} outside length {length}"),
            Self::Narrowing {
                value,
                line,
                column,
                ..
            } => format!(
                "integer conversion value {value} is outside the target range at {line}:{column}"
            ),
        }
    }
}

fn invalid(message: impl Into<String>) -> ReplayError {
    ReplayError::Diagnostic(message.into())
}

fn list(value: &Value) -> Result<&[Value], ReplayError> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("invalid SPG list"))
}

fn name(value: &Value) -> Result<&str, ReplayError> {
    value.as_str().ok_or_else(|| invalid("invalid scalar name"))
}

type Typed<'a> = (Scalar, &'a str);
#[derive(Clone, Default)]
struct Locals<'a> {
    scalars: BTreeMap<&'a str, Typed<'a>>,
    arrays: BTreeMap<&'a str, Vec<Typed<'a>>>,
}

struct Interpreter<'a, F> {
    functions: &'a Map<String, Value>,
    observe: F,
    stop: Option<(&'a str, &'a str)>,
    steps: usize,
}

impl<'a, F> Interpreter<'a, F>
where
    F: FnMut(&str, &str, &[Value]) -> Result<(), ReplayError>,
{
    fn tick(&mut self, depth: usize) -> Result<(), ReplayError> {
        self.steps += 1;
        if depth > MAX_STACK_DEPTH || self.steps > MAX_STEPS {
            return Err(invalid("scalar replay exceeded its execution limit"));
        }
        Ok(())
    }

    fn binary(
        &self,
        operator: &str,
        left: Typed<'a>,
        right: Typed<'a>,
    ) -> Result<Typed<'a>, ReplayError> {
        let ((left, kind), (right, right_kind)) = (left, right);
        if kind != right_kind {
            return Err(invalid("inconsistent operand types"));
        }
        if operator == "==" || operator == "!=" {
            return Ok((
                Scalar::Boolean((left == right) == (operator == "==")),
                "bool",
            ));
        }
        let (Scalar::Integer(left), Scalar::Integer(right)) = (left, right) else {
            return Err(invalid(format!(
                "invalid operands for SPG operator {operator:?}"
            )));
        };
        let compared = match operator {
            "<" => Some(left < right),
            "<=" => Some(left <= right),
            ">" => Some(left > right),
            ">=" => Some(left >= right),
            _ => None,
        };
        if let Some(result) = compared {
            return Ok((Scalar::Boolean(result), "bool"));
        }
        let result = match operator {
            "/" if right == 0 => return Err(ReplayError::Semantic("DivisionByZero".into())),
            "/" => left.checked_div(right),
            "+" => left.checked_add(right),
            "-" => left.checked_sub(right),
            "*" => left.checked_mul(right),
            _ => {
                return Err(invalid(format!(
                    "unsupported SPG binary operator {operator:?}"
                )))
            }
        }
        .filter(|number| Scalar::fits(*number, kind))
        .ok_or_else(|| ReplayError::Semantic("ArithmeticOverflow".into()))?;
        Ok((Scalar::Integer(result), kind))
    }

    fn position(
        &mut self, array: &str, index: &'a Value, locals: &Locals<'a>, caller: &str, depth: usize,
    ) -> Result<usize, ReplayError> {
        let length = locals.arrays.get(array).ok_or_else(|| invalid("unknown array"))?.len();
        let (Scalar::Integer(index), "usize") = self.expression(index, locals, caller, depth + 1)?
            else { return Err(invalid("expected USize index")); };
        let index = u64::try_from(index).map_err(|_| invalid("invalid USize"))?;
        if index >= length as u64 {
            return Err(ReplayError::Bounds { function: caller.into(), array: array.into(), index, length });
        }
        Ok(index as usize)
    }

    fn expression(
        &mut self,
        expression: &'a Value,
        locals: &Locals<'a>,
        caller: &str,
        depth: usize,
    ) -> Result<Typed<'a>, ReplayError> {
        self.tick(depth)?;
        if expression.get("package_call").is_some() {
            return Err(invalid(
                "package calls require resolved provider compatibility",
            ));
        }
        match list(expression)? {
            [tag, array, index] if tag == "index" => {
                let array = name(array)?;
                let position = self.position(array, index, locals, caller, depth)?;
                Ok(locals.arrays[array][position])
            }
            [tag, value] if tag == "var" => {
                let variable = name(value)?;
                locals.scalars
                    .get(variable)
                    .copied()
                    .ok_or_else(|| invalid(format!("unknown SPG variable {variable:?}")))
            }
            [kind, value] => {
                let kind = name(kind)?;
                let scalar = Scalar::parse(value, kind)
                    .ok_or_else(|| invalid(format!("invalid SPG literal of type {kind:?}")))?;
                Ok((scalar, kind))
            }
            [tag, symbol, left, right] if tag == "bin" => {
                let left = self.expression(left, locals, caller, depth + 1)?;
                if symbol == "&&" || symbol == "||" {
                    let (Scalar::Boolean(value), "bool") = left else {
                        return Err(invalid("expected Bool guard"));
                    };
                    if value == (symbol == "||") { return Ok(left); }
                    let result = self.expression(right, locals, caller, depth + 1)?;
                    if !matches!(result, (Scalar::Boolean(_), "bool")) {
                        return Err(invalid("expected Bool operand"));
                    }
                    return Ok(result);
                }
                let right = self.expression(right, locals, caller, depth + 1)?;
                self.binary(name(symbol)?, left, right)
            }
            [tag, target, mode, line, column, operand] if tag == "integer_conversion" => {
                let (operand, source) = self.expression(operand, locals, caller, depth + 1)?;
                let Scalar::Integer(value) = operand else {
                    return Err(invalid("expected fixed-width integers at conversion"));
                };
                let target = name(target)?;
                let Some((low, high)) = integer_type(target) else {
                    return Err(invalid("expected fixed-width integers at conversion"));
                };
                if !Scalar::fits(value, source) {
                    return Err(invalid("expected fixed-width integers at conversion"));
                }
                let converted = if (low..=high).contains(&value) {
                    value
                } else {
                    match name(mode)? {
                        "proof" => {
                            return Err(ReplayError::Narrowing {
                                function: caller.into(),
                                line: line
                                    .as_u64()
                                    .ok_or_else(|| invalid("invalid narrowing line"))?,
                                column: column
                                    .as_u64()
                                    .ok_or_else(|| invalid("invalid narrowing column"))?,
                                value: operand.as_json(),
                            })
                        }
                        "runtime" => {
                            return Err(ReplayError::Semantic("ArithmeticOverflow".into()))
                        }
                        "disable" => (value - low).rem_euclid(high - low + 1) + low,
                        _ => return Err(invalid("invalid conversion mode")),
                    }
                };
                Ok((Scalar::Integer(converted), target))
            }
            [tag, callee, arguments, pin] if tag == "call" => {
                let callee = name(callee)?;
                if let Some((expected, identity)) = self.stop {
                    // Stop before the first provider. Do not fabricate a result,
                    // execute another dependency or accept a different pin.
                    if callee != expected || pin != identity || self.functions.contains_key(callee) {
                        return Err(invalid("unexpected call before public precondition"));
                    }
                    let mut inputs = Vec::new();
                    for arg in list(arguments)? {
                        let [tag, binding] = list(arg)? else { return Err(invalid("expected forwarded slot")); };
                        if tag != "var" { return Err(invalid("expected forwarded slot")); }
                        let (value, ty) = locals.scalars.get(name(binding)?).ok_or_else(|| invalid("missing forwarded slot"))?;
                        inputs.push((value.as_json(), ty.to_string()));
                    }
                    return Err(ReplayError::PublicCall(inputs));
                }
                let function = self
                    .functions
                    .get(callee)
                    .filter(|function| function["impl_hash"] == *pin)
                    .ok_or_else(|| {
                        invalid(format!(
                            "stale or unresolved SPG call binding for {callee:?}"
                        ))
                    })?;
                let mut values = Vec::new();
                for argument in list(arguments)? {
                    values.push(self.expression(argument, locals, caller, depth + 1)?.0);
                }
                let observed = values
                    .iter()
                    .map(|value| value.as_json())
                    .collect::<Vec<_>>();
                (self.observe)(caller, callee, &observed)?;
                self.invoke(function, callee, &values, depth + 1)
            }
            _ => Err(invalid(format!("unsupported SPG expression {expression}"))),
        }
    }

    fn block(
        &mut self,
        statements: &'a Value,
        locals: &mut Locals<'a>,
        caller: &str,
        depth: usize,
    ) -> Result<Option<Typed<'a>>, ReplayError> {
        self.tick(depth)?;
        for statement in list(statements)? {
            self.tick(depth)?;
            match list(statement)? {
                [tag, array, ty, entries] if tag == "array" => {
                    let mut values = Vec::new();
                    for entry in list(entries)? {
                        let value = self.expression(entry, locals, caller, depth + 1)?;
                        if value.1 != name(ty)? { return Err(invalid("unexpected element type")); }
                        values.push(value);
                    }
                    locals.arrays.insert(name(array)?, values);
                }
                [tag, array, index, expression] if tag == "store" => {
                    let array = name(array)?;
                    let position = self.position(array, index, locals, caller, depth)?;
                    let value = self.expression(expression, locals, caller, depth + 1)?;
                    let target = locals.arrays.get_mut(array).ok_or_else(|| invalid("unknown array"))?;
                    if target[position].1 != value.1 { return Err(invalid("array store type mismatch")); }
                    target[position] = value;
                }
                [tag, binding, expression] if tag == "let" => {
                    let binding = name(binding)?;
                    if locals.scalars.contains_key(binding) {
                        return Err(invalid(format!("duplicate SPG variable {binding:?}")));
                    }
                    locals.scalars.insert(
                        binding,
                        self.expression(expression, locals, caller, depth + 1)?,
                    );
                }
                [tag, binding, expression] if tag == "assign" => {
                    let value = self.expression(expression, locals, caller, depth + 1)?;
                    let slot = locals.scalars.get_mut(name(binding)?)
                        .ok_or_else(|| invalid("missing assignment target"))?;
                    if slot.1 != value.1 { return Err(invalid("assignment type mismatch")); }
                    *slot = value;
                }
                [tag, expression] if tag == "return" => {
                    return self
                        .expression(expression, locals, caller, depth + 1)
                        .map(Some);
                }
                [tag, error] if tag == "fail" => {
                    return Err(ReplayError::Semantic(name(error)?.into()));
                }
                [tag, condition, then, otherwise] if tag == "if" => {
                    let (Scalar::Boolean(condition), _) =
                        self.expression(condition, locals, caller, depth + 1)?
                    else {
                        return Err(invalid("SPG branch condition must be bool"));
                    };
                    let branch = if condition { then } else { otherwise };
                    let mut scope = locals.clone();
                    if let Some(outcome) = self.block(branch, &mut scope, caller, depth + 1)? {
                        return Ok(Some(outcome));
                    }
                    // Only already-live bindings can cross the join.
                    for (key, value) in locals.scalars.iter_mut() { *value = scope.scalars[key]; }
                    for (key, array) in locals.arrays.iter_mut() { array.clone_from(&scope.arrays[key]); }
                }
                _ => return Err(invalid(format!("unsupported SPG statement {statement}"))),
            }
        }
        Ok(None)
    }

    fn invoke(
        &mut self,
        function: &'a Value,
        caller: &str,
        arguments: &[Scalar],
        depth: usize,
    ) -> Result<Typed<'a>, ReplayError> {
        let parameters = list(&function["params"])?;
        if parameters.len() != arguments.len() {
            return Err(invalid(format!(
                "expected {} arguments, got {}",
                parameters.len(),
                arguments.len()
            )));
        }
        let mut locals = Locals::default();
        for (parameter, &value) in parameters.iter().zip(arguments) {
            let [binding, kind] = list(parameter)? else {
                return Err(invalid("invalid SPG parameter"));
            };
            let (binding, kind) = (name(binding)?, name(kind)?);
            if Scalar::parse(&value.as_json(), kind).is_none() {
                return Err(invalid(format!("argument {binding:?} must be {kind}")));
            }
            locals.scalars.insert(binding, (value, kind));
        }
        let (value, kind) = self
            .block(&function["body"], &mut locals, caller, depth + 1)?
            .ok_or_else(|| invalid("SPG function did not return"))?;
        if kind != name(&function["result"])? || Scalar::parse(&value.as_json(), kind).is_none() {
            return Err(invalid(
                "SPG function did not return a value of the declared type",
            ));
        }
        Ok((value, kind))
    }
}

pub(super) fn evaluate(
    program: &Value,
    target: &str,
    arguments: &Map<String, Value>,
    observe: impl FnMut(&str, &str, &[Value]) -> Result<(), ReplayError>,
) -> Result<Value, ReplayError> {
    run(program, target, arguments, observe, None)
}

pub(super) fn first_public_call(
    program: &Value, target: &str, arguments: &Map<String, Value>,
    callee: &str, identity: &str,
) -> Result<Vec<(Value, String)>, String> {
    match run(program, target, arguments, |_, _, _| Ok(()), Some((callee, identity))) {
        Err(ReplayError::PublicCall(values)) => Ok(values),
        Err(error) => Err(error.diagnostic()),
        Ok(_) => Err("public call was not reached".into()),
    }
}

fn run(
    program: &Value, target: &str, arguments: &Map<String, Value>,
    observe: impl FnMut(&str, &str, &[Value]) -> Result<(), ReplayError>,
    stop: Option<(&str, &str)>,
) -> Result<Value, ReplayError> {
    if program["schema"] != "llmlang-spg/v1" {
        return Err(invalid("unsupported SPG schema"));
    }
    let functions = program["functions"]
        .as_object()
        .ok_or_else(|| invalid("invalid SPG functions"))?;
    let function = functions
        .get(target)
        .ok_or_else(|| invalid(format!("unknown SPG function {target:?}")))?;
    let mut interpreter = Interpreter {
        functions,
        observe,
        stop,
        steps: 0,
    };
    let mut values = Vec::new();
    for parameter in list(&function["params"])? {
        let [binding, kind] = list(parameter)? else {
            return Err(invalid("invalid SPG parameter"));
        };
        let (binding, kind) = (name(binding)?, name(kind)?);
        values.push(
            Scalar::parse(&arguments[binding], kind)
                .ok_or_else(|| invalid(format!("argument {binding:?} must be {kind}")))?,
        );
    }
    match interpreter.invoke(function, target, &values, 0) {
        Ok((value, _)) => Ok(json!({"value": value.as_json(), "error": null})),
        Err(ReplayError::Semantic(error)) => Ok(json!({"value": null, "error":error})),
        Err(error) => Err(error),
    }
}

#[test]
fn logical_witnesses_observe_only_evaluated_calls_in_order() {
    let call = |name: &str, value: bool| json!(["call", name, [["bool", value]], name]);
    let identity = |name: &str| json!({
        "impl_hash": name, "params": [["x", "bool"]], "result": "bool",
        "body": [["return", ["var", "x"]]],
    });
    for (a, b, expected) in [
        (false, false, vec!["a", "c"]),
        (true, false, vec!["a", "b", "c"]),
        (true, true, vec!["a", "b"]),
    ] {
        let program = json!({"schema": "llmlang-spg/v1", "functions": {
            "a": identity("a"), "b": identity("b"), "c": identity("c"),
            "root": {"params": [], "result": "bool", "body": [["return",
                ["bin", "||", ["bin", "&&", call("a", a), call("b", b)], call("c", false)]]]},
        }});
        let mut observed = Vec::new();
        let result = evaluate(&program, "root", &Map::new(), |_, callee, _| {
            observed.push(callee.to_owned());
            Ok(())
        }).unwrap_or_else(|error| panic!("{}", error.diagnostic()));
        assert_eq!(observed, expected);
        assert_eq!(result, json!({"error": null, "value": a && b}));
    }
}
