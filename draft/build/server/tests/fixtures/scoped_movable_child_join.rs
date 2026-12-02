#[test]
fn scoped_movable_child_retains_result_after_cancelled_and_timed_out_join() {
    use __llmlang_local_tasks::*;
    use std::{
        cell::Cell,
        sync::mpsc,
        time::{Duration, Instant},
    };

    async fn join_for(
        child: &mut MovableChildI64<'_>,
        timeout_ms: u32,
    ) -> Result<Option<Option<i64>>, TaskAlreadyJoined> {
        let readiness = task_movable_child_completion(child);
        if !task_completion_wait_yield_for(&readiness, timeout_ms).await {
            return Ok(None);
        }
        task_take_movable_result_i64(child)
    }

    let result = task_run_movable_scope_i64(|scope| {
        let (entered, waiting) = mpsc::channel();
        let (release, permit) = mpsc::channel();
        let mut child = task_submit_movable_child_i64(scope, async move {
            assert!(task_switch_worker().await);
            entered.send(()).unwrap();
            permit.recv_timeout(Duration::from_secs(5)).unwrap();
            41
        })
        .unwrap();
        waiting.recv_timeout(Duration::from_secs(5)).unwrap();
        let readiness = task_movable_child_completion(&child);

        // A separate native executor can borrow the scoped handle while the
        // admission callback keeps the movable scope alive.
        std::thread::scope(|threads| {
            threads
                .spawn(|| {
                    let timed_out = task_run_pair_i64(
                        async {
                            assert_eq!(join_for(&mut child, 10).await, Ok(None));
                            8
                        },
                        async { 9 },
                    );
                    assert_eq!(
                        timed_out,
                        Some(TaskPairI64 {
                            first: 8,
                            second: 9
                        })
                    );
                    assert!(!task_completion_is_ready(&readiness));
                    assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));

                    let joiner = task_cancel_new();
                    let controller = task_cancel_new();
                    let entered_wait = Cell::new(false);
                    let cancelled = task_run_cancellable_pair_i64(
                        &joiner,
                        async {
                            entered_wait.set(true);
                            let _ = join_for(&mut child, u32::MAX).await;
                            panic!("cancelled joiner reached result acquisition");
                        },
                        &controller,
                        async {
                            assert!(entered_wait.get());
                            // Keep this executor's current turn until the
                            // other executor has made the result ready.
                            release.send(()).unwrap();
                            let deadline = Instant::now() + Duration::from_secs(5);
                            while !task_completion_is_ready(&readiness) {
                                assert!(Instant::now() < deadline);
                                std::thread::yield_now();
                            }
                            assert!(task_cancel(&joiner));
                            7
                        },
                    );
                    assert_eq!(
                        cancelled,
                        Some(TaskPairOutcomeI64 {
                            first: None,
                            second: Some(7)
                        })
                    );
                    assert!(task_completion_is_ready(&readiness));

                    let completed = task_run_pair_i64(
                        async {
                            assert_eq!(join_for(&mut child, 60_000).await, Ok(Some(Some(41))));
                            10
                        },
                        async { 11 },
                    );
                    assert_eq!(
                        completed,
                        Some(TaskPairI64 {
                            first: 10,
                            second: 11
                        })
                    );
                    assert!(task_completion_is_ready(&readiness));
                    assert_eq!(
                        task_take_movable_result_i64(&mut child),
                        Err(TaskAlreadyJoined)
                    );
                })
                .join()
                .unwrap();
        });
        12
    });
    assert_eq!(result, Some(12));
}

#[test]
fn failing_movable_scope_cancels_parked_child_before_resuming_parent_panic() {
    use __llmlang_local_tasks::*;
    use std::{
        panic::{catch_unwind, panic_any, AssertUnwindSafe},
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc, Arc,
        },
        time::Duration,
    };

    struct Cleanup(mpsc::SyncSender<()>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let errno = current_errno().expect("cleanup retains task identity");
            assert_eq!(unsafe { *errno }, 37);
            self.0.send(()).unwrap();
        }
    }

    let (settled, cleanup_receipt) = mpsc::sync_channel(1);
    let (after_park, wait_for_park) = mpsc::sync_channel(0);
    let resumed = Arc::new(AtomicBool::new(false));
    let mut readiness = None;
    let panic = catch_unwind(AssertUnwindSafe(|| {
        task_run_movable_scope_i64(|scope| {
            let child_resumed = Arc::clone(&resumed);
            let child = task_submit_movable_child_i64(scope, async move {
                unsafe {
                    *current_errno().expect("active child") = 37;
                }
                let cleanup = Cleanup(settled);
                // Bound the runtime regression if scope unwinding forgets to cancel.
                task_sleep_for(2_000).await;
                child_resumed.store(true, Ordering::SeqCst);
                drop(cleanup);
                91
            })
            .unwrap();
            readiness = Some(task_movable_child_completion(&child));
            // Both start on the source worker. This marker runs after the child parks.
            assert!(task_submit_movable_i64(scope, async move {
                after_park.send(()).unwrap();
                0
            }));
            wait_for_park.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(!task_completion_is_ready(readiness.as_ref().unwrap()));
            panic_any(73_i64);
        })
    }))
    .unwrap_err();
    assert_eq!(panic.downcast_ref::<i64>(), Some(&73));
    assert_eq!(cleanup_receipt.try_recv(), Ok(()));
    assert_eq!(
        cleanup_receipt.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    );
    assert!(task_completion_is_ready(readiness.as_ref().unwrap()));
    assert!(
        !resumed.load(Ordering::SeqCst),
        "failing scope did not cancel its parked child"
    );
}

