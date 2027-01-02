//! Scoped source facts for the Stage 2 validator's exact signed byte reader.

use super::super::{
    BodyType, BorrowRole, Comparison, ConversionMode, Expression as E, ScalarBody,
    ScalarCallableForm, ScalarCallableKind, ScalarType, Statement as S,
};
use crate::{invalid, Result};
use serde::Serialize;
use ScalarType::{Usize, I32, U8};

/// The signed reader's return and shared-input observations in the typed source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReaderFact {
    pub body_hash: String,
    pub input_binding: u32,
    pub offset_binding: u32,
    pub converted_index_binding: u32,
    pub index_type: &'static str,
    pub minimum_converted_index: u64,
    pub maximum_converted_index: u64,
    pub valid_index_condition: &'static str,
    pub invalid_result: i32,
    pub valid_result_source: &'static str,
    pub minimum_valid_result: i32,
    pub maximum_valid_result: i32,
    pub invalid_input_reads: u32,
    pub valid_input_reads: u32,
    pub input_writes: u32,
}

fn binding(id: u32) -> Box<E> {
    Box::new(E::Binding { id })
}

fn integer(value: &str) -> E {
    E::Integer {
        ty: I32,
        value: value.into(),
    }
}

/// Match an early sentinel return and retain the exact branch condition.
fn rejects(statement: &S, operator: Comparison, left: Box<E>, right: Box<E>) -> bool {
    matches!(statement, S::If { condition, then_branch, else_branch }
        if *condition == E::Compare { operator, left, right }
            && then_branch.as_slice() == [S::Return { value: integer("-1") }]
            && else_branch.is_empty())
}

/// Recognize the complete reader before deriving its scoped bounds and read facts.
pub fn checked_reader(body: &ScalarBody) -> Result<ReaderFact> {
    body.validate()?;
    let input = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(U8)),
        role: BorrowRole::Shared,
    };
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.parameters != [input, BodyType::Scalar(I32)]
        || body.result != BodyType::Scalar(I32)
    {
        return Err(invalid(
            "expected the exact ordinary signed-reader signature",
        ));
    }
    let [negative, convert, outside, returned] = body.statements.as_slice() else {
        return Err(invalid(
            "expected the exact signed-reader statement sequence",
        ));
    };
    if !rejects(
        negative,
        Comparison::Less,
        binding(1),
        Box::new(integer("0")),
    ) {
        return Err(invalid(
            "signed reader must reject negative offsets before conversion",
        ));
    }
    let expected_conversion = S::Let {
        id: 2,
        ty: BodyType::Scalar(Usize),
        initializer: E::IntegerConversion {
            source: I32,
            target: Usize,
            mode: ConversionMode::Proof,
            operand: binding(1),
        },
    };
    if *convert != expected_conversion {
        return Err(invalid(
            "signed reader must convert the guarded original offset",
        ));
    }
    if !rejects(
        outside,
        Comparison::GreaterOrEqual,
        binding(2),
        Box::new(E::SliceLen {
            operand: binding(0),
        }),
    ) {
        return Err(invalid(
            "signed reader must reject the converted offset at or beyond the same input's length",
        ));
    }
    let expected_return = S::Return {
        value: E::IntegerConversion {
            source: U8,
            target: I32,
            mode: ConversionMode::Proof,
            operand: Box::new(E::Index {
                base: binding(0),
                index: binding(2),
            }),
        },
    };
    if *returned != expected_return {
        return Err(invalid(
            "signed reader must widen its one checked U8 read without changing the input",
        ));
    }

    // I32's nonnegative interval fits USize. The second guard excludes the
    // exact endpoint, including an empty slice, so only the final return can
    // read a byte. Every U8 payload fits I32 and is distinct from the sentinel.
    Ok(ReaderFact {
        body_hash: body.body_hash()?,
        input_binding: 0,
        offset_binding: 1,
        converted_index_binding: 2,
        index_type: "USize",
        minimum_converted_index: 0,
        maximum_converted_index: u64::try_from(i32::MAX).expect("nonnegative I32 maximum"),
        valid_index_condition: "0 <= offset && offset < length(input)",
        invalid_result: -1,
        valid_result_source: "input[converted_index] widened from U8 to I32",
        minimum_valid_result: i32::from(u8::MIN),
        maximum_valid_result: i32::from(u8::MAX),
        invalid_input_reads: 0,
        valid_input_reads: 1,
        input_writes: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::named_function_text::signed_read_body;

    #[test]
    fn derive_reader_facts_and_compare_index_boundaries() -> Result<()> {
        let fact = checked_reader(&signed_read_body())?;
        assert_eq!(fact.invalid_result, -1);
        assert_eq!(
            (
                fact.invalid_input_reads,
                fact.valid_input_reads,
                fact.input_writes
            ),
            (0, 1, 0)
        );
        assert_eq!(
            (fact.minimum_valid_result, fact.maximum_valid_result),
            (0, 255)
        );
        let i32_end = u64::try_from(i32::MAX).unwrap();
        assert_eq!(
            (fact.minimum_converted_index, fact.maximum_converted_index),
            (0, i32_end)
        );

        for (offset, length, expected) in [
            (i32::MIN, i32_end + 1, None),
            (-1, 2, None),
            (0, 0, None),
            (0, 1, Some(0)),
            (1, 1, None),
            (1, 2, Some(1)),
            (i32::MAX, i32_end - 1, None),
            (i32::MAX, i32_end, None),
            (i32::MAX, i32_end + 1, Some(i32_end)),
            (i32::MAX, u64::MAX, Some(i32_end)),
        ] {
            let observed = u64::try_from(offset).ok().filter(|index| *index < length);
            assert_eq!(observed, expected, "offset {offset} for length {length}");
        }
        Ok(())
    }

    #[test]
    fn reject_changed_reader_guards_extent_operand_and_widening() {
        let original = signed_read_body();
        let mut guard_order = original.clone();
        guard_order.statements.swap(0, 1);
        assert!(checked_reader(&guard_order).is_err());

        let mut inclusive = original.clone();
        let S::If {
            condition: E::Compare { operator, .. },
            ..
        } = &mut inclusive.statements[2]
        else {
            unreachable!();
        };
        *operator = Comparison::Greater;
        assert!(checked_reader(&inclusive).is_err());

        let mut changed_mode = original.clone();
        let S::Let {
            initializer: E::IntegerConversion { mode, .. },
            ..
        } = &mut changed_mode.statements[1]
        else {
            unreachable!();
        };
        *mode = ConversionMode::Runtime;
        assert!(checked_reader(&changed_mode).is_err());

        let mut changed_index = original.clone();
        let S::Return {
            value: E::IntegerConversion { operand, .. },
        } = &mut changed_index.statements[3]
        else {
            unreachable!();
        };
        let E::Index { index, .. } = operand.as_mut() else {
            unreachable!()
        };
        *index = Box::new(E::Integer {
            ty: Usize,
            value: "0".into(),
        });
        assert!(checked_reader(&changed_index).is_err());
    }
}
