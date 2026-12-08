#[path = "../../../src/server/live_lease.rs"]
mod live_lease;

use live_lease::{Admission, Error, LeaseLedger, Phase, Reservation, Scope};

fn reserve(ledger: &LeaseLedger, scope: &Scope, invocation: u64) -> Reservation {
    let Admission::Granted(reservation) = ledger.reserve(scope, invocation).unwrap() else {
        panic!("expected an admitted acquisition");
    };
    reservation
}

#[test]
fn transfer_moves_capacity_and_invalidates_each_previous_owner() {
    let (ledger, [source, target]) = LeaseLedger::new(2, [1, 1]);
    let (foreign, [foreign_source, foreign_target]) = LeaseLedger::new(2, [1, 1]);
    let first = reserve(&ledger, &source, 1);
    let started = ledger.start(&first).unwrap();
    let lease = ledger.acquired(&started).unwrap();
    let blocked = reserve(&ledger, &target, 1);
    let pending = ledger.start(&blocked).unwrap();
    assert_eq!(ledger.transfer(&lease, &target).unwrap_err(), Error::Capacity);
    assert_eq!(ledger.transfer(&lease, &foreign_target).unwrap_err(), Error::ForeignScope);
    assert_eq!(foreign.release(&lease), Err(Error::ForeignScope));
    assert_eq!(foreign.claimed(&foreign_source), Ok(0));
    assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(1), Ok(1)));

    ledger.failed(&pending).unwrap();
    assert_eq!(ledger.failed(&pending), Err(Error::WrongPhase));
    let moved = ledger.transfer(&lease, &target).unwrap();
    assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(0), Ok(1)));
    assert_eq!(ledger.release(&lease), Err(Error::StaleLease));
    let returned = ledger.transfer(&moved, &source).unwrap();
    assert_eq!(ledger.release(&moved), Err(Error::StaleLease));
    assert_eq!(ledger.release(&lease), Err(Error::StaleLease));
    ledger.release(&returned).unwrap();
    assert_eq!(ledger.release(&returned), Err(Error::StaleLease));
    assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(0), Ok(0)));
}

#[test]
fn cancellation_retains_pending_and_live_capacity_until_terminal_evidence() {
    let (ledger, [source, target]) = LeaseLedger::new(2, [1, 2]);
    let owner = ledger.acquired(&ledger.start(&reserve(&ledger, &source, 1)).unwrap()).unwrap();
    let target_hold = reserve(&ledger, &target, 1);
    let started = ledger.start(&target_hold).unwrap();
    ledger.close(&target).unwrap();

    assert_eq!(ledger.transfer(&owner, &target).unwrap_err(), Error::ClosedScope);
    assert!(matches!(ledger.reserve(&target, 1), Ok(Admission::Recorded(Phase::Running))));
    assert!(matches!(
        ledger.reserve(&target, 2),
        Ok(Admission::Recorded(Phase::Denied(Error::ClosedScope)))
    ));
    assert_eq!(ledger.abandon(&target_hold), Err(Error::WrongPhase));
    assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(1), Ok(1)));
    let late = ledger.acquired(&started).unwrap();
    assert_eq!(ledger.acquired(&started).unwrap_err(), Error::WrongPhase);
    assert_eq!(ledger.claimed(&target), Ok(1));
    ledger.release(&owner).unwrap();
    ledger.release(&late).unwrap();
    assert_eq!(ledger.claimed(&target), Ok(0));
}

#[test]
fn closing_scope_keeps_an_unstarted_reservation_until_abandonment() {
    let (ledger, [source, target]) = LeaseLedger::new(1, [1, 1]);
    let pending = reserve(&ledger, &source, 1);
    ledger.close(&source).unwrap();
    assert_eq!(ledger.start(&pending).unwrap_err(), Error::ClosedScope);
    assert!(matches!(
        ledger.reserve(&target, 1),
        Ok(Admission::Recorded(Phase::Denied(Error::Capacity)))
    ));
    ledger.abandon(&pending).unwrap();
    assert_eq!(ledger.abandon(&pending), Err(Error::WrongPhase));
    let available = reserve(&ledger, &target, 2);
    ledger.abandon(&available).unwrap();
}

