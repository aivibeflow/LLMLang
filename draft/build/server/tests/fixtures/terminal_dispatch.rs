// Included at the end of a temporary copy of the local task module.
// These deliberately synthetic states probe the method, not reachability.
pub fn check_dispatch() {
    struct Probe;
    impl Wake for Probe {
        fn wake(self: Arc<Self>) {
            panic!("commit must not deliver wakes");
        }
    }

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
                let mut state = State::new(2);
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
                let commit =
                    |s: &mut State| s.commit_dispatch(interval, DispatchEnd::Terminal, None, None);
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
