#[test]
fn movable_scope_cancelled_cleanup_keeps_exact_provider_evidence() {
    use live_lease::managed::{Error as ManagedError, ManagedLease, TaskScope};
    use live_lease::{Admission, CleanupProvider, CleanupReceipt, CleanupSettlement, CloseOutcome, Error as LeaseError, LeaseLedger, Phase};
    use managed_executor::{
        task_cancel_movable_child_i64, task_completion_is_ready, task_current_cancel_requested,
        task_movable_child_completion, task_run_movable_scope_i64, task_submit_movable_child_i64,
        task_switch_worker, task_take_movable_result_i64, TaskCompletion,
    };
    use std::future::pending;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread::{self, ThreadId};
    use std::time::{Duration, Instant};

    const DEADLINE: Duration = Duration::from_secs(5);

    struct Cleanup<'a> {
        lease: ManagedLease<'a, File>,
        worker: ThreadId,
        entered: mpsc::Sender<CleanupReceipt>,
        allow_close: mpsc::Receiver<()>,
        terminal: mpsc::Sender<Option<CleanupReceipt>>,
        provider: CleanupProvider<File>,
        wrong_provider: CleanupProvider<File>,
        lose_receipt: bool,
    }

    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            assert_eq!(thread::current().id(), self.worker);
            assert!(self.lease.is_current_owner());
            assert_eq!(task_current_cancel_requested(), Some(true));
            let attempt = self.lease.begin_cleanup().unwrap();
            self.entered.send(attempt.unknown_receipt()).unwrap();
            self.allow_close.recv_timeout(DEADLINE).unwrap();
            let (attempt, refused) = self.wrong_provider.close(attempt).err().unwrap();
            assert_eq!(refused, LeaseError::WrongCleanupProvider);
            let confirmed = self.provider.close(attempt).ok().unwrap();
            assert_eq!(self.lease.begin_cleanup().err(), Some(ManagedError::NoResource));
            self.terminal.send((!self.lose_receipt).then_some(confirmed)).unwrap();
        }
    }

    fn wait_for_terminal(view: &TaskCompletion) {
        let deadline = Instant::now() + DEADLINE;
        while !task_completion_is_ready(view) {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
    }

    for lose_receipt in [false, true] {
        let closes = Arc::new(AtomicUsize::new(0));
        let provider_closes = closes.clone();
        let (ledger, [origin, sibling], provider) =
            LeaseLedger::with_cleanup_provider(1, [1, 1], move |file| {
                assert_eq!(provider_closes.fetch_add(1, Ordering::SeqCst), 0);
                assert!(close(file).is_ok());
                CloseOutcome::Confirmed
            });
        let ledger = Arc::new(ledger);
        let (other, _, wrong_provider) =
            LeaseLedger::with_cleanup_provider(1, [1, 1], |_| panic!("foreign close callback ran"));
        let (parked, parked_notice) = mpsc::channel();
        let (entered, cleanup_notice) = mpsc::channel();
        let (allow_close, close_gate) = mpsc::channel();
        let (terminal, provider_reply) = mpsc::channel();
        let child_ledger = ledger.clone();
        let child_origin = origin.clone();

        let result = task_run_movable_scope_i64(|scope| {
            let mut child = task_submit_movable_child_i64(scope, async move {
                let current = TaskCompletion::current_for_read_fixture().unwrap();
                let binding = TaskScope::bind(&child_ledger, &child_origin, current).unwrap();
                let Admission::Granted(held) = child_ledger.reserve(&child_origin, 1).unwrap() else {
                    panic!("file acquisition must be admitted");
                };
                let opening = child_ledger.start(&held).unwrap();
                let mut lease = ManagedLease::acquired(&binding, &opening, open_input())
                    .unwrap_or_else(|(_, error)| panic!("file acquisition failed to settle: {error:?}"));
                let source = thread::current().id();
                assert!(task_switch_worker().await);
                let destination = thread::current().id();
                assert_ne!(source, destination);
                assert!(lease.is_current_owner());
                let mut bytes = [0; 5];
                assert!(lease.with_resource(|file| read_exact(file, &mut bytes).is_ok()).unwrap());
                assert_eq!(&bytes, b"\x00\xffABC");
                let _cleanup = Cleanup {
                    lease, worker: destination, entered, allow_close: close_gate,
                    terminal, provider, wrong_provider, lose_receipt,
                };
                parked.send(()).unwrap();
                pending::<i64>().await
            }).unwrap();
            let completion = task_movable_child_completion(&child);
            parked_notice.recv_timeout(DEADLINE).unwrap();

            let wrong_owner = completion.clone();
            let peer_ledger = ledger.clone();
            let peer_scope = origin.clone();
            let mut peer = task_submit_movable_child_i64(scope, async move {
                assert!(matches!(TaskScope::bind(&peer_ledger, &peer_scope, wrong_owner), Err(ManagedError::WrongTask)));
                29
            }).unwrap();
            wait_for_terminal(&task_movable_child_completion(&peer));
            assert_eq!(task_take_movable_result_i64(&mut peer), Ok(Some(Some(29))));

            assert!(task_cancel_movable_child_i64(&child));
            let unknown = cleanup_notice.recv_timeout(DEADLINE).unwrap();
            assert_eq!(other.settle_cleanup(&unknown), Err(LeaseError::ForeignScope));
            assert_eq!(ledger.settle_cleanup(&unknown), Ok(CleanupSettlement::Pending));
            assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
            assert_eq!(closes.load(Ordering::SeqCst), 0);
            assert!(matches!(
                ledger.reserve(&sibling, 2),
                Ok(Admission::Recorded(Phase::Denied(LeaseError::Capacity))),
            ));

            allow_close.send(()).unwrap();
            let reply = provider_reply.recv_timeout(DEADLINE).unwrap();
            wait_for_terminal(&completion);
            assert_eq!(task_take_movable_result_i64(&mut child), Ok(Some(None)));
            assert_eq!(ledger.claimed(&origin), Ok(1));
            assert_eq!(closes.load(Ordering::SeqCst), 1);
            match reply {
                Some(terminal) => {
                    assert!(!lose_receipt);
                    assert_eq!(ledger.settle_cleanup(&terminal), Ok(CleanupSettlement::Released));
                    let Admission::Granted(replacement) = ledger.reserve(&sibling, 3).unwrap() else {
                        panic!("matching terminal receipt must return capacity");
                    };
                    assert_eq!(ledger.settle_cleanup(&terminal), Ok(CleanupSettlement::Released));
                    assert_eq!(ledger.settle_cleanup(&unknown), Ok(CleanupSettlement::Released));
                    assert_eq!((ledger.claimed(&origin), ledger.claimed(&sibling)), (Ok(0), Ok(1)));
                    ledger.abandon(&replacement).unwrap();
                }
                None => {
                    assert!(lose_receipt);
                    assert_eq!(ledger.settle_cleanup(&unknown), Ok(CleanupSettlement::Pending));
                    assert!(matches!(
                        ledger.reserve(&sibling, 3),
                        Ok(Admission::Recorded(Phase::Denied(LeaseError::Capacity))),
                    ));
                    assert_eq!((ledger.claimed(&origin), ledger.claimed(&sibling)), (Ok(1), Ok(0)));
                }
            }
            assert_eq!(closes.load(Ordering::SeqCst), 1);
            31
        });
        assert_eq!(result, Some(31));
    }
}
