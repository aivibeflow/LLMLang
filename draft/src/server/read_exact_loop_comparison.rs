//! Bounded and symbolic controls for the read_exact loop.

#[path = "read_exact_provider.rs"]
mod provider;

use crate::{syscall_contracts::ByteCountResult, validation, Result};
use serde_json::{json, Value};
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
enum Read {
    Bytes(u64),
    Eof,
    EmptyRequest,
    Error(Cause),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    Interrupted,
    InvalidAccess,
    PermissionDenied,
    StorageFull,
    Unsupported,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Complete,
    Advance(u64),
    Retry(u64),
    UnexpectedEof(u64),
    ReturnCause { cause: Cause, transferred: u64 },
}

/// Model the ordered source outcomes after the caller has checked the reader domain.
fn source_outcome(progress: u64, outcome: Read) -> Result<Step> {
    Ok(match outcome {
        Read::Bytes(count) => Step::Advance(
            progress
                .checked_add(count)
                .ok_or_else(|| validation("read_exact successful count overflow"))?,
        ),
        Read::Eof | Read::EmptyRequest => Step::UnexpectedEof(progress),
        Read::Error(Cause::Interrupted) => Step::Retry(progress),
        Read::Error(cause) => Step::ReturnCause {
            cause,
            transferred: progress,
        },
    })
}

/// Restrict the checked source outcomes to the selected returning Linux provider.
fn step(
    domain: ByteCountResult,
    length: u64,
    progress: u64,
    outcome: Option<Read>,
) -> Result<(Step, Option<Range<u64>>)> {
    let fail = || validation("impossible read_exact selected count, request or outcome");
    let request = length.checked_sub(progress).ok_or_else(fail)?;
    let loan = progress..length;
    match (request, outcome) {
        (0, None) => Ok((Step::Complete, None)),
        (0, Some(_)) | (_, None | Some(Read::EmptyRequest)) => Err(fail()),
        (_, Some(outcome)) => {
            let raw_success = match outcome {
                Read::Bytes(count) if count > 0 => Some(i64::try_from(count).map_err(validation)?),
                Read::Bytes(_) => return Err(fail()),
                Read::Eof => Some(0),
                Read::EmptyRequest | Read::Error(_) => None,
            };
            let affected = raw_success
                .map(|result| {
                    let prefix = domain.read_prefix(request, result).ok_or_else(fail)?;
                    let end = loan.start.checked_add(prefix.end).ok_or_else(fail)?;
                    if prefix.start != 0 || end > loan.end {
                        return Err(fail());
                    }
                    Ok(loan.start..end)
                })
                .transpose()?;
            Ok((source_outcome(progress, outcome)?, affected))
        }
    }
}

fn allowed_delta(before: &[u8], after: &[u8], affected: &Range<u64>) -> bool {
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .enumerate()
            .all(|(position, (old, new))| old == new || affected.contains(&(position as u64)))
}

