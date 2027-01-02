//! ADR-046 parametric projection. Model constructor bits and only those
//! scalar payloads already fixed by the abstract declaration.
use super::{validation, Package, Result};
use crate::{record_call, sum_call, unified_source};
use llmlang_spg::{
    canonical_ast::{BodyType, Expression as E, Pattern as P, Statement as S},
    named_function_text::{nominal::scalar, parametric_sum, sum_call as ast},
};
use serde_json::{json, Value};

pub(crate) fn covers(row: &Value, sig: &Value) -> bool {
    parametric_sum::observer(sig)
        && if sum_call::covers(row) {
            ast::observer_call(&row["canonical_body"])
        } else {
            parametric_sum::covers(sig)
        }
}

fn bad() -> crate::ServerError {
    validation("expected a parametric tag test or a declared scalar input")
}

#[derive(Clone)]
struct Input {
    term: Value,
    kind: String,
    payload: Option<(bool, Box<Input>)>,
}

type Slots = std::collections::BTreeMap<u32, Input>;

fn bind(inputs: &Slots, pat: &P, value: &Input, success: bool) -> Result<Slots> {
    let mut scope = inputs.clone();
    if let Some((side, input)) = &value.payload {
        if *side == success {
            let (P::Ok { payload } | P::Err { payload }) = pat else {
                return Err(bad());
            };
            match payload.as_ref() {
                P::Binding { id } if scope.insert(*id, *input.clone()).is_none() => (),
                P::Wildcard => (),
                _ => return Err(bad()),
            }
        }
    }
    Ok(scope)
}

fn exits(block: &[S], inputs: &Slots, result: &str) -> Result<Value> {
    let statement = match block {
        [S::Return {
            value: E::Binding { id },
        }] => {
            let value = inputs.get(id).ok_or_else(bad)?;
            if value.kind != result {
                return Err(bad());
            }
            json!(["return", value.term])
        }
        [S::Match {
            scrutinee: E::Binding { id },
            arms,
            temporary,
        }] => {
            let value = inputs.get(id).ok_or_else(bad)?;
            let (guard, yes, no) = match (temporary, arms.as_slice()) {
                (None, [yes, no]) => (None, yes, no),
                (Some(_), [first, yes, no]) => (Some(first), yes, no),
                _ => return Err(bad()),
            };
            match (&yes.pattern, &no.pattern) {
                (P::Some { .. }, P::None) if value.kind.starts_with("Option<") => (),
                (P::Ok { .. }, P::Err { .. }) if value.kind.starts_with("Result<") => (),
                _ => return Err(bad()),
            }
            let mut hit = exits(
                &yes.statements,
                &bind(inputs, &yes.pattern, value, true)?,
                result,
            )?;
            if let Some(first) = guard {
                // checked_row reproduced the complete false-guard suffix.
                let [S::If {
                    condition: E::Binding { id },
                    then_branch,
                    ..
                }] = first.statements.as_slice()
                else {
                    return Err(bad());
                };
                let P::Ok { payload } = &first.pattern else {
                    return Err(bad());
                };
                if !matches!(payload.as_ref(),P::Binding{id:bound} if bound == id) {
                    return Err(bad());
                }
                let scope = bind(inputs, &first.pattern, value, true)?;
                let bit = scope.get(id).filter(|v| v.kind == "Bool").ok_or_else(bad)?;
                hit = json!([["if", bit.term, exits(then_branch, &scope, result)?, hit]]);
            }
            json!([
                "if",
                value.term,
                hit,
                exits(
                    &no.statements,
                    &bind(inputs, &no.pattern, value, false)?,
                    result
                )?
            ])
        }
        _ => return Err(bad()),
    };
    Ok(json!([statement]))
}

// Equal concrete types do not identify the abstract side. Recover the
// provider's typed slots through the checked argument permutation.
fn referenced_payload(row: &Value, id: usize) -> Result<Option<(bool, String)>> {
    let body = &row["canonical_body"]["body"];
    let declared = if sum_call::covers(row) {
        let call = &body["call"];
        let pos = call["arguments"]
            .as_array()
            .ok_or_else(bad)?
            .iter()
            .position(|v| v.as_u64() == Some(id as u64))
            .ok_or_else(bad)?;
        &call["signature"]["parameters"][pos]
    } else {
        &body["parameters"][id]
    };
    declared_payload(&serde_json::from_value(declared.clone()).map_err(validation)?)
}

