//! Replay ownership exits for the checked Linux standard-stream source fragment.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{hash, validation, Result};
use llmlang_spg::structure::ReceiverMode;
use serde_json::{json, Value};

#[derive(Clone, Copy)]
enum Action {
    Acquire,
    BorrowFlags,
    EndFlags,
    Dispose,
    ReturnOwner,
}

/// Bind all terminal ownership paths to the exact source and selected conditional providers.
pub(in crate::native_resource) fn check_exits(request: &Value, provider: &Value, cleanup: &Value) -> Result<Value> {
    use Action::{Acquire, BorrowFlags, Dispose, EndFlags, ReturnOwner};

    let failed_duplicate = replay(&[])?;
    let dispose_after_flags = replay(&[Acquire, BorrowFlags, EndFlags, Dispose])?;
    let returned = replay(&[Acquire, BorrowFlags, EndFlags, ReturnOwner])?;
    let paths = json!({
        "duplicate_errno": failed_duplicate,
        "flags_errno": dispose_after_flags,
        "incompatible_access": dispose_after_flags,
        "success": returned,
    });
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL",
        "source_hash": request["source"]["source_hash"],
        "record_impl_hash": request["source"]["record_impl_hash"],
        "target": request["target"],
        "fcntl_query_hash": provider["query_hash"],
        "cleanup": cleanup,
        "paths": paths,
    });
    evidence["query_hash"] = json!(hash(&("llmlang-stdio-ownership-exits/v1",
        &request["source"], &request["provided_contract_hash"], &evidence))?);
    Ok(evidence)
}

/// Replay one path with the affine tracker and observe the cleanup and returned owner independently.
fn replay(actions: &[Action]) -> Result<Value> {
    const KIND: &str = "LinuxFileDescriptor";
    let invalid = |error| validation(format!("stdio ownership exit: {error:?}"));
    let mut checker = Checker::default();
    checker.enter_scope();
    let mut acquired = None;
    let mut loan_open = false;
    let mut flag_queries = 0;
    let mut dispose_attempts = 0;
    let mut returned = false;
    for action in actions {
        match action {
            Action::Acquire => {
                checker.acquire(&AdmittedAcquisition { kind: KIND }, AcquisitionOutcome::Acquired("duplicate"))
                    .map_err(invalid)?;
                acquired = Some(checker.use_binding("duplicate").map_err(invalid)?);
            }
            Action::BorrowFlags => {
                if loan_open || flag_queries != 0 {
                    return Err(validation("stdio ownership requires one flag query on the duplicate"));
                }
                checker.enter_scope();
                checker.borrow("duplicate", "flags_loan", ReceiverMode::Shared).map_err(invalid)?;
                if Some(checker.use_binding("flags_loan").map_err(invalid)?) != acquired {
                    return Err(validation("stdio ownership flag query refers to a different descriptor"));
                }
                flag_queries += 1;
                loan_open = true;
            }
            Action::EndFlags => {
                if !loan_open {
                    return Err(validation("stdio ownership has no flag loan to end"));
                }
                checker.exit_scope().map_err(invalid)?;
                loan_open = false;
            }
            Action::Dispose => {
                checker.consume("duplicate", KIND).map_err(invalid)?;
                dispose_attempts += 1;
            }
            Action::ReturnOwner => {
                if Some(checker.move_out("duplicate").map_err(invalid)?) != acquired {
                    return Err(validation("stdio ownership must return the acquired descriptor"));
                }
                returned = true;
            }
        }
    }
    if loan_open || (acquired.is_some() && flag_queries != 1) {
        return Err(validation("stdio ownership must finish its flag query before exiting"));
    }
    checker.exit_scope().map_err(invalid)?;
    Ok(json!({"acquired": acquired.is_some(), "flag_queries": flag_queries,
        "dispose_attempts": dispose_attempts, "returned_owner": returned}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Challenge ownership accounting with omitted, duplicate and too-early disposal or transfer.
    #[test]
    fn rejects_incomplete_or_conflicting_stdio_exits() {
        use Action::{Acquire, BorrowFlags, Dispose, EndFlags, ReturnOwner};

        for path in [
            &[Dispose][..],
            &[Acquire, BorrowFlags, EndFlags],
            &[Acquire, BorrowFlags, Dispose, EndFlags],
            &[Acquire, BorrowFlags, ReturnOwner, EndFlags],
            &[Acquire, BorrowFlags, EndFlags, Dispose, Dispose],
            &[Acquire, BorrowFlags, EndFlags, ReturnOwner, Dispose],
            &[Acquire, ReturnOwner],
        ] {
            assert!(replay(path).is_err());
        }
    }
}
