//! Projection of already checked concrete sum exits to ordinary scalar VCs.
//! Each tag and payload is universally quantified. Inactive payloads are
//! never read. Neither tags nor payloads are source predicate variables.
use super::{validation, Package, Result};
use crate::{contract_frontend, scalar_backend, unified_source};
use llmlang_spg::canonical_ast::{Expression as E, MatchArm, Pattern as P, Statement as S};
use serde_json::{json, Value};
use std::collections::BTreeMap;

use llmlang_spg::named_function_text::nominal::{self, scalar};

pub(crate) fn signature(package: &Package, row: &Value) -> Result<Option<Value>> {
    if !unified_source::is_unified_row(package, row) || row["named_text"].is_null() {
        return Ok(None);
    }
    let sig = package.function_signature(row).map_err(validation)?.typed;
    Ok((super::observer::covers(row, &sig) || super::covers_sum_try(&sig) || row["canonical_body"]["body"]["kind"] == nominal::KIND).then_some(sig))
}

/// Check every provided, public or required contract before adding private
/// symbols to the solver's parameter list. ADR-037 has no sum selectors.
pub(crate) fn check_clauses(sig: &Value, rules: &[&Value]) -> Result<()> {
    if rules.is_empty() { return Ok(()); }
    if !(llmlang_spg::named_function_text::parametric_sum::observer(sig) || super::covers_sum_try(sig) || nominal::covers(sig)) || rules.iter().any(|rule|
        !matches!(rule["kind"].as_str(), Some("requires" | "ensures")))
    {
        return Err(validation("concrete sum contracts require scalar requires or ensures clauses"));
    }
    let params = sig["parameters"].as_array().ok_or_else(bad)?.iter()
        .filter_map(|p| scalar(&p["type"]).map(|ty| (p["name"].as_str().unwrap_or_default(), ty)))
        .collect::<Vec<_>>();
    let result = scalar(&sig["result"]);
    let raw = scalar_backend::clauses(rules, &params, result.unwrap_or("bool"))?;
    contract_frontend::compile_scoped(&raw, result.is_some()).map_err(|e| validation(format!(
        "expected an empty provided contract or predicates on visible scalar values: {}", e.message
    )))?;
    Ok(())
}

fn bad() -> crate::ServerError {
    validation("invalid concrete sum proof projection")
}

#[derive(Clone)]
enum Slot {
    Owner,
    Scalar(Value),
    Sum { tag: Value, success: Value, error: Option<Value> },
}
type Slots = BTreeMap<u32, Slot>;

fn slot<'a>(expr: &E, slots: &'a Slots) -> Result<&'a Slot> {
    let E::Binding { id } = expr else { return Err(bad()) };
    slots.get(id).ok_or_else(bad)
}

fn bind(slots: &mut Slots, pat: &P, value: &Value) -> Result<()> {
    match pat {
        P::Binding { id } if slots.insert(*id, Slot::Scalar(value.clone())).is_none() => Ok(()),
        P::Wildcard => Ok(()),
        _ => Err(bad()),
    }
}

fn arm(arm: &MatchArm, slots: &Slots, value: Option<&Value>) -> Result<Value> {
    let mut local = slots.clone();
    match (&arm.pattern, value) {
        (P::Some { payload } | P::Ok { payload } | P::Err { payload }, Some(v)) =>
            bind(&mut local, payload, v)?,
        (P::None, None) => (),
        _ => return Err(bad()),
    }
    statements(&arm.statements, local)
}

fn call(value: &E, slots: &Slots) -> Result<Value> {
    let (mut node, arguments) = match value {
        E::DirectCall { reference, arguments, .. } => (json!({
            "callee_impl_hash":reference.impl_hash, "required_contract_hash":reference.required_contract_hash,
        }), arguments),
        E::PackageCall { reference, arguments, .. } => (json!({"package_call":reference}), arguments),
        _ => return Err(bad()),
    };
    node["arguments"] = Value::Array(arguments.iter().map(|arg| match slot(arg, slots)? {
        Slot::Scalar(term) => Ok(term.clone()),
        _ => Err(bad()),
    }).collect::<Result<Vec<_>>>()?);
    Ok(node)
}

