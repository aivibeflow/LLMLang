//! Checked arithmetic form for a generic FixedInteger receiver and checked result.
use super::{BodyType, CheckedArithmetic, Expression, ScalarBody, ScalarCallableForm, ScalarCallableKind, Statement};
use crate::{invalid, Result};

/// The first operand is read through the shared FixedInteger receiver.
/// The second is a value. Both share the one scoped fixed-width integer
/// variable T, and overflow produces None at the callable boundary.
pub fn body(operator: CheckedArithmetic, left: u32, right: u32) -> Result<ScalarBody> {
    let integer = BodyType::TypeVar { name: "T".into() };
    let body = ScalarBody {
        callable_form: ScalarCallableForm::FixedIntegerOption,
        callable_kind: ScalarCallableKind::Synchronous,
        parameters: vec![integer.clone(), integer.clone()],
        result: integer,
        statements: vec![Statement::Return {
            value: Expression::CheckedArithmetic {
                operator,
                left: Box::new(Expression::Binding { id: left }),
                right: Box::new(Expression::Binding { id: right }),
            },
        }],
    };
    body.validate()?;
    Ok(body)
}

/// Admit only the comparison fragment's typed binary return shape.
pub(super) fn validate(body: &ScalarBody) -> Result<()> {
    let integer = BodyType::TypeVar { name: "T".into() };
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.parameters != [integer.clone(), integer.clone()] || body.result != integer
    {
        return Err(invalid("fixed-integer option comparison requires one synchronous integer type variable"));
    }
    let [Statement::Return { value: Expression::CheckedArithmetic { operator, left, right } }] =
        body.statements.as_slice() else {
        return Err(invalid("fixed-integer option comparison requires one checked binary return"));
    };
    if matches!(operator, CheckedArithmetic::Divide | CheckedArithmetic::Remainder)
        || ![left, right].iter().all(|operand| matches!(operand.as_ref(), Expression::Binding { id: 0 | 1 }))
    {
        return Err(invalid("fixed-integer option comparison requires direct parameter operands and add, subtract or multiply"));
    }
    Ok(())
}

/// Admit only named portable functions with an exact signature and a matching
/// operator, receiver, operand and overflow contract. The server must still
/// discharge every width for both the body and the public interface.
pub(crate) fn check_admission(manifest: &crate::Manifest, function: &crate::semantic_identity::SemanticFunction) -> Result<()> {
    if function.canonical_body["body"]["callable_form"] != "fixed_integer_option" {
        return Ok(());
    }
    let Some(named) = &function.named_text else {
        return Err(invalid("functions: fixed-integer option bodies require generic arithmetic admission"));
    };
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !function.arch.is_empty() || !function.os.is_empty() {
        return Err(invalid("functions: checked integer requires portable arithmetic"));
    }
    let header = named.scalar_signature.as_deref()
        .ok_or_else(|| invalid("missing checked integer declaration"))?;
    let signature = crate::resolve_function_signature(manifest, &function.function_signature_hash, header)?;
    let (expected, body) = crate::named_function_text::NamedFunctionText::from_checked_integer(
        &signature, &named.text, &function.provided_contract_hash)?;
    if &expected != named || body != function.canonical_body {
        return Err(invalid("functions: checked integer differs from named source"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body, AstEnvelope, AST_ENCODING_VERSION};
    use crate::semantic_identity::SemanticFunction;

    /// Bare comparison bodies without named source remain unavailable to FUNCTIONS.
    #[test]
    fn fixed_integer_comparison_round_trips_without_function_admission() {
        let envelope = AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body: body(CheckedArithmetic::Add, 0, 1).unwrap(),
        };
        let ast = serde_json::to_value(envelope).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        assert!(body(CheckedArithmetic::Add, 0, 2).is_err());
        assert!(body(CheckedArithmetic::Divide, 0, 1).is_err());
        let function = SemanticFunction::new(&"aa".repeat(32), ast, &"bb".repeat(32), "", "").unwrap();
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        for published in [false, true] {
            let error = crate::check_semantic_record(
                crate::WireProfile::Unified, &manifest, "functions", &function.impl_hash,
                &serde_json::to_value(&function).unwrap(), published,
            ).unwrap_err();
            assert!(error.to_string().contains("require generic arithmetic admission"), "{error}");
        }
    }
}