fn check_controls(domain: ByteCountResult) -> Result<Value> {
    let mut successful_cases = 0;
    let mut byte_cases = 0;
    for length in 0..=12 {
        assert_eq!(step(domain, length, length, None)?, (Step::Complete, None));
        for progress in 0..length {
            let remaining = length - progress;
            for count in 1..=remaining {
                let expected_end = u128::from(progress) + u128::from(count);
                assert!(expected_end <= u128::from(length));
                let expected_end = u64::try_from(expected_end).map_err(validation)?;
                let (returned, affected) =
                    step(domain, length, progress, Some(Read::Bytes(count)))?;
                assert_eq!(returned, Step::Advance(expected_end));
                let affected = affected.expect("successful frame");
                let before = vec![0u8; length as usize + 2];
                for position in 0..before.len() {
                    let mut changed = before.clone();
                    changed[position] = 1;
                    let position = position as u64;
                    assert_eq!(
                        allowed_delta(&before, &changed, &affected),
                        position >= progress && position < expected_end
                    );
                    byte_cases += 1;
                }
                successful_cases += 1;
            }
            assert_eq!(
                step(domain, length, progress, Some(Read::Eof))?,
                (Step::UnexpectedEof(progress), Some(progress..progress))
            );
            assert_eq!(
                step(
                    domain,
                    length,
                    progress,
                    Some(Read::Error(Cause::Interrupted))
                )?,
                (Step::Retry(progress), None)
            );
            for cause in [
                Cause::InvalidAccess,
                Cause::PermissionDenied,
                Cause::StorageFull,
                Cause::Unsupported,
                Cause::Other,
            ] {
                assert_eq!(
                    step(domain, length, progress, Some(Read::Error(cause)))?,
                    (
                        Step::ReturnCause {
                            cause,
                            transferred: progress
                        },
                        None
                    )
                );
            }
            assert_eq!(
                source_outcome(progress, Read::EmptyRequest)?,
                Step::UnexpectedEof(progress)
            );
            for impossible in [
                Read::EmptyRequest,
                Read::Bytes(0),
                Read::Bytes(remaining + 1),
            ] {
                assert!(step(domain, length, progress, Some(impossible)).is_err());
            }
        }
    }
    assert_eq!(successful_cases, 364);
    assert_eq!(byte_cases, 4095);
    let cap = 0x7fff_f000;
    assert_eq!(
        step(domain, u64::MAX, u64::MAX - 1, Some(Read::Bytes(1)))?,
        (Step::Advance(u64::MAX), Some(u64::MAX - 1..u64::MAX))
    );
    assert_eq!(
        step(domain, u64::MAX, 0, Some(Read::Bytes(cap)))?,
        (Step::Advance(cap), Some(0..cap))
    );
    assert!(step(domain, u64::MAX, 0, Some(Read::Bytes(cap + 1))).is_err());
    assert!(step(domain, 0, 1, Some(Read::Eof)).is_err());
    assert!(step(domain, 0, 0, Some(Read::Eof)).is_err());
    Ok(
        json!({"positive_cases": successful_cases, "single_byte_changes": byte_cases,
        "exhaustive_allocations": "0..=12", "checked_byte_count_cap": cap,
        "maximum_cursor": u64::MAX}),
    )
}

#[test]
fn modeled_read_exact_controls_cover_bounded_allocations_and_abi_endpoints() -> Result<()> {
    let domain =
        serde_json::from_value(json!({"success_cap": 0x7fff_f000, "errno_range": [-4095, -1]}))?;
    check_controls(domain)?;
    Ok(())
}

#[test]
fn symbolic_read_exact_geometry_has_all_entry_and_return_goals() -> Result<()> {
    let query = crate::memory_read::file_progress::geometry()?;
    assert_eq!(
        query["obligations"]
            .as_array()
            .expect("checked goals")
            .len(),
        11
    );
    // Independent wider-integer endpoints include the exact-width addition boundary.
    for (length, cursor, count) in [
        (1_u64, 0_u64, 1_u64),
        (u64::MAX, u64::MAX - 1, 1),
        (u64::MAX, u64::MAX - 0x7fff_f000, 0x7fff_f000),
        (u64::MAX, 0, 0x7fff_f000),
    ] {
        assert!(cursor < length && count > 0 && count <= length - cursor);
        assert!(u128::from(cursor) + u128::from(count) <= u128::from(length));
    }
    Ok(())
}

#[test]
fn half_open_split_covers_geometry_without_claiming_contents() -> Result<()> {
    use crate::{linear_certificate::{implies, Inequality}, memory_read::file_progress::partition};
    assert_eq!(partition()?["obligations"].as_array().unwrap().len(), 4);
    let input = [0_u64, 1, 2, 11, u64::MAX - 1, u64::MAX];
    for upper in input {
        for cut in input.into_iter().filter(|&cut| cut <= upper) {
            // Test exact boundary values, without allocating a buffer of
            // the endpoint size. The witness uses independent membership.
            for index in input
                .into_iter()
                .chain([cut, upper])
                .chain(cut.checked_sub(1))
            {
                let point = u128::from(index);
                let left = (0..u128::from(cut)).contains(&point);
                let right = (u128::from(cut)..u128::from(upper)).contains(&point);
                assert_ne!((left, right), (true, true));
                assert_eq!(left || right, index < upper);
                if cut == upper {
                    assert!(!right);
                }
            }
        }
    }
    let before_inclusive = Inequality {
        coefficients: [0, -1, 1],
        upper: 0,
    };
    let at_or_after = Inequality {
        coefficients: [0, 1, -1],
        upper: 0,
    };
    let impossible = Inequality {
        coefficients: [0, 0, 0],
        upper: -1,
    };
    assert!(!implies(
        &[before_inclusive, at_or_after],
        &[0, 1],
        impossible
    ));
    assert!(!implies(&[at_or_after], &[0, 1], impossible));
    Ok(())
}
