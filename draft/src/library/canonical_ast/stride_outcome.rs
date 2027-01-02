//! Check the guarded widening of the renderer validator's stride result.
use super::{
    BodyType, Comparison, ConversionMode, DirectCallSignature, Expression, MatchArm, Pattern,
    ScalarType, Statement, portable_frame_stride,
    empty_length_contract,
};

/// Match the pinned checked stride applied to a proof-narrowed USize binding.
pub(super) fn comparison_call(value: &Expression) -> bool {
    let Expression::DirectCall {
        reference, signature: DirectCallSignature::Checked { checked_scalar }, arguments,
    } = value else { return false; };
    reference.impl_hash == portable_frame_stride()
        && reference.required_contract_hash == empty_length_contract()
        && checked_scalar.parameters == [ScalarType::I32]
        && checked_scalar.result == ScalarType::I32
        && matches!(arguments.as_slice(), [Expression::IntegerConversion {
            source: ScalarType::Usize, target: ScalarType::I32, mode: ConversionMode::Proof, operand,
        }] if matches!(operand.as_ref(), Expression::Binding { .. }))
}

pub(super) fn false_return(statements: &[Statement]) -> bool {
    matches!(statements, [Statement::Return { value: Expression::Bool { value: false } }])
}

pub(super) fn has_size_join(arms: &[MatchArm]) -> bool {
    arms.iter().any(|arm| {
        matches!(super::branch_temporary(&arm.statements), Some((_, BodyType::Scalar(ScalarType::Usize))))
    })
}

/// Require both rejecting continuations and the widening of the same payload.
pub(super) fn comparison_arms(arms: &[MatchArm]) -> bool {
    let [MatchArm { pattern: Pattern::Ok { payload: ok }, statements: success },
        MatchArm { pattern: Pattern::Err { payload: err }, statements: failure }] = arms
    else { return false; };
    let Pattern::Binding { id: payload } = ok.as_ref() else { return false; };
    let [Statement::If {
        condition: Expression::Compare { operator: Comparison::Less, left, right },
        then_branch, else_branch,
    }, Statement::TempLet {
        ty: BodyType::Scalar(ScalarType::Usize),
        initializer: Expression::IntegerConversion {
            source: ScalarType::I32, target: ScalarType::Usize, mode: ConversionMode::Proof, operand,
        }, ..
    }] = success.as_slice()
    else { return false; };
    let is_payload = |expr: &Expression| matches!(expr, Expression::Binding { id } if id == payload);
    **err == Pattern::Wildcard && false_return(failure) && false_return(then_branch)
        && else_branch.is_empty() && is_payload(left) && is_payload(operand)
        && matches!(right.as_ref(), Expression::Integer { ty: ScalarType::I32, value } if value == "0")
}
