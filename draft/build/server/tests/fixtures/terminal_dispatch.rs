// Included at the end of a temporary copy of the local task module.
// These deliberately synthetic states probe the method, not reachability.
pub fn check_dispatch() {
    struct Probe;
    impl Wake for Probe {
        fn wake(self: Arc<Self>) {
            panic!("commit must not deliver wakes");
        }
    }

    check_cleanup();
    for execution in [
        Execution::Runnable,
        Execution::Running {
            pending_wake: false,
        },
        Execution::Running { pending_wake: true },
        Execution::Waiting,
        Execution::Cleaning,
        Execution::Terminal,
    ] {
        for mask in 0..8 {
            for occupied in [false, true] {
                for sample in [
                    None,
                    Some((None, Some(9))),
                    Some((Some(4), None)),
                    Some((Some(4), Some(8))),
                    Some((Some(4), Some(9))),
                    Some((Some(0), Some(u64::MAX))),
                ] {
                    let mut state = State::new(2);
                    let start_charge = u128::MAX - u128::from(u64::MAX);
                    state.last_heavy_cpu_finish.insert(Worker::Destination, 11);
                    if let Some((start, _)) = sample {
                        state.heavy_lane = Some(HeavyLane {
                            limit: std::num::NonZeroUsize::new(2).unwrap(),
                            max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                            quantum_cpu_ns: None,
                            live: 2,
                            charged_cpu_ns: start_charge,
                            clock_failed: occupied,
                            drain_on_clock_failure: false,
                        });
                        state.slots[0].heavy = true;
                        state.slots[0].permit = Some(HeavyPermit {
                            cpu_start: start,
                            last_cpu: 9,
                            pause_requested: true,
                        });
                    }
                    state.runnable.pop_front();
                    let slot = &mut state.slots[0];
                    slot.execution = execution;
                    slot.cancel_requested = occupied;
                    let mut interval = slot.interval(0);
                    if mask & 1 == 0 {
                        interval.task = 2;
                    }
                    if mask & 2 == 0 {
                        interval.generation += 1;
                    }
                    if mask & 4 == 0 {
                        interval.worker = Worker::Destination;
                    }
                    if occupied {
                        for key in [0, u64::MAX] {
                            slot.completion_waiters
                                .insert(key, Waker::from(Arc::new(Probe)));
                        }
                    }
                    let old = slot.completion_waiters.clone();
                    let commit = |s: &mut State| {
                        s.commit_dispatch(
                            interval,
                            DispatchEnd::Terminal,
                            None,
                            sample.and_then(|(_, end)| end),
                        )
                    };
                    let result = commit(&mut state);
                    let ok = execution == Execution::Cleaning && mask == 7;
                    assert_eq!(result.is_some(), ok);
                    assert!(commit(&mut state).is_none());
                    let current = &state.slots[0];
                    assert_eq!(
                        current.execution,
                        if ok { Execution::Terminal } else { execution }
                    );
                    assert_eq!(current.cancel_requested, occupied);
                    assert_eq!(state.slots[1].execution, Execution::Runnable);
                    assert_eq!(state.runnable, [1]);
                    assert_eq!(state.outstanding, 2 - usize::from(ok));
                    if let Some((start, end)) = sample {
                        let lane = state.heavy_lane.as_ref().unwrap();
                        assert_eq!(current.permit.is_some(), !ok);
                        assert_eq!(lane.live, 2 - usize::from(ok));
                        let valid = start.zip(end).filter(|&(_, finish)| ok && finish >= 9);
                        assert_eq!(
                            lane.charged_cpu_ns,
                            start_charge + valid.map_or(0, |(a, b)| u128::from(b - a))
                        );
                        assert_eq!(lane.clock_failed, occupied || (ok && valid.is_none()));
                        assert_eq!(
                            state.last_heavy_cpu_finish.get(&Worker::Source).copied(),
                            valid.map(|(_, b)| b)
                        );
                        assert_eq!(state.last_heavy_cpu_finish[&Worker::Destination], 11);
                    }
                    let map = if let Some(ref returned) = result {
                        assert!(current.completion_waiters.is_empty());
                        returned
                    } else {
                        &current.completion_waiters
                    };
                    assert_eq!(map.len(), old.len());
                    for (key, original) in old {
                        assert!(map[&key].will_wake(&original));
                    }
                }
            }
        }
    }
}

fn check_cleanup() {
    for execution in [
        Execution::Running {
            pending_wake: false,
        },
        Execution::Running { pending_wake: true },
        Execution::Waiting,
        Execution::Runnable,
        Execution::Cleaning,
        Execution::Terminal,
    ] {
        for requested in [true, false] {
            for blocking in [None, Some(None), Some(Some(None)), Some(Some(Some(42)))] {
                let mut state = State::new(1);
                state.runnable.clear();
                let slot = &mut state.slots[0];
                slot.execution = execution;
                slot.cancel_requested = requested;
                slot.blocking = blocking.map(|receipt| BlockingCall {
                    invocation: 0,
                    receipt: receipt.map(|v| v.map(|value| BlockingResultI64 { value, errno: 0 })),
                    deliver_receipt: true,
                });
                let pending = blocking == Some(None);
                let accepted = !requested && execution != Execution::Terminal;
                let queued = accepted && !pending && execution == Execution::Waiting;
                assert_eq!(state.request_cancel(0), accepted.then_some(queued));
                assert_eq!(state.request_cancel(0), None);
                assert_eq!(state.slots[0].cancel_requested, requested || accepted);
                assert_eq!(state.runnable.len(), usize::from(queued));
                assert_eq!(
                    state.slots[0].execution,
                    if queued {
                        Execution::Runnable
                    } else {
                        execution
                    }
                );
                if matches!(execution, Execution::Running { .. }) {
                    let interval = state.slots[0].interval(0);
                    assert_eq!(state.cleanup_when_settled(interval), !pending);
                    assert_eq!(state.slots[0].blocking.is_some(), pending);
                    assert_eq!(state.outstanding, 1);
                    if pending {
                        assert_eq!(state.slots[0].execution, Execution::Waiting);
                    } else {
                        assert_eq!(state.slots[0].execution, Execution::Cleaning);
                        assert!(state.settle(interval, None).is_empty());
                        assert_eq!(state.outstanding, 0);
                    }
                }
            }
        }
    }
}
