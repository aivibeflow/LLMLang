//! Typed structural projection of the ordinary validator's length and capacity checks.
//!
//! The enclosing caller owns subject identity. Structural projections and local
//! extent obligations convey no whole-body proof.

pub mod extent;
pub mod header;
pub mod header_bounds;

use super::super::{
    BodyType, BorrowRole, Comparison, ConversionMode, DirectCall, DirectCallSignature,
    Expression as E, ScalarBody, ScalarCallSignature, ScalarType, Statement as S,
    ACTIVE_BOOTSTRAP_CAPACITY, BOOTSTRAP_LENGTH_CONTRACT,
};
use crate::{invalid, Result};
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SharedSliceExtent {
    pub argument: u32,
    pub length_binding: u32,
    pub narrowed_binding: u32,
    pub slice_index_bits: u8,
    pub signed_result_bits: u8,
    pub reject_above: u32,
}

/// Match the immutable byte extent, early rejection and guarded narrowing.
pub fn project(body: &ScalarBody) -> Result<SharedSliceExtent> {
    let unsupported = || invalid("unsupported validator shared-slice length prefix");
    use ScalarType::{Bool, Usize, I32, U8};
    let [BodyType::Sequence {
        element,
        role: BorrowRole::Shared,
    }, BodyType::Scalar(U8)] = body.parameters.as_slice()
    else {
        return Err(unsupported());
    };
    if **element != BodyType::Scalar(U8) || body.result != BodyType::Scalar(Bool) {
        return Err(unsupported());
    }
    let [S::Let {
        id: length,
        ty: BodyType::Scalar(Usize),
        initializer: E::SliceLen { operand },
    }, S::If {
        condition:
            E::Compare {
                operator: Comparison::Greater,
                left,
                right,
            },
        then_branch,
        else_branch,
    }, S::Let {
        id: narrowed,
        ty: BodyType::Scalar(I32),
        initializer:
            E::IntegerConversion {
                source: Usize,
                target: I32,
                mode: ConversionMode::Proof,
                operand: narrowed_operand,
            },
    }, ..] = body.statements.as_slice()
    else {
        return Err(unsupported());
    };
    if !matches!(operand.as_ref(), E::Binding { id: 0 })
        || !matches!(left.as_ref(), E::Binding { id } if id == length)
        || !matches!(right.as_ref(), E::Integer { ty: Usize, value } if value == "2147483647")
        || !matches!(
            then_branch.as_slice(),
            [S::Return {
                value: E::Bool { value: false }
            }]
        )
        || !else_branch.is_empty()
        || !matches!(narrowed_operand.as_ref(), E::Binding { id } if id == length)
    {
        return Err(unsupported());
    }
    Ok(SharedSliceExtent {
        argument: 0,
        length_binding: *length,
        narrowed_binding: *narrowed,
        slice_index_bits: 64,
        signed_result_bits: 32,
        reject_above: i32::MAX as u32,
    })
}

/// The first statement after both capacity call results survive their guards.
pub const CAPACITY_END: usize = 7;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CapacityPrefix {
    pub extent: SharedSliceExtent,
    pub calls: [CapacityCall; 2],
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CapacityCall {
    pub statement: usize,
    pub reference: DirectCall,
    pub signature: ScalarCallSignature,
    pub arguments: [CapacityOperand; 2],
    pub result_binding: u32,
    pub rejection: CapacityRejection,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CapacityOperand {
    LiteralI32 { value: i32 },
    NarrowedLengthI32 { binding: u32 },
}

impl CapacityOperand {
    fn expression(&self) -> E {
        match *self {
            Self::LiteralI32 { value } => E::Integer {
                ty: ScalarType::I32,
                value: value.to_string(),
            },
            Self::NarrowedLengthI32 { binding } => E::Binding { id: binding },
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CapacityRejection {
    pub statement: usize,
    pub result_binding: u32,
    pub reject_if_not_equal: i32,
    pub returns: bool,
}

/// Inspect the two ordered ordinary scalar calls and their rejecting successors.
/// This checks caller structure and pins. A resolved provider and its behavior
/// require separate checks at the use site.
pub fn project_capacity(body: &ScalarBody) -> Result<CapacityPrefix> {
    let extent = project(body)?;
    let unsupported = || invalid("unsupported validator capacity prefix");
    let [minimum, maximum, reject_minimum, reject_maximum] = body
        .statements
        .get(3..CAPACITY_END)
        .ok_or_else(unsupported)?
    else {
        return Err(unsupported());
    };
    use CapacityOperand::{LiteralI32, NarrowedLengthI32};
    let narrowed = || NarrowedLengthI32 {
        binding: extent.narrowed_binding,
    };
    let minimum = capacity_call(
        minimum,
        reject_minimum,
        [3, 5],
        [LiteralI32 { value: 9 }, narrowed()],
    )
    .ok_or_else(unsupported)?;
    let maximum = capacity_call(
        maximum,
        reject_maximum,
        [4, 6],
        [narrowed(), LiteralI32 { value: 1284 }],
    )
    .ok_or_else(unsupported)?;
    let reserved = [0, 1, extent.length_binding, extent.narrowed_binding];
    if minimum.result_binding == maximum.result_binding
        || reserved.contains(&minimum.result_binding)
        || reserved.contains(&maximum.result_binding)
    {
        return Err(unsupported());
    }
    Ok(CapacityPrefix {
        extent,
        calls: [minimum, maximum],
    })
}

fn capacity_call(
    call: &S,
    guard: &S,
    [statement, guard_statement]: [usize; 2],
    expected: [CapacityOperand; 2],
) -> Option<CapacityCall> {
    use ScalarType::I32;
    let S::Let {
        id,
        ty: BodyType::Scalar(I32),
        initializer:
            E::DirectCall {
                reference,
                signature: DirectCallSignature::Scalar(signature),
                arguments,
            },
    } = call
    else {
        return None;
    };
    // A checked-result observation has a different typed call signature.
    if reference.impl_hash != ACTIVE_BOOTSTRAP_CAPACITY
        || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
        || signature.parameters != [I32, I32]
        || signature.result != I32
        || arguments.as_slice() != expected.each_ref().map(CapacityOperand::expression)
        || !matches!(false_rejection(guard), Some(E::Compare { operator: Comparison::NotEqual, left, right })
            if **left == (E::Binding { id: *id }) && **right == (CapacityOperand::LiteralI32 { value: 1 }).expression())
    {
        return None;
    }
    Some(CapacityCall {
        statement,
        reference: reference.clone(),
        signature: signature.clone(),
        arguments: expected,
        result_binding: *id,
        rejection: CapacityRejection {
            statement: guard_statement,
            result_binding: *id,
            reject_if_not_equal: 1,
            returns: false,
        },
    })
}

/// Recognize an early false return with an empty else branch.
pub fn false_rejection(statement: &S) -> Option<&E> {
    match statement {
        S::If {
            condition,
            then_branch,
            else_branch,
        } if then_branch.as_slice()
            == [S::Return {
                value: E::Bool { value: false },
            }]
            && else_branch.is_empty() =>
        {
            Some(condition)
        }
        _ => None,
    }
}