// Only scalar results are observable. For a sum result use its discriminant
// internally, including on early exits. Source clauses cannot read it.
fn returned(value: &E, slots: &Slots) -> Result<Value> {
    Ok(match value {
        E::DirectCall { .. } | E::PackageCall { .. } => call(value, slots)?,
        E::Binding { .. } => match slot(value, slots)? {
            Slot::Scalar(v) | Slot::Sum { tag: v, .. } => v.clone(),
            Slot::Owner => return Err(bad()),
        },
        E::Some { operand } | E::Ok { operand } => match operand.as_ref() {
            E::Try { operand } => {
                let Slot::Sum { tag, .. } = slot(operand, slots)? else { return Err(bad()) };
                tag.clone()
            }
            E::Binding { .. } => json!(["bool",true]),
            _ => return Err(bad()),
        },
        E::Err { .. } | E::None { .. } => json!(["bool",false]),
        _ => return Err(bad()),
    })
}

fn statements(items: &[S], mut slots: Slots) -> Result<Value> {
    let (tail, prefix) = items.split_last().ok_or_else(bad)?;
    let mut path = Vec::new();
    for stmt in prefix {
        let (operand, keep) = match stmt {
            S::Let { id, initializer: value @ (E::DirectCall { .. } | E::PackageCall { .. }), .. } => {
                let mut name = format!("leaf_{id}");
                while slots.values().any(|s| matches!(s, Slot::Scalar(v) if v[1] == name)) { name.push('_'); }
                path.push(json!(["let", name, call(value, &slots)?]));
                slots.insert(*id, Slot::Scalar(json!(["var", name])));
                continue;
            }
            S::Let { id, initializer: E::Binding { id: source }, .. } => {
                if !matches!(slots.remove(source), Some(Slot::Owner)) { return Err(bad()); }
                slots.insert(*id, Slot::Owner);
                continue;
            }
            S::Let { id, initializer: E::Try { operand }, .. } => (operand, Some(*id)),
            S::Discard { value: E::Try { operand } } => (operand, None),
            _ => return Err(bad()),
        };
        let Slot::Sum { tag, success, .. } = slot(operand, &slots)?.clone() else { return Err(bad()) };
        // Keep a linear prefix linear. The failure path returns the
        // residual tag immediately and success alone reaches the next test.
        path.push(json!(["if", ["bin", "==", tag, ["bool", false]],
                         [["return", ["bool", false]]], []]));
        if let Some(id) = keep {
            if slots.insert(id, Slot::Scalar(success)).is_some() { return Err(bad()); }
        }
    }
    let exit = match tail {
        S::Return { value } => json!(["return", returned(value, &slots)?]),
        S::Match { scrutinee, arms, temporary } => {
            let Slot::Sum { tag, success, error } = slot(scrutinee, &slots)? else { return Err(bad()) };
            let (guard, hit, miss) = match (temporary, arms.as_slice()) {
                (None, [hit, miss]) => (None, hit, miss),
                (Some(_), [first, hit, miss]) => (Some(first), hit, miss),
                _ => return Err(bad()),
            };
            let mut yes = arm(hit, &slots, Some(success))?;
            let no = arm(miss, &slots, error.as_ref())?;
            if let Some(first) = guard {
                // checked_row verified this condition is the success binder
                // and the false branch is exactly the two-arm suffix.
                let [S::If { then_branch, .. }] = first.statements.as_slice() else { return Err(bad()) };
                let (P::Some { payload } | P::Ok { payload }) = &first.pattern else { return Err(bad()) };
                let mut local = slots.clone();
                bind(&mut local, payload, success)?;
                yes = json!([["if", success, statements(then_branch, local)?, yes]]);
            }
            json!(["if", tag, yes, no])
        }
        _ => return Err(bad()),
    };
    path.push(exit);
    Ok(Value::Array(path))
}

