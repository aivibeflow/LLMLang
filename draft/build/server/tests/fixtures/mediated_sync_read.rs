use mediated_read::{read, Error, ReadCompletion, ReadProgressError, ReadWaiter, SyncReadProfile};
use read_quota::{Denial, Ledger, ReadObservation, ReadState, ReadTotals, Scope, Usage};
use std::cell::Cell;
use std::sync::Arc;

fn open_input() -> File {
    open(b"mediated-input", OpenOptions {
        access: FileAccess::ReadOnly,
        creation: FileCreation::OpenExisting,
        truncate: false,
        append: false,
    }).unwrap()
}

// The existing synchronous provider supplies the exact transferred count on
// early EOF. Only that prefix is eligible to cross the delivery boundary.
fn native_read(file: &mut File, buffer: &mut [u8]) -> Result<usize, ReadProgressError<IoError>> {
    read_exact(file, buffer)
        .map(|()| buffer.len())
        .map_err(|error| ReadProgressError {
            cause: error.cause,
            transferred: usize::try_from(error.transferred).unwrap(),
        })
}

fn usage(ledger: &Ledger, scope: &Scope, held: u64, spent: u64) {
    assert_eq!(ledger.observe(scope), Ok(Usage { held, spent }));
}

fn root_deliveries(bytes: u64, operations: u128) -> ReadObservation {
    let totals = ReadTotals { bytes, operations };
    ReadObservation { own: totals, subtree: totals }
}

#[test]
fn scoped_sync_read_profile() {
    let mut input = open_input();
    let provider_calls = Cell::new(0);
    let (issuer, mut profile) = SyncReadProfile::new(8, |staging: &mut [u8]| {
        provider_calls.set(provider_calls.get() + 1);
        native_read(&mut input, staging)
    });
    let (other_issuer, _) = SyncReadProfile::new(
        8,
        |_: &mut [u8]| -> Result<usize, ReadProgressError<IoError>> {
            panic!("unrelated provider must not run")
        },
    );
    let unrelated = other_issuer.scope();
    let other_grant = other_issuer.issue(unrelated).unwrap();
    let scope = issuer.scope();
    let mut normal = [0xa5; 2];

    assert_eq!(issuer.issue(unrelated).err(), Some(Error::ScopeMismatch));
    assert_eq!(profile.read_into(None, None, 1, &mut normal), Err(Error::ScopeUnavailable));
    assert_eq!(
        profile.read_into(Some(unrelated), Some(&other_grant), 1, &mut normal),
        Err(Error::ScopeMismatch),
    );
    assert_eq!(
        profile.read_into(Some(scope), Some(&other_grant), 1, &mut normal),
        Err(Error::ScopeUnauthorized),
    );
    assert_eq!(
        profile.read_into(Some(scope), None, 1, &mut normal),
        Err(Error::ScopeUnauthorized),
    );
    assert_eq!(provider_calls.get(), 0);
    assert_eq!(normal, [0xa5; 2]);
    assert_eq!(issuer.usage(), Usage { held: 0, spent: 0 });
    assert_eq!(issuer.observe_deliveries(), root_deliveries(0, 0));
    assert_eq!(other_issuer.usage(), Usage { held: 0, spent: 0 });

    let active = scope.clone();
    let grant = issuer.issue(&active).unwrap();
    assert_eq!(profile.read_into(Some(&active), Some(&grant), 1, &mut normal), Ok(Ok(2)));
    assert_eq!(&normal, b"\x00\xff");
    assert_eq!(issuer.usage(), Usage { held: 0, spent: 2 });
    assert_eq!(issuer.observe_deliveries(), root_deliveries(2, 1));

    let mut short = [0xa5; 4];
    assert_eq!(
        profile.read_into(Some(&active), Some(&grant), 2, &mut short),
        Ok(Err(ReadProgressError { cause: IoError::UnexpectedEof, transferred: 3 })),
    );
    assert_eq!(&short, b"ABC\xa5");
    assert_eq!(issuer.usage(), Usage { held: 0, spent: 5 });

    assert_eq!(issuer.observe_deliveries(), root_deliveries(5, 2));
    let mut eof = [0xa5; 2];
    assert_eq!(
        profile.read_into(Some(&active), Some(&grant), 3, &mut eof),
        Ok(Err(ReadProgressError { cause: IoError::UnexpectedEof, transferred: 0 })),
    );
    assert_eq!(eof, [0xa5; 2]);
    assert_eq!(issuer.observe_deliveries(), root_deliveries(5, 3));

    issuer.revoke().unwrap();
    assert_eq!(issuer.issue(&active).err(), Some(Error::Quota(read_quota::Error::ClosedScope)));
    let mut expired = [0xa5; 2];
    assert_eq!(
        profile.read_into(Some(&active), Some(&grant), 4, &mut expired),
        Err(Error::Recorded(ReadState::Denied(Denial::ClosedScope))),
    );
    assert_eq!(provider_calls.get(), 3);
    assert_eq!(expired, [0xa5; 2]);
    assert_eq!(issuer.usage(), Usage { held: 0, spent: 5 });
    assert_eq!(issuer.observe_deliveries(), root_deliveries(5, 3));
}

