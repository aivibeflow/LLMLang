//! Lower only the normal result of an admitted closed scalar computation.
//! The graph checker proves that calls are exact, no unclassified work
//! executes, and each async occurrence is polled inline. Preserve each
//! await in executable code, including its position before error propagation.
use super::{native, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{AstEnvelope, BodyType, DirectCall, Expression, ScalarCallableKind, Statement},
    CallableKind, FunctionSignature,
};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn author(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
) -> Result<(Value, llmlang_spg::named_function_text::NamedFunctionText)> {
    let body = super::callable_source::project_callable_source(package, signature.clone(), source)?;
    let ast = serde_json::to_value(AstEnvelope {
        encoding_version: 1,
        body,
    })?;
    let text = llmlang_spg::named_function_text::NamedFunctionText::from_computation(
        source, signature, &ast,
    )
    .map_err(validation)?;
    Ok((ast, text))
}

pub(super) fn result_signature(
    mut signature: FunctionSignature,
) -> llmlang_spg::Result<FunctionSignature> {
    if signature.callable_kind() != CallableKind::Async {
        return Err(llmlang_spg::Error::Invalid(
            "expected an async scalar computation".into(),
        ));
    }
    signature
        .typed
        .as_object_mut()
        .unwrap()
        .remove("callable_kind");
    signature.into_scalar()
}

#[derive(Clone)]
pub(super) enum Activation {
    Immediate(DirectCall),
    Construct(DirectCall),
    Resume(u32),
}
pub(super) type Polls = BTreeMap<usize, Activation>;

pub(super) fn project(package: &Package, row: &Value, ast: &mut AstEnvelope) -> Result<Polls> {
    let mut polls = Polls::default();
    let signature = package.function_signature(row).map_err(validation)?;
    if ast.body.callable_kind != ScalarCallableKind::Async {
        if signature.callable_kind() != CallableKind::Synchronous {
            return Err(validation("callable kind mismatch"));
        }
        return Ok(polls);
    }
    result_signature(signature).map_err(validation)?;
    for (index, statement) in ast.body.statements.iter_mut().enumerate() {
        let activation = match statement {
            Statement::Let {
                ty: BodyType::Computation(_),
                initializer: Expression::DirectCall { reference, .. },
                ..
            } => Activation::Construct(reference.clone()),
            Statement::Let {
                initializer: value, ..
            }
            | Statement::Return { value } => {
                let Expression::Await { operand } = value else {
                    continue;
                };
                let action = match operand.as_ref() {
                    Expression::Binding { id } => Activation::Resume(*id),
                    Expression::DirectCall { reference, .. } => {
                        Activation::Immediate(reference.clone())
                    }
                    _ => return Err(validation("unsupported await target")),
                };
                *value = operand.as_ref().clone();
                action
            }
            _ => return Err(validation("unsupported computation control flow")),
        };
        if let Activation::Construct(reference) | Activation::Immediate(reference) = &activation {
            let callee = package.tables["functions"]
                .get(&reference.impl_hash)
                .ok_or_else(|| validation("missing async provider"))?;
            native::check_direct_target(callee)?;
            result_signature(package.function_signature(callee).map_err(validation)?)
                .map_err(validation)?;
            if callee["provided_contract_hash"] != reference.required_contract_hash {
                return Err(validation("stale await contract"));
            }
        }
        polls.insert(index, activation);
    }
    Ok(polls)
}

pub(super) fn awaits(
    package: &Package,
    row: &Value,
    implementation: &str,
    contract: &str,
) -> Result<bool> {
    if !super::unified_source::is_unified_row(package, row)
        || row["canonical_body"]["body"]["callable_kind"] != "async"
    {
        return Ok(false);
    }
    let mut envelope = super::unified_source::decode_row(package, row)?;
    Ok(project(package,row,&mut envelope)?.values().any(|a|matches!(a,Activation::Immediate(pin)|Activation::Construct(pin) if pin.impl_hash==implementation && pin.required_contract_hash==contract)))
}

