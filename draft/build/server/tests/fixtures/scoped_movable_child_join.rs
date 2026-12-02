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
        if !task_completion_wait_for(&readiness, timeout_ms).await {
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
