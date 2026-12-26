// Probes the actual methods with deterministic samples, without real I/O.
pub fn probe_handoff() {
    use crate::heavy_policy::{Policy, PolicyError};
    use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};
    let q = NonZeroU64::new(10).unwrap();
    for kind in [Policy::Fifo, Policy::Uniform(q), Policy::FairShare(q)] {
        let fair = matches!(kind, Policy::FairShare(_));
        for end in [None, Some(4), Some(5), Some(15), Some(19)] {
            let weights = if fair {
                BTreeMap::from([(0, NonZeroU32::MIN)])
            } else {
                BTreeMap::new()
            };
            let mut state = State::new(0);
            state.admission_open = true; // Fair-share probe admits a replacement after settlement.
            state.heavy_lane = Some(HeavyLane {
                limit: NonZeroUsize::MIN,
                max_outstanding: NonZeroU32::MIN,
                live: 0,
                charged_cpu_ns: 0,
                clock_failed: false,
                quantum_cpu_ns: None,
                drain_on_clock_failure: false,
                policy: Some(HeavyPolicy::new(kind, NonZeroU32::MIN, weights).unwrap()),
            });
            state.admit_task(true);
            let i = state.dispatch().unwrap();
            let id = state.slots[0].permit.unwrap().policy_grant.unwrap();
            assert_eq!(state.start_blocking(0), None);
            assert!(state.start_cpu(i, Some(5)));
            assert_eq!(state.request_cancel(0), Some(false));
            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
            assert!(state.cleanup_when_settled(i));
            let mut stale = i;
            stale.generation += 1;
            assert!(state
                .commit_dispatch(stale, DispatchEnd::Terminal, None, end)
                .is_none());
            assert_eq!(state.slots[0].permit.unwrap().policy_grant, Some(id));
            state.settle(i, end);
            assert_eq!(state.outstanding, 0);
            assert!(state.slots[0].permit.is_none());
            let lane = state.heavy_lane.as_mut().unwrap();
            let ns = end.and_then(|t| t.checked_sub(5));
            assert_eq!(lane.live, 0);
            assert_eq!(lane.clock_failed, ns.is_none());
            assert_eq!(lane.charged_cpu_ns, u128::from(ns.unwrap_or_default()));
            let policy = lane.policy.as_mut().unwrap();
            assert_eq!(
                policy.committed_service(0),
                fair.then_some(ns.unwrap_or_default())
            );
            assert_eq!(policy.settle(id, 0), Err(PolicyError::UnknownGrant));
            assert_eq!(
                policy.discard_after_handoff(id),
                Err(PolicyError::UnknownGrant)
            );
            if fair && end == Some(19) {
                // Fill group service exactly, then exercise both the standalone
                // checked failure and its caller's discard on the same live id.
                let ready = ReadyHeavy {
                    task: 1,
                    worker: 0,
                    group: 0,
                    ready_sequence: 0,
                };
                let grant = policy.reserve(ready).unwrap();
                let charge = policy.settle(grant.id, u64::MAX - 14).unwrap();
                assert_eq!(charge.overrun_ns, Some(u64::MAX - 24));
                state.admit_task(true);
                let interval = state.dispatch().unwrap();
                let grant = state.slots[1].permit.unwrap().policy_grant.unwrap();
                let policy = state.heavy_lane.as_mut().unwrap().policy.as_mut().unwrap();
                assert_eq!(policy.settle(grant, 1), Err(PolicyError::CounterOverflow));
                assert_eq!(policy.committed_service(0), Some(u64::MAX));
                assert!(state.start_cpu(interval, Some(20)));
                state.begin_cleanup(interval);
                state.settle(interval, Some(21));
                let lane = state.heavy_lane.as_mut().unwrap();
                assert!(lane.clock_failed);
                assert_eq!(
                    (lane.live, lane.charged_cpu_ns, state.outstanding),
                    (0, 15, 0)
                );
                let policy = lane.policy.as_mut().unwrap();
                assert_eq!(policy.committed_service(0), Some(u64::MAX));
                assert_eq!(
                    policy.discard_after_handoff(grant),
                    Err(PolicyError::UnknownGrant)
                );
            }
        }
    }
    for abandon in [false, true] {
        for cancel in [false, true] {
            for payload in [false, true] {
                for park in [false, true] {
                    let mut state = State::new(1);
                    let interval = state.dispatch().unwrap();
                    let id = state.start_blocking(0).unwrap();
                    let waiter = Waker::noop().clone();
                    state.slots[0].completion_waiters.insert(id, waiter.clone());
                    assert_eq!(state.start_blocking(0), None);
                    assert!(state.blocking_receipt(0, id).is_pending());
                    if abandon {
                        state.discard_blocking_receipt(0, id);
                    }
                    if park {
                        assert!(!state.cleanup_when_settled(interval));
                        assert_eq!(state.slots[0].execution, Execution::Waiting);
                        assert_eq!(state.outstanding, 1);
                    }
                    if cancel {
                        assert_eq!(state.request_cancel(0), Some(false));
                    }
                    state.discard_blocking_receipt(0, id + 1);
                    assert!(!state.finish_blocking(0, id + 1, None));
                    assert!(state.slots[0].blocking_pending());
                    let result = || payload.then_some(BlockingResultI64 { value: 7, errno: 2 });
                    assert_eq!(state.finish_blocking(0, id, result()), park);
                    assert!(!state.finish_blocking(0, id, None));
                    assert_eq!(state.runnable.len(), usize::from(park));
                    assert_eq!(state.slots[0].blocking.is_none(), abandon);
                    assert!(state.slots[0].completion_waiters[&id].will_wake(&waiter));
                    assert_eq!(state.outstanding, 1);
                    let active = if park {
                        state.dispatch().unwrap()
                    } else {
                        if !abandon {
                            assert_eq!(
                                state.blocking_receipt(0, id),
                                Poll::Ready(if cancel { None } else { result() })
                            );
                        }
                        if !cancel {
                            let new = state.start_blocking(0).unwrap();
                            assert_ne!(new, id);
                            assert!(!state.finish_blocking(0, id, result()));
                            assert!(state.slots[0].blocking_pending());
                            assert!(!state.finish_blocking(0, new, result()));
                            state.discard_blocking_receipt(0, new);
                        }
                        interval
                    };
                    assert!(state.cleanup_when_settled(active));
                    assert!(state.slots[0].blocking.is_none());
                    let transferred = state.settle(active, None);
                    assert!(transferred[&id].will_wake(&waiter));
                    assert!(state.slots[0].completion_waiters.is_empty());
                    assert_eq!(state.outstanding, 0);
                }
            }
        }
    }
    let mut state = State::new(1);
    state.dispatch().unwrap();
    state.next_invocation = u64::MAX;
    assert_eq!(state.start_blocking(0), None);
    assert_eq!(state.next_invocation, u64::MAX);
    assert!(state.slots[0].blocking.is_none());
}
