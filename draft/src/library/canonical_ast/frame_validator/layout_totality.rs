//! Source-level normal return of the exact frame layout and its two leaf calls.

use super::{
    layout_facts::checked_layout,
    reader_facts::{checked_reader, ReaderFact},
    scalar_facts::{checked_stride, StrideFact},
};
use crate::{canonical_ast::ScalarBody, invalid, Result};
use serde::Serialize;

const LAST_COUNT: i32 = 256;
const MAX_LAYOUT_END: u64 = 1284;

#[derive(Serialize)]
pub struct SourceTotality {
    layout_body_hash: String,
    stride_body_hash: String,
    reader_body_hash: String,
    result_rule: &'static str,
    completed_count_classes: u64,
    length_classes: u64,
    oracle_cases: u64,
    maximum_layout_offset: u64,
    input_writes: u32,
    scope: &'static str,
}

impl SourceTotality {
    /// Instantiate the exact source-return relation checked by this witness.
    pub fn result(&self, count: i32, length: u64) -> i32 {
        oracle(count, length)
    }
}

/// Use the signed reader's exact guard and result classes. The caller only
/// tests the sign, so each in-range result represents all possible bytes.
fn readable(offset: i32, length: u64, reader: &ReaderFact) -> Result<bool> {
    let index = u64::try_from(offset)
        .map_err(|_| invalid("layout called its reader with a negative offset"))?;
    if index > MAX_LAYOUT_END || index > reader.maximum_converted_index {
        return Err(invalid("layout reader exceeded its checked signed offset"));
    }
    Ok(index < length)
}

/// Follow the exact layout's rejection and continuation cases under the
/// freshly checked leaf semantics.
fn execute(count: i32, length: u64, stride: &StrideFact, reader: &ReaderFact) -> Result<i32> {
    if !(1..=LAST_COUNT).contains(&count) {
        return Ok(0);
    }
    let arithmetic_error = || invalid("layout checked source arithmetic failed");
    let mut index = 0_i32;
    let mut end = 4_i32;
    while index < count {
        if !(stride.index_min..=stride.index_max).contains(&index) || stride.arithmetic_can_fail {
            return Err(invalid("layout reached an unproved stride call"));
        }
        let offset = index
            .checked_mul(stride.stride)
            .and_then(|offset| stride.base.checked_add(offset))
            .ok_or_else(arithmetic_error)?;
        if !(0..=1279).contains(&offset) {
            return Ok(0);
        }
        let last = offset.checked_add(4).ok_or_else(arithmetic_error)?;
        if !readable(last, length, reader)? {
            return Ok(0);
        }
        end = last.checked_add(1).ok_or_else(arithmetic_error)?;
        let next = index.checked_add(1).ok_or_else(arithmetic_error)?;
        let previous_variant = count.checked_sub(index).ok_or_else(arithmetic_error)?;
        let next_variant = count.checked_sub(next).ok_or_else(arithmetic_error)?;
        if previous_variant <= 0
            || next_variant < 0
            || previous_variant.checked_sub(1) != Some(next_variant)
        {
            return Err(invalid(
                "layout continuing edge does not decrease its variant",
            ));
        }
        index = next;
    }
    Ok(i32::from(!readable(end, length, reader)?))
}

/// Independent closed-form result. Decode the candidate length by quotient
/// and remainder rather than stepping through signed offsets or reader calls.
fn oracle(count: i32, length: u64) -> i32 {
    let Some(records) = length.checked_sub(4) else {
        return 0;
    };
    if !(1..=LAST_COUNT).contains(&count) || records % 5 != 0 {
        return 0;
    }
    i32::from(u64::try_from(count).ok() == Some(records / 5))
}

/// Check all source return paths for I32 count and a valid shared byte slice.
/// Counts below 1 and above 256 return before any call. Every accessed offset
/// is at most 1284, so lengths at or above 1285 have identical reader signs.
/// Byte contents are irrelevant to the result because every U8 is nonnegative
/// after widening. No generated or linked implementation is inspected.
pub fn checked_source_totality(
    layout: &ScalarBody,
    stride: &ScalarBody,
    reader: &ScalarBody,
) -> Result<SourceTotality> {
    check_totality(layout, stride, reader, checked_layout(layout)?)
}

/// Replay the exact member-specific projection before applying the same
/// exhaustive signed-offset proof as for the portable helper.
pub(crate) fn checked_member_totality(
    member: &str,
    layout: &ScalarBody,
    stride: &ScalarBody,
    reader: &ScalarBody,
) -> Result<SourceTotality> {
    let fact = super::layout_facts::checked_source_layout(layout, member)?;
    check_totality(layout, stride, reader, fact)
}

fn check_totality(
    layout: &ScalarBody,
    stride: &ScalarBody,
    reader: &ScalarBody,
    layout_fact: super::layout_facts::LayoutFact,
) -> Result<SourceTotality> {
    let stride = checked_stride(stride)?;
    let reader = checked_reader(reader)?;
    layout_fact.check_leaf_ranges(&stride, &reader)?;

    let count_representatives = 0..=LAST_COUNT + 1;
    let length_representatives = 0..=MAX_LAYOUT_END + 1;
    let completed_count_classes =
        u64::try_from(count_representatives.clone().count()).expect("finite count partition");
    let length_classes = MAX_LAYOUT_END + 2;
    let oracle_cases = completed_count_classes * length_classes;
    for count in count_representatives {
        for length in length_representatives.clone() {
            if execute(count, length, &stride, &reader)? != oracle(count, length) {
                return Err(invalid(format!(
                    "layout disagrees with the independent result at count {count} and length {length}"
                )));
            }
        }
    }

    Ok(SourceTotality {
        layout_body_hash: layout.body_hash()?,
        stride_body_hash: stride.body_hash,
        reader_body_hash: reader.body_hash,
        result_rule:
            "returns 1 exactly at lengths 4 + 5*count for count in [1, 256], otherwise returns 0",
        completed_count_classes,
        length_classes,
        oracle_cases,
        maximum_layout_offset: MAX_LAYOUT_END,
        input_writes: 0,
        scope: "exact canonical source only",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_result_rejects_off_by_one_length_relations() {
        for count in [1, 2, 255, 256] {
            let admitted = 4 + 5 * u64::try_from(count).unwrap();
            assert_eq!(oracle(count, admitted - 1), 0);
            assert_eq!(oracle(count, admitted), 1);
            assert_eq!(oracle(count, admitted + 1), 0);
            assert_eq!(oracle(count, u64::MAX), 0);
        }
        for count in [i32::MIN, -1, 0, 257, i32::MAX] {
            assert_eq!(oracle(count, 9), 0);
            assert_eq!(oracle(count, 1284), 0);
        }
    }
}
