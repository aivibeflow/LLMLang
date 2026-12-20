//! Check the adjacent stride, read, and opcode narrowing in the validator.
use super::{
    direct_call, stride_outcome, ArgumentRole, BodyType, Comparison, ConversionMode, DirectCallSignature,
    Expression, ScalarType, Statement, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE,
    ARCHIVED_BOOTSTRAP_SIGNED_READ, BOOTSTRAP_LENGTH_CONTRACT,
};

pub(super) fn tracked_read(value: &Expression) -> bool {
    matches!(value, Expression::DirectCall {
        reference, signature: DirectCallSignature::Borrowed { result: BodyType::Scalar(ScalarType::I32), .. }, ..
    } if matches!(reference.impl_hash.as_str(),
        ACTIVE_BOOTSTRAP_SIGNED_READ | ARCHIVED_BOOTSTRAP_SIGNED_READ | ACTIVE_BOOTSTRAP_FRAME_LAYOUT))
}

/// Retain the reader's range fact only for the exact following opcode binding.
pub(super) fn check_prefix(prefix: &[Statement], signed_id: u32) -> bool {
    let [Statement::Match { scrutinee, arms, temporary: None },
        Statement::Let { id: offset, ty: BodyType::Scalar(ScalarType::Usize), initializer: Expression::Binding { id: joined } },
        Statement::Let { id: signed, ty: BodyType::Scalar(ScalarType::I32), initializer },
        Statement::If {
            condition: Expression::Compare { operator: Comparison::Less, left, right },
            then_branch, else_branch,
        }] = prefix
    else { return false; };
    let Expression::DirectCall {
        reference, signature: DirectCallSignature::Borrowed { parameters, argument_roles, result }, arguments,
    } = initializer
    else { return false; };
    let [input, cast] = arguments.as_slice() else { return false; };
    let [input_type, offset_type] = parameters.as_slice() else { return false; };
    *signed == signed_id
        && stride_outcome::comparison_call(scrutinee) && stride_outcome::comparison_arms(arms)
        && matches!(scrutinee, Expression::DirectCall { reference, .. } if reference.impl_hash == ACTIVE_BOOTSTRAP_STRIDE)
        && super::branch_temporary(&arms[0].statements) == Some((*joined, BodyType::Scalar(ScalarType::Usize)))
        && reference.impl_hash == ACTIVE_BOOTSTRAP_SIGNED_READ
        && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
        && direct_call::shared_bytes(input_type) && *offset_type == BodyType::Scalar(ScalarType::I32)
        && argument_roles.as_slice() == [ArgumentRole::Shared, ArgumentRole::Value]
        && *result == BodyType::Scalar(ScalarType::I32)
        && matches!(input, Expression::Binding { .. })
        && matches!(cast, Expression::IntegerConversion {
            source: ScalarType::Usize, target: ScalarType::I32, mode: ConversionMode::Proof, operand,
        } if matches!(operand.as_ref(), Expression::Binding { id } if id == offset))
        && matches!(left.as_ref(), Expression::Binding { id } if id == signed)
        && matches!(right.as_ref(), Expression::Integer { ty: ScalarType::I32, value } if value == "0")
        && stride_outcome::false_return(then_branch) && else_branch.is_empty()
}
