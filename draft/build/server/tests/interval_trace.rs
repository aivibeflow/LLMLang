#![cfg(target_os = "linux")]
// The included hosted translation unit has its own tests and build flags.
#![allow(dead_code, unexpected_cfgs)]

#[path = "../../../src/server/interval_accounting.rs"]
mod interval_accounting;
#[path = "../../../src/server/interval_trace.rs"]
mod interval_trace;
include!("../../../src/server/native_local_tasks.rs");

mod projection {
    use super::__llmlang_local_tasks::{task_offload_i64, task_run_pair_i64, task_yield};
    use super::interval_accounting::{self, Clock, Owner, Sample, Work};
    use super::interval_trace::{replay, Boundary, Error};
    use rustix::time::{clock_gettime, ClockId};
    use serde::Deserialize;
    use std::collections::BTreeMap;
    use std::future::{poll_fn, Future};
    use std::sync::{Arc, Mutex};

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
            cpu_ns: fn() -> Option<u64>,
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