pub(crate) fn project(package: &Package, row: &Value, sig: &Value) -> Result<(Value, Value)> {
    if super::observer::covers(row, sig) { return super::observer::project(package, row, sig); }
    if nominal::covers(sig) { return super::nominal::proof(package, row, sig); }
    super::checked_row(package, row)?.ok_or_else(bad)?;
    let body = unified_source::decode_row(package, row)?.body;
    let inputs = sig["parameters"].as_array().ok_or_else(bad)?;
    let mut params = Vec::new();
    let mut slots = Slots::new();
    let mut prefix = "sum_".to_string();
    while inputs.iter().any(|p| p["name"].as_str().is_some_and(|n| n.starts_with(&prefix))) {
        prefix.push('_');
    }
    for (id, input) in inputs.iter().enumerate() {
        let mut variable = |name: String, kind: &str| {
            params.push(json!([name, kind]));
            json!(["var", name])
        };
        let slot = if input["type"] == "ByteVec" {
            // Ownership is checked on positional IDs before proof projection.
            // No scalar operation can observe a vector in this fragment.
            Slot::Owner
        } else if let Some(kind) = scalar(&input["type"]) {
            Slot::Scalar(variable(input["name"].as_str().ok_or_else(bad)?.to_owned(), kind))
        } else {
            Slot::Sum {
                tag: variable(format!("{prefix}{id}_tag"), "bool"),
                success: variable(format!("{prefix}{id}_success"), "bool"),
                error: (input["type"] == "Result<Bool, I32>")
                    .then(|| variable(format!("{prefix}{id}_error"), "i32")),
            }
        };
        slots.insert(id as u32, slot);
    }
    Ok((json!({"params": params, "result": scalar(&sig["result"]).unwrap_or("bool")}),
        statements(&body.statements, slots)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replay(body: &Value, args: Value) -> Value {
        let program = json!({"schema":"llmlang-spg/v1", "functions":{"observe":{
            "params":[["a","bool"],["b","bool"]], "result":"bool", "body":body,
        }}});
        crate::scalar_replay::evaluate(&program, "observe", args.as_object().unwrap(),
            |_, _, _| unreachable!()).unwrap_or_else(|e| panic!("{}", e.diagnostic()))["value"].clone()
    }

    #[test]
    fn attempts_keep_each_early_exit_in_scalar_ir() {
        let slots = Slots::from([(0, Slot::Sum {
            tag: json!(["var","a"]), success: json!(["var","b"]), error: None,
        }), (1, Slot::Sum {
            tag: json!(["var","b"]), success: json!(["bool",false]), error: None,
        })]);
        let attempt = |id| E::Try { operand: Box::new(E::Binding { id }) };
        let projected = statements(&[
            S::Discard { value: attempt(0) },
            S::Return { value: E::Some { operand: Box::new(attempt(1)) } },
        ], slots).unwrap();
        for a in [false,true] {
            for b in [false,true] {
                assert_eq!(replay(&projected, json!({"a":a,"b":b})), a && b);
            }
        }
    }

    #[test]
    fn guard_false_reenters_the_plain_arm_with_its_own_payload() {
        let slots = Slots::from([(0, Slot::Sum {
            tag: json!(["var","a"]), success: json!(["var","b"]), error: None,
        }), (1, Slot::Scalar(json!(["bool",true])))]);
        let bound = |id| P::Some { payload: Box::new(P::Binding { id }) };
        let ret = |id| S::Return { value: E::Binding { id } };
        let rest = vec![
            MatchArm { pattern: bound(3), statements: vec![ret(3)] },
            MatchArm { pattern: P::None, statements: vec![ret(1)] },
        ];
        let temp = 1 << 31;
        let mut arms = vec![MatchArm { pattern: bound(2), statements: vec![S::If {
            condition: E::Binding { id: 2 }, then_branch: vec![ret(2)],
            else_branch: vec![S::Match {
                scrutinee: E::Binding { id: temp }, temporary: None, arms: rest.clone(),
            }],
        }] }];
        arms.extend(rest);
        let projected = statements(&[S::Match {
            scrutinee: E::Binding { id: 0 }, temporary: Some(temp), arms,
        }], slots).unwrap();
        for a in [false,true] {
            for b in [false,true] {
                assert_eq!(replay(&projected, json!({"a":a,"b":b})), !a || b);
            }
        }
    }
}