#[test]
fn nested_shared_scopes_charge_their_own_deliveries_and_keep_siblings_eligible() {
    let mut input = open_input();
    let provider_calls = Cell::new(0);
    let (root, mut profile) = SyncReadProfile::new(5, |staging: &mut [u8]| {
        provider_calls.set(provider_calls.get() + 1);
        native_read(&mut input, staging)
    });
    let branch = root.shared_child(3).unwrap();
    let nested = branch.shared_child(4).unwrap();
    let sibling = root.shared_child(5).unwrap();
    let nested_scope = nested.scope().clone();
    let nested_grant = nested.issue(&nested_scope).unwrap();
    let sibling_scope = sibling.scope();
    let sibling_grant = sibling.issue(sibling_scope).unwrap();
    let branch_observer = branch.delivery_observer();
    let nested_observer = nested.delivery_observer();

    let mut untouched = [0xa5; 4];
    assert_eq!(
        profile.read_into(Some(&nested_scope), Some(&sibling_grant), 1, &mut untouched),
        Err(Error::ScopeUnauthorized),
    );
    assert_eq!(
        profile.read_into(Some(&nested_scope), Some(&nested_grant), 1, &mut untouched),
        Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
    );
    assert_eq!(provider_calls.get(), 0);
    assert_eq!(untouched, [0xa5; 4]);

    // Invocation numbers are local to the exact requester scope. Both of
    // these deliveries are invocation 2 and settle independently.
    let mut first = [0xa5; 2];
    assert_eq!(
        profile.read_into(Some(&nested_scope), Some(&nested_grant), 2, &mut first),
        Ok(Ok(2)),
    );
    assert_eq!(&first, b"\x00\xff");
    let mut next = [0xa5; 1];
    assert_eq!(
        profile.read_into(Some(sibling_scope), Some(&sibling_grant), 2, &mut next),
        Ok(Ok(1)),
    );
    assert_eq!(&next, b"A");
    let branch_snapshot = ReadObservation {
        own: ReadTotals::default(),
        subtree: ReadTotals { bytes: 2, operations: 1 },
    };
    assert_eq!(branch_observer.observe(), branch_snapshot);
    assert_eq!(nested_observer.observe(), root_deliveries(2, 1));

    let mut beyond_root = [0xa5; 3];
    assert_eq!(
        profile.read_into(Some(sibling_scope), Some(&sibling_grant), 3, &mut beyond_root),
        Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
    );
    assert_eq!(beyond_root, [0xa5; 3]);

    drop(branch);
    assert_eq!(
        nested.issue(&nested_scope).err(),
        Some(Error::Quota(read_quota::Error::ClosedScope)),
    );
    assert_eq!(
        profile.read_into(Some(&nested_scope), Some(&nested_grant), 3, &mut next),
        Err(Error::Recorded(ReadState::Denied(Denial::ClosedScope))),
    );
    assert_eq!(&next, b"A");
    assert_eq!(provider_calls.get(), 2);

    let mut remaining = [0xa5; 2];
    assert_eq!(
        profile.read_into(Some(sibling_scope), Some(&sibling_grant), 4, &mut remaining),
        Ok(Ok(2)),
    );
    assert_eq!(&remaining, b"BC");
    assert_eq!(provider_calls.get(), 3);
    assert_eq!(branch_observer.observe(), branch_snapshot);
    assert_eq!(nested_observer.observe(), root_deliveries(2, 1));
    assert_eq!(sibling.observe_deliveries(), root_deliveries(3, 2));
    assert_eq!(root.observe_deliveries(), ReadObservation {
        own: ReadTotals::default(),
        subtree: ReadTotals { bytes: 5, operations: 3 },
    });
}

