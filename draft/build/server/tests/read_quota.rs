#[path = "../../../src/server/read_quota.rs"]
mod read_quota;

use read_quota::{
    Admission, Denial, Error, Ledger, ReadObservation, ReadState, ReadTotals, Reservation, Scope,
    Usage,
};
use std::sync::{Arc, Barrier};

fn reserve(ledger: &Ledger, scope: &Scope, invocation: u64, maximum: u64) -> Reservation {
    match ledger.reserve(scope, invocation, maximum).unwrap() {
        Admission::Granted(reservation) => reservation,
        other => panic!("expected a new reservation, got {other:?}"),
    }
}

fn recorded(ledger: &Ledger, scope: &Scope, invocation: u64, maximum: u64) -> ReadState {
    match ledger.reserve(scope, invocation, maximum).unwrap() {
        Admission::Recorded(outcome) => outcome,
        other => panic!("expected a recorded outcome, got {other:?}"),
    }
}

fn usage(ledger: &Ledger, scope: &Scope, held: u64, spent: u64) {
    assert_eq!(ledger.observe(scope), Ok(Usage { held, spent }));
}

#[test]
fn partial_success_and_error_charge_only_the_delivered_prefix() {
    let results: [Result<&[u8], &[u8]>; 2] = [Ok(b"ab"), Err(b"ab")];
    for result in results {
        let (ledger, root) = Ledger::new(5);
        let group = ledger.child(&root, 4).unwrap();
        let first = ledger.child(&group, 3).unwrap();
        let second = ledger.child(&root, 3).unwrap();

        let reservation = reserve(&ledger, &first, 1, 3);
        usage(&ledger, &first, 3, 0);
        usage(&ledger, &group, 3, 0);
        usage(&ledger, &root, 3, 0);
        assert_eq!(
            recorded(&ledger, &second, 1, 3),
            ReadState::Denied(Denial::Capacity)
        );
        usage(&ledger, &second, 0, 0);

        let running = ledger.start(&reservation).unwrap();
        // The simulated provider received three bytes and exposed a prefix,
        // carried either by success or by an error with partial progress.
        let received = b"abc";
        assert_eq!(running.maximum, received.len() as u64);
        let delivered = result.unwrap_or_else(|prefix| prefix);
        assert!(received.starts_with(delivered));
        ledger.confirm(&running, delivered.len() as u64).unwrap();
        for scope in [&first, &group, &root] {
            usage(&ledger, scope, 0, 2);
        }

        assert_eq!(
            recorded(&ledger, &second, 1, 3),
            ReadState::Denied(Denial::Capacity)
        );
        let _sibling = reserve(&ledger, &second, 2, 3);
        usage(&ledger, &root, 3, 2);
    }
}

#[test]
fn a_local_or_intermediate_refusal_leaves_the_entire_path_unmodified() {
    let (ledger, root) = Ledger::new(8);
    let group = ledger.child(&root, 3).unwrap();
    let small = ledger.child(&group, 1).unwrap();
    let larger = ledger.child(&group, 7).unwrap();
    for (scope, maximum) in [(&small, 2), (&larger, 4)] {
        assert_eq!(
            recorded(&ledger, scope, 1, maximum),
            ReadState::Denied(Denial::Capacity)
        );
    }
    for scope in [&root, &group, &small, &larger] {
        usage(&ledger, scope, 0, 0);
    }
    let _allowed = reserve(&ledger, &larger, 2, 3);
    usage(&ledger, &root, 3, 0);
    usage(&ledger, &group, 3, 0);
    usage(&ledger, &small, 0, 0);
    usage(&ledger, &larger, 3, 0);
}

#[test]
fn cancellation_needs_proof_that_the_provider_never_started() {
    let (ledger, root) = Ledger::new(5);
    let group = ledger.child(&root, 5).unwrap();
    let child = ledger.child(&group, 5).unwrap();
    let sibling = ledger.child(&root, 5).unwrap();
    let held = reserve(&ledger, &child, 1, 5);

    ledger.close(&group).unwrap();
    assert_eq!(ledger.start(&held).unwrap_err(), Error::ClosedScope);
    assert_eq!(
        recorded(&ledger, &child, 2, 0),
        ReadState::Denied(Denial::ClosedScope)
    );
    assert_eq!(
        recorded(&ledger, &sibling, 1, 1),
        ReadState::Denied(Denial::Capacity)
    );
    usage(&ledger, &root, 5, 0);

    ledger.abandon(&held).unwrap();
    ledger.abandon(&held).unwrap();
    assert_eq!(recorded(&ledger, &child, 1, 5), ReadState::NeverStarted);
    for scope in [&root, &group, &child] {
        usage(&ledger, scope, 0, 0);
    }
    let _sibling = reserve(&ledger, &sibling, 2, 5);
    usage(&ledger, &root, 5, 0);
}

