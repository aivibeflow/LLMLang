#[path = "../../../src/server/mediated_read.rs"]
mod mediated_read;
#[path = "../../../src/server/read_quota.rs"]
mod read_quota;

use mediated_read::{
    read, Error, PartialReadError, ReadCompletion, ReadProgressError, ReadResult, ReadWaiter,
    QueuedRead, SyncReadProfile,
};
use read_quota::{Denial, Ledger, ReadState, Scope, Usage};
use std::io::{Cursor, ErrorKind, Read};
use std::sync::Arc;

fn fixture() -> (Arc<Ledger>, Scope, Scope, Scope) {
    let (ledger, root) = Ledger::new(5);
    let child = ledger.child(&root, 3).unwrap();
    let sibling = ledger.child(&root, 5).unwrap();
    (Arc::new(ledger), root, child, sibling)
}

fn start(
    ledger: &Arc<Ledger>,
    scope: &Scope,
    invocation: u64,
    maximum: usize,
) -> (ReadWaiter, ReadCompletion) {
    let mut completion = None;
    let waiter = read(ledger, scope, invocation, maximum, |handle| {
        assert_eq!(handle.maximum(), maximum as u64);
        completion = Some(handle);
    })
    .unwrap();
    (waiter, completion.unwrap())
}

fn assert_usage(ledger: &Ledger, scope: &Scope, held: u64, spent: u64) {
    assert_eq!(ledger.observe(scope), Ok(Usage { held, spent }));
}

#[test]
fn partial_success_charges_the_returned_bytes_at_delivery() {
    let (ledger, root, child, sibling) = fixture();
    let (mut waiter, completion) = start(&ledger, &child, 1, 3);
    assert_eq!(waiter.try_take(), Ok(None));

    // The fixture provider reads ahead, then hands only the API prefix to
    // the adapter. The receipt cannot carry a separate, caller-supplied count.
    let mut transport = Cursor::new(b"abcd");
    let mut buffered = Vec::new();
    assert_eq!(transport.read_to_end(&mut buffered).unwrap(), 4);
    let receipt = completion.terminal(Ok(buffered[..2].to_vec()));
    completion.complete(&receipt).unwrap();

    assert_usage(&ledger, &child, 3, 0);
    assert_usage(&ledger, &root, 3, 0);
    assert!(matches!(
        read(&ledger, &sibling, 1, 3, |_| panic!("denied read started")),
        Err(Error::Recorded(ReadState::Denied(Denial::Capacity)))
    ));

    let result = waiter.try_take().unwrap().unwrap();
    assert_eq!(result.as_ref().as_deref(), Ok(b"ab".as_slice()));
    assert_usage(&ledger, &child, 0, 2);
    assert_usage(&ledger, &root, 0, 2);
    let _next = start(&ledger, &sibling, 2, 3);
}

#[test]
fn completed_error_delivers_and_charges_its_prefix() {
    let (ledger, root, child, _) = fixture();
    let expected: ReadResult = Err(PartialReadError {
        cause: ErrorKind::UnexpectedEof,
        prefix: b"a".to_vec(),
    });
    let mut waiter = read(&ledger, &child, 1, 3, |completion| {
        let mut source = Cursor::new(b"a");
        let mut prefix = Vec::new();
        source.read_to_end(&mut prefix).unwrap();
        let receipt = completion.terminal(Err(PartialReadError {
            cause: ErrorKind::UnexpectedEof,
            prefix,
        }));
        completion.complete(&receipt).unwrap();
    })
    .unwrap();

    assert_usage(&ledger, &root, 3, 0);
    assert_eq!(waiter.try_take().unwrap().unwrap().as_ref(), &expected);
    assert_usage(&ledger, &child, 0, 1);
    assert_usage(&ledger, &root, 0, 1);
}