fn admit_delegated_read(
    ledger: &Arc<Ledger>,
    scope: &Scope,
    invocation: u64,
    maximum: usize,
) -> (ReadWaiter, ReadCompletion) {
    let mut provider = None;
    let waiter = read(ledger, scope, invocation, maximum, |completion| {
        provider = Some(completion);
    }).unwrap();
    (waiter, provider.unwrap())
}

fn complete_on_blocking_worker(provider: ReadCompletion) {
    use managed_executor::{task_offload_i64, task_run_pair_i64};

    let host = std::thread::current().id();
    let outcome = task_run_pair_i64(
        async move {
            task_offload_i64(move || {
                assert_ne!(std::thread::current().id(), host);
                let mut file = open_input();
                let maximum = usize::try_from(provider.maximum()).unwrap();
                let mut staging = vec![0; maximum];
                assert_eq!(native_read(&mut file, &mut staging), Ok(maximum));
                let receipt = provider.terminal(Ok(staging));
                provider.complete(&receipt).unwrap();
                provider.complete(&receipt).unwrap();
                17i64
            }).await.unwrap().value
        },
        async { 23 },
    ).unwrap();
    assert_eq!((outcome.first, outcome.second), (17, 23));
}

#[test]
fn delegated_receipts_remain_attributed_to_the_originating_scope() {
    let (ledger, root) = Ledger::new(5);
    let ledger = Arc::new(ledger);
    let child = ledger.child(&root, 5).unwrap();
    let parent_observer = ledger.delivery_observer(&root).unwrap();
    let child_observer = ledger.delivery_observer(&child).unwrap();

    let (mut waiter, provider) = admit_delegated_read(&ledger, &child, 1, 3);
    assert_eq!(waiter.try_take(), Ok(None));
    complete_on_blocking_worker(provider);
    assert_eq!(child_observer.observe(), root_deliveries(0, 0));
    assert_eq!(parent_observer.observe(), root_deliveries(0, 0));
    usage(&ledger, &child, 3, 0);

    assert_eq!(
        waiter.try_take().unwrap().unwrap().as_ref().as_deref(),
        Ok(b"\x00\xffA".as_slice()),
    );
    let parent_deliveries = ReadObservation {
        own: ReadTotals::default(),
        subtree: ReadTotals { bytes: 3, operations: 1 },
    };
    assert_eq!(child_observer.observe(), root_deliveries(3, 1));
    assert_eq!(parent_observer.observe(), parent_deliveries);

    let (cancelled, provider) = admit_delegated_read(&ledger, &child, 2, 2);
    drop(cancelled);
    ledger.close(&child).unwrap();
    usage(&ledger, &child, 2, 3);
    assert_eq!(
        read(&ledger, &child, 3, 1, |_| panic!("closed scope started another read")).err(),
        Some(Error::Recorded(ReadState::Denied(Denial::ClosedScope))),
    );

    complete_on_blocking_worker(provider);
    usage(&ledger, &child, 0, 3);
    assert_eq!(child_observer.observe(), root_deliveries(3, 1));
    assert_eq!(parent_observer.observe(), parent_deliveries);
}

