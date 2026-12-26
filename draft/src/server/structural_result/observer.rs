//! ADR-046 parametric projection. The only observation on a sum is its
//! outer constructor. Payloads never become proof variables.
use super::{validation, Package, Result};
use crate::{record_call, sum_call, unified_source};
use llmlang_spg::{
    canonical_ast::{Expression as E, Pattern as P, Statement as S},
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

struct Input {
    term: Value,
    kind: String,
}

// No payload pattern binding enters this environment. Only original
// declared scalar IDs may reach a return, including in nested matches.
fn exits(block: &[S], inputs: &[Input], result: &str) -> Result<Value> {
    let statement = match block {
        [S::Return {
            value: E::Binding { id },
        }] => {
            let value = inputs.get(*id as usize).ok_or_else(bad)?;
            if value.kind != result {
                return Err(bad());
            }
            json!(["return", value.term])
        }
        [S::Match {
            scrutinee: E::Binding { id },
            arms,
            temporary: None,
        }] => {
            let value = inputs.get(*id as usize).ok_or_else(bad)?;
            let [yes, no] = arms.as_slice() else {
                return Err(bad());
            };
            match (&yes.pattern, &no.pattern) {
                (P::Some { .. }, P::None) if value.kind.starts_with("Option<") => (),
                (P::Ok { .. }, P::Err { .. }) if value.kind.starts_with("Result<") => (),
                _ => return Err(bad()),
            }
            json!([
                "if",
                value.term,
                exits(&yes.statements, inputs, result)?,
                exits(&no.statements, inputs, result)?
            ])
        }
        _ => return Err(bad()),
    };
    Ok(json!([statement]))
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
    let mut inputs = vec![];
    for (id, p) in params.iter().enumerate() {
        let kind = p["type"].as_str().ok_or_else(bad)?.to_owned();
        let (name, ty) = if let Some(ty) = scalar(&p["type"]) {
            (p["name"].clone(), ty)
        } else {
            (json!(format!("{prefix}{id}")), "bool")
        };
        expanded.push(json!([name, ty]));
        inputs.push(Input {
            kind,
            term: json!(["var", name]),
        });
    }
    let body = if sum_call::covers(row) {
        // Reproject the exact selected application before reading its permutation.
        record_call::checked(package, row)?;
        let call = &row["canonical_body"]["body"]["call"];
        let imported = record_call::external(row)?;
        let mut args = vec![];
        for slot in call["arguments"].as_array().ok_or_else(bad)? {
            let id = slot.as_u64().ok_or_else(bad)? as usize;
            let input = inputs.get(id).ok_or_else(bad)?;
            if imported.is_none() || scalar(&params[id]["type"]).is_some() {
                args.push(input.term.clone());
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
