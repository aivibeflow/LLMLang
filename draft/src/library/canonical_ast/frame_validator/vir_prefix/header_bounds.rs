//! Solver-neutral read obligations under the ordinary header's capacity premise.

use super::{
    header::{project_header, Branch, HeaderPrefix, HeaderRead},
    CapacityOperand,
};
use crate::{
    canonical_ast::{
        frame_validator::memory::{AccessKind, Extent, Index},
        DirectCall, ScalarBody,
    },
    invalid, Result,
};
use serde::Serialize;

pub const RULE: &str = "ordinary_header_shared_extent_reads/v1";
pub const PREMISE: &str =
    "same_well_formed_shared_u8_slice_and_false_capacity_guards_with_one_iff_lower_le_upper";

/// The bounds obligation retains ordered source paths, branch polarity and
/// the exact same-input length and provider references.
#[derive(Clone, Serialize)]
pub struct HeaderBoundsVc {
    input: u32,
    length: u32,
    minimum_extent: u64,
    capacity_calls: [DirectCall; 2],
    entry_guards: [Branch; 3],
    reads: Vec<HeaderRead>,
}

/// Derive the read obligations from the typed projection of the header.
pub fn generate(header: &HeaderPrefix) -> Result<HeaderBoundsVc> {
    let [CapacityOperand::LiteralI32 { value: minimum }, _] = header.capacity.calls[0].arguments
    else {
        return Err(invalid("ordinary header requires a literal minimum extent"));
    };
    Ok(HeaderBoundsVc {
        input: header.capacity.extent.argument,
        length: header.capacity.extent.length_binding,
        minimum_extent: u64::try_from(minimum)
            .map_err(|_| invalid("ordinary header requires a nonnegative minimum extent"))?,
        capacity_calls: header
            .capacity
            .calls
            .each_ref()
            .map(|call| call.reference.clone()),
        entry_guards: header.entry_guards.clone(),
        reads: header.reads.clone(),
    })
}

/// Reopen the typed source and check every lower and strict upper index
/// bound. The explicitly supplied capacity premise is justified separately.
pub fn check(
    body: &ScalarBody,
    obligation: &HeaderBoundsVc,
    minimum_extent: u64,
) -> Result<Vec<u64>> {
    let source = project_header(body)?;
    let fail = || invalid("ordinary header bounds disagree with the typed source or premise");
    let [CapacityOperand::LiteralI32 { value: minimum }, _] = source.capacity.calls[0].arguments
    else {
        return Err(fail());
    };
    if obligation.input != source.capacity.extent.argument
        || obligation.length != source.capacity.extent.length_binding
        || u64::try_from(minimum).ok() != Some(minimum_extent)
        || obligation.minimum_extent != minimum_extent
        || obligation.entry_guards != source.entry_guards
        || obligation.reads != source.reads
        || !obligation
            .capacity_calls
            .iter()
            .zip(source.capacity.calls)
            .all(|(expected, call)| *expected == call.reference)
    {
        return Err(fail());
    }
    obligation
        .reads
        .iter()
        .map(|read| {
            let (AccessKind::Read, Extent::Input, Index::Header(index)) =
                (read.access.kind, read.access.extent, read.access.index)
            else {
                return Err(fail());
            };
            if read.source_binding != obligation.input {
                return Err(fail());
            }
            // A typed USize literal is already nonnegative. Checking the strict
            // bound at the minimum covers every extent allowed by the premise.
            minimum_extent
                .checked_sub(index)
                .filter(|slack| *slack > 0)
                .ok_or_else(fail)
        })
        .collect()
}

/// Check that missing, duplicated, reordered and rebound proof inputs fail.
pub fn check_mutations(
    body: &ScalarBody,
    obligation: &HeaderBoundsVc,
    minimum_extent: u64,
) -> Result<()> {
    check(body, obligation, minimum_extent)?;
    let reject = |changed: &HeaderBoundsVc| {
        if check(body, changed, minimum_extent).is_err() {
            Ok(())
        } else {
            Err(invalid(
                "ordinary header bounds accepted a mutated obligation",
            ))
        }
    };
    let mut changed = obligation.clone();
    changed.reads.remove(0);
    reject(&changed)?;
    changed = obligation.clone();
    changed.reads[1] = changed.reads[0].clone();
    reject(&changed)?;
    changed = obligation.clone();
    changed.reads.swap(0, 1);
    reject(&changed)?;
    changed = obligation.clone();
    changed
        .reads
        .last_mut()
        .ok_or_else(|| invalid("missing ordinary header arity read"))?
        .when
        .clear();
    reject(&changed)?;
    changed = obligation.clone();
    changed.capacity_calls[0].required_contract_hash = "f".repeat(64);
    reject(&changed)?;
    changed = obligation.clone();
    changed.entry_guards[1].value = true;
    reject(&changed)?;
    changed = obligation.clone();
    changed.reads[0].source_binding = obligation.length;
    reject(&changed)
}