#[test]
fn cancelled_managed_owner_retires_the_grant_before_peer_completion_wait_returns() {
    use managed_executor::{
        task_cancel, task_cancel_new, task_completion, task_completion_wait,
        task_offload_i64, task_run_cancellable_pair_i64,
    };
    use std::future::pending;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let calls = Arc::new(AtomicUsize::new(0));
    let observed_calls = calls.clone();
    let mut file = open_input();
    let (issuer, mut profile) = SyncReadProfile::new(8, move |staging: &mut [u8]| {
        observed_calls.fetch_add(1, Ordering::Relaxed);
        native_read(&mut file, staging)
    });
    let scope = issuer.scope().clone();
    let grant = issuer.issue(&scope).unwrap();
    let observer = issuer.delivery_observer();
    let mut first = [0; 2];
    assert_eq!(profile.read_into(Some(&scope), Some(&grant), 1, &mut first), Ok(Ok(2)));
    assert_eq!(&first, b"\x00\xff");

    let owner = task_cancel_new();
    let peer = task_cancel_new();
    let owner_control = &owner;
    let parked = Cell::new(false);
    let parked_by_owner = &parked;
    let parked_by_peer = &parked;
    let outcome = task_run_cancellable_pair_i64(
        &owner,
        async move {
            let _scope_owner = issuer;
            parked_by_owner.set(true);
            pending::<i64>().await
        },
        &peer,
        async move {
            assert!(parked_by_peer.get());
            let completion = task_completion(owner_control).unwrap();
            assert!(task_cancel(owner_control));
            task_completion_wait(&completion).await;

            // Synchronous provider calls stay on the admitted blocking worker.
            task_offload_i64(move || {
                let (_other_ledger, unrelated) = Ledger::new(8);
                let mut rejected = [0xa5; 2];
                assert_eq!(
                    profile.read_into(Some(&unrelated), Some(&grant), 2, &mut rejected),
                    Err(Error::ScopeMismatch),
                );
                assert_eq!(
                    profile.read_into(Some(&scope), Some(&grant), 2, &mut rejected),
                    Err(Error::Recorded(ReadState::Denied(Denial::ClosedScope))),
                );
                assert_eq!(rejected, [0xa5; 2]);
                assert_eq!(calls.load(Ordering::Relaxed), 1);

                let mut ordinary = [0; 5];
                assert_eq!(native_read(&mut open_input(), &mut ordinary), Ok(5));
                assert_eq!(&ordinary, b"\x00\xffABC");
                17i64
            }).await.unwrap().value
        },
    ).unwrap();
    assert_eq!((outcome.first, outcome.second), (None, Some(17)));
    assert_eq!(observer.observe(), root_deliveries(2, 1));
}


#[test]
fn managed_read_binding_follows_dispatch_and_cancelled_cleanup() {
    use managed_executor::{
        task_cancel, task_cancel_new, task_completion, task_completion_wait,
        task_run_cancellable_pair_i64, task_run_pair_i64, task_yield,
    };
    use mediated_read::ManagedReadBinding;
    use std::cell::RefCell;
    use std::future::pending;

    struct Cleanup<F: FnOnce()>(Option<F>);
    impl<F: FnOnce()> Drop for Cleanup<F> {
        fn drop(&mut self) {
            self.0.take().unwrap()();
        }
    }

    let owner = task_cancel_new();
    let peer = task_cancel_new();
    let mut input = open_input();
    let calls = Cell::new(0);
    let (issuer, profile) = SyncReadProfile::new(8, |staging: &mut [u8]| {
        calls.set(calls.get() + 1);
        native_read(&mut input, staging)
    });
    let profile = RefCell::new(profile);
    let scope = issuer.scope().clone();
    let raw_grant = issuer.issue(&scope).unwrap();
    let totals = issuer.delivery_observer();
    let binding = RefCell::new(None::<ManagedReadBinding>);
    let resumed = Cell::new(false);
    let owner_outcome = task_run_cancellable_pair_i64(
        &owner,
        async {
            let current = task_completion(&owner).unwrap();
            *binding.borrow_mut() = Some(ManagedReadBinding::bind(current, issuer).unwrap());
            let _cleanup = Cleanup(Some(|| {
                let owned = binding.borrow_mut().take().unwrap();
                let mut tail = [0xa5; 2];
                assert_eq!(owned.read_into(&mut profile.borrow_mut(), 3, &mut tail), Ok(Ok(2)));
                assert_eq!(&tail, b"BC");
            }));

            let mut first = [0xa5; 2];
            assert_eq!(
                binding.borrow().as_ref().unwrap().read_into(&mut profile.borrow_mut(), 1, &mut first),
                Ok(Ok(2)),
            );
            assert_eq!(&first, b"\x00\xff");
            task_yield().await;
            let mut next = [0xa5; 1];
            assert_eq!(
                binding.borrow().as_ref().unwrap().read_into(&mut profile.borrow_mut(), 2, &mut next),
                Ok(Ok(1)),
            );
            assert_eq!(&next, b"A");
            resumed.set(true);
            pending::<i64>().await
        },
        &peer,
        async {
            let mut rejected = [0xa5; 2];
            let calls_before = calls.get();
            assert_eq!(
                binding.borrow().as_ref().unwrap().read_into(&mut profile.borrow_mut(), 1, &mut rejected),
                Err(Error::ScopeMismatch),
            );
            assert_eq!(rejected, [0xa5; 2]);
            assert_eq!(calls.get(), calls_before);

            while !resumed.get() {
                task_yield().await;
            }
            let completion = task_completion(&owner).unwrap();
            assert!(task_cancel(&owner));
            task_completion_wait(&completion).await;
            assert!(binding.borrow().is_none());
            assert_eq!(totals.observe(), root_deliveries(5, 3));
            19
        },
    ).unwrap();
    assert_eq!((owner_outcome.first, owner_outcome.second), (None, Some(19)));

    let owner_identity = task_completion(&owner).unwrap();
    assert_eq!(owner_identity.matches_current_task(), None);
    assert!(task_run_pair_i64(
        async {
            // The same slot number in another executor run is unrelated.
            assert_eq!(owner_identity.matches_current_task(), Some(false));
            0
        },
        async { 0 },
    ).is_some());

    let mut retired = [0xa5; 1];
    assert_eq!(
        profile.borrow_mut().read_into(Some(&scope), Some(&raw_grant), 4, &mut retired),
        Err(Error::Recorded(ReadState::Denied(Denial::ClosedScope))),
    );
    assert_eq!(retired, [0xa5; 1]);
    assert_eq!(calls.get(), 3);
}

