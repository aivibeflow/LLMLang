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

/// Recognize the ordinary, guarded stride-to-reader sequence.
pub(super) fn check_ordinary_prefix(prefix: &[Statement], signed_id: u32) -> bool {
    use ScalarType::{I32, Usize};
    let [
        Statement::Let { id: ordinal, ty: BodyType::Scalar(Usize), initializer: Expression::Binding { .. } },
        ordinal_guard,
        Statement::Let { id: narrowed, ty: BodyType::Scalar(I32), initializer: ordinal_cast },
        Statement::Let { id: stride, ty: BodyType::Scalar(I32), initializer: stride_call },
        stride_guard,
        Statement::Let { ty: BodyType::Scalar(Usize), initializer: stride_cast, .. },
        Statement::Let { id: signed, ty: BodyType::Scalar(I32), initializer: read },
        read_guard,
    ] = prefix else { return false; };
    let Expression::DirectCall {
        reference: stride_reference, signature: DirectCallSignature::Scalar(stride_signature),
        arguments: stride_arguments,
    } = stride_call else { return false; };
    let Expression::DirectCall {
        reference: reader_reference,
        signature: DirectCallSignature::Borrowed { parameters, argument_roles, result },
        arguments,
    } = read else { return false; };
    let [input, offset] = arguments.as_slice() else { return false; };
    let [input_type, offset_type] = parameters.as_slice() else { return false; };
    let [stride_argument] = stride_arguments.as_slice() else { return false; };
    *signed == signed_id
        && rejecting_comparison(ordinal_guard, Comparison::Greater, *ordinal, Usize, "2147483647")
        && proof_conversion(ordinal_cast, Usize, I32, *ordinal)
        && stride_reference.impl_hash == ACTIVE_BOOTSTRAP_STRIDE
        && stride_reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
        && stride_signature.parameters == [I32] && stride_signature.result == I32
        && binding_is(stride_argument, *narrowed)
        && rejecting_comparison(stride_guard, Comparison::Less, *stride, I32, "0")
        && proof_conversion(stride_cast, I32, Usize, *stride)
        && reader_reference.impl_hash == ACTIVE_BOOTSTRAP_SIGNED_READ
        && reader_reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
        && direct_call::shared_bytes(input_type) && *offset_type == BodyType::Scalar(I32)
        && argument_roles.as_slice() == [ArgumentRole::Shared, ArgumentRole::Value]
        && *result == BodyType::Scalar(I32)
        && matches!(input, Expression::Binding { .. })
        && binding_is(offset, *stride)
        && rejecting_comparison(read_guard, Comparison::Less, *signed, I32, "0")
}

fn binding_is(value: &Expression, expected: u32) -> bool {
    matches!(value, Expression::Binding { id } if *id == expected)
}

fn proof_conversion(value: &Expression, from: ScalarType, to: ScalarType, expected: u32) -> bool {
    matches!(value, Expression::IntegerConversion {
        source, target, mode: ConversionMode::Proof, operand,
    } if *source == from && *target == to && binding_is(operand, expected))
}

fn rejecting_comparison(
    statement: &Statement, expected: Comparison, binding: u32, ty: ScalarType, literal: &str,
) -> bool {
    matches!(statement, Statement::If {
        condition: Expression::Compare { operator, left, right },
        then_branch, else_branch,
    } if *operator == expected && binding_is(left, binding)
        && matches!(right.as_ref(), Expression::Integer { ty: actual, value } if *actual == ty && value == literal)
        && stride_outcome::false_return(then_branch) && else_branch.is_empty())
}
