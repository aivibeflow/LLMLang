//! Replay ownership exits for the checked Linux standard-stream source fragment.

use super::{acquisition, AcquisitionAction};
use crate::{hash, validation, Result};
use llmlang_spg::structure::ReceiverMode;
use serde_json::{json, Value};

/// Bind all terminal ownership paths to the exact source and selected conditional providers.
pub(in crate::native_resource) fn check_exits(request: &Value, provider: &Value, cleanup: &Value) -> Result<Value> {
    use AcquisitionAction::*;
    let record = request["source"]["record_impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing standard stream resource pin"))?;
    let flags = Loan(ReceiverMode::Shared);
    let failed_duplicate = replay(record, &[])?;
    let dispose_after_flags = replay(record, &[Acquire, flags, EndLoan, ImplicitCleanup])?;
    let returned = replay(record, &[Acquire, flags, EndLoan, Transfer])?;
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

/// The standard stream profile requires exactly one shared flag query before
/// each acquired descriptor is released or returned.
fn replay(record: &str, actions: &[AcquisitionAction]) -> Result<Value> {
    let trace = acquisition::trace(record, actions)?;
    if trace.acquired && (trace.loans != 1 || !actions.iter().any(|action| {
        matches!(action, AcquisitionAction::Loan(ReceiverMode::Shared))
    })) {
        return Err(validation("stdio ownership requires one shared flag query on the duplicate"));
    }
    Ok(
        json!({"acquired": trace.acquired, "flag_queries": trace.loans,
        "dispose_attempts": trace.cleanup_attempts, "returned_owner": trace.returned}),
    )
}

#[test]
fn rejects_missing_repeated_or_exclusive_flag_query() {
    use AcquisitionAction::*;
    let record = "ab".repeat(32);
    let flags = Loan(ReceiverMode::Shared);
    for path in [
        &[Acquire, Transfer][..],
        &[Acquire, Loan(ReceiverMode::Exclusive), EndLoan, Transfer],
        &[Acquire, flags, EndLoan, flags, EndLoan, ImplicitCleanup],
    ] {
        assert!(replay(&record, path).is_err());
    }
}
