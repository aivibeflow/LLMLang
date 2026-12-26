//! Exact body and ordered call sites of the Stage 2 validator.
//!
//! This checks identity and typed call correspondence. Resolution of these
//! references, the provider evidence, and native admission are separate.
pub mod dispatch;
pub mod memory;
pub mod numeric;
pub mod layout_facts;
pub mod layout_totality;
pub mod path_facts;
pub mod reader_facts;
pub mod scalar_facts;
pub mod state;
pub mod vir_prefix;

use super::{
    ArgumentRole, AstEnvelope, BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode,
    DirectCall, DirectCallSignature, Expression, ScalarBody, ScalarCallSignature, ScalarType,
    Statement, ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
    ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE, AST_ENCODING_VERSION,
    BOOTSTRAP_LENGTH_CONTRACT,
};
use crate::{invalid, semantic_identity::body_hash, Result};
use serde_json::Value;

pub const BODY_HASH: &str = "5fea4848435da4f3cf5837036cba40b307235c3ebc97f40a099eded75e6d8676";
pub const ORDINARY_BODY_HASH: &str =
    "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65";
pub const SIGNATURE: &str = "(input: ByteSlice, callee_arity: U8) -> Bool";

/// Verify the complete typed body and return its five references in source order.
///
/// The two capacity occurrences have the same reference and distinct ordered
/// operands. Preserve both for lowering even if obligation lookup deduplicates
/// the selected provider. The layout and reader preserve the shared input,
/// and the stride has a checked result consumed before the reader is called.
pub fn checked_calls(body: &ScalarBody) -> Result<[DirectCall; 5]> {
    let wire = serde_json::to_value(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: body.clone(),
    })?;
    if body_hash(&wire)? != BODY_HASH {
        return Err(invalid("frame validator requires its exact canonical body"));
    }
    if count_direct_calls(&wire["body"]["statements"]) != 5 {
        return Err(invalid(
            "frame validator requires its five ordered direct calls",
        ));
    }

    let [Statement::Let {
        id: length,
        initializer: Expression::SliceLen { operand },
        ..
    }, _, Statement::Let {
        id: size,
        initializer: narrowed,
        ..
    }, Statement::Block {
        statements: capacity_pair,
    }, ..] = body.statements.as_slice()
    else {
        return Err(invalid(
            "frame validator requires the length and eager capacity prefix",
        ));
    };
    let input = binding(0);
    if **operand != input || *narrowed != to_i32(*length) {
        return Err(invalid(
            "frame validator capacity must use the narrowed input length",
        ));
    }
    let [Statement::Match {
        scrutinee: minimum, ..
    }, _, Statement::Match {
        scrutinee: maximum, ..
    }, _, _] = capacity_pair.as_slice()
    else {
        return Err(invalid(
            "frame validator requires the lower and upper capacity checks in order",
        ));
    };

    let count_initializer = Expression::CheckedArithmetic {
        operator: CheckedArithmetic::Divide,
        left: Box::new(Expression::CheckedArithmetic {
            operator: CheckedArithmetic::Subtract,
            left: Box::new(binding(*length)),
            right: Box::new(integer(ScalarType::Usize, 4)),
        }),
        right: Box::new(integer(ScalarType::Usize, 5)),
    };
    let count = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            Statement::Let {
                id, initializer, ..
            } if *initializer == count_initializer => Some(*id),
            _ => None,
        })
        .ok_or_else(|| invalid("frame validator requires its exact record count"))?;
    let layout = body.statements.iter().find_map(|statement| match statement {
        Statement::If {
            condition: Expression::Compare {
                operator: Comparison::NotEqual, left, right,
            }, ..
        } if **right == integer(ScalarType::I32, 1) && matches!(left.as_ref(),
            Expression::DirectCall { reference, .. } if reference.impl_hash == ACTIVE_BOOTSTRAP_FRAME_LAYOUT)
            => Some(left.as_ref()),
        _ => None,
    }).ok_or_else(|| invalid("frame validator requires its checked layout decision before the loop"))?;
    let (index, loop_body) = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            Statement::While { measure, body, .. } => Some((measure.counter, body)),
            _ => None,
        })
        .ok_or_else(|| invalid("frame validator requires its record loop"))?;
    let [Statement::Match {
        scrutinee: stride, ..
    }, Statement::Let {
        id: offset,
        ty: BodyType::Scalar(ScalarType::Usize),
        ..
    }, Statement::Let {
        initializer: reader,
        ..
    }, ..] = loop_body.as_slice()
    else {
        return Err(invalid(
            "frame validator requires the checked stride before the signed byte read",
        ));
    };

    let borrowed = DirectCallSignature::Borrowed {
        parameters: vec![
            BodyType::Sequence {
                element: Box::new(BodyType::Scalar(ScalarType::U8)),
                role: BorrowRole::Shared,
            },
            BodyType::Scalar(ScalarType::I32),
        ],
        argument_roles: vec![ArgumentRole::Shared, ArgumentRole::Value],
        result: BodyType::Scalar(ScalarType::I32),
    };
    let capacity = checked_signature(2);
    Ok([
        check_call(
            minimum,
            ACTIVE_BOOTSTRAP_CAPACITY,
            &capacity,
            &[integer(ScalarType::I32, 9), binding(*size)],
        )?,
        check_call(
            maximum,
            ACTIVE_BOOTSTRAP_CAPACITY,
            &capacity,
            &[binding(*size), integer(ScalarType::I32, 1284)],
        )?,
        check_call(
            layout,
            ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
            &borrowed,
            &[input.clone(), to_i32(count)],
        )?,
        check_call(
            stride,
            ACTIVE_BOOTSTRAP_STRIDE,
            &checked_signature(1),
            &[to_i32(index)],
        )?,
        check_call(
            reader,
            ACTIVE_BOOTSTRAP_SIGNED_READ,
            &borrowed,
            &[input, to_i32(*offset)],
        )?,
    ])
}

fn count_direct_calls(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.iter().map(count_direct_calls).sum(),
        Value::Object(fields) => {
            usize::from(value["kind"] == "direct_call")
                + fields.values().map(count_direct_calls).sum::<usize>()
        }
        _ => 0,
    }
}

fn integer(ty: ScalarType, value: u64) -> Expression {
    Expression::Integer {
        ty,
        value: value.to_string(),
    }
}

fn binding(id: u32) -> Expression {
    Expression::Binding { id }
}

fn to_i32(id: u32) -> Expression {
    Expression::IntegerConversion {
        source: ScalarType::Usize,
        target: ScalarType::I32,
        mode: ConversionMode::Proof,
        operand: Box::new(binding(id)),
    }
}

fn checked_signature(arity: usize) -> DirectCallSignature {
    DirectCallSignature::Checked {
        checked_scalar: ScalarCallSignature {
            parameters: vec![ScalarType::I32; arity],
            result: ScalarType::I32,
        },
    }
}

fn check_call(
    value: &Expression,
    implementation: &str,
    expected_signature: &DirectCallSignature,
    expected_arguments: &[Expression],
) -> Result<DirectCall> {
    if let Expression::DirectCall {
        reference,
        signature,
        arguments,
    } = value
    {
        if reference.impl_hash == implementation
            && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
            && signature == expected_signature
            && arguments.as_slice() == expected_arguments
        {
            return Ok(reference.clone());
        }
    }
    Err(invalid(format!(
        "frame validator call does not match the exact requirement for {implementation}"
    )))
}