#[test]
fn deferred_transfer_matches_the_bounded_capacity_model() {
    for shared in 1..=5 {
        for target_ceiling in 0..=shared {
            for target_holds in 0..=target_ceiling.min(shared - 1) {
                let (ledger, [source, target]) = LeaseLedger::new(shared, [1, target_ceiling]);
                let ticket = reserve(&ledger, &source, 0);
                let lease = ledger.acquired(&ledger.start(&ticket).unwrap()).unwrap();
                let holds: Vec<_> = (0..target_holds).map(|id| reserve(&ledger, &target, id)).collect();
                let result = ledger.transfer(&lease, &target);
                if target_holds < target_ceiling {
                    let destination_lease = result.unwrap();
                    assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(0), Ok(target_holds + 1)));
                    assert_eq!(ledger.release(&lease), Err(Error::StaleLease));
                    ledger.release(&destination_lease).unwrap();
                } else {
                    assert_eq!(result.unwrap_err(), Error::Capacity);
                    assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(1), Ok(target_holds)));
                    ledger.release(&lease).unwrap();
                }
                for hold in holds {
                    ledger.abandon(&hold).unwrap();
                }
                assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(0), Ok(0)));
            }
        }
    }
}

#[test]
fn cleanup_receipt_recovers_the_exact_transferred_generation() {
    use live_lease::{CleanupSettlement, CloseOutcome};

    let (ledger, [source, target], provider) =
        LeaseLedger::with_cleanup_provider(1, [1, 1], |()| CloseOutcome::Confirmed);
    let (foreign, _, wrong_provider) =
        LeaseLedger::with_cleanup_provider(1, [1, 1], |()| panic!("foreign close callback ran"));
    let acquired = ledger.start(&reserve(&ledger, &source, 1)).unwrap();
    let original = ledger.acquired(&acquired).unwrap();
    let owner = ledger.transfer(&original, &target).unwrap();
    assert_eq!(ledger.begin_cleanup(&original, ()).err(), Some(((), Error::StaleLease)));

    assert_eq!(ledger.release(&owner), Err(Error::CleanupProviderRequired));
    let attempt = ledger.begin_cleanup(&owner, ()).unwrap();
    let (attempt, error) = wrong_provider.close(attempt).err().unwrap();
    assert_eq!(error, Error::WrongCleanupProvider);
    let unknown = attempt.unknown_receipt();
    assert_eq!(ledger.settle_cleanup(&unknown), Ok(CleanupSettlement::Pending));
    assert!(matches!(ledger.reserve(&source, 1), Ok(Admission::Recorded(Phase::Cleaning))));
    assert_eq!(foreign.settle_cleanup(&unknown), Err(Error::ForeignScope));
    assert_eq!(ledger.release(&owner), Err(Error::StaleLease));
    assert_eq!(ledger.transfer(&owner, &source).unwrap_err(), Error::StaleLease);
    assert_eq!(ledger.begin_cleanup(&owner, ()).err(), Some(((), Error::StaleLease)));
    assert_eq!((ledger.claimed(&source), ledger.claimed(&target)), (Ok(0), Ok(1)));

    let terminal = provider.close(attempt).ok().unwrap();
    assert_eq!(ledger.settle_cleanup(&terminal), Ok(CleanupSettlement::Released));
    let newer = reserve(&ledger, &target, 2);
    assert_eq!(ledger.settle_cleanup(&terminal), Ok(CleanupSettlement::Released));
    assert_eq!(ledger.settle_cleanup(&unknown), Ok(CleanupSettlement::Released));
    assert_eq!(ledger.claimed(&target), Ok(1));
    ledger.abandon(&newer).unwrap();
}

#[test]
fn unknown_provider_outcome_never_returns_capacity_or_a_close_right() {
    use live_lease::{CleanupSettlement, CloseOutcome};

    let (ledger, [owner, sibling], provider) =
        LeaseLedger::with_cleanup_provider(1, [1, 1], |()| CloseOutcome::Unknown);
    let acquisition = ledger.start(&reserve(&ledger, &owner, 1)).unwrap();
    let lease = ledger.acquired(&acquisition).unwrap();
    let attempt = ledger.begin_cleanup(&lease, ()).unwrap();
    let unknown = provider.close(attempt).ok().unwrap();
    ledger.close(&owner).unwrap();
    assert_eq!(ledger.settle_cleanup(&unknown), Ok(CleanupSettlement::Pending));
    assert_eq!(ledger.settle_cleanup(&unknown), Ok(CleanupSettlement::Pending));
    assert!(matches!(
        ledger.reserve(&sibling, 2),
        Ok(Admission::Recorded(Phase::Denied(Error::Capacity)))
    ));
    assert_eq!(ledger.begin_cleanup(&lease, ()).err(), Some(((), Error::StaleLease)));
    assert_eq!(ledger.claimed(&owner), Ok(1));
}

#[test]
fn ledger_without_provider_cannot_issue_a_close_attempt() {
    let (ledger, [owner, _]) = LeaseLedger::new(1, [1, 1]);
    let acquisition = ledger.start(&reserve(&ledger, &owner, 1)).unwrap();
    let lease = ledger.acquired(&acquisition).unwrap();

    assert_eq!(ledger.begin_cleanup(&lease, 17).err(), Some((17, Error::CleanupProviderRequired)));
    assert_eq!(ledger.claimed(&owner), Ok(1));
}
