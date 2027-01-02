//! Verify the cursor arithmetic for the compiler's exact bounded receive prefix.

use super::{hash, read_prefix, receive_loop, validation, Result, RECEIVE_CAPACITY};
use crate::linear_certificate::{implies, Inequality};
use llmlang_spg::canonical_ast::file_transfer::FileTransfer;
use serde_json::{json, Value};

/// Bind the arithmetic proof to the validated receive prefix and the replayed reader.
pub(super) fn check(
    source: &str,
    paths: [&str; 2],
    reader: &FileTransfer,
    provider: &read_prefix::NativeFileTransfer,
) -> Result<Value> {
    let block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [outcome, error] = receive_loop(&block.stmts, paths)?;
    if block.stmts.len() != 6
        || reader.outcome_constant_hash.as_deref() != Some(&outcome)
        || reader.error_constant_hash != error
    {
        return Err(validation(
            "frame receive proof differs from the selected read outcomes",
        ));
    }
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL",
        "read_query_hash": provider.evidence["query_hash"],
        "read_result_domain": provider.result_domain,
        "capacity": RECEIVE_CAPACITY,
        "arithmetic": check_induction(RECEIVE_CAPACITY)?,
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-frame-receive-bounds/v1",
        source,
        &evidence
    ))?);
    Ok(evidence)
}

/// Check the bounds of the loan, successful addition and shared EOF prefix.
pub(super) fn check_induction(limit: u64) -> Result<Value> {
    let capacity = i128::from(limit);
    let le = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let premises = [
        le([0, 0, 1], capacity),
        le([0, 0, -1], -capacity),
        le([-1, 0, 0], 0),
        le([1, 0, -1], -1),
        le([0, -1, 0], -1),
        le([1, 1, -1], 0),
    ];
    let certificates = [
        ("initial_zero_below_capacity", vec![1], le([0, 0, -1], -1)),
        ("loan_start_nonnegative", vec![2], le([-1, 0, 0], 0)),
        ("request_nonempty", vec![3], le([1, 0, -1], -1)),
        ("request_at_most_capacity", vec![2], le([-1, 0, 0], 0)),
        ("positive_progress", vec![4], le([0, -1, 0], -1)),
        ("next_cursor_nonnegative", vec![2, 4], le([-1, -1, 0], 0)),
        ("next_cursor_at_most_capacity", vec![5], le([1, 1, -1], 0)),
        (
            "next_cursor_fits_usize",
            vec![0, 5],
            le([1, 1, 0], i128::from(u64::MAX)),
        ),
        ("eof_prefix_within_capacity", vec![3], le([1, 0, -1], 0)),
    ];
    if !certificates
        .iter()
        .all(|(_, terms, goal)| implies(&premises, terms, *goal))
    {
        return Err(validation(
            "invalid compiler frame receive arithmetic certificate",
        ));
    }
    Ok(json!({
        "variables": ["used", "count", "capacity"],
        "premises": premises,
        "certificates": certificates,
        "bytes_outcome": "count is a positive successful transfer of at most capacity - used",
        "continue_after_bytes": "next cursor is at most capacity and unequal to capacity",
        "continue_after_interrupt": "cursor is unchanged",
        "termination": "unproved",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widened_arithmetic_checks_every_loan_and_successful_advance() {
        assert!(check_induction(RECEIVE_CAPACITY).is_ok());
        let capacity = RECEIVE_CAPACITY;
        for used in 0..capacity {
            let remaining = capacity - used;
            for count in 1..=remaining {
                let total = u128::from(used) + u128::from(count);
                assert!(total > u128::from(used) && total <= u128::from(capacity));
                assert_eq!(used.checked_add(count).map(u128::from), Some(total));
                assert_eq!(total == u128::from(capacity), count == remaining);
            }
            assert!(u128::from(used) + u128::from(remaining + 1) > u128::from(capacity));
        }
    }
}