#[test]
fn cancellation_of_a_running_read_keeps_the_hold_until_terminal_discard() {
    let (ledger, root) = Ledger::new(5);
    let child = ledger.child(&root, 5).unwrap();
    let sibling = ledger.child(&root, 5).unwrap();
    let held = reserve(&ledger, &child, 1, 3);
    let running = ledger.start(&held).unwrap();

    ledger.close(&child).unwrap();
    assert_eq!(
        ledger.abandon(&held),
        Err(Error::InvalidTransition(ReadState::Running))
    );
    assert_eq!(recorded(&ledger, &child, 1, 3), ReadState::Running);
    assert_eq!(
        recorded(&ledger, &child, 2, 0),
        ReadState::Denied(Denial::ClosedScope)
    );
    let _sibling = reserve(&ledger, &sibling, 1, 2);
    usage(&ledger, &child, 3, 0);
    usage(&ledger, &root, 5, 0);

    ledger.discard(&running).unwrap();
    ledger.discard(&running).unwrap();
    assert_eq!(ledger.confirm(&running, 0), Err(Error::ConflictingReceipt));
    assert_eq!(recorded(&ledger, &child, 1, 3), ReadState::Discarded);
    usage(&ledger, &child, 0, 0);
    usage(&ledger, &root, 2, 0);
    let _next = reserve(&ledger, &sibling, 2, 3);
}

#[test]
fn retries_neither_start_twice_nor_settle_another_invocation() {
    let (ledger, root) = Ledger::new(5);
    let held = reserve(&ledger, &root, 1, 3);
    assert_eq!(recorded(&ledger, &root, 1, 3), ReadState::Held);
    assert!(matches!(
        ledger.reserve(&root, 1, 2),
        Err(Error::ConflictingRequest)
    ));
    let running = ledger.start(&held).unwrap();
    assert_eq!(
        ledger.start(&held).unwrap_err(),
        Error::InvalidTransition(ReadState::Running)
    );
    let successor = reserve(&ledger, &root, 2, 2);
    let successor = ledger.start(&successor).unwrap();

    let (foreign_ledger, foreign_root) = Ledger::new(3);
    let foreign = reserve(&foreign_ledger, &foreign_root, 1, 3);
    let foreign = foreign_ledger.start(&foreign).unwrap();
    assert_eq!(ledger.confirm(&foreign, 2), Err(Error::ForeignScope));

    ledger.confirm(&running, 2).unwrap();
    ledger.confirm(&running, 2).unwrap();
    assert_eq!(ledger.confirm(&running, 0), Err(Error::ConflictingReceipt));
    assert_eq!(recorded(&ledger, &root, 1, 3), ReadState::Delivered(2));
    assert_eq!(recorded(&ledger, &root, 2, 2), ReadState::Running);
    usage(&ledger, &root, 2, 2);
    usage(&foreign_ledger, &foreign_root, 3, 0);

    ledger.confirm(&successor, 1).unwrap();
    usage(&ledger, &root, 0, 3);
}

#[test]
fn over_delivery_retains_the_hold_and_disables_admission_for_the_provider() {
    let (ledger, root) = Ledger::new(u64::MAX);
    let reservation = reserve(&ledger, &root, 1, u64::MAX - 1);
    let running = ledger.start(&reservation).unwrap();
    let pending = reserve(&ledger, &root, 2, 1);

    for _ in 0..2 {
        assert_eq!(
            ledger.confirm(&running, u64::MAX),
            Err(Error::ProviderViolation)
        );
    }
    assert_eq!(ledger.confirm(&running, 0), Err(Error::ConflictingReceipt));
    assert_eq!(
        recorded(&ledger, &root, 1, u64::MAX - 1),
        ReadState::ProviderViolation(u64::MAX)
    );
    assert_eq!(
        recorded(&ledger, &root, 3, 0),
        ReadState::Denied(Denial::ProviderViolation)
    );
    assert_eq!(ledger.start(&pending).unwrap_err(), Error::ProviderViolation);
    ledger.abandon(&pending).unwrap();
    usage(&ledger, &root, u64::MAX - 1, 0);
}