// Snapshot eager arguments before any intervening checked operation. Only
// the unique resume imports the provider's result and error obligations.
pub(super) fn proof_steps(steps: Vec<Value>, polls: Polls, parameters: &[String]) -> Result<Value> {
    use serde_json::json;
    let mut result = Vec::new();
    let mut pending = BTreeMap::new();
    for (index, mut step) in steps.into_iter().enumerate() {
        match polls.get(&index) {
            Some(Activation::Construct(_)) => {
                let mut call = step[2].take();
                for (n, arg) in call["arguments"]
                    .as_array_mut()
                    .ok_or_else(|| validation("missing captures"))?
                    .iter_mut()
                    .enumerate()
                {
                    let mut name = format!("capture{index}arg{n}");
                    while parameters.contains(&name) {
                        name.push('x');
                    }
                    result.push(json!(["let", name, arg.take()]));
                    *arg = json!(["var", name]);
                }
                pending.insert(step[1].as_str().unwrap().to_owned(), call);
                continue;
            }
            Some(Activation::Resume(id)) => {
                let name = format!("v{id}");
                let slot = step.as_array_mut().unwrap().last_mut().unwrap();
                if *slot != json!(["var", name]) {
                    return Err(validation("wrong resume slot"));
                }
                *slot = pending
                    .remove(&name)
                    .ok_or_else(|| validation("unknown or consumed future"))?;
            }
            _ => (),
        }
        result.push(step);
    }
    if !pending.is_empty() {
        return Err(validation("pending unpolled computation"));
    }
    Ok(Value::Array(result))
}

#[test]
fn native_poll_sites_are_ordered_and_pinned() {
    use super::scalar_source::compile_with_polls;
    use llmlang_spg::canonical_ast::DirectCall;
    use quote::ToTokens;
    use serde_json::json;
    let pin = DirectCall {
        impl_hash: "a".repeat(64),
        required_contract_hash: "b".repeat(64),
    };
    let call = json!({"callee_impl_hash":pin.impl_hash, "required_contract_hash":pin.required_contract_hash,
                      "arguments":[["i64", 4]]});
    let body = json!([["let", "first", call], ["return", call]]);
    let pin = Activation::Immediate(pin);
    let polls = Polls::from([(0, pin.clone()), (1, pin.clone())]);
    let emitted = compile_with_polls(&body, polls.clone())
        .unwrap()
        .to_token_stream()
        .to_string();
    assert_eq!(emitted.matches(". await ?").count(), 2, "{emitted}");
    for field in ["callee_impl_hash", "required_contract_hash"] {
        let mut stale = body.clone();
        stale[1][1][field] = json!("c".repeat(64));
        assert!(compile_with_polls(&stale, polls.clone()).is_err());
    }
    assert!(compile_with_polls(&body, Polls::from([(2, pin)])).is_err());
}

#[test]
fn captures_precede_intervening_work_and_only_resume_calls_provider() {
    use super::scalar_source::compile_with_polls;
    use quote::ToTokens;
    use serde_json::json;
    let pin = DirectCall {
        impl_hash: "a".repeat(64),
        required_contract_hash: "b".repeat(64),
    };
    let arg = json!(["bin", "+", ["var", "capture0arg0"], ["i64", 1]]);
    let call = json!({"callee_impl_hash":pin.impl_hash, "required_contract_hash":pin.required_contract_hash,
        "arguments":[arg]});
    let steps = vec![
        json!(["let", "v1", call]),
        json!(["let", "v2", ["i64", 7]]),
        json!(["return", ["var", "v1"]]),
    ];
    let mut actions = Polls::from([(0, Activation::Construct(pin)), (2, Activation::Resume(1))]);
    let proof = proof_steps(steps.clone(), actions.clone(), &["capture0arg0".into()]).unwrap();
    assert_eq!(proof[0], json!(["let", "capture0arg0x", arg]));
    assert_eq!(proof[1], steps[1]);
    assert_eq!(proof[2][1]["callee_impl_hash"], call["callee_impl_hash"]);
    assert_eq!(proof[2][1]["arguments"], json!([["var", "capture0arg0x"]]));
    let body = Value::Array(steps.clone());
    let emitted = compile_with_polls(&body, actions.clone())
        .unwrap()
        .to_token_stream()
        .to_string();
    assert_eq!(emitted.matches(". await ?").count(), 1);
    assert!(emitted.find("let v2").unwrap() < emitted.find("v1 . await").unwrap());
    actions.insert(2, Activation::Resume(2));
    assert!(compile_with_polls(&body, actions.clone()).is_err());
    assert!(proof_steps(steps, actions, &[]).is_err());
}
