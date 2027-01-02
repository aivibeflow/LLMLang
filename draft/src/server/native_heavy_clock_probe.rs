// Optional real-clock probe. The deterministic scheduler tests use their own clock.
#[test]
#[ignore = "measure with measure_pinned_heavy.py"]
fn measure_two_pinned_heavy_grants() {
    use crate::heavy_policy::Policy;
    use std::{hint::black_box, num::{NonZeroU32, NonZeroU64, NonZeroUsize}, thread};

    const QUANTUM_NS: u64 = 200_000;
    const HEAVY_TASKS: usize = 4;
    const FOREGROUND: usize = HEAVY_TASKS;
    const TASKS: usize = FOREGROUND + 1;
    const SHORT_ITERATIONS: u64 = 262_144;
    const LONG_ITERATIONS: u64 = 1_048_576;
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

    let seed = std::env::var("LLMLANG_HEAVY_MEASURE_SEED").map_or(0, |seed| {
        seed.parse::<u64>().expect("unsigned measurement seed")
    });
    // Each group has one short and one long job. The seed swaps placement
    // within each group and supplies bounded, checkpoint-aligned jitter.
    let mut jitter = seed;
    let work: [u64; HEAVY_TASKS] = std::array::from_fn(|task| {
        jitter = jitter.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let short_worker = ((seed >> (task / 2)) & 1) as usize;
        let base = if task % 2 == short_worker { SHORT_ITERATIONS } else { LONG_ITERATIONS };
        base + (jitter >> 56) * CHECK_STRIDE
    });

    let resolution = thread_cpu_resolution_ns().expect("thread CPU clock resolution");
    let quantum = NonZeroU64::new(QUANTUM_NS).unwrap();
    assert!(quantum >= resolution, "configured quantum below reported resolution");
    let permits = NonZeroU32::new(2).unwrap();
    println!("clock=CLOCK_THREAD_CPUTIME_ID resolution_ns={resolution} available_parallelism={} quantum_ns={quantum} check_stride={CHECK_STRIDE} seed={seed} heavy_tasks={HEAVY_TASKS} running_cap={permits} foreground_iterations={FOREGROUND_ITERATIONS} clock_probe_reads={CLOCK_PROBE_READS}",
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
            max_outstanding: NonZeroU32::new(HEAVY_TASKS.try_into().unwrap()).unwrap(),
            quantum_cpu_ns: Some(quantum),
            live: 0,
            charged_cpu_ns: 0,
            clock_failed: false,
            drain_on_clock_failure: true,
            policy: Some(HeavyPolicy::new(policy, permits, weights).unwrap()),
        });
        let admitted = Instant::now();
        for task in 0..HEAVY_TASKS {
            state.admit_task(true);
            state.slots[task].worker = if task % 2 == 0 { Worker::Source } else { Worker::Destination };
            state.slots[task].policy_group = (task / 2) as u64;
        }
        state.admit();
        state.slots[FOREGROUND].worker = Worker::Foreground;
        let queue = Queue::with_cpu_clock(state, Some(sample));
        let (entered, wait_entered) = mpsc::channel();

        let (workers, (foreground_ns, ready_to_start_ns, queued)) = thread::scope(|scope| {
            let mut workers = Vec::new();
            let mut start = Vec::new();
            for (worker_index, worker) in [Worker::Source, Worker::Destination].into_iter().enumerate() {
                let (signal, wait_start) = mpsc::channel();
                start.push(signal);
                let queue = Arc::clone(&queue);
                let entered = entered.clone();
                workers.push(scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    let observed_step = observed_clock_step();
                    let owner = thread::current().id();
                    let gate = RefCell::new(Some((entered, wait_start)));
                    let first_dispatches: [Cell<Option<u128>>; HEAVY_TASKS] = std::array::from_fn(|_| Cell::new(None));
                    let mut tasks: [Option<Computation<'_>>; TASKS] = std::array::from_fn(|_| None);
                    for task in (worker_index..HEAVY_TASKS).step_by(2) {
                        let first_dispatch = &first_dispatches[task];
                        let gate = &gate;
                        let iterations = work[task];
                        let fiber = Fiber::new(move || {
                            first_dispatch.set(Some(admitted.elapsed().as_nanos()));
                            let start = gate.borrow_mut().take();
                            if let Some((entered, wait_start)) = start {
                                entered.send(worker).unwrap();
                                wait_start.recv_timeout(TIMEOUT).unwrap();
                            }
                            let mut value = 0u64;
                            for iteration in 0..iterations {
                                value = black_box(value).wrapping_add(iteration);
                                if iteration % CHECK_STRIDE == CHECK_STRIDE - 1
                                    && unsafe { checked_cpu_checkpoint() }
                                {
                                    assert_eq!(thread::current().id(), owner);
                                }
                            }
                            Some(black_box(value) as i64)
                        }).unwrap();
                        tasks[task] = Some(Computation::Fiber(Box::pin(fiber)));
                    }
                    let mut intervals = Vec::new();
                    let outcomes = drive_pinned_on(Arc::clone(&queue), worker, tasks, [const { None }; TASKS], |interval| {
                        let state = queue.state.lock().unwrap();
                        let slot = &state.slots[interval.task];
                        let permit = slot.permit.expect("live heavy grant before commit");
                        let finish = LAST_SAMPLE.get().expect("sample taken before leaving task context");
                        let cpu_ns = finish.checked_sub(permit.cpu_start.expect("interval start")).unwrap();
                        intervals.push((interval.task, interval.generation, permit.pause_requested, cpu_ns));
                    });
                    for task in (worker_index..HEAVY_TASKS).step_by(2) {
                        assert_eq!(outcomes[task], Some((work[task] * (work[task] - 1) / 2) as i64));
                    }
                    (worker, observed_step, first_dispatches.map(Cell::into_inner), intervals)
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
                    let ready_to_start_ns = admitted.elapsed().as_nanos();
                    let queued = {
                        let state = queue.state.lock().unwrap();
                        assert_eq!(state.heavy_lane.as_ref().unwrap().live, 2);
                        assert!(state.slots[FOREGROUND].permit.is_none());
                        let mask = std::array::from_fn::<_, HEAVY_TASKS, _>(|task| {
                            state.slots[task].execution == Execution::Runnable
                        });
                        assert_eq!(mask.iter().filter(|&&waiting| waiting).count(), 2);
                        mask
                    };
                    let begin = thread_cpu_time_ns().expect("foreground start");
                    for signal in start {
                        signal.send(()).unwrap();
                    }
                    let mut value = 0u64;
                    for iteration in 0..FOREGROUND_ITERATIONS {
                        value = black_box(value).wrapping_add(iteration);
                    }
                    let finish = thread_cpu_time_ns().expect("foreground finish");
                    observation.set(Some((finish.checked_sub(begin).unwrap(), ready_to_start_ns, queued)));
                    black_box(value) as i64
                };
                let mut tasks: [Option<Computation<'_>>; TASKS] = std::array::from_fn(|_| None);
                tasks[FOREGROUND] = Some(Computation::Stackless(Box::pin(ordinary)));
                let outcomes = drive_pinned_on(
                    Arc::clone(&queue), Worker::Foreground, tasks, [const { None }; TASKS], |_| {},
                );
                assert_eq!(outcomes[FOREGROUND], Some((FOREGROUND_ITERATIONS * (FOREGROUND_ITERATIONS - 1) / 2) as i64));
                observation.into_inner().unwrap()
            });
            (workers.into_iter().map(|worker| worker.join().unwrap()).collect::<Vec<_>>(), foreground.join().unwrap())
        });

        let state = queue.state.lock().unwrap();
        let lane = state.heavy_lane.as_ref().unwrap();
        #[derive(Default)]
        struct GroupService {
            cpu_ns: u128,
            quantum_ends: usize,
            overrun_ns: u128,
            max_overrun_ns: u64,
        }
        let mut service = [GroupService::default(), GroupService::default()];
        assert_eq!((state.outstanding, lane.live), (0, 0));
        assert!(!lane.clock_failed);
        for (worker, observed_step, first_dispatches, intervals) in workers {
            println!("policy={name} worker={worker:?} observed_min_positive_step_ns={}",
                observed_step.map_or_else(|| "unobserved".into(), |step| step.to_string()));
            for (task, first_ns) in first_dispatches.into_iter().enumerate() {
                if let Some(first_ns) = first_ns {
                    println!("policy={name} worker={worker:?} task={task} group={} iterations={} queued_at_foreground={} first_dispatch_wall_ns={first_ns}",
                        task / 2, work[task], queued[task]);
                }
            }
            for (task, generation, paused, cpu_ns) in intervals {
                let end = if paused { "quantum" } else { "terminal" };
                let overrun = cpu_ns.saturating_sub(QUANTUM_NS);
                let group = task / 2;
                let measured = &mut service[group];
                measured.cpu_ns += u128::from(cpu_ns);
                measured.quantum_ends += usize::from(paused);
                measured.overrun_ns += u128::from(overrun);
                measured.max_overrun_ns = measured.max_overrun_ns.max(overrun);
                println!("policy={name} worker={worker:?} task={task} group={group} epoch={generation} end={end} cpu_ns={cpu_ns} overrun_ns={overrun}");
            }
        }
        let total: u128 = service.iter().map(|group| group.cpu_ns).sum();
        // Reconcile exact interval charges. Fair-share's committed service
        // can include eligibility-floor adjustments, which are not CPU use.
        assert_eq!(lane.charged_cpu_ns, total);
        for (group, measured) in service.into_iter().enumerate() {
            let queued_jobs = queued[group * 2..group * 2 + 2].iter().filter(|&&waiting| waiting).count();
            println!("policy={name} group={group} queued_jobs_at_foreground={queued_jobs} group_cpu_ns={} quantum_ends={} group_overrun_ns={} group_max_overrun_ns={}",
                measured.cpu_ns, measured.quantum_ends, measured.overrun_ns, measured.max_overrun_ns);
        }
        println!("policy={name} foreground_service_ns={foreground_ns} ready_to_start_wall_ns={ready_to_start_ns} live_heavy_at_start=2 queued_heavy_at_start=2 heavy_charged_ns={total}");
    }
}