#[test]
fn concurrent_siblings_cannot_overcommit_the_parent() {
    let (ledger, root) = Ledger::new(5);
    let first = ledger.child(&root, 3).unwrap();
    let second = ledger.child(&root, 3).unwrap();
    let ready = Barrier::new(2);
    let (left, right) = std::thread::scope(|threads| {
        let left = threads.spawn(|| {
            ready.wait();
            ledger.reserve(&first, 1, 3).unwrap()
        });
        let right = threads.spawn(|| {
            ready.wait();
            ledger.reserve(&second, 1, 3).unwrap()
        });
        (left.join().unwrap(), right.join().unwrap())
    });
    let held = match (left, right) {
        (Admission::Granted(held), Admission::Recorded(ReadState::Denied(Denial::Capacity)))
        | (Admission::Recorded(ReadState::Denied(Denial::Capacity)), Admission::Granted(held)) => {
            held
        }
        outcomes => panic!("expected one new reservation, got {outcomes:?}"),
    };
    usage(&ledger, &root, 3, 0);

    let running = ledger.start(&held).unwrap();
    std::thread::scope(|threads| {
        let left = threads.spawn(|| {
            ready.wait();
            ledger.confirm(&running, 2).unwrap();
        });
        let right = threads.spawn(|| {
            ready.wait();
            ledger.confirm(&running, 2).unwrap();
        });
        left.join().unwrap();
        right.join().unwrap();
    });
    usage(&ledger, &root, 0, 2);
}

#[test]
fn abandoning_and_starting_the_same_hold_are_mutually_exclusive() {
    let (ledger, root) = Ledger::new(3);
    let held = reserve(&ledger, &root, 1, 3);
    let ready = Barrier::new(2);
    let (started, abandoned) = std::thread::scope(|threads| {
        let started = threads.spawn(|| {
            ready.wait();
            ledger.start(&held)
        });
        let abandoned = threads.spawn(|| {
            ready.wait();
            ledger.abandon(&held)
        });
        (started.join().unwrap(), abandoned.join().unwrap())
    });
    match (started, abandoned) {
        (Ok(running), Err(Error::InvalidTransition(ReadState::Running))) => {
            usage(&ledger, &root, 3, 0);
            ledger.confirm(&running, 2).unwrap();
            usage(&ledger, &root, 0, 2);
        }
        (Err(Error::InvalidTransition(ReadState::NeverStarted)), Ok(())) => {
            usage(&ledger, &root, 0, 0);
        }
        outcomes => panic!("expected start or abandonment to win, got {outcomes:?}"),
    }
}

#[test]
fn retiring_the_provider_root_refuses_starts_and_keeps_running_receipts() {
    let (ledger, root) = Ledger::new(5);
    let child = ledger.child(&root, 5).unwrap();
    let first = reserve(&ledger, &child, 1, 3);
    let running = ledger.start(&first).unwrap();
    let held = reserve(&ledger, &child, 2, 2);

    ledger.retirement(&root).unwrap().retire();
    assert_eq!(ledger.start(&held).unwrap_err(), Error::ClosedScope);
    assert_eq!(
        recorded(&ledger, &child, 3, 0),
        ReadState::Denied(Denial::ClosedScope)
    );
    ledger.abandon(&held).unwrap();
    ledger.confirm(&running, 2).unwrap();
    usage(&ledger, &child, 0, 2);
    usage(&ledger, &root, 0, 2);
}

#[test]
fn retiring_a_subtree_preserves_its_running_hold_against_siblings() {
    let (ledger, root) = Ledger::new(5);
    let branch = ledger.child(&root, 5).unwrap();
    let nested = ledger.child(&branch, 5).unwrap();
    let sibling = ledger.child(&root, 5).unwrap();
    let running = ledger.start(&reserve(&ledger, &nested, 1, 3)).unwrap();

    ledger.retirement(&branch).unwrap().retire();
    assert_eq!(recorded(&ledger, &nested, 2, 1), ReadState::Denied(Denial::ClosedScope));
    assert_eq!(recorded(&ledger, &sibling, 1, 3), ReadState::Denied(Denial::Capacity));
    usage(&ledger, &root, 3, 0);

    ledger.confirm(&running, 2).unwrap();
    let sibling_read = ledger.start(&reserve(&ledger, &sibling, 2, 3)).unwrap();
    ledger.confirm(&sibling_read, 3).unwrap();
    usage(&ledger, &branch, 0, 2);
    usage(&ledger, &sibling, 0, 3);
    usage(&ledger, &root, 0, 5);
}