#[test]
fn cancelled_partition_read_holds_ancestor_capacity_until_native_receipt() {
    use managed_executor::{
        task_cancel, task_cancel_new, task_completion, task_completion_wait,
        task_run_cancellable_pair_i64, task_yield,
    };
    use mediated_read::{ManagedDelegatedRead, ManagedReadBinding, PartialReadError};
    use std::io::ErrorKind;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Mutex};
    use std::time::Duration;

    let (release, blocked) = mpsc::channel();
    let blocked = Mutex::new(blocked);
    let calls = Arc::new(AtomicUsize::new(0));
    let provider_calls = calls.clone();
    let dispatch_worker = std::thread::current().id();
    let (root, profile) = ManagedDelegatedRead::new(5, move |maximum| {
        assert_ne!(std::thread::current().id(), dispatch_worker);
        let mut file = open_input();
        if provider_calls.fetch_add(1, Ordering::SeqCst) == 0 {
            blocked.lock().unwrap().recv_timeout(Duration::from_secs(5)).unwrap();
        } else {
            let mut advance = [0; 4];
            native_read(&mut file, &mut advance).unwrap();
        }
        let mut bytes = vec![0; maximum];
        match native_read(&mut file, &mut bytes) {
            Ok(count) => {
                bytes.truncate(count);
                Ok(bytes)
            }
            Err(error) => {
                assert_eq!(error.cause, IoError::UnexpectedEof);
                bytes.truncate(error.transferred);
                Err(PartialReadError { cause: ErrorKind::UnexpectedEof, prefix: bytes })
            }
        }
    });
    let cancelled_scope = root.reserved_child(4).unwrap();
    let cancelled_totals = cancelled_scope.delivery_observer();
    let cancelled_identity = cancelled_scope.scope().clone();
    let sibling_scope = root.shared_child(5).unwrap();
    let sibling_totals = sibling_scope.delivery_observer();
    let sibling_identity = sibling_scope.scope().clone();
    let owner = task_cancel_new();
    let peer = task_cancel_new();
    let outcome = task_run_cancellable_pair_i64(
        &owner,
        async {
            let binding =
                ManagedReadBinding::bind(task_completion(&owner).unwrap(), cancelled_scope).unwrap();
            let result = profile.read(&binding, 1, 3).await;
            panic!("cancelled wait delivered a result: {result:?}");
        },
        &peer,
        async {
            let binding =
                ManagedReadBinding::bind(task_completion(&peer).unwrap(), sibling_scope).unwrap();
            while calls.load(Ordering::SeqCst) == 0 {
                task_yield().await;
            }

            let (_foreign_issuer, foreign_provider) = ManagedDelegatedRead::new(5, |_| {
                panic!("foreign provider must not run");
            });
            assert_eq!(foreign_provider.read(&binding, 1, 3).await, Err(Error::ScopeMismatch));
            assert_eq!(root.usage(), Usage { held: 3, spent: 0 });
            assert_eq!(
                // The worker holds three bytes. A fourth remains reserved
                // for the partition even though the worker never reserved it.
                profile.read(&binding, 1, 2).await,
                Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
            );
            assert_eq!(
                root.revoke_partition(&sibling_identity),
                Err(Error::Quota(read_quota::Error::PartitionNotOwned)),
            );
            assert_eq!(root.revoke_partition(&cancelled_identity), Ok(()));
            assert!(task_cancel(&owner));
            assert_eq!(
                profile.read(&binding, 2, 3).await,
                Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
            );
            assert_eq!(root.usage(), Usage { held: 3, spent: 0 });
            assert_eq!(root.observe_deliveries(), root_deliveries(0, 0));
            assert_eq!(calls.load(Ordering::SeqCst), 1);

            release.send(()).unwrap();
            task_completion_wait(&task_completion(&owner).unwrap()).await;
            assert_eq!(root.usage(), Usage { held: 0, spent: 0 });
            assert_eq!(root.revoke_partition(&cancelled_identity), Ok(()));
            assert_eq!(cancelled_totals.observe(), root_deliveries(0, 0));
            let result = profile.read(&binding, 3, 3).await.unwrap();
            assert_eq!(*result, Err(PartialReadError {
                cause: ErrorKind::UnexpectedEof,
                prefix: b"C".to_vec(),
            }));
            assert_eq!(
                profile.read(&binding, 3, 3).await,
                Err(Error::Recorded(ReadState::Delivered(1))),
            );
            23
        },
    ).unwrap();
    assert_eq!((outcome.first, outcome.second), (None, Some(23)));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(sibling_totals.observe(), root_deliveries(1, 1));
    assert_eq!(root.observe_deliveries(), ReadObservation {
        own: ReadTotals::default(),
        subtree: ReadTotals { bytes: 1, operations: 1 },
    });
}

