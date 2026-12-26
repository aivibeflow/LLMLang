// Real stackless frame and task-local Drop callbacks. The mode injecting
// panics uses ordinary unwind and catches at the outside of the driver.
pub fn probe_entry() {
    use crate::heavy_policy::{Policy, PolicyError};
    use std::num::{NonZeroU32, NonZeroUsize};
    type Log = Arc<Mutex<Vec<&'static str>>>;
    struct Local(&'static str, Log, bool);
    impl Drop for Local {
        fn drop(&mut self) {
            assert_eq!(
                with_task_local(LocalIdentity::Constant("late"), || 0, |_| ()),
                Err(FiberLocalError::TearingDown)
            );
            self.1.lock().unwrap().push(self.0);
            if self.2 {
                std::panic::panic_any(self.0)
            }
        }
    }
    struct Frame {
        queue: Arc<Queue>,
        log: Log,
        mode: &'static str,
    }
    impl Future for Frame {
        type Output = i64;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<i64> {
            let state = self.queue.state.lock().unwrap();
            let grant = state.slots[0].permit.unwrap().policy_grant.unwrap();
            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
            self.log.lock().unwrap().push("poll");
            drop(state);
            for key in ["a", "b", "a"] {
                with_task_local(
                    LocalIdentity::Constant(key),
                    || Local(key, self.log.clone(), self.mode == "panic"),
                    |_| (),
                )
                .unwrap();
            }
            if self.mode == "cancel" {
                let mut state = self.queue.state.lock().unwrap();
                assert_eq!(state.request_cancel(0), Some(false));
                assert_eq!(state.slots[0].permit.unwrap().policy_grant, Some(grant));
                Poll::Pending
            } else {
                Poll::Ready(37)
            }
        }
    }
    impl Drop for Frame {
        fn drop(&mut self) {
            assert!(ACTIVE_TASK.get().is_some());
            let state = self.queue.state.lock().unwrap();
            assert_eq!(state.slots[0].execution, Execution::Cleaning);
            assert!(state.slots[0].permit.unwrap().policy_grant.is_some());
            assert_eq!(state.outstanding, 1);
            self.log.lock().unwrap().push("frame");
        }
    }
    fn state() -> State {
        let mut s = State::new(0);
        s.heavy_lane = Some(HeavyLane {
            limit: NonZeroUsize::MIN,
            max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
            live: 0,
            charged_cpu_ns: 0,
            clock_failed: false,
            quantum_cpu_ns: None,
            drain_on_clock_failure: false,
            policy: Some(HeavyPolicy::new(Policy::Fifo, NonZeroU32::MIN, BTreeMap::new()).unwrap()),
        });
        s.admit_task(true);
        s
    }
    for mode in ["ready", "cancel", "cold", "panic"] {
        let mut s = state();
        if mode == "cold" {
            assert_eq!(s.request_cancel(0), Some(false));
        }
        let queue = Queue::with_cpu_clock(s, Some(|| Some(12)));
        let log: Log = Arc::default();
        let frame = Frame {
            queue: queue.clone(),
            log: log.clone(),
            mode,
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            drive_pinned_on(
                queue.clone(),
                Worker::Source,
                [Some(Computation::Stackless(Box::pin(frame)))],
                [None],
                |interval| {
                    assert!(ACTIVE_TASK.get().is_none());
                    let state = queue.state.lock().unwrap();
                    let slot = &state.slots[interval.task];
                    assert!(slot.permit.unwrap().policy_grant.is_some());
                    log.lock()
                        .unwrap()
                        .push(if slot.execution == Execution::Cleaning {
                            "commit"
                        } else {
                            "pending"
                        });
                },
            )
        }));
        assert!(ACTIVE_TASK.get().is_none());
        let events = log.lock().unwrap().clone();
        let s = queue.state.lock().unwrap();
        let lane = s.heavy_lane.as_ref().unwrap();
        if mode == "panic" {
            assert_eq!(*outcome.unwrap_err().downcast::<&str>().unwrap(), "b");
            assert_eq!(events, ["poll", "frame", "b", "a"]);
            assert_eq!(s.slots[0].execution, Execution::Cleaning);
            assert_eq!((s.outstanding, lane.live), (1, 1));
            continue;
        }
        assert_eq!(outcome.unwrap(), [(mode == "ready").then_some(37)]);
        assert_eq!(s.slots[0].execution, Execution::Terminal);
        assert_eq!((s.outstanding, lane.live), (0, 0));
        assert!(s.slots[0].permit.is_none());
        match mode {
            "cold" => assert_eq!(events, ["frame", "commit"]),
            "cancel" => assert_eq!(events, ["poll", "pending", "frame", "b", "a", "commit"]),
            _ => assert_eq!(events, ["poll", "frame", "b", "a", "commit"]),
        }
    }

    // Use the hosted-policy compilation without the multi-group test cfg.
    // A parked task keeps its admission while ordinary work uses its worker.
    let mut s = state();
    s.admission_open = true;
    s.admit_task(true);
    s.slots[1].worker = Worker::Destination;
    s.admit();
    s.policy_workers = Some([Worker::Source as usize].into_iter().collect());
    assert!(s.dispatch_on(Worker::Destination).is_none());
    let parked = s.dispatch().unwrap();
    assert!(s.start_cpu(parked, Some(100)));
    s.finish_pending(parked, DispatchEnd::Wait, None, Some(103));
    let peer = s.dispatch().unwrap();
    assert_eq!(peer.task, 2);
    assert_eq!(s.request_cancel(parked.task), Some(true));
    assert!(s.try_admit_task(true).is_none());
    assert!(s.dispatch().is_none());
    s.policy_workers
        .as_mut()
        .unwrap()
        .insert(Worker::Destination as usize);
    let other = s.dispatch_on(Worker::Destination).unwrap();
    assert!(s.start_cpu(other, Some(1)));
    s.begin_cleanup(peer);
    s.begin_cleanup(other);
    s.settle(other, Some(5));
    assert!(s.dispatch().is_none());
    s.settle(peer, None);
    let cleanup = s.dispatch().unwrap();
    assert!(cleanup.cancel_requested);
    assert_eq!(cleanup.task, parked.task);
    assert!(s.start_cpu(cleanup, Some(200)));
    s.begin_cleanup(cleanup);
    for invalid in [
        parked,
        Interval {
            worker: Worker::Destination,
            ..cleanup
        },
    ] {
        assert!(s
            .commit_dispatch(invalid, DispatchEnd::Terminal, None, Some(201))
            .is_none());
    }
    assert_eq!(s.heavy_lane.as_ref().unwrap().live, 1);
    s.settle(cleanup, Some(205));
    assert!(s
        .commit_dispatch(cleanup, DispatchEnd::Terminal, None, Some(206))
        .is_none());
    let lane = s.heavy_lane.unwrap();
    assert_eq!((s.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, 12));

    // Queue position differs from task number. A stale interval cannot
    // consume the fresh grant after the selected task is dispatched again.
    let mut s = state();
    s.slots[0].worker = Worker::Destination;
    s.admit_task(true);
    s.runnable.swap(0, 1);
    let old = s.dispatch().unwrap();
    assert_eq!(old.task, 1);
    let original = s.slots[1].permit.unwrap().policy_grant.unwrap();
    assert!(s.start_cpu(old, Some(10)));
    s.wake(old);
    s.finish_pending(old, DispatchEnd::Wait, None, Some(12));
    let new = s.dispatch().unwrap();
    assert_eq!(new.task, 1);
    assert_eq!(new.generation, old.generation + 1);
    let current = s.slots[1].permit.unwrap().policy_grant.unwrap();
    assert_ne!(current, original);
    assert!(s.start_cpu(new, Some(12)));
    s.begin_cleanup(new);
    assert!(s
        .commit_dispatch(old, DispatchEnd::Terminal, None, Some(13))
        .is_none());
    assert_eq!(s.slots[1].permit.unwrap().policy_grant, Some(current));
    s.settle(new, Some(15));
    assert_eq!(s.heavy_lane.unwrap().charged_cpu_ns, 5);

    let mut p =
        HeavyPolicy::new(Policy::Fifo, NonZeroU32::new(3).unwrap(), BTreeMap::new()).unwrap();
    let selected = ReadyHeavy {
        task: 7,
        worker: 1,
        group: 0,
        ready_sequence: 0,
    };
    let g = p.reserve(selected).unwrap();
    for conflict in [
        selected,
        ReadyHeavy {
            worker: 0,
            ..selected
        },
        ReadyHeavy {
            task: 8,
            ..selected
        },
    ] {
        assert_eq!(p.reserve(conflict), Err(PolicyError::GrantUnavailable));
    }
    p.settle(g.id, 7).unwrap();
    assert_eq!(p.settle(g.id, 7), Err(PolicyError::UnknownGrant));

    let mut full = HeavyPolicy::new(Policy::Fifo, NonZeroU32::MIN, BTreeMap::new()).unwrap();
    let g = full.reserve(selected).unwrap();
    assert_eq!(
        full.reserve(ReadyHeavy {
            task: 9,
            worker: 2,
            ..selected
        }),
        Err(PolicyError::GrantUnavailable)
    );
    full.discard_after_handoff(g.id).unwrap();
    let mut fair = HeavyPolicy::new(
        Policy::FairShare(std::num::NonZeroU64::MIN),
        NonZeroU32::MIN,
        BTreeMap::from([(0, NonZeroU32::MIN)]),
    )
    .unwrap();
    assert_eq!(fair.reserve(selected), Err(PolicyError::UnknownGroup(0)));

    // clear refuses a live borrow before sealing. Retrying after release
    // destroys the payload once and subsequent calls cannot recreate it.
    struct Counter(Log);
    impl Drop for Counter {
        fn drop(&mut self) {
            self.0.lock().unwrap().push("once");
        }
    }
    let locals = TaskLocals::default();
    let log: Log = Arc::default();
    locals
        .with(
            LocalIdentity::Constant("k"),
            || Counter(log.clone()),
            |_| {
                assert!(
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| locals.clear()))
                        .is_err()
                );
                assert!(!locals.tearing_down.get());
            },
        )
        .unwrap();
    assert!(log.lock().unwrap().is_empty());
    locals.clear();
    locals.clear();
    assert_eq!(*log.lock().unwrap(), ["once"]);
    assert_eq!(
        locals.with(
            LocalIdentity::Constant("k"),
            || Counter(log.clone()),
            |_| ()
        ),
        Err(FiberLocalError::TearingDown)
    );
}