#[test]
fn cancellation_detaches_the_waiter_but_keeps_the_hold_until_the_receipt() {
    let (ledger, root, child, sibling) = fixture();
    let (waiter, completion) = start(&ledger, &child, 1, 3);
    drop(waiter);

    assert_usage(&ledger, &child, 3, 0);
    assert_usage(&ledger, &root, 3, 0);
    assert!(matches!(
        read(&ledger, &sibling, 1, 3, |_| panic!("provider still pending")),
        Err(Error::Recorded(ReadState::Denied(Denial::Capacity)))
    ));

    let receipt = completion.terminal(Ok(b"ab".to_vec()));
    completion.complete(&receipt).unwrap();
    completion.complete(&receipt).unwrap();
    assert_usage(&ledger, &child, 0, 0);
    assert_usage(&ledger, &root, 0, 0);
    let _new_child_read = start(&ledger, &child, 2, 3);
    assert_usage(&ledger, &root, 3, 0);
}

#[test]
fn cancelling_after_provider_completion_discards_unclaimed_bytes() {
    let (ledger, root, child, _) = fixture();
    let (waiter, completion) = start(&ledger, &child, 1, 3);
    let receipt = completion.terminal(Ok(b"abc".to_vec()));
    completion.complete(&receipt).unwrap();
    assert_usage(&ledger, &root, 3, 0);

    drop(waiter);
    completion.complete(&receipt).unwrap();
    assert_usage(&ledger, &root, 0, 0);
}

#[test]
fn duplicate_receipts_are_idempotent_and_scoped_to_the_invocation() {
    let (ledger, root, child, sibling) = fixture();
    let (mut waiter, completion) = start(&ledger, &child, 1, 3);
    let (_other_waiter, other) = start(&ledger, &sibling, 1, 2);
    let receipt = completion.terminal(Ok(b"ab".to_vec()));
    let conflicting = completion.terminal(Ok(b"xy".to_vec()));

    assert_eq!(other.complete(&receipt), Err(Error::ForeignReceipt));
    completion.complete(&receipt).unwrap();
    completion.complete(&receipt).unwrap();
    assert_eq!(
        completion.complete(&conflicting),
        Err(Error::ConflictingReceipt)
    );
    assert_usage(&ledger, &root, 5, 0);

    assert_eq!(
        waiter.try_take().unwrap().unwrap().as_ref(),
        &Ok(b"ab".to_vec())
    );
    assert_eq!(waiter.try_take(), Err(Error::WaiterFinished));
    completion.complete(&receipt).unwrap();
    assert_eq!(
        completion.complete(&conflicting),
        Err(Error::ConflictingReceipt)
    );
    assert_usage(&ledger, &root, 2, 2);
    assert_usage(&ledger, &sibling, 2, 0);
}

#[test]
fn an_invalid_receipt_proves_neither_delivery_nor_refund() {
    let (ledger, root, child, _) = fixture();
    let (mut waiter, completion) = start(&ledger, &child, 1, 3);
    let invalid = completion.terminal(Ok(b"abcd".to_vec()));
    assert_eq!(completion.complete(&invalid), Err(Error::OversizedResult));
    assert_eq!(waiter.try_take(), Ok(None));
    assert_usage(&ledger, &root, 3, 0);

    drop(waiter);
    assert_eq!(completion.complete(&invalid), Err(Error::OversizedResult));
    assert_usage(&ledger, &root, 3, 0);
}

#[test]
fn a_closed_scope_cannot_submit_a_read_to_the_provider() {
    let (ledger, root, child, _) = fixture();
    ledger.close(&child).unwrap();
    assert!(matches!(
        read(&ledger, &child, 1, 3, |_| panic!("closed scope started")),
        Err(Error::Recorded(ReadState::Denied(Denial::ClosedScope)))
    ));
    assert_usage(&ledger, &root, 0, 0);
}