#[test]
fn observes_own_and_subtree_deliveries_without_counting_discarded_results() {
    let (ledger, root) = Ledger::new(6);
    let ledger = Arc::new(ledger);
    let (_foreign, foreign_scope) = Ledger::new(6);
    assert!(matches!(ledger.delivery_observer(&foreign_scope), Err(Error::ForeignScope)));
    let group = ledger.child(&root, 5).unwrap();
    let first = ledger.child(&group, 3).unwrap();
    let second = ledger.child(&group, 2).unwrap();

    let local = ledger.start(&reserve(&ledger, &root, 1, 1)).unwrap();
    ledger.confirm(&local, 1).unwrap();
    let data = ledger.start(&reserve(&ledger, &first, 1, 3)).unwrap();
    ledger.confirm(&data, 2).unwrap();
    ledger.confirm(&data, 2).unwrap();
    assert_eq!(ledger.discard(&data), Err(Error::ConflictingReceipt));

    let eof = ledger.start(&reserve(&ledger, &second, 1, 1)).unwrap();
    ledger.confirm(&eof, 0).unwrap();
    let discarded = ledger.start(&reserve(&ledger, &second, 2, 1)).unwrap();
    ledger.discard(&discarded).unwrap();
    ledger.discard(&discarded).unwrap();

    let own_root = ReadTotals { bytes: 1, operations: 1 };
    let own_first = ReadTotals { bytes: 2, operations: 1 };
    let own_second = ReadTotals { bytes: 0, operations: 1 };
    for (scope, own, subtree) in [
        (&root, own_root, ReadTotals { bytes: 3, operations: 3 }),
        (&group, ReadTotals::default(), ReadTotals { bytes: 2, operations: 2 }),
        (&first, own_first, own_first),
        (&second, own_second, own_second),
    ] {
        assert_eq!(
            ledger.delivery_observer(scope).unwrap().observe(),
            ReadObservation { own, subtree },
        );
    }
}

#[test]
fn revoked_nested_partitions_return_only_proven_free_capacity() {
    let (ledger, root) = Ledger::new(8);
    let middle = ledger.child(&root, 6).unwrap();
    let outside = ledger.child(&root, 8).unwrap();
    let outer = ledger.partition(&middle, 5).unwrap();
    let inner = ledger.partition(&outer, 4).unwrap();
    let leaf = ledger.child(&inner, 4).unwrap();

    let (other, unrelated) = Ledger::new(8);
    assert!(matches!(ledger.partition(&unrelated, 1), Err(Error::ForeignScope)));
    assert_eq!(other.close(&outer), Err(Error::ForeignScope));
    assert!(matches!(ledger.partition(&middle, 2), Err(Error::PartitionCapacity)));
    assert_eq!(recorded(&ledger, &outside, 1, 4), ReadState::Denied(Denial::Capacity));
    usage(&ledger, &root, 0, 0);

    let spent = ledger.start(&reserve(&ledger, &leaf, 1, 2)).unwrap();
    ledger.confirm(&spent, 2).unwrap();
    let pending = ledger.start(&reserve(&ledger, &leaf, 2, 2)).unwrap();
    usage(&ledger, &root, 2, 2);
    ledger.close(&outer).unwrap();
    ledger.close(&outer).unwrap();
    assert_eq!(recorded(&ledger, &leaf, 3, 0), ReadState::Denied(Denial::ClosedScope));
    assert_eq!(recorded(&ledger, &outside, 2, 5), ReadState::Denied(Denial::Capacity));
    let outside_hold = reserve(&ledger, &outside, 3, 4);

    ledger.confirm(&pending, 1).unwrap();
    ledger.confirm(&pending, 1).unwrap();
    ledger.close(&outer).unwrap();
    usage(&ledger, &outer, 0, 3);
    usage(&ledger, &root, 4, 3);
    ledger.abandon(&outside_hold).unwrap();
    assert_eq!(recorded(&ledger, &outside, 4, 6), ReadState::Denied(Denial::Capacity));
    let remaining = reserve(&ledger, &outside, 5, 5);
    ledger.abandon(&remaining).unwrap();

    let fresh = ledger.partition(&middle, 3).unwrap();
    assert!(!fresh.same_lifetime(&outer));
    assert_eq!(ledger.check_scope_open(&outer), Err(Error::ClosedScope));
}

