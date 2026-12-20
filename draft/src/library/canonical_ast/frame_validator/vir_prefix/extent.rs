//! Solver-neutral narrowing obligation for the ordinary validator's initial slice extent.

use super::{project, SharedSliceExtent};
use crate::{
    canonical_ast::{BorrowRole, Comparison, ConversionMode, ScalarBody, ScalarType},
    invalid, Result,
};
use serde::Serialize;

pub const RULE: &str = "slice_extent_false_guard_i32_inclusion/v1";
pub const PREMISE: &str = "well_formed_shared_u8_slice_with_64_bit_usize_extent";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct SliceLength {
    shared_argument: u32,
    element: ScalarType,
    borrow: BorrowRole,
    binding: u32,
    usize_bits: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Fallthrough {
    operand: u32,
    comparison: Comparison,
    limit: u32,
    guard_result: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Narrowing {
    operand: u32,
    binding: u32,
    source: ScalarType,
    target: ScalarType,
    mode: ConversionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NarrowingVc {
    length: SliceLength,
    fallthrough: Fallthrough,
    narrowing: Narrowing,
}

/// Generate the guarded, value-preserving narrowing obligation.
pub fn generate(extent: &SharedSliceExtent) -> NarrowingVc {
    NarrowingVc {
        length: SliceLength {
            shared_argument: extent.argument,
            element: ScalarType::U8,
            borrow: BorrowRole::Shared,
            binding: extent.length_binding,
            usize_bits: extent.slice_index_bits,
        },
        fallthrough: Fallthrough {
            operand: extent.length_binding,
            comparison: Comparison::Greater,
            limit: extent.reject_above,
            guard_result: false,
        },
        narrowing: Narrowing {
            operand: extent.length_binding,
            binding: extent.narrowed_binding,
            source: ScalarType::Usize,
            target: ScalarType::I32,
            mode: ConversionMode::Proof,
        },
    }
}

/// A local interval consequence under the well-formed shared-slice premise.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CheckedNarrowing {
    minimum: u32,
    maximum: u32,
}

/// Replay source correspondence, then check interval inclusion independently
/// of VC generation and solver search. The typed source projector and the
/// well-formed shared-slice USize semantics are in the trusted base.
pub fn check(body: &ScalarBody, obligation: &NarrowingVc) -> Result<CheckedNarrowing> {
    let extent = project(body)?;
    let NarrowingVc {
        length,
        fallthrough,
        narrowing,
    } = obligation;
    if length.shared_argument != extent.argument
        || length.element != ScalarType::U8
        || length.borrow != BorrowRole::Shared
        || length.binding != extent.length_binding
        || length.usize_bits != 64
        || extent.slice_index_bits != 64
        || extent.signed_result_bits != 32
        || extent.length_binding < 2
        || extent.narrowed_binding < 2
        || extent.length_binding == extent.narrowed_binding
        || fallthrough.operand != length.binding
        || fallthrough.comparison != Comparison::Greater
        || fallthrough.guard_result
        || fallthrough.limit != extent.reject_above
        || narrowing.operand != length.binding
        || narrowing.binding != extent.narrowed_binding
        || narrowing.source != ScalarType::Usize
        || narrowing.target != ScalarType::I32
        || narrowing.mode != ConversionMode::Proof
    {
        return Err(invalid(
            "slice extent obligation disagrees with its source prefix",
        ));
    }
    check_interval(fallthrough.limit)
}

fn check_interval(limit: u32) -> Result<CheckedNarrowing> {
    // USize supplies the lower bound 0. The false edge of length > limit
    // adds length <= limit. Every integer in the closed interval is
    // representable as I32 when its upper endpoint is representable.
    i32::try_from(limit)
        .map_err(|_| invalid("slice extent fallthrough exceeds the signed conversion domain"))?;
    Ok(CheckedNarrowing {
        minimum: 0,
        maximum: limit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{BodyType, Expression as E, Statement as S};

    #[test]
    fn binds_no_solver_extent_obligation_to_source_and_polarity() -> Result<()> {
        let value = |id| Box::new(E::Binding { id });
        let body = ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![
                BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(ScalarType::U8)),
                    role: BorrowRole::Shared,
                },
                BodyType::Scalar(ScalarType::U8),
            ],
            result: BodyType::Scalar(ScalarType::Bool),
            statements: vec![
                S::Let {
                    id: 2,
                    ty: BodyType::Scalar(ScalarType::Usize),
                    initializer: E::SliceLen { operand: value(0) },
                },
                S::If {
                    condition: E::Compare {
                        operator: Comparison::Greater,
                        left: value(2),
                        right: Box::new(E::Integer {
                            ty: ScalarType::Usize,
                            value: i32::MAX.to_string(),
                        }),
                    },
                    then_branch: vec![S::Return {
                        value: E::Bool { value: false },
                    }],
                    else_branch: vec![],
                },
                S::Let {
                    id: 3,
                    ty: BodyType::Scalar(ScalarType::I32),
                    initializer: E::IntegerConversion {
                        source: ScalarType::Usize,
                        target: ScalarType::I32,
                        mode: ConversionMode::Proof,
                        operand: value(2),
                    },
                },
                S::Return {
                    value: E::Bool { value: false },
                },
            ],
        };
        let vc = generate(&project(&body)?);
        let checked = check(&body, &vc)?;
        for length in [
            0,
            1,
            i32::MAX as u64 - 1,
            i32::MAX as u64,
            i32::MAX as u64 + 1,
            u64::MAX,
        ] {
            assert_eq!(
                (u64::from(checked.minimum)..=u64::from(checked.maximum)).contains(&length),
                i32::try_from(length).is_ok(),
            );
        }
        assert!(check_interval(i32::MAX as u32 + 1).is_err());
        let mut wrong_slice = vc.clone();
        wrong_slice.length.shared_argument = 1;
        let mut wrong_width = vc.clone();
        wrong_width.length.usize_bits = 32;
        let mut wrong_polarity = vc.clone();
        wrong_polarity.fallthrough.guard_result = true;
        let mut wrong_limit = vc.clone();
        wrong_limit.fallthrough.limit += 1;
        let mut wrong_operand = vc.clone();
        wrong_operand.narrowing.operand = 1;
        for changed in [
            wrong_slice,
            wrong_width,
            wrong_polarity,
            wrong_limit,
            wrong_operand,
        ] {
            assert!(check(&body, &changed).is_err());
        }
        let mut wrong_source = body.clone();
        let S::Let {
            initializer: E::SliceLen { operand },
            ..
        } = &mut wrong_source.statements[0]
        else {
            unreachable!("test slice length source");
        };
        *operand = value(1);
        assert!(check(&wrong_source, &vc).is_err());
        Ok(())
    }
}
