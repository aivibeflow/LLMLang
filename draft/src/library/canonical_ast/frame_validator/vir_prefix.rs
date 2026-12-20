//! Typed structural projection of the ordinary validator's first three statements.
//!
//! The enclosing caller owns subject identity. This projection creates no
//! verification obligations and conveys no whole-body proof.

use super::super::{
    BodyType, BorrowRole, Comparison, ConversionMode, Expression as E, ScalarBody, ScalarType,
    Statement as S,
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