#[test]
fn an_open_partition_keeps_its_refunds_local_until_retired() {
    let (ledger, root) = Ledger::new(5);
    let partition = ledger.partition(&root, 4).unwrap();
    let sibling = ledger.child(&root, 5).unwrap();
    let pending = ledger.start(&reserve(&ledger, &partition, 1, 4)).unwrap();
    ledger.discard(&pending).unwrap();
    usage(&ledger, &root, 0, 0);
    assert_eq!(recorded(&ledger, &sibling, 1, 2), ReadState::Denied(Denial::Capacity));
    ledger.retirement(&partition).unwrap().retire();
    let available = reserve(&ledger, &sibling, 2, 5);
    ledger.abandon(&available).unwrap();
    usage(&ledger, &root, 0, 0);
}

#[test]
fn reserved_capacity_matches_the_bounded_reclamation_model() {
    fn available(ledger: &Ledger, sibling: &Scope, invocation: u64, expected: u64) {
        let held = reserve(ledger, sibling, invocation, expected);
        assert_eq!(recorded(ledger, sibling, invocation + 1, 1), ReadState::Denied(Denial::Capacity));
        ledger.abandon(&held).unwrap();
    }

    for cap in 1..=6 {
        for delegated in 1..=cap {
            for spent in 0..=delegated {
                for outstanding in 0..=delegated - spent {
                    for delivered in 0..=outstanding {
                        let (ledger, root) = Ledger::new(cap);
                        let partition = ledger.partition(&root, delegated).unwrap();
                        let sibling = ledger.child(&root, cap).unwrap();
                        let completed = ledger.start(&reserve(&ledger, &partition, 1, spent)).unwrap();
                        ledger.confirm(&completed, spent).unwrap();
                        let pending = ledger.start(&reserve(&ledger, &partition, 2, outstanding)).unwrap();

                        available(&ledger, &sibling, 1, cap - delegated);
                        ledger.close(&partition).unwrap();
                        available(&ledger, &sibling, 3, cap - spent - outstanding);
                        ledger.confirm(&pending, delivered).unwrap();
                        ledger.close(&partition).unwrap();
                        available(&ledger, &sibling, 5, cap - spent - delivered);
                    }
                }
            }
        }
    }
}

#[test]
fn parent_revocation_is_scoped_to_the_issued_partition_lifetime() {
    let (ledger, root) = Ledger::new(6);
    let child = ledger.partition(&root, 4).unwrap();
    let nested = ledger.partition(&child, 3).unwrap();
    let sibling = ledger.child(&root, 6).unwrap();
    let (other, other_root) = Ledger::new(6);
    let foreign = other.partition(&other_root, 4).unwrap();
    let queued = reserve(&ledger, &nested, 1, 3);

    for (parent, target) in [(&root, &nested), (&root, &sibling), (&sibling, &child)] {
        assert_eq!(ledger.revoke_partition(parent, target), Err(Error::PartitionNotOwned));
    }
    assert_eq!(ledger.revoke_partition(&root, &foreign), Err(Error::ForeignScope));
    assert_eq!(ledger.revoke_partition(&root, &child), Ok(()));
    assert_eq!(ledger.revoke_partition(&root, &child), Ok(()));
    assert_eq!(ledger.start(&queued).unwrap_err(), Error::ClosedScope);
    assert_eq!(recorded(&ledger, &sibling, 1, 4), ReadState::Denied(Denial::Capacity));
    let proven_free = reserve(&ledger, &sibling, 2, 3);
    ledger.abandon(&proven_free).unwrap();

    ledger.abandon(&queued).unwrap();
    ledger.abandon(&queued).unwrap();
    usage(&ledger, &root, 0, 0);
    let replacement = ledger.partition(&root, 4).unwrap();
    assert_eq!(ledger.revoke_partition(&root, &child), Ok(()));
    assert_eq!(ledger.check_scope_open(&replacement), Ok(()));
    assert_eq!(recorded(&ledger, &sibling, 3, 3), ReadState::Denied(Denial::Capacity));
    ledger.abandon(&reserve(&ledger, &replacement, 1, 4)).unwrap();
}
