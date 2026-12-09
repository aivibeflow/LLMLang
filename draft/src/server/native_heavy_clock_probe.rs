// Optional real-clock probe. The deterministic scheduler tests use their own clock.
#[test]
#[ignore = "measure with measure_pinned_heavy.py"]
fn measure_two_pinned_heavy_grants() {
    use crate::heavy_policy::Policy;
    use std::{hint::black_box, num::{NonZeroU32, NonZeroU64, NonZeroUsize}, thread};

    const QUANTUM_NS: u64 = 200_000;
    const HEAVY_ITERATIONS: u64 = 1_048_576;
    const FOREGROUND_ITERATIONS: u64 = 131_072;
    const CHECK_STRIDE: u64 = 64;
    const CLOCK_PROBE_READS: usize = 256;
    const TIMEOUT: Duration = Duration::from_secs(5);

    thread_local! {
        static LAST_SAMPLE: Cell<Option<u64>> = const { Cell::new(None) };
    }
    fn sample() -> Option<u64> {
        let reading = thread_cpu_time_ns();
        LAST_SAMPLE.set(reading);
        reading
    }
    fn observed_clock_step() -> Option<u64> {
        let mut previous = thread_cpu_time_ns().expect("thread CPU clock");
        let mut smallest = None;
        for _ in 0..CLOCK_PROBE_READS {
            let next = thread_cpu_time_ns().expect("thread CPU clock");
            let delta = next.checked_sub(previous).expect("monotonic thread CPU clock");
            if delta > 0 {
                smallest = Some(smallest.map_or(delta, |value: u64| value.min(delta)));
            }
            previous = next;
        }
        smallest
    }

    let resolution = thread_cpu_resolution_ns().expect("thread CPU clock resolution");
    let quantum = NonZeroU64::new(QUANTUM_NS).unwrap();
    assert!(quantum >= resolution, "configured quantum below reported resolution");
    let permits = NonZeroU32::new(2).unwrap();
    println!("clock=CLOCK_THREAD_CPUTIME_ID resolution_ns={resolution} available_parallelism={} quantum_ns={quantum} check_stride={CHECK_STRIDE} heavy_iterations={HEAVY_ITERATIONS} foreground_iterations={FOREGROUND_ITERATIONS} clock_probe_reads={CLOCK_PROBE_READS}",
        thread::available_parallelism().unwrap());

    for (name, policy) in [("uniform", Policy::Uniform(quantum)), ("fair-share", Policy::FairShare(quantum))] {
        let weights = if matches!(policy, Policy::FairShare(_)) {
            BTreeMap::from([(0, NonZeroU32::MIN), (1, permits)])
        } else {
            BTreeMap::new()
        };
        let mut state = State::new(0);
        state.policy_workers = Some(BTreeSet::from([Worker::Source as usize, Worker::Destination as usize]));
        state.heavy_lane = Some(HeavyLane {
            limit: NonZeroUsize::new(2).unwrap(),
            quantum_cpu_ns: Some(quantum),
            live: 0,
            charged_cpu_ns: 0,
            clock_failed: false,
            drain_on_clock_failure: true,
            policy: Some(HeavyPolicy::new(policy, permits, weights).unwrap()),
        });
        state.admit_task(true);
        state.admit_task(true);
        let foreground_ready = Instant::now();
        state.admit();
        state.slots[1].worker = Worker::Destination;
        state.slots[1].policy_group = 1;
        state.slots[2].worker = Worker::Foreground;
        let queue = Queue::with_cpu_clock(state, Some(sample));
        let (entered, wait_entered) = mpsc::channel();

        let (workers, (foreground_ns, ready_to_start_ns)) = thread::scope(|scope| {
            let mut workers = Vec::new();
            let mut start = Vec::new();
            for (task, worker) in [Worker::Source, Worker::Destination].into_iter().enumerate() {
                let (signal, wait_start) = mpsc::channel();
                start.push(signal);
                let queue = Arc::clone(&queue);
                let entered = entered.clone();
                workers.push(scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    let observed_step = observed_clock_step();
                    let owner = thread::current().id();
                    let fiber = Fiber::new(|| {
                        entered.send(worker).unwrap();
                        wait_start.recv_timeout(TIMEOUT).unwrap();
                        let mut value = 0u64;
                        for iteration in 0..HEAVY_ITERATIONS {
                            value = black_box(value).wrapping_add(iteration);
                            if iteration % CHECK_STRIDE == CHECK_STRIDE - 1
                                && unsafe { checked_cpu_checkpoint() }
                            {
                                assert_eq!(thread::current().id(), owner);
                            }
                        }
                        Some(black_box(value) as i64)
                    }).unwrap();
                    let mut tasks = [None, None, None];
                    tasks[task] = Some(Computation::Fiber(Box::pin(fiber)));
                    let mut intervals = Vec::new();
                    let outcomes = drive_pinned_on(Arc::clone(&queue), worker, tasks, [None, None, None], |interval| {
                        let state = queue.state.lock().unwrap();
                        let slot = &state.slots[interval.task];
                        let permit = slot.permit.expect("live heavy grant before commit");
                        let finish = LAST_SAMPLE.get().expect("sample taken before leaving task context");
                        let cpu_ns = finish.checked_sub(permit.cpu_start.expect("interval start")).unwrap();
                        intervals.push((interval.generation, permit.pause_requested, cpu_ns));
                    });
                    assert_eq!(outcomes[task], Some((HEAVY_ITERATIONS * (HEAVY_ITERATIONS - 1) / 2) as i64));
                    (worker, observed_step, intervals)
                }));
            }
            let queue = Arc::clone(&queue);
            let foreground = scope.spawn(move || {
                let _abort = AbortMovableDispatch(&queue);
                let _execution = ExecutionGuard::enter().unwrap();
                let first = wait_entered.recv_timeout(TIMEOUT).unwrap();
                let second = wait_entered.recv_timeout(TIMEOUT).unwrap();
                assert_ne!(first, second);
                let observation = Cell::new(None);
                let ordinary = async {
                    let ready_to_start_ns = foreground_ready.elapsed().as_nanos();
                    {
                        let state = queue.state.lock().unwrap();
                        assert_eq!(state.heavy_lane.as_ref().unwrap().live, 2);
                        assert!(state.slots[2].permit.is_none());
                    }
                    let begin = thread_cpu_time_ns().expect("foreground start");
                    for signal in start {
                        signal.send(()).unwrap();
                    }
                    let mut value = 0u64;
                    for iteration in 0..FOREGROUND_ITERATIONS {
                        value = black_box(value).wrapping_add(iteration);
                    }
                    let finish = thread_cpu_time_ns().expect("foreground finish");
                    observation.set(Some((finish.checked_sub(begin).unwrap(), ready_to_start_ns)));
                    black_box(value) as i64
                };
                let outcomes = drive_pinned_on(
                    Arc::clone(&queue), Worker::Foreground,
                    [None, None, Some(Computation::Stackless(Box::pin(ordinary)))],
                    [None, None, None], |_| {},
                );
                assert_eq!(outcomes[2], Some((FOREGROUND_ITERATIONS * (FOREGROUND_ITERATIONS - 1) / 2) as i64));
                observation.into_inner().unwrap()
            });
            (workers.into_iter().map(|worker| worker.join().unwrap()).collect::<Vec<_>>(), foreground.join().unwrap())
        });

        let state = queue.state.lock().unwrap();
        let lane = state.heavy_lane.as_ref().unwrap();
        let total: u128 = workers.iter().flat_map(|(_, _, intervals)| intervals.iter())
            .map(|(_, _, cpu_ns)| u128::from(*cpu_ns)).sum();
        assert_eq!((state.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, total));
        assert!(!lane.clock_failed);
        for (worker, observed_step, intervals) in workers {
            println!("policy={name} worker={worker:?} observed_min_positive_step_ns={}",
                observed_step.map_or_else(|| "unobserved".into(), |step| step.to_string()));
            for (generation, paused, cpu_ns) in intervals {
                let end = if paused { "quantum" } else { "terminal" };
                let overrun = cpu_ns.saturating_sub(QUANTUM_NS);
                println!("policy={name} worker={worker:?} epoch={generation} end={end} cpu_ns={cpu_ns} overrun_ns={overrun}");
            }
        }
        println!("policy={name} foreground_service_ns={foreground_ns} ready_to_start_wall_ns={ready_to_start_ns} live_heavy_at_start=2 heavy_charged_ns={total}");
    }
}