fn declared_payload(ty: &BodyType) -> Result<Option<(bool, String)>> {
    let BodyType::Result(ok, err) = ty else {
        return Ok(None);
    };
    let (success, fixed) = match (ok.as_ref(), err.as_ref()) {
        (fixed @ BodyType::Scalar(_), BodyType::TypeVar { .. }) => (true, fixed),
        (BodyType::TypeVar { .. }, fixed @ BodyType::Scalar(_)) => (false, fixed),
        (BodyType::TypeVar { .. }, BodyType::TypeVar { .. }) => return Ok(None),
        _ => return Err(bad()),
    };
    Ok(Some((success, fixed.unified_annotation().map_err(validation)?)))
}

pub(super) fn project(package: &Package, row: &Value, sig: &Value) -> Result<(Value, Value)> {
    let params = sig["parameters"].as_array().ok_or_else(bad)?;
    let mut prefix = "sum_tag_".to_string();
    while params
        .iter()
        .any(|p| p["name"].as_str().is_some_and(|n| n.starts_with(&prefix)))
    {
        prefix.push('_');
    }
    let mut expanded = vec![];
    let mut inputs = Slots::new();
    // A forwarder may fix a field of an otherwise unconstrained provider.
    // Its own proof signature must agree with the callers of that forwarder.
    let forwarding = if sum_call::covers(row) {
        record_call::checked(package, row)?;
        sig.get("type_parameters")
            .map(|_| ast::prototype(sig).map_err(validation))
            .transpose()?
    } else {
        None
    };
    for (id, p) in params.iter().enumerate() {
        let kind = p["type"].as_str().ok_or_else(bad)?.to_owned();
        let (name, ty) = if let Some(ty) = scalar(&p["type"]) {
            (p["name"].clone(), ty)
        } else {
            (json!(format!("{prefix}{id}")), "bool")
        };
        expanded.push(json!([name, ty]));
        let declared = match &forwarding {
            Some(header) => declared_payload(header.parameters.get(id).ok_or_else(bad)?)?,
            None => referenced_payload(row, id)?,
        };
        let payload = if let Some((success, fixed)) = declared {
            let private = format!("{prefix}payload_{id}");
            let ty = scalar(&Value::String(fixed.clone())).ok_or_else(bad)?;
            expanded.push(json!([private, ty]));
            Some((
                success,
                Box::new(Input {
                    kind: fixed,
                    term: json!(["var", private]),
                    payload: None,
                }),
            ))
        } else {
            None
        };
        inputs.insert(
            id as u32,
            Input {
                payload,
                kind,
                term: json!(["var", name]),
            },
        );
    }
    let body = if sum_call::covers(row) {
        let call = &row["canonical_body"]["body"]["call"];
        let imported = record_call::external(row)?;
        let mut args = vec![];
        for slot in call["arguments"].as_array().ok_or_else(bad)? {
            let id = slot.as_u64().ok_or_else(bad)? as usize;
            let input = inputs.get(&(id as u32)).ok_or_else(bad)?;
            if imported.is_none() || scalar(&params[id]["type"]).is_some() {
                args.push(input.term.clone());
                // An unconstrained provider receives only the tag, even if
                // this forwarding edge fixed one of its type arguments.
                if let Some((side, kind)) = referenced_payload(row, id)? {
                    let (_, fixed) = input.payload.as_ref()
                        .filter(|(success, slot)| *success == side && slot.kind == kind)
                        .ok_or_else(bad)?;
                    args.push(fixed.term.clone());
                }
            }
        }
        let node = if let Some(reference) = imported {
            // Public predicates cannot mention tags. A package call passes
            // only its declared scalar arguments to the abstract contract.
            json!({"package_call":reference,"arguments":args})
        } else {
            let r = &call["reference"];
            json!({"callee_impl_hash":r["impl_hash"],"required_contract_hash":r["required_contract_hash"],"arguments":args})
        };
        json!([["return", node]])
    } else {
        super::checked_row(package, row)?.ok_or_else(bad)?;
        exits(
            &unified_source::decode_row(package, row)?.body.statements,
            &inputs,
            sig["result"].as_str().ok_or_else(bad)?,
        )?
    };
    Ok((
        json!({"params":expanded,"result":scalar(&sig["result"]).ok_or_else(bad)?}),
        body,
    ))
}
