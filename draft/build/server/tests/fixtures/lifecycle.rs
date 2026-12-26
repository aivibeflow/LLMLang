// Interleave two actual stackless frames in the production driver.
// Deliver synthetic blocking results only from the heavy peer.
pub fn probe_lifecycle() {
    use crate::heavy_policy::{Policy, PolicyError};
    use std::num::{NonZeroU32, NonZeroUsize};

    struct Count<'a>(&'a Cell<usize>, Pin<Box<dyn Future<Output = i64> + 'a>>);
    impl Future for Count<'_> {
        type Output = i64;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<i64> {
            self.1.as_mut().poll(cx)
        }
    }
    impl Drop for Count<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1)
        }
    }
    for cancel in 0..3 {
        for abandoned in [false, true] {
            for empty in [false, true] {
                for extra_wake in [false, true] {
                    let mut state = State::new(1);
                    state.heavy_lane = Some(HeavyLane {
                        limit: NonZeroUsize::MIN,
                        max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                        live: 0,
                        charged_cpu_ns: 0,
                        clock_failed: false,
                        quantum_cpu_ns: None,
                        drain_on_clock_failure: false,
                        policy: Some(
                            HeavyPolicy::new(Policy::Fifo, NonZeroU32::MIN, BTreeMap::new())
                                .unwrap(),
                        ),
                    });
                    state.admit_task(true);
                    let queue = Queue::with_cpu_clock(state, Some(|| Some(11)));
                    let first_drops = Cell::new(0);
                    let second_drops = Cell::new(0);
                    let id = Cell::new(0);
                    let first = async {
                        let mut s = queue.state.lock().unwrap();
                        id.set(s.start_blocking(0).unwrap());
                        if abandoned {
                            s.discard_blocking_receipt(0, id.get());
                        }
                        37
                    };
                    let second = async {
                        let (prior, old) = {
                            let mut s = queue.state.lock().unwrap();
                            assert_eq!(s.slots[0].execution, Execution::Waiting);
                            assert_eq!(s.outstanding, 2);
                            assert_eq!(first_drops.get(), 0);
                            assert_eq!(s.heavy_lane.as_ref().unwrap().live, 1);
                            assert!(!s.finish_blocking(0, id.get() + 1, None));
                            if cancel == 1 {
                                assert_eq!(s.request_cancel(0), Some(false));
                            }
                            let target = s.slots[0].interval(0);
                            if extra_wake {
                                assert!(s.wake(target));
                            }
                            (
                                s.slots[1].interval(1),
                                s.slots[1].permit.unwrap().policy_grant.unwrap(),
                            )
                        };
                        task_yield().await;
                        let mut s = queue.state.lock().unwrap();
                        assert_eq!(s.slots[0].generation, 1 + u64::from(extra_wake));
                        assert_eq!(s.slots[0].execution, Execution::Waiting);
                        assert_eq!(s.outstanding, 2);
                        assert_eq!(first_drops.get(), 0);
                        let new = s.slots[1].permit.unwrap().policy_grant.unwrap();
                        assert_ne!(old, new);
                        assert!(s
                            .commit_dispatch(prior, DispatchEnd::Wait, None, None)
                            .is_none());
                        let lane = s.heavy_lane.as_mut().unwrap();
                        assert_eq!(lane.live, 1);
                        assert_eq!(
                            lane.policy.as_mut().unwrap().settle(old, 0),
                            Err(PolicyError::UnknownGrant)
                        );
                        let payload = (!empty).then_some(BlockingResultI64 {
                            value: 41,
                            errno: 0,
                        });
                        assert!(s.finish_blocking(0, id.get(), payload));
                        if cancel == 2 {
                            assert_eq!(s.request_cancel(0), Some(false));
                        }
                        assert!(!s.finish_blocking(0, id.get(), None));
                        assert_eq!(s.runnable, [0]);
                        19
                    };
                    let mut commits = vec![];
                    let results = drive_pinned_on(
                        queue.clone(),
                        Worker::Source,
                        [
                            Some(Computation::Stackless(Box::pin(Count(
                                &first_drops,
                                Box::pin(first),
                            )))),
                            Some(Computation::Stackless(Box::pin(Count(
                                &second_drops,
                                Box::pin(second),
                            )))),
                        ],
                        [None, None],
                        |interval| {
                            let s = queue.state.lock().unwrap();
                            if s.slots[interval.task].execution == Execution::Cleaning {
                                assert_eq!(s.outstanding, 2 - commits.len());
                                assert_eq!(second_drops.get(), 1);
                                assert_eq!(first_drops.get(), usize::from(interval.task == 0));
                                commits.push(interval.task);
                            }
                        },
                    );
                    assert_eq!(commits, [1, 0]);
                    assert_eq!(results, [Some(37), Some(19)]);
                    assert_eq!((first_drops.get(), second_drops.get()), (1, 1));
                    let mut s = queue.state.lock().unwrap();
                    assert_eq!(s.heavy_lane.as_ref().unwrap().live, 0);
                    assert!(s
                        .slots
                        .iter()
                        .all(|slot| slot.execution == Execution::Terminal
                            && slot.blocking.is_none()
                            && slot.permit.is_none()));
                    assert_eq!(s.outstanding, 0);
                    assert_eq!(s.request_cancel(0), None);
                    assert!(!s.finish_blocking(0, id.get(), None));
                }
            }
        }
    }
}
