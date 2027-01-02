//! Conditional layout facts for the exact typed provider used by the validator.

use super::super::{
    frame_layout, DirectCall, ScalarBody, portable_frame_signed_read, portable_frame_stride,
    empty_length_contract,
};
use crate::{invalid, Result};
use serde::Serialize;

const COUNT_MIN: i32 = 1;
const COUNT_MAX: i32 = 256;
const HEADER_BYTES: i32 = 4;
const RECORD_BYTES: i32 = 5;

#[derive(Serialize)]
struct Premise {
    implementation_hash: &'static str,
    required_contract_hash: &'static str,
    semantics: &'static str,
}

/// Bounds established for the returning success case under the stated provider premises.
#[derive(Serialize)]
pub struct LayoutFact {
    status: &'static str,
    body_hash: String,
    premises: [Premise; 2],
    count_min: i32,
    count_max: i32,
    header_bytes: i32,
    record_bytes: i32,
    record_offset_min: i32,
    record_offset_max: i32,
    input_length_min: i32,
    input_length_max: i32,
    success_implies_exact_length: bool,
}

impl LayoutFact {
    /// Check that the exact leaf facts cover the geometry used by this derivation.
    pub fn check_leaf_ranges(
        &self,
        stride: &super::scalar_facts::StrideFact,
        reader: &super::reader_facts::ReaderFact,
    ) -> Result<()> {
        if stride.index_min != 0
            || stride.index_max != self.count_max - 1
            || stride.base != self.header_bytes
            || stride.stride != self.record_bytes
            || stride.result_min != self.record_offset_min
            || stride.result_max != self.record_offset_max
            || stride.arithmetic_can_fail
            || reader.minimum_converted_index != 0
            || reader.maximum_converted_index < self.input_length_max as u64
            || reader.minimum_valid_result != 0
            || reader.maximum_valid_result != i32::from(u8::MAX)
            || reader.invalid_result != -1
            || reader.invalid_input_reads != 0
            || reader.valid_input_reads != 1
            || reader.input_writes != 0
        {
            return Err(invalid(
                "frame layout leaf ranges do not cover its checked geometry",
            ));
        }
        Ok(())
    }
}

/// Reproduce the same direct reference used in the named layout projection.
fn reference(implementation_hash: &str) -> DirectCall {
    DirectCall {
        impl_hash: implementation_hash.into(),
        required_contract_hash: empty_length_contract().into(),
    }
}

/// Derive the next record end using the typed body's signed checked arithmetic.
fn end_after(index: i32, offset: i32) -> Result<i32> {
    let invalid_arithmetic = || invalid("frame layout fact has inconsistent checked arithmetic");
    let stride = index
        .checked_mul(RECORD_BYTES)
        .and_then(|stride| stride.checked_add(HEADER_BYTES))
        .ok_or_else(invalid_arithmetic)?;
    if stride != offset || !(0..=1279).contains(&stride) {
        return Err(invalid_arithmetic());
    }
    stride
        .checked_add(RECORD_BYTES - 1)
        .and_then(|last| last.checked_add(1))
        .ok_or_else(invalid_arithmetic)
}

/// Replay the canonical named layout body and derive the success-case bounds.
///
/// For each admitted count, check the loop invariant that the end before
/// iteration `i` is `4 + 5*i`. The loop only advances after the signed
/// reader accepts `end - 1`. For the final iteration this gives
/// `end <= input length`. The final signed read rejects an in-range
/// `end`, so a returning success also requires `input length <= end`.
/// The signed reader's return and frame semantics remain open premises.
pub fn checked_layout(body: &ScalarBody) -> Result<LayoutFact> {
    derive(body, [portable_frame_stride(), portable_frame_signed_read()])
}

pub fn checked_source_layout(body: &ScalarBody, member: &str) -> Result<LayoutFact> {
    derive(body, frame_layout::source_layout_pins(member)?)
}

fn derive(body: &ScalarBody, [stride, read]: [&'static str; 2]) -> Result<LayoutFact> {
    let expected = frame_layout::project(reference(stride), reference(read))?;
    if *body != expected.body {
        return Err(invalid(
            "expected exact typed frame layout with active providers",
        ));
    }

    let mut end = HEADER_BYTES;
    let mut input_length_min = None;
    let mut record_offset_max = HEADER_BYTES;
    for index in 0..COUNT_MAX {
        record_offset_max = end;
        let next_end = end_after(index, end)?;
        let next_index = index
            .checked_add(1)
            .ok_or_else(|| invalid("frame layout count overflow"))?;
        if next_end <= end || next_end != HEADER_BYTES + RECORD_BYTES * next_index {
            return Err(invalid(
                "frame layout checked step does not preserve the end",
            ));
        }
        end = next_end;
        if next_index == COUNT_MIN {
            input_length_min = Some(end);
        }
    }
    let input_length_min = input_length_min
        .ok_or_else(|| invalid("frame layout minimum count is outside the checked steps"))?;

    Ok(LayoutFact {
        status: "CONDITIONAL",
        body_hash: body.body_hash()?,
        premises: [
            Premise {
                implementation_hash: stride,
                required_contract_hash: empty_length_contract(),
                semantics: "for index in [0, 255], any successful stride returns 4 + 5*index",
            },
            Premise {
                implementation_hash: read,
                required_contract_hash: empty_length_contract(),
                semantics: "on normal return the signed reader yields a nonnegative result exactly at in-range offsets and preserves the shared input",
            },
        ],
        count_min: COUNT_MIN,
        count_max: COUNT_MAX,
        header_bytes: HEADER_BYTES,
        record_bytes: RECORD_BYTES,
        record_offset_min: HEADER_BYTES,
        record_offset_max,
        input_length_min,
        input_length_max: end,
        success_implies_exact_length: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{Expression, ScalarType, Statement};

    /// Check both interval endpoints and reject a well-typed changed return.
    #[test]
    fn layout_fact_uses_exact_typed_body() {
        let mut body = frame_layout::project(
            reference(portable_frame_stride()),
            reference(portable_frame_signed_read()),
        )
        .unwrap()
        .body;
        let fact = checked_layout(&body).unwrap();
        assert_eq!((fact.record_offset_min, fact.record_offset_max), (4, 1279));
        assert_eq!((fact.input_length_min, fact.input_length_max), (9, 1284));
        assert_eq!(fact.status, "CONDITIONAL");
        *body.statements.last_mut().unwrap() = Statement::Return {
            value: Expression::Integer {
                ty: ScalarType::I32,
                value: "0".into(),
            },
        };
        assert!(checked_layout(&body).is_err());
    }
}
