//! Lower only the normal result of an admitted closed scalar computation.
//! The graph checker proves that calls are exact, no unclassified work
//! executes, and each async occurrence is polled inline. Preserve each
//! await in executable code, including its position before error propagation.
use super::{native, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{AstEnvelope, Expression, ScalarCallableKind, Statement},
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

pub(super) type Polls = BTreeMap<usize, llmlang_spg::canonical_ast::DirectCall>;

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
        let value = match statement {
            Statement::Let { initializer, .. } => initializer,
            Statement::Return { value } => value,
            _ => return Err(validation("unsupported computation control flow")),
        };
        if let Expression::Await { operand } = value {
            let Expression::DirectCall { reference, .. } = operand.as_ref() else {
                return Err(validation("expected a direct await"));
            };
            let callee = package.tables["functions"]
                .get(&reference.impl_hash)
                .ok_or_else(|| validation("missing async provider"))?;
            native::check_direct_target(callee)?;
            result_signature(package.function_signature(callee).map_err(validation)?)
                .map_err(validation)?;
            if callee["provided_contract_hash"] != reference.required_contract_hash {
                return Err(validation("stale await contract"));
            }
            polls.insert(index, reference.clone());
            *value = operand.as_ref().clone();
        }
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
    let envelope = super::unified_source::decode_row(package, row)?;
    Ok(envelope.body.statements.iter().any(|statement| {
        let value = match statement {
            Statement::Let { initializer, .. } => initializer,
            Statement::Return { value } => value,
            _ => return false,
        };
        let Expression::Await { operand } = value else {
            return false;
        };
        let Expression::DirectCall { reference, .. } = operand.as_ref() else {
            return false;
        };
        reference.impl_hash == implementation && reference.required_contract_hash == contract
    }))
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
