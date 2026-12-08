#![cfg(target_os = "linux")]
// The included hosted translation unit has its own tests and build flags.
#![allow(dead_code, unexpected_cfgs)]

#[path = "../../../src/server/interval_accounting.rs"]
mod interval_accounting;
#[path = "../../../src/server/interval_trace.rs"]
mod interval_trace;
#[cfg(llmlang_stackful)]
#[path = "../../../src/server/native_fiber_stack.rs"]
mod native_fiber_stack;
include!("../../../src/server/native_local_tasks.rs");

mod projection {
    use super::__llmlang_local_tasks::{
        task_cancel, task_cancel_new, task_completion, task_completion_is_ready, task_completion_wait,
        task_current_cancel_requested, task_offload_i64, task_run_cancellable_pair_i64,
        task_run_pair_i64, task_yield, TaskCancel, TaskCompletion,
    };
    use super::interval_accounting::{self, Clock, Owner, Sample, Work};
    use super::interval_trace::{replay, Boundary, Error};
    use rustix::time::{clock_gettime, ClockId};
    use serde::Deserialize;
    use std::cell::Cell;
    use std::collections::BTreeMap;
    use std::future::{pending, poll_fn, Future};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, ThreadId};

    const READER: Owner = Owner {
        task: 1,
        task_lifetime: 1,
        scope: 1,
        scope_lifetime: 1,
    };
    const PEER: Owner = Owner { task: 2, ..READER };
    const HOST: Clock = Clock(1, 1);
    const OFFLOAD: Clock = Clock(2, 1);
    const INVOCATION: u64 = 7;

    fn sample(clock: Clock, cpu_ns: Option<u64>) -> Sample {
        Sample { clock, cpu_ns }
    }

    #[derive(Default)]
    struct Capture(Mutex<Vec<Boundary>>);

    impl Capture {
        fn around<T>(
            &self,
            work: Work,
            clock: Clock,
            cpu_ns: impl Fn() -> Option<u64>,
            run: impl FnOnce() -> T,
        ) -> T {
            let segment = {
                let mut trace = self.0.lock().unwrap();
                let segment = trace.len() as u64;
                trace.push(Boundary::Enter {
                    segment,
                    work,
                    sample: sample(clock, cpu_ns()),
                });
                segment
            };
            let output = run();
            let end = sample(clock, cpu_ns());
            self.0.lock().unwrap().push(Boundary::Leave { segment, sample: end });
            output
        }
    }

    // Test-only clock sampling around the fixture's polls and offload closure.
    fn linux_cpu_ns() -> Option<u64> {
        let reading = clock_gettime(ClockId::ThreadCPUTime);
        u64::try_from(reading.tv_sec).ok()?.checked_mul(1_000_000_000)?
            .checked_add(u64::try_from(reading.tv_nsec).ok()?)
    }

    fn unavailable() -> Option<u64> {
        None
    }

    async fn trace_polls(
        capture: &Capture,
        owner: Owner,
        cpu_ns: fn() -> Option<u64>,
        task: impl Future<Output = i64>,
    ) -> i64 {
        let mut task = std::pin::pin!(task);
        poll_fn(|context| {
            capture.around(Work::Dispatch(owner), HOST, cpu_ns, || {
                task.as_mut().poll(context)
            })
        })
        .await
    }

    #[test]
    fn hosted_polls_and_real_offload_replay_with_missing_peer_samples() {
        let capture = Arc::new(Capture::default());
        capture.0.lock().unwrap().push(Boundary::Delegation {
            invocation: INVOCATION,
            requester: READER,
        });
        let worker_capture = capture.clone();
        let host_thread = std::thread::current().id();
        let pair = task_run_pair_i64(
            trace_polls(&capture, READER, linux_cpu_ns, async move {
                task_yield().await;
                task_offload_i64(move || {
                    assert_ne!(std::thread::current().id(), host_thread);
                    worker_capture.around(
                        Work::Delegated { invocation: INVOCATION },
                        OFFLOAD,
                        linux_cpu_ns,
                        || {
                            for n in 0..128 {
                                std::hint::black_box(n);
                            }
                            41
                        },
                    )
                }).await.unwrap().value
            }),
            trace_polls(&capture, PEER, unavailable, async { 17 }),
        ).unwrap();
        assert_eq!((pair.first, pair.second), (41, 17));

        let trace = capture.0.lock().unwrap();
        let ledger = replay(trace.iter().copied().chain(trace.iter().copied())).unwrap();
        let reader = ledger.observe(READER);
        let own = reader.own.exact_cpu_ns().unwrap();
        let delegated = reader.delegated.exact_cpu_ns().unwrap();
        assert!(reader.own.measured_intervals >= 2);
        assert_eq!(reader.delegated.measured_intervals, 1);
        assert_eq!(reader.total().exact_cpu_ns(), Some(own + delegated));

        let peer = ledger.observe(PEER).total();
        assert_eq!(peer.unavailable_intervals, 1);
        assert_eq!(peer.exact_cpu_ns(), None);
    }

    // Replay labels are assigned only after matching the actual executor task.
    // This captures the destructor's work inside the active task context.
    struct Cleanup<'a, F: Fn() -> Option<u64>> {
        capture: &'a Capture,
        owner: TaskCompletion,
        worker: ThreadId,
        cpu_ns: F,
        finished: &'a Cell<bool>,
    }

    impl<F: Fn() -> Option<u64>> Drop for Cleanup<'_, F> {
        fn drop(&mut self) {
            self.capture.around(Work::Cleanup(READER), HOST, &self.cpu_ns, || {
                assert_eq!(self.owner.matches_current_task(), Some(true));
                assert_eq!(thread::current().id(), self.worker);
                assert_eq!(task_current_cancel_requested(), Some(true));
                assert!(!task_completion_is_ready(&self.owner));
                assert!(!self.finished.replace(true));
            });
        }
    }

    fn sample_tick(ticks: &Cell<u64>) -> Option<u64> {
        ticks.set(ticks.get() + 10);
        Some(ticks.get())
    }

    async fn cancel_reader(
        capture: &Capture,
        reader: &TaskCancel,
        peer: &TaskCancel,
        finished: &Cell<bool>,
        ticks: &Cell<u64>,
    ) -> i64 {
        let owner = task_completion(reader).unwrap();
        let peer = task_completion(peer).unwrap();
        capture.around(Work::Dispatch(PEER), HOST, || sample_tick(ticks), || {
            assert_eq!(peer.matches_current_task(), Some(true));
            assert_eq!(owner.matches_current_task(), Some(false));
            assert!(!finished.get());
            assert!(task_cancel(reader));
        });
        task_completion_wait(&owner).await;
        assert!(finished.get());
        19
    }

    fn assert_cleanup_replay(capture: Capture, measure_cleanup: bool) {
        let trace = capture.0.into_inner().unwrap();
        let cleanup: Vec<_> = trace.iter().filter_map(|event| match event {
            Boundary::Enter { segment, work: Work::Cleanup(READER), .. } => Some(*segment),
            _ => None,
        }).collect();
        assert_eq!(cleanup.len(), 1);
        let ledger = replay(trace.iter().copied().chain(trace.iter().copied())).unwrap();
        let own = ledger.observe(READER).own;
        let measured = u128::from(measure_cleanup);
        assert_eq!(own.known_cpu_ns, 10 + 10 * measured);
        assert_eq!(own.measured_intervals, 1 + measured);
        assert_eq!(own.unavailable_intervals, 1 - measured);
        assert_eq!(own.exact_cpu_ns(), measure_cleanup.then_some(20));
        assert_eq!(ledger.observe(PEER).own.exact_cpu_ns(), Some(10));

        let incomplete = trace.into_iter().filter(|event|
            !matches!(event, Boundary::Leave { segment, .. } if *segment == cleanup[0]));
        assert!(matches!(replay(incomplete), Err(Error::LeaveMissing(segment)) if segment == cleanup[0]));
    }

    #[test]
    fn cancelled_frame_cleanup_replays_under_the_original_task_lifetime() {
        for measure_cleanup in [true, false] {
            let capture = Capture::default();
            let reader = task_cancel_new();
            let peer = task_cancel_new();
            let finished = Cell::new(false);
            let ticks = Cell::new(0);
            let worker = thread::current().id();
            let pair = task_run_cancellable_pair_i64(
                &reader,
                async {
                    let owner = task_completion(&reader).unwrap();
                    capture.around(Work::Dispatch(READER), HOST, || sample_tick(&ticks), || {
                        assert_eq!(owner.matches_current_task(), Some(true));
                        assert_eq!(thread::current().id(), worker);
                    });
                    let _cleanup = Cleanup {
                        capture: &capture, owner, worker, finished: &finished,
                        cpu_ns: || if measure_cleanup { sample_tick(&ticks) } else { None },
                    };
                    pending::<i64>().await
                },
                &peer,
                cancel_reader(&capture, &reader, &peer, &finished, &ticks),
            ).unwrap();
            assert_eq!((pair.first, pair.second), (None, Some(19)));
            assert_cleanup_replay(capture, measure_cleanup);
        }
    }

    #[cfg(llmlang_stackful)]
    #[test]
    fn cancelled_fiber_cleanup_replays_under_the_original_task_lifetime() {
        use super::__llmlang_local_tasks::{
            task_fiber_cancel_current, task_fiber_wait_cancel, task_run_cancellable_fiber_pair_i64,
        };

        for measure_cleanup in [true, false] {
            let capture = Capture::default();
            let reader = task_cancel_new();
            let peer = task_cancel_new();
            let finished = Cell::new(false);
            let ticks = Cell::new(0);
            let worker = thread::current().id();
            let pair = task_run_cancellable_fiber_pair_i64(
                &reader,
                || {
                    let owner = task_completion(&reader).unwrap();
                    capture.around(Work::Dispatch(READER), HOST, || sample_tick(&ticks), || {
                        assert_eq!(owner.matches_current_task(), Some(true));
                        assert_eq!(thread::current().id(), worker);
                    });
                    let _cleanup = Cleanup {
                        capture: &capture, owner, worker, finished: &finished,
                        cpu_ns: || if measure_cleanup { sample_tick(&ticks) } else { None },
                    };
                    // End the dispatch sample before parking. Destructors run on
                    // this stack when the scheduler resumes it for cancellation.
                    assert!(task_fiber_wait_cancel());
                    assert!(task_fiber_cancel_current());
                    None
                },
                &peer,
                cancel_reader(&capture, &reader, &peer, &finished, &ticks),
            ).unwrap();
            assert_eq!((pair.first, pair.second), (None, Some(19)));
            assert_cleanup_replay(capture, measure_cleanup);
        }
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum FixtureTask {
        Reader,
        Worker,
    }

    #[derive(Deserialize)]
    struct FixtureRun {
        dispatch_segments: Vec<(FixtureTask, u64)>,
        profiled: BTreeMap<String, u64>,
    }

    #[test]
    fn replays_the_retained_native_rt26_dispatch_sample() {
        let runs: BTreeMap<String, FixtureRun> = serde_json::from_str(include_str!(
            "../../../../research/runtime-and-systems/RT-26/COROUTINE-CPU-01/sample.json"
        )).unwrap();
        for case in ["normal", "cancel"] {
            let run = &runs[case];
            let mut cursor: u64 = 0;
            let mut trace = Vec::new();
            for (index, (task, elapsed)) in run.dispatch_segments.iter().enumerate() {
                let segment = index as u64;
                let owner = match task {
                    FixtureTask::Reader => READER,
                    FixtureTask::Worker => PEER,
                };
                // The archive retains disjoint same-thread deltas only.
                // Pack them on a relative axis without asserting absolute samples.
                trace.push(Boundary::Enter {
                    segment,
                    work: Work::Dispatch(owner),
                    sample: sample(HOST, Some(cursor)),
                });
                cursor = cursor.checked_add(*elapsed).unwrap();
                trace.push(Boundary::Leave { segment, sample: sample(HOST, Some(cursor)) });
            }
            let ledger = replay(trace).unwrap();
            for (label, owner) in [("reader", READER), ("worker", PEER)] {
                let observation = ledger.observe(owner);
                assert_eq!(observation.own.exact_cpu_ns(), Some(u128::from(run.profiled[label])));
                assert_eq!(observation.delegated.measured_intervals, 0);
            }
        }
    }

    #[test]
    fn an_incomplete_capture_is_distinct_from_an_unavailable_sample() {
        let enter = Boundary::Enter {
            segment: 3,
            work: Work::Dispatch(READER),
            sample: sample(HOST, Some(10)),
        };
        let leave = Boundary::Leave { segment: 3, sample: sample(HOST, None) };
        assert_eq!(replay([enter]).err(), Some(Error::LeaveMissing(3)));
        assert_eq!(replay([leave]).err(), Some(Error::EnterMissing(3)));
        let ledger = replay([enter, leave]).unwrap();
        assert_eq!(ledger.observe(READER).own.unavailable_intervals, 1);
        assert_eq!(ledger.observe(READER).own.exact_cpu_ns(), None);
        let different_leave = Boundary::Leave { segment: 3, sample: sample(HOST, Some(10)) };
        assert_eq!(
            replay([enter, leave, different_leave]).err(),
            Some(Error::Interval { segment: 3, cause: interval_accounting::Error::ConflictingEvent }),
        );
    }
}