#[test]
fn scoped_child_cancel_keeps_the_receipt_pending_during_cleanup() {
    use __llmlang_local_tasks::*;
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };

    struct Cleanup {
        started: mpsc::Sender<()>,
        finish: mpsc::Receiver<()>,
    }

    impl Drop for Cleanup {
        fn drop(&mut self) {
            self.started.send(()).unwrap();
            self.finish.recv_timeout(Duration::from_secs(5)).unwrap();
        }
    }

    fn wait_ready(view: &TaskCompletion) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !task_completion_is_ready(view) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
    }

    let result = task_run_movable_scope_i64(|scope| {
        let (cleanup_started, cleanup_entered) = mpsc::channel();
        let (finish_cleanup, cleanup_permission) = mpsc::channel();
        let mut target = task_submit_movable_child_i64(scope, async move {
            let _cleanup = Cleanup {
                started: cleanup_started,
                finish: cleanup_permission,
            };
            std::future::pending::<i64>().await
        })
        .unwrap();
        let view = task_movable_child_completion(&target);
        let (after_park, parked) = mpsc::channel();
        // Both children start on the same worker. The second runs after the first parks.
        assert!(task_submit_movable_i64(scope, async move {
            after_park.send(()).unwrap();
            0
        }));
        parked.recv_timeout(Duration::from_secs(5)).unwrap();

        assert!(task_cancel_movable_child_i64(&target));
        cleanup_entered
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert!(!task_cancel_movable_child_i64(&target));
        assert!(!task_completion_is_ready(&view));
        assert_eq!(task_take_movable_result_i64(&mut target), Ok(None));

        finish_cleanup.send(()).unwrap();
        wait_ready(&view);
        assert_eq!(task_take_movable_result_i64(&mut target), Ok(Some(None)));
        assert_eq!(
            task_take_movable_result_i64(&mut target),
            Err(TaskAlreadyJoined)
        );
        assert_eq!(
            cleanup_entered.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        );
        73
    });
    assert_eq!(result, Some(73));
}

#[test]
fn current_own_request_is_masked_in_a_foreign_frame() {
    use __llmlang_local_tasks::*;

    assert_eq!(task_current_cancel_requested(), None);
    let target = task_cancel_new();
    let sibling = task_cancel_new();
    let result = task_run_cancellable_pair_i64(
        &target,
        async {
            assert_eq!(task_current_cancel_requested(), Some(false));
            assert!(task_cancel(&target));
            assert_eq!(task_current_cancel_requested(), Some(true));
            let foreign = enter_foreign();
            assert_eq!(task_current_cancel_requested(), None);
            assert!(!task_cancel_checkpoint().await);
            drop(foreign);
            assert_eq!(task_current_cancel_requested(), Some(true));
            71
        },
        &sibling,
        async {
            assert_eq!(task_current_cancel_requested(), Some(false));
            7
        },
    );
    assert_eq!(
        result,
        Some(TaskPairOutcomeI64 {
            first: Some(71),
            second: Some(7)
        })
    );
    assert_eq!(task_current_cancel_requested(), None);
}

#[test]
fn cancellation_checkpoint_drops_nested_frames_before_terminal_readiness() {
    use __llmlang_local_tasks::*;
    use std::{
        cell::RefCell,
        future::Future,
        pin::pin,
        task::{Context, Poll, Waker},
    };

    struct Cleanup<'a> {
        name: &'static str,
        task: &'a TaskCancel,
        drops: &'a RefCell<Vec<&'static str>>,
    }

    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            assert_eq!(task_current_cancel_requested(), Some(true));
            let errno = current_errno().expect("cleanup retains task identity");
            assert_eq!(unsafe { *errno }, 37);
            assert!(!task_completion_is_ready(
                &task_completion(self.task).unwrap()
            ));
            self.drops.borrow_mut().push(self.name);
        }
    }

    async fn nested(task: &TaskCancel, drops: &RefCell<Vec<&'static str>>) {
        let _inner = Cleanup {
            name: "inner",
            task,
            drops,
        };
        task_cancel_checkpoint().await;
        panic!("a cancelled checkpoint resumed");
    }

    let mut outside = pin!(task_cancel_checkpoint());
    assert_eq!(
        outside
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop())),
        Poll::Ready(false)
    );
    let task = task_cancel_new();
    let peer = task_cancel_new();
    let drops = RefCell::new(Vec::new());
    let result = task_run_cancellable_pair_i64(
        &task,
        async {
            assert!(task_cancel_checkpoint().await);
            unsafe {
                *current_errno().expect("active task") = 37;
            }
            let _outer = Cleanup {
                name: "outer",
                task: &task,
                drops: &drops,
            };
            assert!(task_cancel(&task));
            nested(&task, &drops).await;
            panic!("the outer frame resumed after nested cancellation");
        },
        &peer,
        async {
            let view = task_completion(&task).unwrap();
            task_completion_wait(&view).await;
            assert_eq!(*drops.borrow(), ["inner", "outer"]);
            71
        },
    );
    assert_eq!(
        result,
        Some(TaskPairOutcomeI64 {
            first: None,
            second: Some(71)
        })
    );
}