#[test]
fn synchronous_delivery_exposes_only_the_reported_prefix() {
    let (issuer, mut profile) = SyncReadProfile::new(3, |staging: &mut [u8]| {
        if staging.len() == 2 {
            staging.fill(b'z');
            return Ok(0);
        }
        staging.copy_from_slice(b"abc");
        Err(ReadProgressError { cause: ErrorKind::UnexpectedEof, transferred: 1 })
    });
    let scope = issuer.scope();
    let grant = issuer.issue(scope).unwrap();
    let mut destination = [0xa5; 3];
    let result = profile.read_into(Some(scope), Some(&grant), 1, &mut destination);
    assert_eq!(result, Ok(Err(ReadProgressError {
        cause: ErrorKind::UnexpectedEof,
        transferred: 1,
    })));
    assert_eq!(&destination, b"a\xa5\xa5");
    assert_eq!(issuer.usage(), Usage { held: 0, spent: 1 });

    let mut retry = [0xa5; 3];
    assert_eq!(
        profile.read_into(Some(scope), Some(&grant), 1, &mut retry),
        Err(Error::Recorded(ReadState::Delivered(1))),
    );
    assert_eq!(retry, [0xa5; 3]);

    assert_eq!(profile.read_into(Some(scope), Some(&grant), 2, &mut retry[..2]), Ok(Ok(0)));
    assert_eq!(retry, [0xa5; 3]);
    assert_eq!(issuer.usage(), Usage { held: 0, spent: 1 });
    let observations = issuer.delivery_observer();
    let expected = issuer.observe_deliveries();
    assert_eq!(expected.own, read_quota::ReadTotals { bytes: 1, operations: 2 });
    drop(issuer);
    drop(profile);
    assert_eq!(observations.observe(), expected);
}

#[test]
fn synchronous_delivery_keeps_the_destination_private_on_refusal_or_invalid_progress() {
    let (issuer, mut profile) = SyncReadProfile::new(3, |staging: &mut [u8]| {
        assert_eq!(staging.len(), 3);
        staging.fill(b'x');
        Ok::<_, ReadProgressError<ErrorKind>>(4)
    });
    let scope = issuer.scope();
    let grant = issuer.issue(scope).unwrap();
    let mut too_large = [0xa5; 4];
    assert_eq!(
        profile.read_into(Some(scope), Some(&grant), 1, &mut too_large),
        Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
    );
    assert_eq!(too_large, [0xa5; 4]);
    assert_eq!(issuer.usage(), Usage { held: 0, spent: 0 });

    let mut destination = [0xa5; 3];
    assert_eq!(
        profile.read_into(Some(scope), Some(&grant), 2, &mut destination),
        Err(Error::OversizedResult),
    );
    assert_eq!(destination, [0xa5; 3]);
    assert_eq!(issuer.usage(), Usage { held: 3, spent: 0 });
    assert_eq!(
        profile.read_into(Some(scope), Some(&grant), 3, &mut destination),
        Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
    );
}

#[test]
fn dropping_a_queued_job_proves_no_provider_start() {
    let (ledger, root, child, sibling) = fixture();
    let queued = QueuedRead::new(&ledger, &child, 1, 3).unwrap();
    assert!(matches!(
        QueuedRead::new(&ledger, &sibling, 1, 3),
        Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
    ));
    drop(queued);
    assert_usage(&ledger, &root, 0, 0);
    assert!(matches!(
        QueuedRead::new(&ledger, &child, 1, 3),
        Err(Error::Recorded(ReadState::NeverStarted)),
    ));
}

#[test]
fn invalid_delegated_progress_disables_the_provider_without_a_charge() {
    let (ledger, root, child, sibling) = fixture();
    let queued = QueuedRead::new(&ledger, &child, 1, 3).unwrap();
    assert!(matches!(queued.run(|| Ok(b"abcd".to_vec())), Err(Error::OversizedResult)));
    assert_usage(&ledger, &root, 3, 0);
    assert!(matches!(
        QueuedRead::new(&ledger, &sibling, 1, 1),
        Err(Error::Recorded(ReadState::Denied(Denial::ProviderViolation))),
    ));
}
