//! Ownership replay for terminal paths supplied by a checked acquisition body.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Disposition, Error};
use crate::validation;
use llmlang_spg::structure::ReceiverMode;

#[derive(Clone, Copy)]
pub(crate) enum AcquisitionAction {
    Acquire,
    Loan(ReceiverMode),
    EndLoan,
    ImplicitCleanup,
    Transfer,
}

/// Source-specific admission determines reachability and supplies all exits.
/// The empty trace means the call failed before it acquired any resource.
pub(crate) fn check_acquisition_exits(
    record: &str,
    paths: &[&[AcquisitionAction]],
) -> crate::Result<()> {
    let state = Checker::for_record(record)?;
    let mut joined = state.join(paths.iter().copied(), |arm, path| replay(arm, path).map(drop))
        .map_err(rejected)?.ok_or_else(|| validation("missing acquisition exits"))?;
    joined.exit_scope().map_err(rejected)
}

fn rejected(error: Error) -> crate::ServerError {
    validation(format!("invalid resource acquisition exit: {error:?}"))
}

impl Checker<'_> {
    pub(super) fn for_record(record: &str) -> crate::Result<Self> {
        llmlang_spg::check_hash(record).map_err(validation)?;
        let record = record
            .as_bytes()
            .try_into()
            .map_err(|_| validation("invalid resource pin"))?;
        let mut state = Self {
            record: Some(record),
            ..Self::default()
        };
        state.enter_scope();
        Ok(state)
    }
}

#[derive(Default)]
pub(super) struct Trace {
    pub acquired: bool,
    pub loans: usize,
    pub cleanup_attempts: usize,
    pub returned: bool,
}

pub(super) fn trace(record: &str, path: &[AcquisitionAction]) -> crate::Result<Trace> {
    let mut state = Checker::for_record(record)?;
    let result = replay(&mut state, path).map_err(rejected)?;
    state.exit_scope().map_err(rejected)?;
    Ok(result)
}

fn replay(state: &mut Checker<'_>, path: &[AcquisitionAction]) -> Result<Trace, Error> {
    use AcquisitionAction::*;
    let boundary = AdmittedAcquisition {
        kind: "declared resource",
    };
    let mut trace = Trace::default();
    let mut acquired = None;
    let mut loan_open = false;
    if path.is_empty() {
        state.acquire(&boundary, AcquisitionOutcome::Empty)?;
    }
    for action in path {
        match *action {
            Acquire => {
                state.acquire(&boundary, AcquisitionOutcome::Acquired("owner"))?;
                acquired = Some(state.use_binding("owner")?);
                trace.acquired = true;
            }
            Loan(mode) => {
                if loan_open {
                    return Err(Error::ConflictingLoan);
                }
                state.enter_scope();
                state.borrow("owner", "inspection", mode)?;
                if Some(state.use_binding("inspection")?) != acquired {
                    return Err(Error::Unavailable);
                }
                loan_open = true;
                trace.loans += 1;
            }
            EndLoan => {
                if !loan_open {
                    return Err(Error::ConflictingLoan);
                }
                state.exit_scope()?;
                loan_open = false;
            }
            ImplicitCleanup => {
                let id = acquired.ok_or(Error::Unavailable)?;
                state.finish("owner", id, Disposition::Consumed)?;
                trace.cleanup_attempts += 1;
            }
            Transfer => {
                if Some(state.move_out("owner")?) != acquired {
                    return Err(Error::Unavailable);
                }
                trace.returned = true;
            }
        }
    }
    if loan_open {
        return Err(Error::ConflictingLoan);
    }
    Ok(trace)
}

#[test]
fn acquisition_exits_reject_incomplete_or_conflicting_paths() {
    use AcquisitionAction::*;
    use ReceiverMode::*;
    let record = "ab".repeat(32);
    let success = &[Acquire, Loan(Shared), EndLoan, Transfer];
    // A pending caller can require cleanup but cannot claim it happened.
    assert_eq!(pending_exit(&record, &success[..3]).unwrap()["action"], "requires_cleanup");
    assert!(pending_exit(&record, &[Acquire, ImplicitCleanup]).is_err());
    assert!(pending_exit(&record, &[Acquire, Loan(Shared)]).is_err());
    check_acquisition_exits(
        &record,
        &[
            &[],
            &[Acquire, Loan(Exclusive), EndLoan, ImplicitCleanup],
            success,
        ],
    )
    .unwrap();
    assert!(check_acquisition_exits(&record, &[]).is_err());
    assert!(check_acquisition_exits("invalid", &[success]).is_err());
    for malformed in [
        &[Transfer][..],
        &[ImplicitCleanup],
        &[Acquire],
        &[Acquire, Acquire, Transfer],
        &[Acquire, Loan(Owned), EndLoan, Transfer],
        &[Acquire, Loan(Shared), ImplicitCleanup, EndLoan],
        &[Acquire, Loan(Exclusive), Transfer, EndLoan],
        &[Acquire, EndLoan, Transfer],
        &[Acquire, Loan(Shared)],
        &[Acquire, Transfer, ImplicitCleanup],
        &[Acquire, ImplicitCleanup, Transfer],
        &[Acquire, ImplicitCleanup, ImplicitCleanup],
    ] {
        assert!(check_acquisition_exits(&record, &[success, malformed]).is_err());
    }
}