#[test]
fn movable_delegated_read_preserves_identity_and_shared_capacity() {
    use managed_executor::{
        task_completion_wait, task_run_movable_pair_i64, task_switch_worker, task_yield,
        TaskCompletion,
    };
    use mediated_read::{ManagedDelegatedRead, ManagedReadBinding, PartialReadError};
    use std::io::ErrorKind;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Mutex, OnceLock};
    use std::thread::{self, ThreadId};
    use std::time::{Duration, Instant};

    struct Cleanup {
        owner: TaskCompletion,
        worker: ThreadId,
    }

    impl Drop for Cleanup {
        fn drop(&mut self) {
            assert_eq!(self.owner.matches_current_task(), Some(true));
            assert_eq!(thread::current().id(), self.worker);
        }
    }

    let source = thread::current().id();
    let destination = Arc::new(OnceLock::new());
    let provider_destination = destination.clone();
    let (owner_identity, identity) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let calls = Arc::new(AtomicUsize::new(0));
    let provider_calls = calls.clone();
    let (root, profile) = ManagedDelegatedRead::new(5, move |maximum| {
        assert!(TaskCompletion::current_for_read_fixture().is_none());
        assert_ne!(thread::current().id(), source);
        assert_ne!(Some(&thread::current().id()), provider_destination.get());
        let mut file = open_input();
        if provider_calls.fetch_add(1, Ordering::SeqCst) == 0 {
            let mut advance = [0; 3];
            native_read(&mut file, &mut advance).unwrap();
            wait.lock().unwrap().recv_timeout(Duration::from_secs(5)).unwrap();
        }
        let mut bytes = vec![0; maximum];
        match native_read(&mut file, &mut bytes) {
            Ok(count) => {
                bytes.truncate(count);
                Ok(bytes)
            }
            Err(error) => {
                assert_eq!(error.cause, IoError::UnexpectedEof);
                bytes.truncate(error.transferred);
                Err(PartialReadError { cause: ErrorKind::UnexpectedEof, prefix: bytes })
            }
        }
    });
    let first = root.shared_child(5).unwrap();
    let first_totals = first.delivery_observer();
    let peer = root.shared_child(5).unwrap();
    let peer_totals = peer.delivery_observer();
    let profile = &profile;
    let root = &root;
    let calls = &calls;
    let destination = &destination;
    let pair = task_run_movable_pair_i64(
        async {
            assert_eq!(thread::current().id(), source);
            let owner = TaskCompletion::current_for_read_fixture().unwrap();
            owner_identity.send(owner.clone()).unwrap();
            let binding = ManagedReadBinding::bind(owner.clone(), first).unwrap();
            assert_eq!(profile.read(&binding, 1, 3).await, Err(Error::OffloadUnavailable));
            assert_eq!(root.usage(), Usage { held: 0, spent: 0 });
            assert_eq!(calls.load(Ordering::SeqCst), 0);

            assert!(task_switch_worker().await);
            let worker = thread::current().id();
            assert_ne!(worker, source);
            destination.set(worker).unwrap();
            let _cleanup = Cleanup { owner, worker };
            assert_eq!(
                profile.read(&binding, 1, 3).await,
                Err(Error::Recorded(ReadState::NeverStarted)),
            );
            let result = profile.read(&binding, 2, 3).await.unwrap();
            assert_eq!(*result, Err(PartialReadError {
                cause: ErrorKind::UnexpectedEof,
                prefix: b"BC".to_vec(),
            }));
            assert_eq!(thread::current().id(), worker);
            27
        },
        async move {
            let current = TaskCompletion::current_for_read_fixture().unwrap();
            let binding = ManagedReadBinding::bind(current, peer).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            while calls.load(Ordering::SeqCst) == 0 {
                assert!(Instant::now() < deadline);
                task_yield().await;
            }
            let owner = identity.try_recv().unwrap();
            assert_eq!(owner.matches_current_task(), Some(false));
            assert_eq!(root.usage(), Usage { held: 3, spent: 0 });
            assert_eq!(
                profile.read(&binding, 1, 3).await,
                Err(Error::Recorded(ReadState::Denied(Denial::Capacity))),
            );

            release.send(()).unwrap();
            task_completion_wait(&owner).await;
            assert_eq!(root.usage(), Usage { held: 0, spent: 2 });
            assert!(task_switch_worker().await);
            assert_eq!(Some(&thread::current().id()), destination.get());
            let result = profile.read(&binding, 2, 3).await.unwrap();
            assert_eq!(result.as_ref().as_deref(), Ok(b"\x00\xffA".as_slice()));
            31
        },
    ).unwrap();
    assert_eq!((pair.first, pair.second), (27, 31));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(first_totals.observe(), root_deliveries(2, 1));
    assert_eq!(peer_totals.observe(), root_deliveries(3, 1));
    assert_eq!(root.observe_deliveries(), ReadObservation {
        own: ReadTotals::default(),
        subtree: ReadTotals { bytes: 5, operations: 2 },
    });
}

#[test]
fn native_file_lease_moves_only_after_destination_admission() {
    use live_lease::{Admission, Error as LeaseError, LeaseLedger, Phase};

    let (ledger, [origin, destination]) = LeaseLedger::new(2, [1, 1]);
    let Admission::Granted(origin_hold) = ledger.reserve(&origin, 1).unwrap() else {
        panic!("origin must be admitted");
    };
    let pending_open = ledger.start(&origin_hold).unwrap();
    let file = open_input();
    let original_lease = ledger.acquired(&pending_open).unwrap();

    let Admission::Granted(destination_hold) = ledger.reserve(&destination, 1).unwrap() else {
        panic!("destination probe must be admitted");
    };
    let failed_open = ledger.start(&destination_hold).unwrap();
    assert_eq!(ledger.transfer(&original_lease, &destination).unwrap_err(), LeaseError::Capacity);
    assert!(open(b"absent-lease-fixture", OpenOptions {
        access: FileAccess::ReadOnly,
        creation: FileCreation::OpenExisting,
        truncate: false,
        append: false,
    }).is_err());
    ledger.failed(&failed_open).unwrap();

    let destination_lease = ledger.transfer(&original_lease, &destination).unwrap();
    let (mut adopted, owner) = (file, destination_lease);
    assert_eq!(ledger.release(&original_lease), Err(LeaseError::StaleLease));
    assert_eq!((ledger.claimed(&origin), ledger.claimed(&destination)), (Ok(0), Ok(1)));
    ledger.close(&destination).unwrap();
    assert!(matches!(
        ledger.reserve(&destination, 2),
        Ok(Admission::Recorded(Phase::Denied(LeaseError::ClosedScope))),
    ));

    let mut bytes = [0; 5];
    assert!(read_exact(&mut adopted, &mut bytes).is_ok());
    assert_eq!(&bytes, b"\x00\xffABC");
    assert_eq!(ledger.claimed(&destination), Ok(1));
    assert_eq!(close(adopted), Ok(()));
    assert_eq!(ledger.claimed(&destination), Ok(1));
    ledger.release(&owner).unwrap();
    assert_eq!(ledger.release(&owner), Err(LeaseError::StaleLease));
    assert_eq!(ledger.claimed(&destination), Ok(0));
}
