// Hosted local execution of cold stackless computations.

mod __llmlang_local_tasks {
    #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
    use crate::heavy_policy::{GrantId, HeavyPolicy, ReadyHeavy};
    #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
    use std::collections::BTreeSet;
    use std::any::Any;
    use std::cell::{Cell, OnceCell, RefCell, RefMut, UnsafeCell};
    use std::collections::{BTreeMap, VecDeque};
    use std::future::{poll_fn, Future};
    use std::pin::Pin;
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::sync::{mpsc, Arc, Condvar, Mutex, TryLockError, Weak};
    use std::task::{Context, Poll, Wake, Waker};
    use std::time::{Duration, Instant};

    #[derive(Debug, Eq, PartialEq)]
    pub struct TaskPairI64 {
        pub first: i64,
        pub second: i64,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub struct TaskPairOutcomeI64 {
        pub first: Option<i64>,
        pub second: Option<i64>,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub struct BlockingResultI64 {
        pub value: i64,
        pub errno: i32,
    }

    pub trait BlockingValue {
        fn into_value(self) -> Option<i64>;
    }

    impl BlockingValue for i64 {
        fn into_value(self) -> Option<i64> {
            Some(self)
        }
    }

    impl<E> BlockingValue for Result<i64, E> {
        fn into_value(self) -> Option<i64> {
            self.ok()
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Execution {
        Runnable,
        Running { pending_wake: bool },
        Waiting,
        Cleaning,
        Terminal,
    }

    struct Slot {
        // Also serves as the wait generation for this poll or stack resume.
        generation: u64,
        execution: Execution,
        heavy: bool,
        #[cfg(llmlang_heavy_policy_probe)]
        policy_group: u64,
        permit: Option<HeavyPermit>,
        cancel_requested: bool,
        #[cfg(test)]
        transferred_to: Option<TaskCompletion>,
        blocking: Option<BlockingCall>,
        worker: Worker,
        returned_to_source: bool,
        completion_waiters: BTreeMap<u64, Waker>,
    }

    struct BlockingCall {
        invocation: u64,
        receipt: Option<Option<BlockingResultI64>>,
        deliver_receipt: bool,
    }

    impl Slot {
        fn occupies_worker(&self) -> bool {
            matches!(self.execution, Execution::Running { .. } | Execution::Cleaning)
        }

        fn interval(&self, task: usize) -> Interval {
            Interval {
                task,
                generation: self.generation,
                worker: self.worker,
                heavy: self.heavy,
                cancel_requested: self.cancel_requested,
                returned_to_source: self.returned_to_source,
            }
        }

        fn blocking_pending(&self) -> bool {
            self.blocking.as_ref().is_some_and(|call| call.receipt.is_none())
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct Interval {
        task: usize,
        generation: u64,
        worker: Worker,
        heavy: bool,
        cancel_requested: bool,
        returned_to_source: bool,
    }

    #[derive(Clone, Copy, Default)]
    struct HeavyPermit {
        cpu_start: Option<u64>,
        last_cpu: u64,
        pause_requested: bool,
        #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
        policy_grant: Option<GrantId>,
    }

    type CpuClock = fn() -> Option<u64>;

    struct HeavyLane {
        limit: std::num::NonZeroUsize,
        max_outstanding: std::num::NonZeroU32,
        quantum_cpu_ns: Option<std::num::NonZeroU64>,
        live: usize,
        charged_cpu_ns: u128,
        clock_failed: bool,
        drain_on_clock_failure: bool,
        #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
        policy: Option<HeavyPolicy>,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum DispatchEnd {
        Wait,
        Yield,
        Quantum,
        DeferredExit,
        Terminal,
    }

    struct State {
        slots: Vec<Slot>,
        runnable: VecDeque<usize>,
        outstanding: usize,
        heavy_lane: Option<HeavyLane>,
        last_heavy_cpu_finish: BTreeMap<Worker, u64>,
        #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
        policy_workers: Option<BTreeSet<usize>>,
        next_invocation: u64,
        dispatch_aborted: bool,
        next_completion_wait: u64,
        timers: BTreeMap<(Instant, u64), Interval>,
        next_timer: u64,
        admission_open: bool,
        // Fixed pinned batches are built before the queue is shared.
        preparing_batch: bool,
    }

    impl State {
        fn new(count: usize) -> Self {
            let mut state = Self {
                slots: Vec::with_capacity(count),
                runnable: VecDeque::with_capacity(count),
                outstanding: 0,
                heavy_lane: None,
                last_heavy_cpu_finish: BTreeMap::new(),
                #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
                policy_workers: None,
                next_invocation: 0,
                dispatch_aborted: false,
                next_completion_wait: 0,
                timers: BTreeMap::new(),
                next_timer: 0,
                admission_open: false,
                preparing_batch: true,
            };
            for _ in 0..count {
                state.admit();
            }
            state
        }

        fn admit(&mut self) {
            self.admit_task(false);
        }

        fn admit_task(&mut self, heavy: bool) {
            self.try_admit_task(heavy).expect("validated initial task batch");
        }

        fn try_admit_task(&mut self, heavy: bool) -> Option<()> {
            if heavy {
                let lane = self.heavy_lane.as_ref()?;
                let capacity = usize::try_from(lane.max_outstanding.get()).ok()?;
                // A queue may shut down before any slot has an epoch.
                // Once published only an open scope can admit replacements.
                if lane.limit.get() > capacity || lane.clock_failed || self.dispatch_aborted
                    || (!self.admission_open && !self.preparing_batch)
                {
                    return None;
                }
                // Waiting, cancelled and cleaning tasks still own their slots.
                // Use the dispatcher's terminal transition as the only release.
                let outstanding = self.slots.iter()
                    .filter(|slot| slot.heavy && slot.execution != Execution::Terminal)
                    .count();
                if outstanding >= capacity {
                    return None;
                }
            }
            self.runnable.push_back(self.slots.len());
            self.slots.push(Slot {
                generation: 0,
                execution: Execution::Runnable,
                heavy,
                #[cfg(llmlang_heavy_policy_probe)]
                policy_group: 0,
                permit: None,
                cancel_requested: false,
                #[cfg(test)]
                transferred_to: None,
                blocking: None,
                worker: Worker::Source,
                returned_to_source: false,
                completion_waiters: BTreeMap::new(),
            });
            self.outstanding += 1;
            Some(())
        }

        fn dispatch(&mut self) -> Option<Interval> {
            self.dispatch_on(Worker::Source)
        }

        fn dispatch_on(&mut self, worker: Worker) -> Option<Interval> {
            self.preparing_batch = false;
            // An ordinary poll also occupies the worker until the saved
            // handoff or terminal commit, including during local cleanup.
            if self.heavy_lane.is_some() && self.slots.iter().any(|slot| {
                slot.worker == worker && slot.occupies_worker()
            }) {
                return None;
            }
            #[cfg(all(test, llmlang_heavy_policy_probe))]
            if worker == Worker::Foreground {
                // Reserved foreground capacity is independent of heavy
                // eligibility, saturation and clock or policy failures.
                let index = self.runnable.iter().position(|&task| {
                    let slot = &self.slots[task];
                    slot.worker == worker && !slot.heavy
                })?;
                return Some(self.begin_dispatch(index));
            }
            #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
            if self.heavy_lane.as_ref().is_some_and(|lane| lane.policy.is_some() && !lane.clock_failed) {
                let mut available = self.policy_workers.clone()
                    .unwrap_or_else(|| [worker as usize].into_iter().collect());
                // A live grant already excludes its worker in choose().
                // Ordinary tasks own no grant, but their pinned queues
                // must not depress the active fair-share floor either.
                if self.policy_workers.is_some() {
                    for slot in &self.slots {
                        if !slot.heavy && slot.occupies_worker() {
                            available.remove(&(slot.worker as usize));
                        }
                    }
                }
                return self.dispatch_policy_on(worker, &available);
            }
            self.dispatch_without_policy(worker)
        }

        fn dispatch_without_policy(&mut self, worker: Worker) -> Option<Interval> {
            let heavy_available = self.heavy_lane.as_ref()
                .is_some_and(|lane| {
                    lane.live < lane.limit.get() && (!lane.clock_failed || lane.drain_on_clock_failure)
                });
            let index = self.runnable.iter().position(|&task| {
                let slot = &self.slots[task];
                slot.worker == worker && (!slot.heavy || heavy_available)
            })?;
            Some(self.begin_dispatch(index))
        }

        #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
        fn dispatch_policy_on(&mut self, worker: Worker, available: &BTreeSet<usize>) -> Option<Interval> {
            let ready = self.runnable.iter().enumerate().filter_map(|(index, &task)| {
                let slot = &self.slots[task];
                // The existing queue's positions encode the relative ready order.
                #[cfg(llmlang_heavy_policy_probe)]
                let group = slot.policy_group;
                #[cfg(not(llmlang_heavy_policy_probe))]
                let group = 0;
                slot.heavy.then_some(ReadyHeavy {
                    task, worker: slot.worker as usize, group,
                    ready_sequence: index as u64,
                })
            }).collect::<Vec<_>>();
            let ordinary = self.runnable.iter().position(|&task| {
                !self.slots[task].heavy && self.slots[task].worker == worker
            }).filter(|_| available.contains(&(worker as usize)));
            let lane = self.heavy_lane.as_mut().unwrap();
            let policy = lane.policy.as_mut().unwrap();
            let selected = match policy.choose(worker as usize, available, &ready) {
                Ok(selected) if lane.live < lane.limit.get() => selected,
                Ok(_) => None,
                Err(_) => {
                    lane.clock_failed = true;
                    return available.contains(&(worker as usize))
                        .then(|| self.dispatch_without_policy(worker)).flatten();
                }
            };
            if let Some(index) = ordinary.filter(|&index| {
                selected.is_none_or(|heavy| index as u64 <= heavy.ready_sequence)
            }) {
                return Some(self.begin_dispatch(index));
            }
            let selected = selected?;
            let grant = match policy.reserve(selected) {
                Ok(grant) => grant,
                Err(_) => {
                    lane.clock_failed = true;
                    return available.contains(&(worker as usize))
                        .then(|| self.dispatch_without_policy(worker)).flatten();
                }
            };
            let interval = self.begin_dispatch(selected.ready_sequence as usize);
            self.running_slot(interval).permit.as_mut().unwrap().policy_grant = Some(grant.id);
            Some(interval)
        }

        fn begin_dispatch(&mut self, index: usize) -> Interval {
            let task = self.runnable.remove(index).expect("runnable index");
            let slot = &mut self.slots[task];
            assert_eq!(slot.execution, Execution::Runnable);
            if slot.heavy {
                assert!(slot.permit.is_none());
                self.heavy_lane.as_mut().unwrap().live += 1;
                slot.permit = Some(HeavyPermit::default());
            }
            slot.generation = slot
                .generation
                .checked_add(1)
                .expect("dispatch epoch exhausted");
            slot.execution = Execution::Running {
                pending_wake: false,
            };
            slot.interval(task)
        }

        // Return whether a parked task became newly runnable.
        fn wake(&mut self, interval: Interval) -> bool {
            let Some(slot) = self.slots.get_mut(interval.task) else {
                return false;
            };
            if slot.generation != interval.generation {
                return false;
            }
            match &mut slot.execution {
                Execution::Running { pending_wake } => *pending_wake = true,
                Execution::Waiting => {
                    slot.execution = Execution::Runnable;
                    self.runnable.push_back(interval.task);
                    return true;
                }
                Execution::Runnable | Execution::Cleaning | Execution::Terminal => {}
            }
            false
        }

        fn request_cancel(&mut self, task: usize) -> Option<bool> {
            let slot = &mut self.slots[task];
            if slot.cancel_requested || slot.execution == Execution::Terminal {
                return None;
            }
            #[cfg(test)]
            if let Some(destination) = &slot.transferred_to {
                // The private handoff only publishes a fresh destination.
                // Lock order follows the one-way admission-to-owner route.
                if !request_admitted_task_cancel(destination) {
                    return None;
                }
                slot.cancel_requested = true;
                return Some(false);
            }
            slot.cancel_requested = true;
            if slot.execution == Execution::Waiting && !slot.blocking_pending() {
                slot.execution = Execution::Runnable;
                self.runnable.push_back(task);
                return Some(true);
            }
            Some(false)
        }

        fn cancel_admitted_tasks(&mut self) -> bool {
            self.preparing_batch = false;
            let mut changed = std::mem::take(&mut self.admission_open);
            for task in 0..self.slots.len() {
                changed |= self.request_cancel(task).is_some();
            }
            changed
        }

        fn cancel_parked_heavy_on_clock_failure(&mut self) -> bool {
            if !self.heavy_lane.as_ref().is_some_and(|lane| {
                lane.clock_failed && lane.drain_on_clock_failure
            }) {
                return false;
            }
            // A parked heavy frame may otherwise wait indefinitely for an
            // external event. Wake it through cancellation on its own worker.
            // Running grants still settle at their original commit points.
            let mut woke = false;
            for task in 0..self.slots.len() {
                let slot = &self.slots[task];
                if slot.heavy && slot.execution == Execution::Waiting {
                    woke |= self.request_cancel(task) == Some(true);
                }
            }
            woke
        }

        fn dispatch_slot(&mut self, interval: Interval) -> Option<&mut Slot> {
            self.slots.get_mut(interval.task).filter(|slot| {
                slot.generation == interval.generation && slot.worker == interval.worker
            })
        }

        fn running_dispatch(&mut self, interval: Interval) -> Option<&mut Slot> {
            self.dispatch_slot(interval)
                .filter(|slot| matches!(slot.execution, Execution::Running { .. }))
        }

        fn running_slot(&mut self, interval: Interval) -> &mut Slot {
            self.running_dispatch(interval).expect("current running dispatch")
        }

        fn start_cpu(&mut self, interval: Interval, cpu_ns: Option<u64>) -> bool {
            if !interval.heavy {
                return false;
            }
            if self.heavy_lane.as_ref().is_some_and(|lane| lane.clock_failed) {
                return false;
            }
            // A worker's clock must remain monotonic across grants. Time
            // it spends outside a heavy dispatch is still excluded.
            let previous_finish = self.last_heavy_cpu_finish.get(&interval.worker).copied();
            let Some(permit) = self.running_dispatch(interval)
                .and_then(|slot| slot.permit.as_mut())
            else {
                return false;
            };
            if permit.cpu_start.is_some() {
                return false;
            }
            let Some(cpu_ns) = cpu_ns.filter(|&now| previous_finish.is_none_or(|finish| now >= finish)) else {
                self.heavy_lane.as_mut().unwrap().clock_failed = true;
                return false;
            };
            permit.cpu_start = Some(cpu_ns);
            permit.last_cpu = cpu_ns;
            true
        }

        // This is only a request. The dispatcher still owns the grant until
        // the matching continuation returns with saved state or finishes.
        #[cfg(any(llmlang_stackful, test))]
        fn request_quantum_pause(&mut self, interval: Interval, cpu_ns: Option<u64>) -> bool {
            if !interval.heavy {
                return false;
            }
            let Some(lane) = self.heavy_lane.as_ref().filter(|lane| !lane.clock_failed) else {
                return false;
            };
            let quantum = lane.quantum_cpu_ns.map(std::num::NonZeroU64::get);
            #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
            let quantum = lane.policy.as_ref().map_or(quantum, HeavyPolicy::quantum_ns);
            let Some(quantum) = quantum else { return false };
            let Some(permit) = self.running_dispatch(interval)
                .and_then(|slot| slot.permit.as_mut())
            else {
                return false;
            };
            // No clock observation is due until the context is installed
            // and start_cpu accepts its first sample for this grant.
            if permit.cpu_start.is_none() || permit.pause_requested {
                return false;
            }
            let Some((start, now)) = permit.cpu_start.zip(cpu_ns)
                .filter(|&(_, now)| now >= permit.last_cpu)
            else {
                permit.cpu_start = None;
                self.heavy_lane.as_mut().unwrap().clock_failed = true;
                return false;
            };
            permit.last_cpu = now;
            permit.pause_requested = now - start >= quantum;
            permit.pause_requested
        }

        // Called on the dispatcher after the frame is saved, or after
        // terminal cleanup. A cancelled task can still own a live grant.
        // The caller takes the exit CPU sample before leaving task context.
        fn commit_dispatch(
            &mut self,
            interval: Interval,
            end: DispatchEnd,
            move_to: Option<Worker>,
            cpu_ns: Option<u64>,
        ) -> Option<BTreeMap<u64, Waker>> {
            let slot = self.dispatch_slot(interval)?;
            let pending_wake = match (end, slot.execution) {
                (DispatchEnd::Terminal, Execution::Cleaning) => false,
                (DispatchEnd::Terminal, _) => return None,
                (_, Execution::Running { pending_wake }) => pending_wake,
                _ => return None,
            };
            match end {
                DispatchEnd::Quantum if !slot.permit.is_some_and(|permit| permit.pause_requested) => {
                    return None;
                }
                DispatchEnd::DeferredExit if !slot.blocking_pending() => return None,
                _ => {}
            }

            let mut waiters = BTreeMap::new();
            let next = match end {
                DispatchEnd::Terminal => {
                    waiters = std::mem::take(&mut slot.completion_waiters);
                    Execution::Terminal
                }
                DispatchEnd::DeferredExit => Execution::Waiting,
                DispatchEnd::Quantum => Execution::Runnable,
                // Voluntary yield still uses the existing self-wake protocol.
                DispatchEnd::Wait | DispatchEnd::Yield => {
                    if pending_wake || (slot.cancel_requested && !slot.blocking_pending()) {
                        Execution::Runnable
                    } else {
                        Execution::Waiting
                    }
                }
            };
            if let Some(worker) = move_to {
                slot.worker = worker;
                slot.returned_to_source |= worker == Worker::Source;
            }
            slot.execution = next;
            if let Some(permit) = slot.permit.take() {
                let lane = self.heavy_lane.as_mut().unwrap();
                lane.live -= 1;
                let measured = permit.cpu_start.zip(cpu_ns)
                    .filter(|&(_, finish)| finish >= permit.last_cpu)
                    .map(|(start, finish)| (finish, finish - start));
                #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
                if let Some(id) = permit.policy_grant {
                    let policy = lane.policy.as_mut().expect("policy grant owner");
                    if measured.is_none_or(|(_, ns)| policy.settle(id, ns).is_err()) {
                        policy.discard_after_handoff(id).expect("checked live grant");
                        lane.clock_failed = true;
                    }
                }
                if let Some((finish, ns)) = measured {
                    self.last_heavy_cpu_finish.insert(interval.worker, finish);
                    lane.charged_cpu_ns += u128::from(ns);
                } else {
                    // Keep each live grant until its own handoff. The fixed native
                    // pair can drain already admitted work within the same cap.
                    lane.clock_failed = true;
                }
            }
            if next == Execution::Runnable {
                self.runnable.push_back(interval.task);
            } else if next == Execution::Terminal {
                self.outstanding -= 1;
            }
            Some(waiters)
        }

        fn finish_pending(
            &mut self,
            interval: Interval,
            end: DispatchEnd,
            move_to: Option<Worker>,
            cpu_ns: Option<u64>,
        ) {
            self.commit_dispatch(interval, end, move_to, cpu_ns)
                .expect("current suspended dispatch");
        }

        fn begin_cleanup(&mut self, interval: Interval) {
            self.running_slot(interval).execution = Execution::Cleaning;
        }

        fn cleanup_when_settled(&mut self, interval: Interval) -> bool {
            let slot = self.running_slot(interval);
            if slot.blocking_pending() {
                self.finish_pending(interval, DispatchEnd::DeferredExit, None, None);
                return false;
            }
            slot.blocking = None;
            self.begin_cleanup(interval);
            true
        }

        fn start_blocking(&mut self, task: usize) -> Option<u64> {
            let slot = &mut self.slots[task];
            if slot.heavy || slot.blocking.is_some() || slot.cancel_requested
                || !matches!(slot.execution, Execution::Running { .. })
            {
                return None;
            }
            let invocation = self.next_invocation.checked_add(1)?;
            self.next_invocation = invocation;
            slot.blocking = Some(BlockingCall { invocation, receipt: None, deliver_receipt: true });
            Some(invocation)
        }

        fn finish_blocking(
            &mut self,
            task: usize,
            invocation: u64,
            receipt: Option<BlockingResultI64>,
        ) -> bool {
            let slot = &mut self.slots[task];
            let Some(call) = slot.blocking.as_mut()
                .filter(|call| call.invocation == invocation && call.receipt.is_none())
            else {
                return false;
            };
            if call.deliver_receipt {
                call.receipt = Some(receipt);
            } else {
                slot.blocking = None;
            }
            let interval = slot.interval(task);
            self.wake(interval)
        }

        fn discard_blocking_receipt(&mut self, task: usize, invocation: u64) {
            let blocking = &mut self.slots[task].blocking;
            let Some(call) = blocking.as_mut().filter(|call| call.invocation == invocation) else {
                return;
            };
            if call.receipt.is_some() {
                *blocking = None;
            } else {
                // Keep the invocation live until the native worker settles.
                call.deliver_receipt = false;
            }
        }

        fn blocking_receipt(&mut self, task: usize, invocation: u64) -> Poll<Option<BlockingResultI64>> {
            let slot = &mut self.slots[task];
            let call = slot.blocking.as_mut()
                .filter(|call| call.invocation == invocation)
                .expect("current blocking invocation");
            let Some(receipt) = call.receipt.take() else {
                return Poll::Pending;
            };
            slot.blocking = None;
            // Cancellation and receipt delivery are ordered under the same state lock.
            Poll::Ready(if slot.cancel_requested { None } else { receipt })
        }

        fn settle(&mut self, interval: Interval, cpu_ns: Option<u64>) -> BTreeMap<u64, Waker> {
            self.commit_dispatch(interval, DispatchEnd::Terminal, None, cpu_ns)
                .expect("current terminal dispatch")
        }

        fn wake_expired(&mut self, now: Instant) {
            while self
                .timers
                .first_key_value()
                .is_some_and(|(&(deadline, _), _)| deadline <= now)
            {
                let (_, interval) = self.timers.pop_first().expect("an expired timer");
                self.wake(interval);
            }
        }
    }

    struct Queue {
        state: Mutex<State>,
        changed: Condvar,
        cpu_clock: Option<CpuClock>,
        #[cfg(all(test, llmlang_heavy_policy_probe))]
        destination_waiting: std::sync::atomic::AtomicBool,
    }

    impl Queue {
        fn new(count: usize) -> Arc<Self> {
            Self::with_state(State::new(count))
        }

        fn with_state(state: State) -> Arc<Self> {
            Self::with_cpu_clock(state, None)
        }

        fn with_cpu_clock(mut state: State, cpu_clock: Option<CpuClock>) -> Arc<Self> {
            state.preparing_batch = false;
            Arc::new(Self {
                state: Mutex::new(state),
                changed: Condvar::new(),
                cpu_clock,
                #[cfg(all(test, llmlang_heavy_policy_probe))]
                destination_waiting: std::sync::atomic::AtomicBool::new(false),
            })
        }

        fn sample_cpu(&self) -> Option<u64> {
            (self.cpu_clock?)()
        }

        fn next(&self) -> Option<Interval> {
            self.next_on(Worker::Source)
        }

        fn next_on(&self, worker: Worker) -> Option<Interval> {
            let mut state = self.state.lock().unwrap();
            loop {
                if state.dispatch_aborted {
                    return None;
                }
                if state.cancel_parked_heavy_on_clock_failure() {
                    self.changed.notify_all();
                }
                if !state.timers.is_empty() {
                    state.wake_expired(Instant::now());
                }
                let ready = match worker {
                    Worker::Source => state.dispatch(),
                    Worker::Destination => state.dispatch_on(worker),
                    #[cfg(all(test, llmlang_heavy_policy_probe))]
                    Worker::Foreground => state.dispatch_on(worker),
                };
                if let Some(interval) = ready {
                    return Some(interval);
                }
                if state.outstanding == 0 && !state.admission_open {
                    return None;
                }
                #[cfg(all(test, llmlang_heavy_policy_probe))]
                if worker == Worker::Destination {
                    self.destination_waiting.store(true, std::sync::atomic::Ordering::Release);
                }
                state = if let Some((&(deadline, _), _)) = state.timers.first_key_value() {
                    self.changed
                        .wait_timeout(state, deadline.saturating_duration_since(Instant::now()))
                        .unwrap()
                        .0
                } else {
                    self.changed.wait(state).unwrap()
                };
                #[cfg(all(test, llmlang_heavy_policy_probe))]
                if worker == Worker::Destination {
                    self.destination_waiting.store(false, std::sync::atomic::Ordering::Release);
                }
            }
        }

        fn cancel_admitted_tasks(&self) -> bool {
            let changed = self.state.lock().unwrap().cancel_admitted_tasks();
            if changed {
                self.changed.notify_all();
            }
            changed
        }

        fn settle(&self, interval: Interval, cpu_ns: Option<u64>) {
            let waiters = self.state.lock().unwrap().settle(interval, cpu_ns);
            self.changed.notify_all();
            for waiter in waiters.into_values() {
                waiter.wake();
            }
        }
    }

    #[derive(Clone)]
    pub struct TaskCompletion {
        queue: Arc<Queue>,
        task: usize,
    }

    #[cfg(test)]
    impl TaskCompletion {
        /// Capture the executor-owned task identity for the hosted fixture.
        /// The movable fixed pair does not expose an admission handle.
        #[cfg(llmlang_managed_read_fixture)]
        #[inline(never)]
        pub(crate) fn current_for_read_fixture() -> Option<Self> {
            if FOREIGN.get() {
                return None;
            }
            // The interval guard retains the context until this call returns.
            let current = unsafe { ACTIVE_TASK.get()?.as_ref() };
            Some(Self { queue: Arc::clone(&current.queue), task: current.task })
        }

        #[cfg(all(llmlang_stackful, llmlang_heavy_policy_probe))]
        pub(crate) fn pinned_probe_grant_generation(&self) -> Option<u64> {
            let state = self.queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(lane.limit.get(), 1);
            assert_eq!(state.slots.iter().filter(|slot| slot.permit.is_some()).count(), lane.live);
            let slot = &state.slots[self.task];
            slot.permit.map(|_| slot.generation)
        }

        // The queue and slot identify a task lifetime independently of the
        // worker, dispatch generation, or user fiber-local state.
        #[inline(never)]
        pub(crate) fn matches_current_task(&self) -> Option<bool> {
            if FOREIGN.get() {
                return None;
            }
            // The active guard keeps the context alive through frame cleanup.
            let current = unsafe { ACTIVE_TASK.get()?.as_ref() };
            let matches_dispatch = |target: &Self|
                target.task == current.task && Arc::ptr_eq(&target.queue, &current.queue);
            Some(matches_dispatch(self) || self.queue.state.lock().unwrap().slots[self.task]
                .transferred_to.as_ref().is_some_and(matches_dispatch))
        }
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum FiberCompletionWaitOutcome {
        Ready,
        TimedOut,
        Cancelled,
        Unavailable,
    }

    pub struct TaskCancel {
        requested: Cell<bool>,
        target: OnceCell<TaskCompletion>,
    }

    pub fn task_cancel_new() -> TaskCancel {
        TaskCancel {
            requested: Cell::new(false),
            target: OnceCell::new(),
        }
    }

    pub fn task_cancel_requested(control: &TaskCancel) -> bool {
        control.requested.get()
    }

    #[cfg_attr(llmlang_stackful, inline(never))]
    pub fn task_current_cancel_requested() -> Option<bool> {
        if FOREIGN.get() {
            return None;
        }
        // The interval guard keeps this task context alive through polling and cleanup.
        let context = unsafe { ACTIVE_TASK.get()?.as_ref() };
        let requested = context.queue.state.lock().unwrap().slots[context.task].cancel_requested;
        Some(requested)
    }

    pub async fn task_cancel_checkpoint() -> bool {
        match task_current_cancel_requested() {
            Some(false) => true,
            None => false,
            // A pending interval with a recorded request is settled by the
            // dispatcher. It drops the frame after any foreign receipt settles.
            Some(true) => std::future::pending().await,
        }
    }

    pub fn task_completion(control: &TaskCancel) -> Option<TaskCompletion> {
        control.target.get().cloned()
    }

    pub fn task_completion_is_ready(completion: &TaskCompletion) -> bool {
        completion.queue.state.lock().unwrap().slots[completion.task].execution
            == Execution::Terminal
    }

    pub fn task_completion_block_for(completion: &TaskCompletion, timeout_ms: u32) -> Option<bool> {
        if EXECUTING.get() || FOREIGN.get() || ACTIVE_TASK.get().is_some() {
            return None;
        }
        let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
        let queue = &completion.queue;
        let mut state = queue.state.lock().unwrap();
        loop {
            if state.slots[completion.task].execution == Execution::Terminal {
                return Some(true);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Some(false);
            }
            state = queue.changed.wait_timeout(state, remaining).unwrap().0;
        }
    }

    struct CompletionWait<'a> {
        completion: &'a TaskCompletion,
        registration: Option<u64>,
        deadline: Option<TaskDeadline>,
    }

    struct TaskDeadline {
        queue: Arc<Queue>,
        task: usize,
        expires: Instant,
        timer: Option<u64>,
    }

    impl TaskDeadline {
        fn after(milliseconds: u32) -> Self {
            let context = ACTIVE_TASK.get().expect("timer requires an active executor");
            // The interval guard keeps the context alive during this poll.
            let context = unsafe { context.as_ref() };
            Self {
                queue: Arc::clone(&context.queue),
                task: context.task,
                expires: Instant::now() + Duration::from_millis(u64::from(milliseconds)),
                timer: None,
            }
        }

        fn arm(&mut self) {
            let mut state = self.queue.state.lock().unwrap();
            let slot = &state.slots[self.task];
            let interval = slot.interval(self.task);
            let timer = *self.timer.get_or_insert_with(|| {
                state.next_timer = state
                    .next_timer
                    .checked_add(1)
                    .expect("timer identity exhausted");
                state.next_timer
            });
            // A re-poll replaces the old dispatch generation after an unrelated wake.
            state.timers.insert((self.expires, timer), interval);
        }

        fn poll(&mut self) -> Poll<()> {
            if Instant::now() >= self.expires {
                Poll::Ready(())
            } else {
                self.arm();
                Poll::Pending
            }
        }
    }

    impl Drop for TaskDeadline {
        fn drop(&mut self) {
            if let Some(timer) = self.timer {
                self.queue
                    .state
                    .lock()
                    .unwrap()
                    .timers
                    .remove(&(self.expires, timer));
            }
        }
    }

    impl CompletionWait<'_> {
        fn poll(&mut self, context: &Context<'_>, now: impl FnOnce() -> Instant) -> Poll<bool> {
            let waker = context.waker().clone();
            let mut state = self.completion.queue.state.lock().unwrap();
            let task = self.completion.task;
            if state.slots[task].execution == Execution::Terminal {
                return Poll::Ready(true);
            }
            if self
                .deadline
                .as_ref()
                .is_some_and(|deadline| deadline.expires <= now())
            {
                return Poll::Ready(false);
            }
            let registration = *self.registration.get_or_insert_with(|| {
                state.next_completion_wait = state
                    .next_completion_wait
                    .checked_add(1)
                    .expect("completion registration exhausted");
                state.next_completion_wait
            });
            // Replace the previous poll's waker, which may have an older
            // dispatch generation. Drop it after releasing the queue lock.
            let previous = state.slots[task]
                .completion_waiters
                .insert(registration, waker);
            drop(state);
            drop(previous);
            if let Some(deadline) = &mut self.deadline {
                deadline.arm();
            }
            Poll::Pending
        }
    }

    impl Drop for CompletionWait<'_> {
        fn drop(&mut self) {
            if let Some(registration) = self.registration {
                let removed = self.completion.queue.state.lock().unwrap().slots[self.completion.task]
                    .completion_waiters
                    .remove(&registration);
                drop(removed);
            }
        }
    }

    async fn wait_for_completion(completion: &TaskCompletion, timeout_ms: Option<u32>) -> bool {
        task_cancel_checkpoint().await;
        let mut wait = CompletionWait {
            completion,
            registration: None,
            deadline: timeout_ms.map(TaskDeadline::after),
        };
        let ready = poll_fn(|context| wait.poll(context, Instant::now)).await;
        drop(wait);
        // The target may have settled while a cancellation request arrived
        // on the waiter's executor. Check the waiter before returning either outcome.
        task_cancel_checkpoint().await;
        ready
    }

    pub async fn task_completion_wait(completion: &TaskCompletion) {
        wait_for_completion(completion, None).await;
    }

    pub async fn task_completion_wait_for(completion: &TaskCompletion, timeout_ms: u32) -> bool {
        wait_for_completion(completion, Some(timeout_ms)).await
    }

    pub async fn task_completion_wait_yield_for(completion: &TaskCompletion, timeout_ms: u32) -> bool {
        let observed_ready = task_completion_wait_for(completion, timeout_ms).await;
        if observed_ready {
            task_yield().await;
        }
        let ready = observed_ready && task_completion_is_ready(completion);
        task_cancel_checkpoint().await;
        ready
    }

    pub async fn task_sleep_for(duration_ms: u32) {
        let mut deadline = TaskDeadline::after(duration_ms);
        poll_fn(|_| deadline.poll()).await;
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum TaskChannelSendError<T> {
        Closed(T),
        TimedOut(T),
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum TaskChannelTrySendError<T> {
        Full(T),
        Closed(T),
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum TaskChannelReceiveOutcome<T> {
        Value(T),
        Closed,
        TimedOut,
    }

    pub struct TaskChannelSender<T> {
        slot: Rc<RefCell<TaskChannelSlot<T>>>,
    }

    pub struct TaskChannelReceiver<T> {
        slot: Rc<RefCell<TaskChannelSlot<T>>>,
    }

    struct TaskChannelSlot<T> {
        value: Option<T>,
        sender_open: bool,
        receiver_open: bool,
        sender_waker: Option<Waker>,
        receiver_waker: Option<Waker>,
    }

    pub struct TaskChannel<T> {
        pub sender: TaskChannelSender<T>,
        pub receiver: TaskChannelReceiver<T>,
    }

    impl<T> TaskChannel<T> {
        pub fn new() -> Self {
            let slot = Rc::new(RefCell::new(TaskChannelSlot {
                value: None,
                sender_open: true,
                receiver_open: true,
                sender_waker: None,
                receiver_waker: None,
            }));
            Self {
                sender: TaskChannelSender { slot: Rc::clone(&slot) },
                receiver: TaskChannelReceiver { slot },
            }
        }
    }

    pub type TaskChannelI64 = TaskChannel<i64>;
    pub type TaskChannelSenderI64 = TaskChannelSender<i64>;
    pub type TaskChannelReceiverI64 = TaskChannelReceiver<i64>;
    pub type TaskChannelSendErrorI64 = TaskChannelSendError<i64>;
    pub type TaskChannelReceiveOutcomeI64 = TaskChannelReceiveOutcome<i64>;

    pub fn task_channel_i64() -> TaskChannelI64 {
        TaskChannel::new()
    }

    pub async fn task_channel_send_i64(
        sender: &mut TaskChannelSenderI64, value: i64, timeout_ms: u32,
    ) -> Result<(), TaskChannelSendErrorI64> {
        sender.send(value, timeout_ms).await
    }

    pub async fn task_channel_receive_i64(receiver: &mut TaskChannelReceiverI64) -> Option<i64> {
        receiver.receive().await
    }

    pub async fn task_channel_receive_for_i64(
        receiver: &mut TaskChannelReceiverI64, timeout_ms: u32,
    ) -> TaskChannelReceiveOutcomeI64 {
        receiver.receive_for(timeout_ms).await
    }

    pub fn task_channel_close_i64(receiver: &mut TaskChannelReceiverI64) -> Option<i64> {
        receiver.close()
    }

    pub type TaskChannelCancelToken = TaskChannel<TaskCancel>;
    pub type TaskChannelSenderCancelToken = TaskChannelSender<TaskCancel>;
    pub type TaskChannelReceiverCancelToken = TaskChannelReceiver<TaskCancel>;
    pub type TaskChannelSendErrorCancelToken = TaskChannelSendError<TaskCancel>;
    pub type TaskChannelTrySendErrorCancelToken = TaskChannelTrySendError<TaskCancel>;

    pub fn task_channel_cancel_token() -> TaskChannelCancelToken {
        TaskChannel::new()
    }

    pub async fn task_channel_send_cancel_token(
        sender: &mut TaskChannelSenderCancelToken, value: TaskCancel, timeout_ms: u32,
    ) -> Result<(), TaskChannelSendErrorCancelToken> {
        sender.send(value, timeout_ms).await
    }

    pub fn task_channel_try_send_cancel_token(
        sender: &mut TaskChannelSenderCancelToken, value: TaskCancel,
    ) -> Result<(), TaskChannelTrySendErrorCancelToken> {
        sender.try_send(value)
    }

    pub async fn task_channel_receive_cancel_token(receiver: &mut TaskChannelReceiverCancelToken) -> Option<TaskCancel> {
        receiver.receive().await
    }

    pub fn task_channel_close_cancel_token(receiver: &mut TaskChannelReceiverCancelToken) -> Option<TaskCancel> {
        receiver.close()
    }

    impl<T> TaskChannelSender<T> {
        pub fn try_send(&mut self, value: T) -> Result<(), TaskChannelTrySendError<T>> {
            let wake = {
                let mut slot = self.slot.borrow_mut();
                if !slot.receiver_open {
                    return Err(TaskChannelTrySendError::Closed(value));
                }
                if slot.value.is_some() {
                    return Err(TaskChannelTrySendError::Full(value));
                }
                slot.value = Some(value);
                slot.receiver_waker.take()
            };
            if let Some(waker) = wake {
                waker.wake();
            }
            Ok(())
        }

        pub async fn send(&mut self, value: T, timeout_ms: u32) -> Result<(), TaskChannelSendError<T>> {
            let mut send = TaskChannelSend {
                sender: self,
                deadline: TaskDeadline::after(timeout_ms),
                value: Some(value),
            };
            poll_fn(|context| send.poll(context, Instant::now())).await
        }
    }

    impl<T> TaskChannelReceiver<T> {
        pub async fn receive(&mut self) -> Option<T> {
            use TaskChannelReceiveOutcome::{Closed, TimedOut, Value};
            let mut receive = TaskChannelReceive { receiver: self, deadline: None };
            match poll_fn(|context| receive.poll(context, Instant::now)).await {
                Value(value) => Some(value),
                Closed => None,
                TimedOut => unreachable!("an untimed receive cannot expire"),
            }
        }

        pub async fn receive_for(&mut self, timeout_ms: u32) -> TaskChannelReceiveOutcome<T> {
            let mut receive = TaskChannelReceive {
                receiver: self,
                deadline: Some(TaskDeadline::after(timeout_ms)),
            };
            poll_fn(|context| receive.poll(context, Instant::now)).await
        }

        pub fn close(&mut self) -> Option<T> {
            let (value, wake) = {
                let mut slot = self.slot.borrow_mut();
                slot.receiver_open = false;
                (slot.value.take(), slot.sender_waker.take())
            };
            if let Some(waker) = wake {
                waker.wake();
            }
            value
        }
    }

    impl<T> Drop for TaskChannelSender<T> {
        fn drop(&mut self) {
            let wake = {
                let mut slot = self.slot.borrow_mut();
                slot.sender_open = false;
                slot.receiver_waker.take()
            };
            if let Some(waker) = wake {
                waker.wake();
            }
        }
    }

    struct TaskChannelSend<'a, T> {
        sender: &'a mut TaskChannelSender<T>,
        // On cancellation the deadline unregisters before the unsent value is dropped.
        deadline: TaskDeadline,
        value: Option<T>,
    }

    impl<T> TaskChannelSend<'_, T> {
        fn poll(
            &mut self, context: &Context<'_>, now: Instant,
        ) -> Poll<Result<(), TaskChannelSendError<T>>> {
            let waker = context.waker().clone();
            // Readiness takes precedence over an expired deadline.
            let value = self.value.take().expect("pending task channel send value");
            match self.sender.try_send(value) {
                Ok(()) => return Poll::Ready(Ok(())),
                Err(TaskChannelTrySendError::Closed(value)) => {
                    return Poll::Ready(Err(TaskChannelSendError::Closed(value)));
                }
                Err(TaskChannelTrySendError::Full(value)) if self.deadline.expires <= now => {
                    return Poll::Ready(Err(TaskChannelSendError::TimedOut(value)));
                }
                Err(TaskChannelTrySendError::Full(value)) => self.value = Some(value),
            }
            let previous = self.sender.slot.borrow_mut().sender_waker.replace(waker);
            drop(previous);
            self.deadline.arm();
            Poll::Pending
        }
    }

    impl<T> Drop for TaskChannelSend<'_, T> {
        fn drop(&mut self) {
            let previous = self.sender.slot.borrow_mut().sender_waker.take();
            drop(previous);
        }
    }

    impl<T> Drop for TaskChannelReceiver<T> {
        fn drop(&mut self) {
            drop(self.close());
        }
    }

    struct TaskChannelReceive<'a, T> {
        receiver: &'a mut TaskChannelReceiver<T>,
        deadline: Option<TaskDeadline>,
    }

    impl<T> TaskChannelReceive<'_, T> {
        fn poll(
            &mut self, context: &Context<'_>, now: impl FnOnce() -> Instant,
        ) -> Poll<TaskChannelReceiveOutcome<T>> {
            use TaskChannelReceiveOutcome::{Closed, TimedOut, Value};
            let waker = context.waker().clone();
            let mut slot = self.receiver.slot.borrow_mut();
            if let Some(value) = slot.value.take() {
                let wake = slot.sender_waker.take();
                drop(slot);
                if let Some(waker) = wake {
                    waker.wake();
                }
                return Poll::Ready(Value(value));
            }
            if !slot.sender_open || !slot.receiver_open {
                return Poll::Ready(Closed);
            }
            if self.deadline.as_ref().is_some_and(|deadline| deadline.expires <= now()) {
                return Poll::Ready(TimedOut);
            }
            let previous = slot.receiver_waker.replace(waker);
            drop(slot);
            drop(previous);
            if let Some(deadline) = &mut self.deadline {
                deadline.arm();
            }
            Poll::Pending
        }
    }

    impl<T> Drop for TaskChannelReceive<'_, T> {
        fn drop(&mut self) {
            let previous = self.receiver.slot.borrow_mut().receiver_waker.take();
            drop(previous);
        }
    }

    type TaskMutexWaiter = Rc<Cell<Option<Waker>>>;

    pub struct TaskMutexI64 {
        value: RefCell<i64>,
        waiters: RefCell<VecDeque<TaskMutexWaiter>>,
    }

    impl TaskMutexI64 {
        pub fn new(value: i64) -> Self {
            Self { value: RefCell::new(value), waiters: RefCell::new(VecDeque::new()) }
        }

        pub async fn lock(&self) -> TaskMutexGuardI64<'_> {
            let mut acquire = TaskMutexAcquireI64 { mutex: self, waiter: None };
            poll_fn(|context| acquire.poll(context)).await
        }

        fn wake_next(&self) {
            let wake = self.waiters.borrow().front().and_then(|waiter| waiter.take());
            if let Some(waker) = wake {
                waker.wake();
            }
        }
    }

    pub fn task_mutex_i64(value: i64) -> TaskMutexI64 {
        TaskMutexI64::new(value)
    }

    pub async fn task_mutex_with_i64(
        mutex: &TaskMutexI64, callback: impl FnOnce(&mut i64) -> i64,
    ) -> i64 {
        mutex.lock().await.with(callback)
    }

    pub struct TaskMutexGuardI64<'a> {
        mutex: &'a TaskMutexI64,
        value: Option<RefMut<'a, i64>>,
    }

    impl TaskMutexGuardI64<'_> {
        pub fn with<R>(&mut self, use_value: impl FnOnce(&mut i64) -> R) -> R {
            use_value(self.value.as_deref_mut().expect("held task mutex"))
        }
    }

    impl Drop for TaskMutexGuardI64<'_> {
        fn drop(&mut self) {
            // Release the payload before waking another task.
            drop(self.value.take());
            self.mutex.wake_next();
        }
    }

    struct TaskMutexAcquireI64<'a> {
        mutex: &'a TaskMutexI64,
        waiter: Option<TaskMutexWaiter>,
    }

    impl<'a> TaskMutexAcquireI64<'a> {
        fn poll(&mut self, context: &Context<'_>) -> Poll<TaskMutexGuardI64<'a>> {
            let waker = context.waker().clone();
            let mut queue = self.mutex.waiters.borrow_mut();
            let turn = match (queue.front(), self.waiter.as_ref()) {
                (None, None) => true,
                (Some(first), Some(waiter)) => Rc::ptr_eq(first, waiter),
                _ => false,
            };
            // A wake grants a new poll; it cannot grant an exclusive borrow.
            if turn {
                if let Ok(value) = self.mutex.value.try_borrow_mut() {
                    let waiter = self.waiter.take();
                    let removed = if waiter.is_some() { queue.pop_front() } else { None };
                    let guard = TaskMutexGuardI64 { mutex: self.mutex, value: Some(value) };
                    drop(queue);
                    drop(removed);
                    drop(waiter);
                    return Poll::Ready(guard);
                }
            }

            let previous = if let Some(waiter) = &self.waiter {
                waiter.replace(Some(waker))
            } else {
                let waiter = Rc::new(Cell::new(Some(waker)));
                queue.push_back(Rc::clone(&waiter));
                self.waiter = Some(waiter);
                None
            };
            drop(queue);
            drop(previous);
            Poll::Pending
        }
    }

    impl Drop for TaskMutexAcquireI64<'_> {
        fn drop(&mut self) {
            let Some(waiter) = self.waiter.take() else { return };
            let mut queue = self.mutex.waiters.borrow_mut();
            let position = queue.iter().position(|entry| Rc::ptr_eq(entry, &waiter))
                .expect("registered task mutex waiter");
            let removed = queue.remove(position);
            drop(queue);
            let wake_next = position == 0 && self.mutex.value.try_borrow_mut().is_ok();
            if wake_next {
                self.mutex.wake_next();
            }
            drop(removed);
            drop(waiter);
        }
    }

    pub struct TaskConditionI64 {
        mutex: TaskMutexI64,
        waiters: RefCell<VecDeque<Rc<TaskConditionWaiter>>>,
        next_listener: Cell<u64>,
    }

    struct TaskConditionWaiter {
        sequence: u64,
        notification: Cell<ConditionNotification>,
        waker: Cell<Option<Waker>>,
    }

    #[derive(Clone, Copy)]
    enum ConditionNotification {
        Waiting,
        Delivered,
        One { cutoff: u64 },
    }

    impl TaskConditionI64 {
        pub fn new(value: i64) -> Self {
            Self {
                mutex: TaskMutexI64::new(value),
                waiters: RefCell::new(VecDeque::new()),
                next_listener: Cell::new(0),
            }
        }

        pub async fn with(&self, use_value: impl FnOnce(&mut i64) -> i64) -> i64 {
            task_mutex_with_i64(&self.mutex, use_value).await
        }

        pub async fn wait_while(
            &self, mut should_wait: impl FnMut(&i64) -> bool, consume: impl FnOnce(&mut i64) -> i64,
        ) -> i64 {
            let mut previous: Option<TaskConditionWait<'_>> = None;
            loop {
                let mut notification = {
                    let mut guard = self.mutex.lock().await;
                    if !guard.with(|value| should_wait(value)) {
                        if let Some(wait) = previous.take() {
                            wait.acknowledge();
                        }
                        return guard.with(consume);
                    }
                    // Pass an unclaimed notification to the next existing listener.
                    drop(previous.take());
                    // Subscribe under the same lock as the predicate check.
                    self.listen()
                };
                (&mut notification).await;
                previous = Some(notification);
            }
        }

        pub fn notify_one(&self) {
            self.notify_next(self.next_listener.get());
        }

        fn notify_next(&self, cutoff: u64) {
            let waiter = {
                let mut waiters = self.waiters.borrow_mut();
                if !waiters.front().is_some_and(|waiter| waiter.sequence < cutoff) {
                    return;
                }
                waiters.pop_front().expect("eligible task condition listener")
            };
            waiter.notification.set(ConditionNotification::One { cutoff });
            if let Some(waker) = waiter.waker.take() {
                waker.wake();
            }
        }

        pub fn notify_all(&self) {
            let waiters = self.waiters.take();
            // Record the notification before waking any task, including one not yet polled.
            for waiter in &waiters {
                waiter.notification.set(ConditionNotification::Delivered);
            }
            for waiter in waiters {
                if let Some(waker) = waiter.waker.take() {
                    waker.wake();
                }
            }
        }

        fn listen(&self) -> TaskConditionWait<'_> {
            let sequence = self.next_listener.get();
            self.next_listener.set(sequence.checked_add(1).expect("task condition listener sequence exhausted"));
            let waiter = Rc::new(TaskConditionWaiter {
                sequence,
                notification: Cell::new(ConditionNotification::Waiting),
                waker: Cell::new(None),
            });
            self.waiters.borrow_mut().push_back(Rc::clone(&waiter));
            TaskConditionWait { condition: self, waiter }
        }
    }

    struct TaskConditionWait<'a> {
        condition: &'a TaskConditionI64,
        waiter: Rc<TaskConditionWaiter>,
    }

    impl TaskConditionWait<'_> {
        fn acknowledge(self) {
            self.waiter.notification.set(ConditionNotification::Delivered);
        }
    }

    impl Future for TaskConditionWait<'_> {
        type Output = ();

        fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
            let waker = context.waker().clone();
            if !matches!(self.waiter.notification.get(), ConditionNotification::Waiting) {
                return Poll::Ready(());
            }
            drop(self.waiter.waker.replace(Some(waker)));
            Poll::Pending
        }
    }

    impl Drop for TaskConditionWait<'_> {
        fn drop(&mut self) {
            match self.waiter.notification.get() {
                ConditionNotification::Waiting => self.condition.waiters.borrow_mut()
                    .retain(|waiter| !Rc::ptr_eq(waiter, &self.waiter)),
                ConditionNotification::One { cutoff } => self.condition.notify_next(cutoff),
                ConditionNotification::Delivered => (),
            }
        }
    }

    pub fn task_condition_i64(value: i64) -> TaskConditionI64 {
        TaskConditionI64::new(value)
    }

    pub async fn task_condition_with_i64(
        condition: &TaskConditionI64, callback: impl FnOnce(&mut i64) -> i64,
    ) -> i64 {
        condition.with(callback).await
    }

    pub async fn task_condition_wait_while_i64(
        condition: &TaskConditionI64, predicate: impl FnMut(&i64) -> bool,
        consume: impl FnOnce(&mut i64) -> i64,
    ) -> i64 {
        condition.wait_while(predicate, consume).await
    }

    pub fn task_condition_notify_all_i64(condition: &TaskConditionI64) {
        condition.notify_all();
    }

    pub fn task_condition_notify_one_i64(condition: &TaskConditionI64) {
        condition.notify_one();
    }

    pub fn task_cancel(control: &TaskCancel) -> bool {
        if control.requested.get() {
            return false;
        }
        if control.target.get().is_some_and(|target| !request_admitted_task_cancel(target)) {
            return false;
        }
        control.requested.set(true);
        true
    }

    fn request_admitted_task_cancel(target: &TaskCompletion) -> bool {
        let queue = &target.queue;
        let Some(enqueued) = queue.state.lock().unwrap().request_cancel(target.task) else {
            return false;
        };
        if enqueued {
            // Thread completion waiters share this condition with dispatch.
            queue.changed.notify_all();
        }
        true
    }

    struct Registration {
        queue: Weak<Queue>,
        interval: Interval,
    }

    impl Wake for Registration {
        fn wake(self: Arc<Self>) {
            self.wake_by_ref();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            if let Some(queue) = self.queue.upgrade() {
                let enqueued = queue.state.lock().unwrap().wake(self.interval);
                if enqueued {
                    queue.changed.notify_all();
                }
            }
        }
    }

    thread_local! {
        static EXECUTING: Cell<bool> = const { Cell::new(false) };
        static FOREIGN: Cell<bool> = const { Cell::new(false) };
        static ACTIVE_TASK: Cell<Option<NonNull<TaskContext>>> = const { Cell::new(None) };
    }

    struct TaskContext {
        dispatch_end: Cell<DispatchEnd>,
        #[cfg(llmlang_stackful)]
        heavy_dispatch: Cell<Option<Interval>>,
        errno: TaskErrno,
        locals: TaskLocals,
        queue: Arc<Queue>,
        task: usize,
        #[cfg(llmlang_stackful)]
        cancellation: Option<TaskCompletion>,
        blocking: Option<BlockingContext>,
        placement: Cell<Placement>,
    }

    enum TaskErrno {
        Local(UnsafeCell<i32>),
        Movable(Box<UnsafeCell<i32>>),
    }

    impl Default for TaskErrno {
        fn default() -> Self {
            Self::Local(UnsafeCell::new(0))
        }
    }

    impl TaskErrno {
        fn get(&self) -> *mut i32 {
            match self {
                Self::Local(slot) => slot.get(),
                Self::Movable(slot) => slot.get(),
            }
        }
    }

    type LocalValue = Box<dyn Any + Send>;
    type LocalSlot = Arc<Mutex<Option<LocalValue>>>;

    #[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
    enum LocalIdentity {
        Native(usize),
        Constant(&'static str),
    }

    #[derive(Default)]
    struct TaskLocals {
        slots: RefCell<BTreeMap<LocalIdentity, LocalSlot>>,
        initialized: RefCell<Vec<LocalIdentity>>,
        active_borrows: Cell<usize>,
        tearing_down: Cell<bool>,
    }

    impl TaskLocals {
        fn with<T: Send + 'static, R>(
            &self,
            identity: LocalIdentity,
            initialize: impl FnOnce() -> T,
            access: impl FnOnce(&mut T) -> R,
        ) -> Result<R, FiberLocalError> {
            if self.tearing_down.get() {
                return Err(FiberLocalError::TearingDown);
            }
            let slot = Arc::clone(self.slots.borrow_mut().entry(identity).or_default());
            // No map borrow survives an initializer or callback. A nested access
            // can allocate a different key without moving any lent value.
            let mut slot = match slot.try_lock() {
                Ok(slot) => slot,
                Err(TryLockError::WouldBlock) => return Err(FiberLocalError::AlreadyBorrowed),
                Err(TryLockError::Poisoned(slot)) => slot.into_inner(),
            };
            self.active_borrows.set(self.active_borrows.get() + 1);
            let _borrow = LocalAccess(&self.active_borrows);
            let value = slot.get_or_insert_with(|| {
                let value = Box::new(initialize());
                self.initialized.borrow_mut().push(identity);
                value
            });
            Ok(access(value.downcast_mut().expect("task-local key type")))
        }

        fn clear(&self) {
            assert_eq!(self.active_borrows.get(), 0, "task-local borrow outlived its interval");
            if self.tearing_down.replace(true) {
                return;
            }
            let mut slots = self.slots.take();
            let mut first_panic = None;
            for identity in self.initialized.take().into_iter().rev() {
                let slot = slots.remove(&identity).expect("initialized task-local key");
                let value = slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
                // Continue in reverse order even if a destructor panics.
                let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(value)));
                if let Err(payload) = dropped {
                    if first_panic.is_none() {
                        first_panic = Some(payload);
                    }
                }
            }
            if let Some(payload) = first_panic {
                std::panic::resume_unwind(payload);
            }
        }
    }

    struct LocalAccess<'a>(&'a Cell<usize>);

    impl Drop for LocalAccess<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }

    /// A typed native key whose value belongs to the active task.
    pub struct FiberLocalKey<T: Send + 'static> {
        initialize: fn() -> T,
        // A key's Rust identity must retain exactly the same erased value type.
        invariant: std::marker::PhantomData<fn(T) -> T>,
    }

    impl<T: Send + 'static> FiberLocalKey<T> {
        pub const fn new(initialize: fn() -> T) -> Self {
            Self { initialize, invariant: std::marker::PhantomData }
        }

        pub fn with<R>(&'static self, access: impl FnOnce(&mut T) -> R) -> Result<R, FiberLocalError> {
            // A static key has one identity and one type for the process lifetime.
            with_task_local(LocalIdentity::Native(std::ptr::from_ref(self).addr()), self.initialize, access)
        }
    }

    #[inline(never)]
    fn with_task_local<T: Send + 'static, R>(
        identity: LocalIdentity,
        initialize: impl FnOnce() -> T,
        access: impl FnOnce(&mut T) -> R,
    ) -> Result<R, FiberLocalError> {
        let context = ACTIVE_TASK.get().ok_or(FiberLocalError::NoTask)?;
        // The interval and scoped callback keep the active context alive.
        unsafe { context.as_ref() }.locals.with(identity, initialize, access)
    }

    /// Generated callers use the exact, type-checked constant declaration.
    pub fn task_local_with_constant<T: Send + 'static>(
        hash: &'static str,
        initial: T,
        access: impl FnOnce(&mut T) -> T,
    ) -> Result<T, FiberLocalError> {
        with_task_local(LocalIdentity::Constant(hash), || initial, access)
    }

    static PRIMARY_LOCAL_I64: FiberLocalKey<i64> = FiberLocalKey::new(|| 0);
    static SECONDARY_LOCAL_I64: FiberLocalKey<i64> = FiberLocalKey::new(|| 0);

    pub enum FiberLocalI64Key {
        Primary,
        Secondary,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum FiberLocalError {
        NoTask,
        AlreadyBorrowed,
        TearingDown,
    }

    /// Accesses the primary slot used by the hosted LLMLang wrapper.
    pub fn fiber_local_with_i64<R>(
        access: impl FnOnce(&mut i64) -> R,
    ) -> Result<R, FiberLocalError> {
        fiber_local_with_key_i64(FiberLocalI64Key::Primary, access)
    }

    // Resolve the task slot on the worker running this callback.
    #[inline(never)]
    pub fn fiber_local_with_key_i64<R>(
        key: FiberLocalI64Key,
        access: impl FnOnce(&mut i64) -> R,
    ) -> Result<R, FiberLocalError> {
        match key {
            FiberLocalI64Key::Primary => PRIMARY_LOCAL_I64.with(access),
            FiberLocalI64Key::Secondary => SECONDARY_LOCAL_I64.with(access),
        }
    }

    pub fn task_local_with_i64(
        callback: impl FnOnce(&mut i64) -> i64,
    ) -> Result<i64, FiberLocalError> {
        fiber_local_with_i64(callback)
    }

    pub fn task_local_with_secondary_i64(
        callback: impl FnOnce(&mut i64) -> i64,
    ) -> Result<i64, FiberLocalError> {
        fiber_local_with_key_i64(FiberLocalI64Key::Secondary, callback)
    }

    fn task_has_local_borrow(context: &TaskContext) -> bool {
        context.locals.active_borrows.get() != 0
    }

    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    enum Placement {
        #[default]
        Local,
        Source,
        Transfer,
        #[cfg(all(test, llmlang_stackful))]
        CheckedStackfulTransfer,
        Destination,
        Returning,
        ReturnedSource,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Worker {
        Source,
        Destination,
        #[cfg(all(test, llmlang_heavy_policy_probe))]
        Foreground,
    }

    struct ActiveTask<'a> {
        previous: Option<NonNull<TaskContext>>,
        #[cfg(llmlang_shared_context)]
        previous_errno: *mut i32,
        context: &'a TaskContext,
    }

    #[cfg(llmlang_shared_context)]
    extern "C" {
        fn __llmlang_context_v1_swap_errno(slot: *mut i32) -> *mut i32;
    }

    impl TaskContext {
        fn enter(&self) -> ActiveTask<'_> {
            self.dispatch_end.set(DispatchEnd::Wait);
            ActiveTask {
                previous: ACTIVE_TASK.replace(Some(NonNull::from(self))),
                #[cfg(llmlang_shared_context)]
                // The guard retains the slot for the entire execution interval.
                previous_errno: unsafe { __llmlang_context_v1_swap_errno(self.errno.get()) },
                context: self,
            }
        }
    }

    impl Drop for ActiveTask<'_> {
        fn drop(&mut self) {
            #[cfg(llmlang_shared_context)]
            // Restore the previous slot before releasing the task context.
            unsafe {
                __llmlang_context_v1_swap_errno(self.previous_errno);
            }
            ACTIVE_TASK.set(self.previous);
        }
    }

    // Keep the TLS lookup on the current worker. Inlining can let LLVM reuse
    // the source worker's TLS address after a stackful handoff.
    #[inline(never)]
    pub fn current_errno() -> Option<*mut i32> {
        ACTIVE_TASK.get().map(|context| {
            // The interval guard retains the task context on this OS thread
            // until the poll and any terminal cleanup finish.
            unsafe { context.as_ref().errno.get() }
        })
    }

    pub struct ForeignGuard(bool);

    // A movable stack can enter another foreign call on a different worker.
    // Keep each TLS access at a call boundary in stackful artifacts.
    #[cfg_attr(llmlang_stackful, inline(never))]
    pub fn enter_foreign() -> ForeignGuard {
        ForeignGuard(FOREIGN.replace(true))
    }

    impl Drop for ForeignGuard {
        #[cfg_attr(llmlang_stackful, inline(never))]
        fn drop(&mut self) {
            FOREIGN.set(self.0);
        }
    }

    struct ExecutionGuard;

    impl ExecutionGuard {
        fn enter() -> Option<Self> {
            if FOREIGN.get() || EXECUTING.replace(true) {
                return None;
            }
            Some(Self)
        }
    }

    impl Drop for ExecutionGuard {
        fn drop(&mut self) {
            EXECUTING.set(false);
        }
    }

    enum Computation<'a> {
        Stackless(Pin<Box<dyn Future<Output = i64> + 'a>>),
        #[cfg(llmlang_stackful)]
        Fiber(Pin<Box<pinned_fiber::Fiber<'a>>>),
    }

    impl Computation<'_> {
        fn poll(&mut self, context: &mut Context<'_>) -> Poll<Option<i64>> {
            match self {
                Self::Stackless(task) => task.as_mut().poll(context).map(Some),
                #[cfg(llmlang_stackful)]
                Self::Fiber(task) => task.as_mut().poll(context),
            }
        }
    }

    const BLOCKING_WORKERS: usize = 2;
    type BlockingJob = Box<dyn FnOnce() + Send>;

    struct BlockingPool {
        sender: Option<mpsc::SyncSender<BlockingJob>>,
        workers: Vec<std::thread::JoinHandle<()>>,
    }

    impl BlockingPool {
        fn new() -> Option<Self> {
            let (sender, receiver) = mpsc::sync_channel::<BlockingJob>(BLOCKING_WORKERS);
            let receiver = Arc::new(Mutex::new(receiver));
            let mut pool = Self { sender: Some(sender), workers: Vec::new() };
            for _ in 0..BLOCKING_WORKERS {
                let receiver = Arc::clone(&receiver);
                pool.workers.push(std::thread::Builder::new().spawn(move || {
                    loop {
                        let job = receiver.lock().unwrap().recv();
                        let Ok(job) = job else { break };
                        job();
                    }
                }).ok()?);
            }
            Some(pool)
        }
    }

    impl Drop for BlockingPool {
        fn drop(&mut self) {
            drop(self.sender.take());
            for worker in self.workers.drain(..) {
                let _ = worker.join();
            }
        }
    }

    struct BlockingContext {
        queue: Weak<Queue>,
        task: usize,
        pool: Rc<OnceCell<BlockingPool>>,
    }

    extern "C" {
        fn __errno_location() -> *mut i32;
    }

    pub async fn task_offload_i64<R: BlockingValue>(
        entry: impl FnOnce() -> R + Send + 'static,
    ) -> Option<BlockingResultI64> {
        task_offload_with_errno_i64(entry, || unsafe { __errno_location() }).await
    }

    struct BlockingReceiptWait {
        queue: Arc<Queue>,
        task: usize,
        invocation: u64,
        received: bool,
    }

    impl Drop for BlockingReceiptWait {
        fn drop(&mut self) {
            if !self.received {
                self.queue.state.lock().unwrap().discard_blocking_receipt(self.task, self.invocation);
            }
        }
    }

    pub async fn task_offload_with_errno_i64<R: BlockingValue>(
        entry: impl FnOnce() -> R + Send + 'static,
        thread_errno_slot: fn() -> *mut i32,
    ) -> Option<BlockingResultI64> {
        let (queue, task, invocation) = submit_offload(entry, thread_errno_slot)?;
        let mut wait = BlockingReceiptWait { queue, task, invocation, received: false };
        let receipt = poll_fn(|_| wait.queue.state.lock().unwrap().blocking_receipt(task, invocation)).await;
        wait.received = true;
        receipt
    }

    fn submit_offload<R: BlockingValue>(
        entry: impl FnOnce() -> R + Send + 'static,
        thread_errno_slot: fn() -> *mut i32,
    ) -> Option<(Arc<Queue>, usize, u64)> {
        if FOREIGN.get() {
            return None;
        }
        // Return only owned handles to callers that suspend.
        let context = unsafe { ACTIVE_TASK.get()?.as_ref() };
        let blocking = context.blocking.as_ref()?;
        let queue = blocking.queue.upgrade()?;
        let pool = match blocking.pool.get() {
            Some(pool) => pool,
            None => {
                assert!(blocking.pool.set(BlockingPool::new()?).is_ok());
                blocking.pool.get().unwrap()
            }
        };
        let task = blocking.task;
        let invocation = queue.state.lock().unwrap().start_blocking(task)?;
        let worker_queue = Arc::downgrade(&queue);
        let job = Box::new(move || {
            let _foreign = enter_foreign();
            // The blocking pool enters foreign code on a dedicated OS worker.
            let slot = thread_errno_slot();
            let previous = unsafe { slot.replace(0) };
            let receipt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let result = entry();
                let errno = unsafe { *slot };
                result.into_value().map(|value| BlockingResultI64 { value, errno })
            })).ok().flatten();
            unsafe { slot.write(previous) };
            if let Some(queue) = worker_queue.upgrade() {
                if queue.state.lock().unwrap().finish_blocking(task, invocation, receipt) {
                    // A movable queue can have waiters for different placements.
                    queue.changed.notify_all();
                }
            }
        });
        if pool.sender.as_ref().unwrap().try_send(job).is_err() {
            queue.state.lock().unwrap().finish_blocking(task, invocation, None);
        }
        Some((queue, task, invocation))
    }

    pub fn task_run_pair_i64<'a>(
        first: impl Future<Output = i64> + 'a,
        second: impl Future<Output = i64> + 'a,
    ) -> Option<TaskPairI64> {
        let _execution = ExecutionGuard::enter()?;
        let outcomes = drive_pair(Queue::new(2), [
            Computation::Stackless(Box::pin(first)), Computation::Stackless(Box::pin(second)),
        ], None);
        Some(TaskPairI64 {
            first: outcomes.first.unwrap(),
            second: outcomes.second.unwrap(),
        })
    }

    pub fn task_run_cancellable_pair_i64<'a>(
        first_control: &TaskCancel,
        first: impl Future<Output = i64> + 'a,
        second_control: &TaskCancel,
        second: impl Future<Output = i64> + 'a,
    ) -> Option<TaskPairOutcomeI64> {
        let _execution = ExecutionGuard::enter()?;
        let queue = cancellable_pair(first_control, second_control)?;
        Some(drive_pair(queue, [
            Computation::Stackless(Box::pin(first)), Computation::Stackless(Box::pin(second)),
        ], None))
    }

    fn cancellable_pair(first_control: &TaskCancel, second_control: &TaskCancel) -> Option<Arc<Queue>> {
        cancellable_pair_on(|| Queue::new(2), first_control, second_control)
    }

    fn cancellable_pair_on(
        make_queue: impl FnOnce() -> Arc<Queue>,
        first_control: &TaskCancel,
        second_control: &TaskCancel,
    ) -> Option<Arc<Queue>> {
        // Validate both controls before attaching either one.
        if std::ptr::eq(first_control, second_control)
            || first_control.target.get().is_some()
            || second_control.target.get().is_some()
        {
            return None;
        }
        let queue = make_queue();
        // Controls are local to the dispatcher thread.
        for (task, control) in [first_control, second_control].into_iter().enumerate() {
            assert!(control
                .target
                .set(TaskCompletion {
                    queue: Arc::clone(&queue),
                    task
                })
                .is_ok());
            if control.requested.get() {
                queue.state.lock().unwrap().request_cancel(task);
            }
        }
        Some(queue)
    }

    fn drive_pair(
        queue: Arc<Queue>,
        [first, second]: [Computation<'_>; 2],
        cooperative_first: Option<TaskCompletion>,
    ) -> TaskPairOutcomeI64 {
        let [first, second] = drive_pinned_on(
            queue, Worker::Source, [Some(first), Some(second)], [cooperative_first, None], |_| {},
        );
        TaskPairOutcomeI64 { first, second }
    }

    fn drive_pinned_on<const N: usize>(
        queue: Arc<Queue>,
        worker: Worker,
        mut tasks: [Option<Computation<'_>>; N],
        cancellations: [Option<TaskCompletion>; N],
        mut before_handoff_commit: impl FnMut(Interval),
    ) -> [Option<i64>; N] {
        let blocking_pool = Rc::new(OnceCell::new());
        // Each live context stays at a fixed address until its task settles.
        let mut contexts: Box<[_; N]> = Box::new(std::array::from_fn(|task| Some(TaskContext {
            dispatch_end: Cell::new(DispatchEnd::Wait),
            #[cfg(llmlang_stackful)]
            heavy_dispatch: Cell::new(None),
            errno: TaskErrno::default(),
            locals: TaskLocals::default(),
            placement: Cell::new(Placement::Local),
            blocking: Some(BlockingContext {
                queue: Arc::downgrade(&queue),
                task,
                pool: Rc::clone(&blocking_pool),
            }),
            queue: Arc::clone(&queue),
            task,
            #[cfg(llmlang_stackful)]
            cancellation: None,
        })));
        let resume_live = cancellations.each_ref().map(Option::is_some);
        #[cfg(llmlang_stackful)]
        for (context, cancellation) in contexts.iter_mut().zip(cancellations) {
            context.as_mut().unwrap().cancellation = cancellation;
        }
        let mut results = [None; N];
        let mut pending_exit = [None; N];
        while let Some(interval) = match worker {
            Worker::Source => queue.next(),
            Worker::Destination => queue.next_on(worker),
            #[cfg(all(test, llmlang_heavy_policy_probe))]
            Worker::Foreground => queue.next_on(worker),
        } {
            let task = &mut tasks[interval.task];
            let context = &mut contexts[interval.task];
            let active = context.as_ref().expect("runnable task has a context").enter();
            // Read the executing thread's clock after installing the task context.
            let cpu_started = interval.heavy && {
                let cpu_ns = queue.sample_cpu();
                queue.state.lock().unwrap().start_cpu(interval, cpu_ns)
            };
            #[cfg(llmlang_stackful)]
            active.context.heavy_dispatch.set(cpu_started.then_some(interval));
            // A started fiber must leave its own stack through ordinary returns.
            let resume_for_cleanup = resume_live[interval.task] && interval.generation > 1;
            // A failed start sample leaves a cold heavy entry without a budget.
            // Settle its captures without running it. If a stack was already
            // saved, continue the existing drain path so its cleanup can run.
            let cold_heavy_without_clock = interval.heavy && interval.generation == 1 && !cpu_started;
            let outcome = if let Some(value) = pending_exit[interval.task].take() {
                Poll::Ready(value)
            } else if cold_heavy_without_clock || (interval.cancel_requested && !resume_for_cleanup) {
                Poll::Ready(None)
            } else {
                let waker = Waker::from(Arc::new(Registration {
                    queue: Arc::downgrade(&queue),
                    interval,
                }));
                task.as_mut()
                    .expect("runnable task has a future")
                    .poll(&mut Context::from_waker(&waker))
            };
            match outcome {
                Poll::Ready(value) => {
                    if !queue.state.lock().unwrap().cleanup_when_settled(interval) {
                        pending_exit[interval.task] = Some(value);
                        continue;
                    }
                    drop(task.take());
                    active.context.locals.clear();
                    let cpu_ns = if cpu_started { queue.sample_cpu() } else { None };
                    drop(active);
                    drop(context.take());
                    results[interval.task] = value;
                    before_handoff_commit(interval);
                    queue.settle(interval, cpu_ns);
                }
                Poll::Pending => {
                    let end = active.context.dispatch_end.get();
                    let cpu_ns = if cpu_started { queue.sample_cpu() } else { None };
                    drop(active);
                    before_handoff_commit(interval);
                    queue.state.lock().unwrap().finish_pending(interval, end, None, cpu_ns);
                    if interval.heavy {
                        // The committed handoff frees a permit for another worker.
                        queue.changed.notify_all();
                    }
                }
            }
        }
        results
    }

    #[cfg(llmlang_stackful)]
    mod pinned_fiber {
        use super::*;
        use crate::native_fiber_stack::{
            __llmlang_fiber_switch, thread_cpu_resolution_ns, thread_cpu_time_ns,
            Context as FiberContext, Stack,
        };
        use std::{ffi::c_void, io};

        struct Switch {
            scheduler: FiberContext,
            fiber: FiberContext,
            waker: Option<Waker>,
            result: Poll<Option<i64>>,
        }

        impl Default for Switch {
            fn default() -> Self {
                Self {
                    scheduler: FiberContext::default(),
                    fiber: FiberContext::default(),
                    waker: None,
                    result: Poll::Pending,
                }
            }
        }

        struct Frame<'a> {
            switch: Switch,
            entry: Option<Box<dyn FnOnce() -> Option<i64> + 'a>>,
        }

        pub(super) struct Fiber<'a> {
            frame: Box<UnsafeCell<Frame<'a>>>,
            _stack: Stack,
        }

        thread_local! {
            static ACTIVE_FIBER: Cell<*mut Switch> = const { Cell::new(std::ptr::null_mut()) };
        }

        impl<'a> Fiber<'a> {
            fn new(entry: impl FnOnce() -> Option<i64> + 'a) -> io::Result<Self> {
                let stack = Stack::allocate()?;
                let frame = Box::new(UnsafeCell::new(Frame {
                    switch: Switch::default(),
                    entry: Some(Box::new(entry)),
                }));
                // Both the heap frame and stack mapping outlive every resume.
                unsafe {
                    (*frame.get()).switch.fiber =
                        FiberContext::start(&stack, enter, frame.get().cast());
                }
                Ok(Self { frame, _stack: stack })
            }
        }

        impl Future for Fiber<'_> {
            type Output = Option<i64>;

            fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
                let switch = unsafe { &raw mut (*self.frame.get()).switch };
                assert!(unsafe { (*switch).result.is_pending() });
                unsafe { (*switch).waker = Some(context.waker().clone()) };
                assert!(ACTIVE_FIBER.replace(switch).is_null());
                unsafe {
                    __llmlang_fiber_switch(
                        &raw mut (*switch).scheduler, &raw const (*switch).fiber,
                    );
                }
                ACTIVE_FIBER.set(std::ptr::null_mut());
                unsafe { (*switch).waker = None };
                unsafe { (*switch).result }
            }
        }

        impl Drop for Fiber<'_> {
            fn drop(&mut self) {
                let frame = self.frame.get_mut();
                // Unmapping a suspended stack would skip its live Rust values.
                if frame.entry.is_none() && frame.switch.result.is_pending() {
                    std::process::abort();
                }
            }
        }

        extern "C" fn enter(argument: *mut c_void) -> ! {
            let frame = argument.cast::<Frame<'_>>();
            let entry = unsafe { (*frame).entry.take() }.expect("cold fiber entry");
            let result = entry();
            unsafe {
                (*frame).switch.result = Poll::Ready(result);
                park(&raw mut (*frame).switch);
            }
            std::process::abort()
        }

        unsafe fn park(switch: *mut Switch) {
            unsafe {
                __llmlang_fiber_switch(
                    &raw mut (*switch).fiber, &raw const (*switch).scheduler,
                );
            }
        }

        // The eventual lowering must certify finite work between checkpoints
        // and prove that this location can switch with all live state.
        // The runtime can additionally reject known forbidden contexts.
        #[allow(dead_code)]
        #[inline(never)]
        pub(crate) unsafe fn checked_cpu_checkpoint() -> bool {
            let Some(switch) = prepare_cpu_checkpoint() else { return false };
            // Leave the fiber stack before the dispatcher checks and releases
            // its matching permit. No scheduler lock or context borrow crosses it.
            unsafe { park(switch) };
            true
        }

        fn prepare_cpu_checkpoint() -> Option<*mut Switch> {
            let switch = ACTIVE_FIBER.get();
            if switch.is_null() || FOREIGN.get() {
                return None;
            }
            {
                let context = ACTIVE_TASK.get()?;
                // The dispatcher retains the active context across this call.
                let context = unsafe { context.as_ref() };
                if context.placement.get() != Placement::Local || task_has_local_borrow(context) {
                    return None;
                }
                let interval = context.heavy_dispatch.get()?;
                if interval.task != context.task || !interval.heavy {
                    return None;
                }
                let cpu_ns = context.queue.sample_cpu();
                if !context.queue.state.lock().unwrap().request_quantum_pause(interval, cpu_ns) {
                    return None;
                }
                context.dispatch_end.set(DispatchEnd::Quantum);
            }
            Some(switch)
        }

        // Fiber entry points resolve TLS independently in each execution interval.
        #[inline(never)]
        pub fn task_fiber_yield() -> bool {
            let switch = ACTIVE_FIBER.get();
            if switch.is_null() || FOREIGN.get() {
                return false;
            }
            if ACTIVE_TASK.get().is_some_and(|context| task_has_local_borrow(unsafe { context.as_ref() })) {
                return false;
            }
            mark_voluntary_yield();
            unsafe {
                (*switch).waker.as_ref().expect("active fiber waker").wake_by_ref();
                park(switch);
            }
            true
        }

        /// A migrated fiber retains its stack until the blocking worker settles.
        /// Cancellation recorded before the receipt is taken suppresses delivery.
        #[inline(never)]
        pub fn task_fiber_offload_with_errno_i64<R: BlockingValue>(
            entry: impl FnOnce() -> R + Send + 'static,
            thread_errno_slot: fn() -> *mut i32,
        ) -> Option<BlockingResultI64> {
            let switch = ACTIVE_FIBER.get();
            if switch.is_null()
                || !ACTIVE_TASK.get().is_some_and(|context| {
                    let context = unsafe { context.as_ref() };
                    context.placement.get() == Placement::Destination && !task_has_local_borrow(context)
                })
            {
                return None;
            }
            let (queue, task, invocation) = submit_offload(entry, thread_errno_slot)?;
            loop {
                {
                    let mut state = queue.state.lock().unwrap();
                    if let Poll::Ready(receipt) = state.blocking_receipt(task, invocation) {
                        return receipt;
                    }
                }
                // Worker completion wakes the existing scheduler interval.
                // Never retain its mutex guard or any reference to the task context.
                unsafe { park(switch) };
            }
        }

        fn active_cancel_request() -> Option<bool> {
            if ACTIVE_FIBER.get().is_null() || FOREIGN.get() {
                return None;
            }
            let context = ACTIVE_TASK.get()?;
            let target = unsafe { context.as_ref() }.cancellation.as_ref()?;
            let requested = target.queue.state.lock().unwrap().slots[target.task].cancel_requested;
            Some(requested)
        }

        #[inline(never)]
        fn wait_cancel(mut force_ready_yield: bool) -> bool {
            if ACTIVE_TASK.get().is_some_and(|context| task_has_local_borrow(unsafe { context.as_ref() })) {
                return false;
            }
            loop {
                match active_cancel_request() {
                    Some(true) if force_ready_yield => {
                        if !task_fiber_yield() {
                            return false;
                        }
                    }
                    Some(true) => return true,
                    Some(false) => unsafe { park(ACTIVE_FIBER.get()) },
                    None => return false,
                }
                force_ready_yield = false;
            }
        }

        pub fn task_fiber_wait_cancel() -> bool {
            wait_cancel(false)
        }

        pub fn task_fiber_wait_cancel_forced() -> bool {
            wait_cancel(true)
        }

        #[inline(never)]
        pub fn task_fiber_sleep_for(duration_ms: u32) -> bool {
            let switch = ACTIVE_FIBER.get();
            let Some(context) = ACTIVE_TASK.get() else { return false };
            if switch.is_null() || FOREIGN.get() || task_has_local_borrow(unsafe { context.as_ref() }) {
                return false;
            }

            let mut deadline = TaskDeadline::after(duration_ms);
            loop {
                if task_current_cancel_requested() == Some(true) {
                    return false;
                }
                if deadline.poll().is_ready() {
                    return true;
                }
                unsafe { park(switch) };
            }
        }

        pub fn task_fiber_wait_completion_for(
            completion: &TaskCompletion,
            timeout_ms: u32,
            mut force_ready_yield: bool,
        ) -> FiberCompletionWaitOutcome {
            use FiberCompletionWaitOutcome::{Cancelled, Ready, TimedOut, Unavailable};

            let switch = ACTIVE_FIBER.get();
            let Some(context) = ACTIVE_TASK.get() else { return Unavailable };
            if switch.is_null() || FOREIGN.get() || unsafe { context.as_ref() }.placement.get() != Placement::Local
                || task_has_local_borrow(unsafe { context.as_ref() })
            {
                return Unavailable;
            }
            let mut wait = CompletionWait {
                completion,
                registration: None,
                deadline: Some(TaskDeadline::after(timeout_ms)),
            };
            loop {
                if task_current_cancel_requested() == Some(true) {
                    return Cancelled;
                }
                let disposition = {
                    let waker = unsafe { (*switch).waker.as_ref() }.expect("active fiber waker");
                    wait.poll(&Context::from_waker(waker), Instant::now)
                };
                match disposition {
                    Poll::Pending => unsafe { park(switch) },
                    Poll::Ready(true) if std::mem::take(&mut force_ready_yield) => {
                        if !task_fiber_yield() {
                            return Unavailable;
                        }
                    }
                    Poll::Ready(ready) => {
                        return if task_current_cancel_requested() == Some(true) {
                            Cancelled
                        } else if ready {
                            Ready
                        } else {
                            TimedOut
                        };
                    }
                }
            }
        }

        #[inline(never)]
        pub fn task_fiber_cancel_current() -> bool {
            active_cancel_request() == Some(true)
        }

        #[inline(never)]
        pub fn task_fiber_switch_worker() -> bool {
            #[cfg(test)]
            let pending = Placement::CheckedStackfulTransfer;
            #[cfg(not(test))]
            let pending = Placement::Transfer;
            request_fiber_move(Placement::Source, pending)
        }

        #[inline(never)]
        pub fn task_fiber_return_worker() -> bool {
            request_fiber_move(Placement::Destination, Placement::Returning)
        }

        #[inline(never)]
        fn request_fiber_move(from: Placement, pending: Placement) -> bool {
            let switch = ACTIVE_FIBER.get();
            if switch.is_null() || FOREIGN.get() {
                return false;
            }
            let Some(slot) = ACTIVE_TASK.get().and_then(|context| {
                let context = unsafe { context.as_ref() };
                let placement = &context.placement;
                if placement.get() != from || task_has_local_borrow(context) {
                    return None;
                }
                placement.set(pending);
                Some(context.errno.get().addr())
            }) else {
                return false;
            };
            unsafe {
                (*switch).waker.as_ref().expect("active fiber waker").wake_by_ref();
                park(switch);
            }
            // A resume alone is not a successful placement. A cancellation
            // can leave a suspended fiber on its original worker for cleanup.
            let expected = if from == Placement::Source {
                Placement::Destination
            } else {
                Placement::ReturnedSource
            };
            resumed_fiber_on(switch, slot, expected)
        }

        // Reload TLS on the resuming thread. The suspended frame and boxed
        // errno slot keep their addresses while TaskContext is re-created.
        #[inline(never)]
        fn resumed_fiber_on(switch: *mut Switch, slot: usize, expected: Placement) -> bool {
            ACTIVE_FIBER.get() == switch && !FOREIGN.get() && ACTIVE_TASK.get().is_some_and(|active| {
                let context = unsafe { active.as_ref() };
                context.placement.get() == expected && context.errno.get().addr() == slot
                    && !task_has_local_borrow(context)
            })
        }

        struct MovableFiber(Fiber<'static>);

        // The compiler checks the entry and every resumed provider. Only the
        // suspended continuation is moved, with its stack and context at fixed addresses.
        unsafe impl Send for MovableFiber {}

        impl Future for MovableFiber {
            type Output = Option<i64>;

            fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
                Pin::new(&mut self.0).poll(context)
            }
        }

        /// A single-use cancellation control for a movable fiber.
        #[derive(Default)]
        pub struct MovableFiberCancel {
            target: std::sync::OnceLock<TaskCompletion>,
        }

        /// Owned permission to request cancellation of one admitted movable fiber.
        #[derive(Clone)]
        pub struct MovableFiberCancelRequest(TaskCompletion);

        impl MovableFiberCancelRequest {
            /// Blocks an external thread until handoff, settlement, or executor abort.
            /// Returns whether this requester recorded a new cancellation.
            pub fn request_when_handed_off(&self) -> bool {
                self.request_when(CancellationCheckpoint::Handoff)
            }

            /// Waits specifically for the scheduler to return ownership to the original worker.
            pub fn request_when_returned(&self) -> bool {
                self.request_when(CancellationCheckpoint::Return)
            }

            fn request_when(&self, checkpoint: CancellationCheckpoint) -> bool {
                if EXECUTING.get() || FOREIGN.get() || ACTIVE_TASK.get().is_some() {
                    return false;
                }
                request_movable_fiber_cancellation(&self.0, checkpoint, true)
            }
        }

        impl MovableFiberCancel {
            /// Returns an observer once the executor admits the fiber.
            pub fn completion(&self) -> Option<TaskCompletion> {
                self.target.get().cloned()
            }

            pub fn requester(&self) -> Option<MovableFiberCancelRequest> {
                self.completion().map(MovableFiberCancelRequest)
            }

            /// Records at most one request after the first scheduler handoff.
            pub fn request_after_handoff(&self) -> bool {
                self.target.get().is_some_and(|target|
                    request_movable_fiber_cancellation(target, CancellationCheckpoint::Handoff, false))
            }
        }

        #[derive(Clone, Copy)]
        enum CancellationCheckpoint {
            Handoff,
            Return,
        }

        fn request_movable_fiber_cancellation(
            target: &TaskCompletion, checkpoint: CancellationCheckpoint, wait: bool,
        ) -> bool {
            let queue = &target.queue;
            let enqueued = {
                let mut state = queue.state.lock().unwrap();
                loop {
                    let slot = &state.slots[target.task];
                    if state.dispatch_aborted || slot.execution == Execution::Terminal {
                        return false;
                    }
                    let reached = match checkpoint {
                        CancellationCheckpoint::Handoff => {
                            #[cfg(test)]
                            let transferred = slot.transferred_to.is_some();
                            #[cfg(not(test))]
                            let transferred = false;
                            transferred || slot.worker == Worker::Destination || slot.returned_to_source
                        },
                        CancellationCheckpoint::Return => slot.returned_to_source,
                    };
                    if reached {
                        break state.request_cancel(target.task);
                    }
                    if !wait {
                        return false;
                    }
                    state = queue.changed.wait(state).unwrap();
                }
            };
            if enqueued == Some(true) {
                queue.changed.notify_all();
            }
            enqueued.is_some()
        }

        /// The entry must have a checked movable call chain. It may return once to the first worker.
        pub unsafe fn task_run_movable_fiber_i64(
            entry: impl FnOnce() -> Option<i64> + Send + 'static,
        ) -> Option<i64> {
            run_movable(
                || Some([MovableTask::new(MovableFiber(Fiber::new(entry).ok()?))]),
                Some(|| Stack::check_target().is_ok()),
                true,
                None,
            ).map(|[value]| value.expect("checked movable fiber has no cancellation exit"))
        }

        /// Drive a movable fiber and a stackless peer on the same two workers.
        ///
        /// # Safety
        ///
        /// The entry must have a checked movable call chain and exit through ordinary frame returns.
        pub unsafe fn task_run_movable_fiber_with_peer_i64<'a>(
            entry: impl FnOnce() -> Option<i64> + Send + 'static,
            peer: impl Future<Output = i64> + Send + 'a,
        ) -> Option<TaskPairI64> {
            let [second, first] = run_movable(
                || Some([
                    MovableTask::new(async move { Some(peer.await) }),
                    MovableTask::new(MovableFiber(Fiber::new(entry).ok()?)),
                ]),
                Some(|| Stack::check_target().is_ok()),
                true,
                None,
            )?;
            Some(TaskPairI64 {
                first: first.expect("checked movable fiber has no cancellation exit"),
                second: second.expect("stackless peer produces a value"),
            })
        }

        /// The checked entry can return `None` after acknowledging a request following handoff.
        ///
        /// # Safety
        ///
        /// As with the non-cancellable entry, suspended frames and values must be valid
        /// on the new OS thread. The entry must exit through ordinary frame returns.
        pub unsafe fn task_run_cancellable_movable_fiber_i64(
            control: &MovableFiberCancel,
            entry: impl FnOnce() -> Option<i64> + Send + 'static,
        ) -> Option<Option<i64>> {
            run_controlled_movable_fiber(control, entry, None)
        }

        fn run_controlled_movable_fiber(
            control: &MovableFiberCancel,
            entry: impl FnOnce() -> Option<i64> + Send + 'static,
            publish: Option<mpsc::Sender<TaskCompletion>>,
        ) -> Option<Option<i64>> {
            run_movable(
                || Some([MovableTask::new(MovableFiber(Fiber::new(entry).ok()?))]),
                Some(|| Stack::check_target().is_ok()),
                true,
                Some(MovableAdmission { target: &control.target, publish }),
            ).map(|[value]| value)
        }

        /// A scope receives the fiber outcome and joins its external requester.
        ///
        /// # Safety
        ///
        /// The entry must satisfy the movable frame and cooperative exit requirements.
        pub unsafe fn task_run_cancellable_movable_fiber_pair_i64(
            entry: impl FnOnce() -> Option<i64> + Send + 'static,
            requester: impl FnOnce(&MovableFiberCancelRequest) -> i64 + Send,
        ) -> Option<TaskPairOutcomeI64> {
            let control = MovableFiberCancel::default();
            std::thread::scope(|scope| {
                let (publish, admitted) = mpsc::channel();
                let requester = std::thread::Builder::new().spawn_scoped(scope, move || {
                    let request = MovableFiberCancelRequest(admitted.recv().ok()?);
                    Some(requester(&request))
                }).ok()?;
                let first = run_controlled_movable_fiber(&control, entry, Some(publish))?;
                let second = requester.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
                Some(TaskPairOutcomeI64 { first, second })
            })
        }

        pub fn task_request_movable_fiber_cancel(request: &MovableFiberCancelRequest) -> bool {
            request.request_when_handed_off()
        }

        pub fn task_request_movable_fiber_cancel_after_return(request: &MovableFiberCancelRequest) -> bool {
            request.request_when_returned()
        }

        /// # Safety
        /// The entry must be an exact checked movable provider. It must
        /// transfer at its declared park and cooperatively return cancellation.
        #[cfg(test)]
        pub(crate) unsafe fn run_checked_movable_handoff_test(
            entry: fn() -> Option<i64>, expect_owned_stdin: bool,
        ) {
            const TIMEOUT: Duration = Duration::from_secs(5);
            type Tid = std::thread::ThreadId;

            fn stdin_duplicates(target: &std::path::Path) -> usize {
                // The compiler test gives the child a private regular file on
                // stdin. Inspect descriptor links without taking ownership.
                std::fs::read_dir("/proc/self/fd").unwrap()
                    .filter_map(std::result::Result::ok)
                    .filter(|fd| fd.file_name().to_string_lossy().parse::<u32>().is_ok_and(|n| n >= 3))
                    .filter(|fd| std::fs::read_link(fd.path()).is_ok_and(|path| path == target))
                    .count()
            }

            struct Cleanup {
                completion: TaskCompletion,
                reports: mpsc::Sender<Tid>,
                fls_address: usize,
                errno_address: usize,
                stdin_target: Option<std::path::PathBuf>,
            }

            impl Drop for Cleanup {
                fn drop(&mut self) {
                    assert_eq!(self.completion.matches_current_task(), Some(true));
                    assert!(!task_completion_is_ready(&self.completion));
                    assert_eq!(fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)),
                        Ok((self.fls_address, 73)));
                    let errno = current_errno().unwrap();
                    assert_eq!(errno.addr(), self.errno_address);
                    assert_eq!(unsafe { *errno }, 41);
                    if let Some(target) = &self.stdin_target {
                        // The emitted provider has returned through its owned
                        // frame. The original admission is still pending here.
                        assert_eq!(stdin_duplicates(target), 0, "authored File must have been released");
                    }
                    self.reports.send(std::thread::current().id()).unwrap();
                }
            }

            struct DrainOnFailure<'a>(&'a Queue);

            impl Drop for DrainOnFailure<'_> {
                fn drop(&mut self) {
                    if std::thread::panicking() {
                        self.0.cancel_admitted_tasks();
                    }
                }
            }

            let home = Queue::new(1);
            let destination = Queue::with_state(State { admission_open: true, ..State::new(0) });
            let destination_store = Mutex::new(Vec::new());
            let view = TaskCompletion { queue: Arc::clone(&home), task: 0 };
            let control = MovableFiberCancel::default();
            assert!(control.target.set(view.clone()).is_ok());
            let request = control.requester().unwrap();
            let entry_view = view.clone();
            let (poll_report, polls) = mpsc::channel::<(Tid, Waker)>();
            let (cleanup_report, cleanup) = mpsc::channel::<Tid>();
            let stdin_target = expect_owned_stdin.then(|| std::fs::read_link("/proc/self/fd/0").unwrap());
            if let Some(target) = &stdin_target {
                assert_eq!(stdin_duplicates(target), 0, "probe must start with an unaliased stdin");
            }
            let cleanup_stdin = stdin_target.clone();
            let frame = Fiber::new(move || {
                let fls_address = fiber_local_with_i64(|slot| {
                    *slot = 73;
                    std::ptr::from_mut(slot).addr()
                }).unwrap();
                let errno_address = {
                    let slot = current_errno().unwrap();
                    unsafe { *slot = 41; }
                    slot.addr()
                };
                let _cleanup = Cleanup {
                    completion: entry_view, reports: cleanup_report, fls_address, errno_address,
                    stdin_target: cleanup_stdin,
                };
                let old_wake = unsafe { (*ACTIVE_FIBER.get()).waker.as_ref().unwrap().clone() };
                poll_report.send((std::thread::current().id(), old_wake)).unwrap();
                entry()
            }).expect("source stack target");
            let source_store = Mutex::new(vec![Some(MovableTask::new(MovableFiber(frame)))]);

            std::thread::scope(|threads| {
                let (checked, admission) = mpsc::sync_channel(0);
                let (published, result) = mpsc::channel();
                let _drain = DrainOnFailure(&destination);
                let (home_queue, destination_queue, store, home_task) =
                    (&home, &destination, &destination_store, view.task);
                let worker = threads.spawn(move || {
                    let _execution = ExecutionGuard::enter().unwrap();
                    let allowed = Stack::check_target().is_ok();
                    checked.send(allowed).unwrap();
                    if !allowed {
                        return;
                    }
                    let mut outcome = None;
                    drive_movable(destination_queue, store, Worker::Destination, None, true,
                        |task, value| {
                            assert_eq!(task, 0);
                            assert!(outcome.replace(value).is_none());
                        });
                    let value = outcome.expect("cooperative native exit delivered once");
                    let home_interval = {
                        let mut state = home_queue.state.lock().unwrap();
                        let slot = &mut state.slots[home_task];
                        assert!(slot.cancel_requested && slot.transferred_to.is_some());
                        assert_eq!(slot.execution, Execution::Waiting);
                        slot.execution = Execution::Cleaning;
                        slot.interval(home_task)
                    };
                    published.send(value).unwrap();
                    home_queue.settle(home_interval, None);
                    home_queue.state.lock().unwrap().slots[home_task].transferred_to = None;
                });
                assert!(admission.recv_timeout(TIMEOUT).unwrap());
                {
                    let _execution = ExecutionGuard::enter().unwrap();
                    drive_movable_with_handoff(&home, &source_store, Worker::Source, None, true,
                        |_, _| unreachable!("source surrendered the only dispatch"),
                        Some(&PrivateStackfulHandoff { destination: &destination, store: &destination_store }));
                }
                let (source, old_wake) = polls.recv_timeout(TIMEOUT).unwrap();
                let dest = worker.thread().id();
                assert_ne!(source, dest);
                old_wake.wake_by_ref();
                old_wake.wake_by_ref();
                assert!(home.state.lock().unwrap().dispatch().is_none());
                assert!(source_store.lock().unwrap()[0].is_none());
                assert!(!task_completion_is_ready(&view));
                let deadline = Instant::now() + TIMEOUT;
                loop {
                    if destination.state.lock().unwrap().slots.first()
                        .is_some_and(|slot| slot.execution == Execution::Waiting)
                    {
                        break;
                    }
                    assert!(Instant::now() < deadline, "destination did not park for cancellation");
                    std::thread::yield_now();
                }
                if let Some(target) = &stdin_target {
                    assert_eq!(stdin_duplicates(target), 1, "authored File must survive the handoff");
                }
                assert!(request.request_when_handed_off());
                assert!(!request.request_when_handed_off());
                assert_eq!(cleanup.recv_timeout(TIMEOUT).unwrap(), dest);
                worker.join().unwrap();
                assert!(task_completion_is_ready(&view));
                assert_eq!(result.recv_timeout(TIMEOUT).unwrap(), None);
                assert!(matches!(result.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
                assert!(matches!(cleanup.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
                assert!(home.next().is_none());
            });
        }

        #[cfg(test)]
        #[test]
        fn checked_stackful_park_routes_original_cancellation_across_queues() {
            #[inline(never)]
            fn descend(depth: i64) -> Option<i64> {
                if depth != 0 {
                    let result = descend(depth - 1);
                    return result.map(|value| value + std::hint::black_box(depth));
                }
                {
                    let foreign = enter_foreign();
                    assert!(!task_fiber_switch_worker());
                    drop(foreign);
                }
                assert_eq!(fiber_local_with_i64(|_| task_fiber_switch_worker()), Ok(false));
                assert!(task_fiber_switch_worker());
                assert!(task_fiber_wait_cancel());
                assert!(task_fiber_cancel_current());
                None
            }

            // The fixture uses the existing private native entry contract.
            // Its only state across the park is the scalar recursion depth.
            unsafe { run_checked_movable_handoff_test(|| descend(4), false) }
        }

        #[test]
        fn incompatible_destination_refuses_the_fiber_before_entry() {
            struct Capture(Arc<Mutex<Vec<std::thread::ThreadId>>>);

            impl Drop for Capture {
                fn drop(&mut self) {
                    assert_eq!(current_errno(), None);
                    self.0.lock().unwrap().push(std::thread::current().id());
                }
            }

            static CHECKED_WORKER: Mutex<Option<std::thread::ThreadId>> = Mutex::new(None);
            let source = std::thread::current().id();
            let drops = Arc::new(Mutex::new(Vec::new()));
            let capture = Capture(Arc::clone(&drops));
            let control = MovableFiberCancel::default();
            let (publish, completion) = mpsc::channel();
            let result = run_movable(
                || {
                    let fiber = Fiber::new(move || {
                        drop(capture);
                        panic!("refused fiber reached its body");
                    }).ok()?;
                    Some([MovableTask::new(MovableFiber(fiber))])
                },
                Some(|| {
                    *CHECKED_WORKER.lock().unwrap() = Some(std::thread::current().id());
                    false
                }),
                false,
                Some(MovableAdmission { target: &control.target, publish: Some(publish) }),
            );
            let checked = CHECKED_WORKER.lock().unwrap().take().expect("destination checked");
            assert_ne!(checked, source);
            assert_eq!(result, None);
            assert_eq!(&*drops.lock().unwrap(), &[source]);
            assert!(control.completion().is_none());
            assert!(control.requester().is_none());
            assert!(!control.request_after_handoff());
            assert!(matches!(completion.try_recv(), Err(mpsc::TryRecvError::Disconnected)));

            let outcome = unsafe {
                task_run_cancellable_movable_fiber_i64(&control, || {
                    task_fiber_switch_worker().then_some(17)
                })
            };
            assert_eq!(outcome, Some(Some(17)));
            assert!(task_completion_is_ready(&control.completion().unwrap()));
            assert_eq!(&*drops.lock().unwrap(), &[source]);
        }

        #[cfg(test)]
        #[test]
        fn movable_fiber_ignores_stale_source_wake_and_coalesces_destination_wakes() {
            fn active_waker() -> Waker {
                let active = ACTIVE_FIBER.get();
                assert!(!active.is_null());
                unsafe { (*active).waker.as_ref().unwrap().clone() }
            }

            fn wait_for_park(view: &TaskCompletion, after: u64) -> u64 {
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    let state = view.queue.state.lock().unwrap();
                    let slot = &state.slots[view.task];
                    if slot.execution == Execution::Waiting && slot.generation > after {
                        assert!(slot.worker == Worker::Destination);
                        return slot.generation;
                    }
                    drop(state);
                    assert!(Instant::now() < deadline, "destination did not park");
                    std::thread::yield_now();
                }
            }

            let control = Arc::new(MovableFiberCancel::default());
            let (send_wakers, receive_wakers) = mpsc::channel::<(Waker, Waker)>();
            std::thread::scope(|scope| {
                let requester_control = Arc::clone(&control);
                let requester = scope.spawn(move || {
                    let (old, current) = receive_wakers.recv().unwrap();
                    let view = requester_control.completion().unwrap();
                    let parked = wait_for_park(&view, 0);
                    old.wake_by_ref();
                    {
                        let state = view.queue.state.lock().unwrap();
                        assert_eq!(state.slots[view.task].execution, Execution::Waiting);
                        assert_eq!(state.slots[view.task].generation, parked);
                    }
                    std::thread::scope(|scope| {
                        scope.spawn(|| current.wake_by_ref());
                        current.wake_by_ref();
                    });
                    assert_eq!(wait_for_park(&view, parked), parked + 1);
                    assert!(!task_completion_is_ready(&view));
                    assert!(requester_control.request_after_handoff());
                });
                let entry = move || {
                    let source = active_waker();
                    assert!(task_fiber_switch_worker());
                    send_wakers.send((source, active_waker())).unwrap();
                    assert!(task_fiber_wait_cancel());
                    assert!(task_fiber_cancel_current());
                    None
                };
                assert_eq!(unsafe { task_run_cancellable_movable_fiber_i64(&control, entry) }, Some(None));
                requester.join().unwrap();
            });
        }

        // Internal Linux x86-64 entry for a checked pinned body and an ordinary
        // peer. The caller proves checkpoint coverage, admissible effects, and
        // switch-safe live state. Source-level admission needs compiler lowering.
        #[allow(dead_code)]
        pub(crate) unsafe fn run_checked_pinned_pair_i64<'a>(
            quantum_cpu_ns: std::num::NonZeroU64,
            first_control: &TaskCancel,
            first: impl FnOnce() -> Option<i64> + 'a,
            peer_control: &TaskCancel,
            peer: impl Future<Output = i64> + 'a,
        ) -> Option<TaskPairOutcomeI64> {
            let select_clock = || {
                (quantum_cpu_ns >= thread_cpu_resolution_ns()?)
                    .then_some(thread_cpu_time_ns as CpuClock)
            };
            unsafe {
                run_checked_pair_with_clock(
                    Some(quantum_cpu_ns), select_clock, |_| {}, first_control, first, peer_control, peer,
                )
            }
        }

        #[cfg(any(all(test, llmlang_heavy_policy_probe), llmlang_pinned_heavy_policy))]
        fn checked_pinned_policy(policy: crate::heavy_policy::Policy) -> HeavyPolicy {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU32;

            // The checked launcher admits one heavy continuation and an
            // ordinary peer. Group identity and weight are executor-owned.
            let weights = if matches!(policy, Policy::FairShare(_)) {
                [(0, NonZeroU32::MIN)].into_iter().collect()
            } else {
                BTreeMap::new()
            };
            HeavyPolicy::new(policy, NonZeroU32::MIN, weights)
                .expect("validated single-worker policy")
        }

        #[cfg(llmlang_pinned_heavy_policy)]
        pub(crate) unsafe fn run_checked_pinned_pair_with_policy_i64<'a>(
            policy: crate::heavy_policy::Policy,
            first_control: &TaskCancel,
            first: impl FnOnce() -> Option<i64> + 'a,
            peer_control: &TaskCancel,
            peer: impl Future<Output = i64> + 'a,
        ) -> Option<TaskPairOutcomeI64> {
            use std::num::NonZeroU64;

            let quantum = policy.quantum().and_then(NonZeroU64::new);
            let select_clock = || {
                if let Some(budget) = quantum {
                    if budget < thread_cpu_resolution_ns()? {
                        return None;
                    }
                }
                Some(thread_cpu_time_ns as CpuClock)
            };
            let heavy_policy = checked_pinned_policy(policy);
            unsafe {
                run_checked_pair_with_clock(
                    quantum, select_clock, |lane| lane.policy = Some(heavy_policy),
                    first_control, first, peer_control, peer,
                )
            }
        }

        fn checked_pinned_lane(
            quantum_cpu_ns: Option<std::num::NonZeroU64>,
            max_outstanding: std::num::NonZeroU32,
        ) -> HeavyLane {
            HeavyLane {
                limit: std::num::NonZeroUsize::MIN,
                max_outstanding,
                quantum_cpu_ns,
                live: 0,
                charged_cpu_ns: 0,
                clock_failed: false,
                drain_on_clock_failure: true,
                #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
                policy: None,
            }
        }

        unsafe fn run_checked_pair_with_clock<'a>(
            quantum_cpu_ns: Option<std::num::NonZeroU64>,
            select_clock: impl FnOnce() -> Option<CpuClock>,
            configure_lane: impl FnOnce(&mut HeavyLane),
            first_control: &TaskCancel,
            first: impl FnOnce() -> Option<i64> + 'a,
            peer_control: &TaskCancel,
            peer: impl Future<Output = i64> + 'a,
        ) -> Option<TaskPairOutcomeI64> {
            let _execution = ExecutionGuard::enter()?;
            let clock = select_clock()?;
            clock()?;
            let fiber = Fiber::new(first).ok()?;
            let mut state = State::new(0);
            state.heavy_lane = Some(checked_pinned_lane(quantum_cpu_ns, std::num::NonZeroU32::MIN));
            configure_lane(state.heavy_lane.as_mut().unwrap());
            state.try_admit_task(true)?;
            state.admit();
            let queue = cancellable_pair_on(
                || Queue::with_cpu_clock(state, Some(clock)), first_control, peer_control,
            )?;
            let outcomes = drive_pair(queue.clone(), [
                Computation::Fiber(Box::pin(fiber)),
                Computation::Stackless(Box::pin(peer)),
            ], task_completion(first_control));
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(state.outstanding, 0);
            assert_eq!(lane.live, 0);
            // The fixed, already admitted pair has drained on the same worker.
            // With an invalid reading the executor must not report success.
            (!lane.clock_failed).then_some(outcomes)
        }

        // The probe accepts two native bodies whose checkpoint safety is
        // established by the test caller. The executor binds both lifetimes to
        // the same queue before dispatching either one.
        #[cfg(all(test, llmlang_heavy_policy_probe))]
        pub(crate) unsafe fn run_checked_two_pinned_with_clock<'a>(
            quantum: std::num::NonZeroU64,
            clock: CpuClock,
            first: (&TaskCancel, impl FnOnce() -> Option<i64> + 'a),
            second: (&TaskCancel, impl FnOnce() -> Option<i64> + 'a),
        ) -> Option<TaskPairOutcomeI64> {
            let _execution = ExecutionGuard::enter()?;
            clock()?;
            let (first_control, first_body) = first;
            let (second_control, second_body) = second;
            let first = Fiber::new(first_body).ok()?;
            let second = Fiber::new(second_body).ok()?;
            let queue = cancellable_pair_on(|| {
                let mut state = State::new(0);
                let mut lane = checked_pinned_lane(Some(quantum), std::num::NonZeroU32::new(2).unwrap());
                lane.policy = Some(checked_pinned_policy(crate::heavy_policy::Policy::Uniform(quantum)));
                state.heavy_lane = Some(lane);
                state.admit_task(true);
                state.admit_task(true);
                Queue::with_cpu_clock(state, Some(clock))
            }, first_control, second_control)?;
            let [first, second] = drive_pinned_on(
                Arc::clone(&queue), Worker::Source,
                [Some(Computation::Fiber(Box::pin(first))), Some(Computation::Fiber(Box::pin(second)))],
                [task_completion(first_control), task_completion(second_control)], |_| {},
            );
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!((state.outstanding, lane.live), (0, 0));
            (!lane.clock_failed).then_some(TaskPairOutcomeI64 { first, second })
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn checked_two_pinned_admission_preserves_ownership_through_cancelled_resume() {
            thread_local! {
                static NOW: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                Some(NOW.get())
            }

            let first = task_cancel_new();
            let second = task_cancel_new();
            let owner = std::thread::current().id();
            let result = unsafe {
                run_checked_two_pinned_with_clock(10.try_into().unwrap(), clock, (&first, || {
                    let ticket = task_completion(&first).unwrap();
                    let saved = std::hint::black_box(17);
                    NOW.set(11);
                    assert!(checked_cpu_checkpoint());
                    assert_eq!(ticket.matches_current_task(), Some(true));
                    assert_eq!(std::thread::current().id(), owner);
                    assert_eq!(std::hint::black_box(saved), 17);
                    assert!(task_fiber_cancel_current());
                    NOW.set(NOW.get() + 3);
                    None
                }), (&second, || {
                    let current = task_completion(&second).unwrap();
                    let parked = task_completion(&first).unwrap();
                    assert!(Arc::ptr_eq(&current.queue, &parked.queue));
                    assert_eq!(current.matches_current_task(), Some(true));
                    assert_eq!(parked.matches_current_task(), Some(false));
                    assert_eq!(std::thread::current().id(), owner);
                    {
                        let state = current.queue.state.lock().unwrap();
                        let lane = state.heavy_lane.as_ref().unwrap();
                        assert_eq!((lane.live, lane.charged_cpu_ns), (1, 11));
                        assert!(state.slots[parked.task].permit.is_none());
                        assert!(state.slots[current.task].permit.is_some());
                    }
                    assert!(task_cancel(&first));
                    NOW.set(NOW.get() + 5);
                    Some(23)
                }))
            };
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(23) }));
            let first = task_completion(&first).unwrap();
            let state = first.queue.state.lock().unwrap();
            assert_eq!(state.slots[first.task].generation, 2);
            assert_eq!(state.heavy_lane.as_ref().unwrap().charged_cpu_ns, 19);
            assert!(state.slots.iter().all(|slot| {
                slot.worker == Worker::Source && slot.execution == Execution::Terminal && slot.permit.is_none()
            }));
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn checked_two_pinned_admission_rejects_invalid_controls_without_attaching_a_task() {
            let quantum = 10.try_into().unwrap();
            let fresh = task_cancel_new();
            let unavailable = task_cancel_new();
            let bound = task_cancel_new();
            let other = task_cancel_new();
            let bound_queue = cancellable_pair(&bound, &other).unwrap();
            let never_run = || panic!("invalid pair must not enter a pinned body");

            assert!(unsafe {
                run_checked_two_pinned_with_clock(quantum, || Some(0), (&fresh, never_run), (&fresh, never_run))
            }.is_none());
            assert!(unsafe {
                run_checked_two_pinned_with_clock(quantum, || Some(0), (&fresh, never_run), (&bound, never_run))
            }.is_none());
            assert!(unsafe {
                run_checked_two_pinned_with_clock(quantum, || None, (&fresh, never_run), (&unavailable, never_run))
            }.is_none());
            assert!(task_completion(&fresh).is_none());
            assert!(task_completion(&unavailable).is_none());
            assert!(Arc::ptr_eq(&task_completion(&bound).unwrap().queue, &bound_queue));
        }

        pub fn task_run_fiber_pair_i64<'a>(
            first: impl FnOnce() -> Option<i64> + 'a,
            second: impl Future<Output = i64> + 'a,
        ) -> Option<TaskPairI64> {
            let _execution = ExecutionGuard::enter()?;
            let fiber = Fiber::new(first).ok()?;
            let outcomes = drive_pair(Queue::new(2), [
                Computation::Fiber(Box::pin(fiber)), Computation::Stackless(Box::pin(second)),
            ], None);
            Some(TaskPairI64 { first: outcomes.first?, second: outcomes.second? })
        }

        pub fn task_run_cancellable_fiber_pair_i64<'a>(
            first_control: &TaskCancel,
            first: impl FnOnce() -> Option<i64> + 'a,
            second_control: &TaskCancel,
            second: impl Future<Output = i64> + 'a,
        ) -> Option<TaskPairOutcomeI64> {
            let _execution = ExecutionGuard::enter()?;
            let fiber = Fiber::new(first).ok()?;
            let queue = cancellable_pair(first_control, second_control)?;
            Some(drive_pair(queue, [
                Computation::Fiber(Box::pin(fiber)), Computation::Stackless(Box::pin(second)),
            ], task_completion(first_control)))
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn two_pinned_workers_conserve_the_grant_through_affinity_reentry() {
            use crate::heavy_policy::Policy;
            use std::num::{NonZeroU32, NonZeroU64};

            thread_local! {
                static CPU_NS: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> { Some(CPU_NS.get()) }
            fn peer_service(state: &State) -> u64 {
                state.heavy_lane.as_ref().unwrap().policy.as_ref().unwrap().committed_service(1).unwrap()
            }

            let quantum = NonZeroU64::new(10).unwrap();
            let both = [Worker::Source as usize, Worker::Destination as usize].into_iter().collect::<BTreeSet<_>>();
            let mut state = State::new(0);
            state.policy_workers = Some(both.clone());
            state.heavy_lane = Some(HeavyLane {
                limit: std::num::NonZeroUsize::MIN,
                max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                quantum_cpu_ns: Some(quantum),
                live: 0,
                charged_cpu_ns: 0,
                clock_failed: false,
                drain_on_clock_failure: false,
                policy: Some(HeavyPolicy::new(
                    Policy::FairShare(quantum),
                    NonZeroU32::MIN,
                    [(0, NonZeroU32::MIN), (1, NonZeroU32::new(3).unwrap())].into_iter().collect(),
                ).unwrap()),
            });
            state.admit_task(true);
            state.admit_task(true);
            state.slots[1].worker = Worker::Destination;
            state.slots[1].policy_group = 1;
            let queue = Queue::with_cpu_clock(state, Some(clock));
            let timeout = Duration::from_secs(5);
            let (source_at_gate, source_gates) = mpsc::channel();
            let (release_source, source_release) = mpsc::channel();
            let (sample_destination, destination_requests) = mpsc::channel();
            let (destination_sample, destination_samples) = mpsc::channel();

            std::thread::scope(|scope| {
                let source_queue = Arc::clone(&queue);
                let source = scope.spawn(move || {
                    let _execution = ExecutionGuard::enter().unwrap();
                    CPU_NS.set(0);
                    let owner = std::thread::current().id();
                    let fiber = Fiber::new(|| {
                        let mut value = 3i64;
                        let address = std::ptr::addr_of!(value);
                        for sample in [12, 31] {
                            value += sample;
                            CPU_NS.set(sample as u64);
                            assert!(unsafe { checked_cpu_checkpoint() });
                            assert_eq!(std::thread::current().id(), owner);
                            assert_eq!(std::ptr::addr_of!(value), address);
                        }
                        CPU_NS.set(44);
                        Some(value)
                    }).unwrap();
                    drive_pinned_on(
                        source_queue, Worker::Source, [Some(Computation::Fiber(Box::pin(fiber))), None],
                        [None, None], |interval| {
                            assert_eq!(interval.worker, Worker::Source);
                            if matches!(interval.generation, 1 | 3) {
                                // The stack has returned to the dispatcher and
                                // the task context has already been restored.
                                source_at_gate.send(interval.generation).unwrap();
                                source_release.recv_timeout(timeout).unwrap();
                            }
                        },
                    )
                });

                let destination_queue = Arc::clone(&queue);
                let destination = scope.spawn(move || {
                    let _execution = ExecutionGuard::enter().unwrap();
                    CPU_NS.set(100);
                    let owner = std::thread::current().id();
                    for _ in 0..2 {
                        destination_requests.recv_timeout(timeout).unwrap();
                        let mut state = destination_queue.state.lock().unwrap();
                        // This is the normal dispatcher selection on worker B.
                        // Its affinity is eligible at both attempted grants.
                        assert!(state.dispatch_on(Worker::Destination).is_none());
                        let lane = state.heavy_lane.as_ref().unwrap();
                        destination_sample.send((lane.live, lane.charged_cpu_ns, peer_service(&state))).unwrap();
                    }
                    let fiber = Fiber::new(|| {
                        assert_eq!(std::thread::current().id(), owner);
                        CPU_NS.set(107);
                        Some(23)
                    }).unwrap();
                    drive_pinned_on(
                        destination_queue, Worker::Destination,
                        [None, Some(Computation::Fiber(Box::pin(fiber)))], [None, None],
                        |interval| assert_eq!(interval.worker, Worker::Destination),
                    )
                });

                let _abort_on_panic = AbortMovableDispatch(&queue);
                // A has saved its stack in response to a quantum request.
                // Until the dispatcher commits that handoff, B cannot run.
                assert_eq!(source_gates.recv_timeout(timeout).unwrap(), 1);
                assert!(queue.state.lock().unwrap().slots[0].permit.unwrap().pause_requested);
                sample_destination.send(()).unwrap();
                assert_eq!(destination_samples.recv_timeout(timeout).unwrap(), (1, 0, 0));
                queue.state.lock().unwrap().policy_workers = Some([Worker::Source as usize].into_iter().collect());
                release_source.send(()).unwrap();

                assert_eq!(source_gates.recv_timeout(timeout).unwrap(), 3);
                {
                    let mut state = queue.state.lock().unwrap();
                    assert_eq!(peer_service(&state), 0);
                    assert_eq!(state.slots[0].execution, Execution::Cleaning);
                    assert_eq!(state.heavy_lane.as_ref().unwrap().charged_cpu_ns, 31);
                    state.policy_workers = Some(both);
                }
                sample_destination.send(()).unwrap();
                // Reentry lifts B's group to 31 * 3. That floor adjustment
                // contributes zero to the measured worker CPU total.
                assert_eq!(destination_samples.recv_timeout(timeout).unwrap(), (1, 31, 93));
                release_source.send(()).unwrap();

                assert_ne!(source.thread().id(), destination.thread().id());
                assert_eq!(source.join().unwrap(), [Some(46), None]);
                assert_eq!(destination.join().unwrap(), [None, Some(23)]);
            });
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(state.outstanding, 0);
            assert_eq!(lane.live, 0);
            assert_eq!(lane.charged_cpu_ns, 51);
            assert_eq!(peer_service(&state), 100);
            assert!(!lane.clock_failed);
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn pinned_ordinary_cleanup_holds_worker_but_not_heavy_capacity() {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU32;

            thread_local! {
                static CPU: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> { Some(CPU.get()) }
            let quantum = 10.try_into().unwrap();
            let mut lane = checked_pinned_lane(Some(quantum), NonZeroU32::new(2).unwrap());
            lane.policy = Some(HeavyPolicy::new(
                Policy::FairShare(quantum), NonZeroU32::MIN,
                [(0, NonZeroU32::MIN), (1, NonZeroU32::MIN)].into_iter().collect(),
            ).unwrap());
            let mut state = State::new(0);
            state.heavy_lane = Some(lane);
            state.policy_workers = Some([Worker::Source as usize, Worker::Destination as usize]
                .into_iter().collect());
            state.admit_task(true);
            state.admit();
            state.admit_task(true);
            state.slots[1].worker = Worker::Destination;
            state.slots[2].worker = Worker::Destination;
            state.slots[2].policy_group = 1;
            let queue = Queue::with_cpu_clock(state, Some(clock));
            let (at_cleanup, cleanup) = mpsc::channel();
            let (release, released) = mpsc::channel();
            let timeout = Duration::from_secs(5);
            std::thread::scope(|scope| {
                let destination = queue.clone();
                let peer = scope.spawn(move || {
                    let _execution = ExecutionGuard::enter().unwrap();
                    let ordinary = async {
                        CPU.set(1000);
                        assert!(destination.state.lock().unwrap().dispatch_on(Worker::Destination).is_none());
                        11
                    };
                    let fiber = Fiber::new(|| {
                        assert_eq!(CPU.get(), 1000);
                        CPU.set(1004);
                        Some(12)
                    }).unwrap();
                    drive_pinned_on(
                        destination.clone(), Worker::Destination,
                        [None, Some(Computation::Stackless(Box::pin(ordinary))),
                         Some(Computation::Fiber(Box::pin(fiber)))],
                        [None, None, None], |i| {
                            if i.task == 1 {
                                // Only block at dispatcher hooks after context restoration.
                                assert!(current_errno().is_none());
                                at_cleanup.send(()).unwrap();
                                released.recv_timeout(timeout).unwrap();
                            }
                        },
                    )
                });
                cleanup.recv_timeout(timeout).unwrap();
                let source = queue.clone();
                let first = scope.spawn(move || {
                    let _execution = ExecutionGuard::enter().unwrap();
                    let fiber = Fiber::new(|| {
                        for sample in [20, 40] {
                            CPU.set(sample);
                            assert!(unsafe { checked_cpu_checkpoint() });
                        }
                        CPU.set(44);
                        Some(10)
                    }).unwrap();
                    drive_pinned_on(
                        source.clone(), Worker::Source,
                        [Some(Computation::Fiber(Box::pin(fiber))), None, None],
                        [None, None, None], |i| {
                            let mut state = source.state.lock().unwrap();
                            assert_eq!(state.slots[1].execution, Execution::Cleaning);
                            assert!(state.dispatch_on(Worker::Destination).is_none());
                            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
                            if i.generation == 3 {
                                release.send(()).unwrap();
                            }
                        },
                    )
                });
                assert_eq!(first.join().unwrap(), [Some(10), None, None]);
                assert_eq!(peer.join().unwrap(), [None, Some(11), Some(12)]);
            });
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!((state.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, 48));
            let policy = lane.policy.as_ref().unwrap();
            assert_eq!(policy.committed_service(0), Some(44));
            // Group 1 rejoins at floor 40, then earns its own four ns.
            assert_eq!(policy.committed_service(1), Some(44));
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn checked_pinned_policies_keep_the_permit_until_paused_and_run_the_ordinary_peer() {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU64;
            use std::sync::atomic::{AtomicBool, Ordering};

            thread_local! {
                static CPU_NS: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                Some(CPU_NS.get())
            }

            let quantum = NonZeroU64::new(10).unwrap();
            for policy in [Policy::Uniform(quantum), Policy::FairShare(quantum)] {
                let both = [Worker::Source as usize, Worker::Destination as usize]
                    .into_iter().collect::<BTreeSet<_>>();
                let mut state = State::new(0);
                state.policy_workers = Some(both.clone());
                state.heavy_lane = Some(HeavyLane {
                    limit: std::num::NonZeroUsize::MIN,
                    max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                    quantum_cpu_ns: Some(quantum),
                    live: 0,
                    charged_cpu_ns: 0,
                    clock_failed: false,
                    drain_on_clock_failure: false,
                    policy: Some(checked_pinned_policy(policy)),
                });
                state.admit_task(true);
                state.admit_task(true);
                state.admit();
                state.slots[1].worker = Worker::Destination;
                state.slots[2].worker = Worker::Destination;
                let queue = Queue::with_cpu_clock(state, Some(clock));
                let heavy_running = AtomicBool::new(false);
                let heavy_running = &heavy_running;
                let (pause_requested, start_destination) = mpsc::channel();
                let timeout = Duration::from_secs(5);

                std::thread::scope(|scope| {
                    let source_queue = Arc::clone(&queue);
                    let source = scope.spawn(move || {
                        let _abort_on_panic = AbortMovableDispatch(&source_queue);
                        let _execution = ExecutionGuard::enter().unwrap();
                        let owner = std::thread::current().id();
                        let fiber = Fiber::new(|| {
                            assert!(!heavy_running.swap(true, Ordering::AcqRel));
                            CPU_NS.set(11);
                            let switch = prepare_cpu_checkpoint().expect("due checked pause");
                            pause_requested.send(()).unwrap();
                            // Leave the request unacknowledged until the real
                            // destination dispatcher runs its ordinary task and
                            // then waits for a grant. No queue lock crosses park.
                            let deadline = Instant::now() + timeout;
                            while !source_queue.destination_waiting.load(Ordering::Acquire) {
                                assert!(Instant::now() < deadline, "destination did not wait");
                                std::hint::spin_loop();
                            }
                            assert!(heavy_running.swap(false, Ordering::AcqRel));
                            unsafe { park(switch) };
                            assert!(!heavy_running.swap(true, Ordering::AcqRel));
                            assert_eq!(std::thread::current().id(), owner);
                            CPU_NS.set(15);
                            assert!(heavy_running.swap(false, Ordering::AcqRel));
                            Some(17)
                        }).unwrap();
                        drive_pinned_on(
                            Arc::clone(&source_queue), Worker::Source,
                            [Some(Computation::Fiber(Box::pin(fiber))), None, None], [None, None, None],
                            |interval| {
                                if interval.generation == 1 {
                                    let state = source_queue.state.lock().unwrap();
                                    assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
                                    assert!(state.slots[0].permit.unwrap().pause_requested);
                                    assert!(state.slots[1].permit.is_none());
                                    assert_eq!(state.slots[2].execution, Execution::Terminal);
                                }
                            },
                        )
                    });

                    let destination_queue = Arc::clone(&queue);
                    let destination = scope.spawn(move || {
                        let _abort_on_panic = AbortMovableDispatch(&destination_queue);
                        let _execution = ExecutionGuard::enter().unwrap();
                        start_destination.recv_timeout(timeout).unwrap();
                        CPU_NS.set(100);
                        let fiber = Fiber::new(|| {
                            assert!(!heavy_running.swap(true, Ordering::AcqRel));
                            {
                                let mut state = destination_queue.state.lock().unwrap();
                                let lane = state.heavy_lane.as_ref().unwrap();
                                assert_eq!((lane.live, lane.charged_cpu_ns), (1, 11));
                                assert_eq!(state.slots[0].execution, Execution::Runnable);
                                assert!(state.slots[0].permit.is_none());
                                assert!(state.slots[1].permit.unwrap().policy_grant.is_some());
                                assert_eq!(state.slots[2].execution, Execution::Terminal);
                                state.policy_workers = Some(both);
                            }
                            CPU_NS.set(105);
                            assert!(heavy_running.swap(false, Ordering::AcqRel));
                            Some(23)
                        }).unwrap();
                        let ordinary = async {
                            assert!(heavy_running.load(Ordering::Acquire));
                            let mut state = destination_queue.state.lock().unwrap();
                            let lane = state.heavy_lane.as_ref().unwrap();
                            assert_eq!((lane.live, lane.charged_cpu_ns), (1, 0));
                            let permit = state.slots[0].permit.unwrap();
                            assert!(permit.pause_requested && permit.policy_grant.is_some());
                            assert_eq!(state.slots[1].execution, Execution::Runnable);
                            assert!(state.slots[1].permit.is_none());
                            assert!(state.slots[2].permit.is_none());
                            // Source must wait behind the destination after
                            // handing off its current grant.
                            state.policy_workers = Some([Worker::Destination as usize].into_iter().collect());
                            31
                        };
                        drive_pinned_on(
                            Arc::clone(&destination_queue), Worker::Destination,
                            [None, Some(Computation::Fiber(Box::pin(fiber))),
                             Some(Computation::Stackless(Box::pin(ordinary)))],
                            [None, None, None], |_| {},
                        )
                    });

                    assert_ne!(source.thread().id(), destination.thread().id());
                    assert_eq!(source.join().unwrap(), [Some(17), None, None]);
                    assert_eq!(destination.join().unwrap(), [None, Some(23), Some(31)]);
                });

                let state = queue.state.lock().unwrap();
                let lane = state.heavy_lane.as_ref().unwrap();
                assert_eq!(state.outstanding, 0);
                assert_eq!((lane.live, lane.charged_cpu_ns), (0, 20));
                assert!(state.slots.iter().all(|slot| slot.permit.is_none()));
                assert!(!lane.clock_failed);
            }
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn uniform_rotates_long_pinned_work_behind_a_short_job_and_ordinary_peer() {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU64;

            thread_local! {
                static CPU_NS: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                Some(CPU_NS.get())
            }

            const LONG: usize = 0;
            const SHORT: usize = 1;
            const ORDINARY: usize = 2;
            CPU_NS.set(0);
            let quantum = NonZeroU64::new(10).unwrap();
            let mut state = State::new(0);
            state.heavy_lane = Some(HeavyLane {
                limit: std::num::NonZeroUsize::MIN,
                max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                quantum_cpu_ns: Some(quantum),
                live: 0,
                charged_cpu_ns: 0,
                clock_failed: false,
                drain_on_clock_failure: false,
                policy: Some(checked_pinned_policy(Policy::Uniform(quantum))),
            });
            state.admit_task(true);
            state.admit_task(true);
            state.admit();
            let queue = Queue::with_cpu_clock(state, Some(clock));
            let _execution = ExecutionGuard::enter().unwrap();
            let owner = std::thread::current().id();
            let trace = RefCell::new(Vec::new());
            let long = Fiber::new(|| {
                trace.borrow_mut().push("long start");
                let saved = std::hint::black_box(37);
                let address = std::ptr::addr_of!(saved);
                fiber_local_with_i64(|value| *value = 91).unwrap();
                CPU_NS.set(12);
                assert!(unsafe { checked_cpu_checkpoint() });

                trace.borrow_mut().push("long resume");
                {
                    let state = queue.state.lock().unwrap();
                    let lane = state.heavy_lane.as_ref().unwrap();
                    assert_eq!((lane.live, lane.charged_cpu_ns), (1, 17));
                    let permit = state.slots[LONG].permit.unwrap();
                    assert_eq!(permit.cpu_start, Some(117));
                    assert!(!permit.pause_requested);
                    assert_eq!(state.slots[LONG].generation, 2);
                    assert!(state.slots[SHORT].permit.is_none());
                }
                assert_eq!(std::thread::current().id(), owner);
                assert_eq!(std::ptr::addr_of!(saved), address);
                assert_eq!(std::hint::black_box(saved), 37);
                assert_eq!(fiber_local_with_i64(|value| *value), Ok(91));
                CPU_NS.set(120);
                Some(saved)
            }).unwrap();
            let short = Fiber::new(|| {
                trace.borrow_mut().push("short");
                let state = queue.state.lock().unwrap();
                let lane = state.heavy_lane.as_ref().unwrap();
                assert_eq!((lane.live, lane.charged_cpu_ns), (1, 12));
                assert_eq!(state.slots[LONG].execution, Execution::Runnable);
                assert!(state.slots[LONG].permit.is_none());
                assert!(state.slots[SHORT].permit.is_some());
                assert_eq!(fiber_local_with_i64(|value| *value), Ok(0));
                CPU_NS.set(17);
                Some(23)
            }).unwrap();
            let ordinary = async {
                trace.borrow_mut().push("ordinary");
                let state = queue.state.lock().unwrap();
                let lane = state.heavy_lane.as_ref().unwrap();
                assert_eq!((lane.live, lane.charged_cpu_ns), (0, 17));
                assert!(state.slots[ORDINARY].permit.is_none());
                CPU_NS.set(117);
                31
            };
            let outcomes = drive_pinned_on(
                Arc::clone(&queue), Worker::Source,
                [Some(Computation::Fiber(Box::pin(long))), Some(Computation::Fiber(Box::pin(short))),
                 Some(Computation::Stackless(Box::pin(ordinary)))],
                [None, None, None],
                |interval| {
                    if interval.task == LONG && interval.generation == 1 {
                        // The saved fiber has returned to the dispatcher. Its
                        // grant remains live until the handoff is committed.
                        let state = queue.state.lock().unwrap();
                        let lane = state.heavy_lane.as_ref().unwrap();
                        assert_eq!((lane.live, lane.charged_cpu_ns), (1, 0));
                        assert!(state.slots[LONG].permit.unwrap().pause_requested);
                        assert_eq!(state.slots[SHORT].execution, Execution::Runnable);
                        assert!(state.slots[SHORT].permit.is_none());
                    }
                },
            );
            assert_eq!(outcomes, [Some(37), Some(23), Some(31)]);
            assert_eq!(trace.into_inner(), ["long start", "short", "ordinary", "long resume"]);
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(state.outstanding, 0);
            assert_eq!((lane.live, lane.charged_cpu_ns), (0, 20));
            assert!(!lane.clock_failed);
            assert!(state.slots.iter().all(|slot| {
                slot.worker == Worker::Source && slot.execution == Execution::Terminal && slot.permit.is_none()
            }));
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn two_live_pinned_grants_preserve_reserved_foreground_progress() {
            use crate::heavy_policy::Policy;
            use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};

            const FIRST: usize = 0;
            const SECOND: usize = 1;
            const QUEUED: usize = 2;
            const FOREGROUND: usize = 3;
            const TIMEOUT: Duration = Duration::from_secs(5);
            thread_local! {
                static CPU_NS: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                Some(CPU_NS.get())
            }
            struct Cleanup<'a>(&'a Cell<u32>);
            impl Drop for Cleanup<'_> {
                fn drop(&mut self) {
                    self.0.set(self.0.get() + 1);
                }
            }

            let quantum = NonZeroU64::new(10).unwrap();
            for policy in [Policy::Uniform(quantum), Policy::FairShare(quantum)] {
                let weights = if matches!(policy, Policy::FairShare(_)) {
                    BTreeMap::from([(0, NonZeroU32::MIN)])
                } else {
                    BTreeMap::new()
                };
                let mut state = State::new(0);
                state.policy_workers = Some(BTreeSet::from([Worker::Source as usize, Worker::Destination as usize]));
                state.heavy_lane = Some(HeavyLane {
                    limit: NonZeroUsize::new(2).unwrap(),
                    max_outstanding: std::num::NonZeroU32::new(3).unwrap(),
                    quantum_cpu_ns: Some(quantum),
                    live: 0,
                    charged_cpu_ns: 0,
                    clock_failed: false,
                    drain_on_clock_failure: false,
                    policy: Some(HeavyPolicy::new(policy, NonZeroU32::new(2).unwrap(), weights).unwrap()),
                });
                state.admit_task(true);
                state.admit_task(true);
                state.admit_task(true);
                state.admit();
                state.slots[SECOND].worker = Worker::Destination;
                state.slots[FOREGROUND].worker = Worker::Foreground;

                // An accidental heavy placement on the reserved worker
                // remains ineligible even before the permit cap is reached.
                state.slots[QUEUED].worker = Worker::Foreground;
                state.slots[FOREGROUND].worker = Worker::Source;
                assert!(state.dispatch_on(Worker::Foreground).is_none());
                state.slots[QUEUED].worker = Worker::Source;
                state.slots[FOREGROUND].worker = Worker::Foreground;

                let queue = Queue::with_cpu_clock(state, Some(clock));
                let cancel_target = TaskCompletion { queue: Arc::clone(&queue), task: FIRST };
                let (pause_requested, wait_pause) = mpsc::channel();
                let (second_running, wait_second) = mpsc::channel();
                let (allow_save, wait_save) = mpsc::channel();
                let (finish_second, wait_finish_second) = mpsc::channel();

                std::thread::scope(|scope| {
                    let source_queue = Arc::clone(&queue);
                    let source_target = cancel_target.clone();
                    let source = scope.spawn(move || {
                        let _abort = AbortMovableDispatch(&source_queue);
                        let _execution = ExecutionGuard::enter().unwrap();
                        let owner = std::thread::current().id();
                        let drops = Cell::new(0);
                        let first = Fiber::new(|| {
                            let _cleanup = Cleanup(&drops);
                            CPU_NS.set(11);
                            let switch = prepare_cpu_checkpoint().expect("due checked pause");
                            pause_requested.send(()).unwrap();
                            wait_save.recv_timeout(TIMEOUT).unwrap();
                            unsafe { park(switch) };
                            assert_eq!(std::thread::current().id(), owner);
                            assert_eq!(source_target.matches_current_task(), Some(true));
                            assert!(task_fiber_cancel_current());
                            CPU_NS.set(18);
                            finish_second.send(()).unwrap();
                            None
                        }).unwrap();
                        let short = Fiber::new(|| {
                            let state = source_queue.state.lock().unwrap();
                            let lane = state.heavy_lane.as_ref().unwrap();
                            assert_eq!((lane.live, lane.charged_cpu_ns), (2, 11));
                            assert!(state.slots[FIRST].permit.is_none());
                            assert!(state.slots[SECOND].permit.is_some());
                            assert!(state.slots[QUEUED].permit.is_some());
                            CPU_NS.set(15);
                            Some(29)
                        }).unwrap();
                        let mut saved = 0;
                        let mut terminal = 0;
                        let outcomes = drive_pinned_on(
                            Arc::clone(&source_queue), Worker::Source,
                            [Some(Computation::Fiber(Box::pin(first))), None,
                             Some(Computation::Fiber(Box::pin(short))), None],
                            [Some(source_target.clone()), None, None, None],
                            |interval| {
                                let state = source_queue.state.lock().unwrap();
                                if interval.task == FIRST && interval.generation == 1 {
                                    saved += 1;
                                    assert_eq!(state.heavy_lane.as_ref().unwrap().live, 2);
                                    assert!(state.slots[FIRST].permit.unwrap().pause_requested);
                                    assert!(state.slots[QUEUED].permit.is_none());
                                } else {
                                    terminal += 1;
                                    assert_eq!(state.slots[interval.task].execution, Execution::Cleaning);
                                    assert!(state.slots[interval.task].permit.is_some());
                                }
                            },
                        );
                        assert_eq!((saved, terminal, drops.get()), (1, 2, 1));
                        outcomes
                    });

                    let destination_queue = Arc::clone(&queue);
                    let destination = scope.spawn(move || {
                        let _abort = AbortMovableDispatch(&destination_queue);
                        let _execution = ExecutionGuard::enter().unwrap();
                        let owner = std::thread::current().id();
                        let second = Fiber::new(|| {
                            second_running.send(()).unwrap();
                            wait_finish_second.recv_timeout(TIMEOUT).unwrap();
                            assert_eq!(std::thread::current().id(), owner);
                            CPU_NS.set(7);
                            Some(23)
                        }).unwrap();
                        let mut terminal = 0;
                        let outcomes = drive_pinned_on(
                            Arc::clone(&destination_queue), Worker::Destination,
                            [None, Some(Computation::Fiber(Box::pin(second))), None, None],
                            [None, None, None, None],
                            |interval| {
                                terminal += 1;
                                let state = destination_queue.state.lock().unwrap();
                                assert_eq!(state.slots[interval.task].execution, Execution::Cleaning);
                                assert!(state.slots[interval.task].permit.is_some());
                            },
                        );
                        assert_eq!(terminal, 1);
                        outcomes
                    });

                    let foreground_queue = Arc::clone(&queue);
                    let foreground = scope.spawn(move || {
                        let _abort = AbortMovableDispatch(&foreground_queue);
                        let _execution = ExecutionGuard::enter().unwrap();
                        wait_pause.recv_timeout(TIMEOUT).unwrap();
                        wait_second.recv_timeout(TIMEOUT).unwrap();
                        let ordinary = async {
                            assert!(request_admitted_task_cancel(&cancel_target));
                            assert!(!request_admitted_task_cancel(&cancel_target));
                            {
                                let mut state = foreground_queue.state.lock().unwrap();
                                let lane = state.heavy_lane.as_ref().unwrap();
                                assert_eq!((lane.live, lane.charged_cpu_ns), (2, 0));
                                let first = state.slots[FIRST].permit.unwrap();
                                let second = state.slots[SECOND].permit.unwrap();
                                assert!(first.pause_requested && first.policy_grant.is_some());
                                assert!(second.policy_grant.is_some());
                                assert_ne!(first.policy_grant, second.policy_grant);
                                assert!(state.slots[FOREGROUND].permit.is_none());
                                assert_eq!(state.slots[QUEUED].execution, Execution::Runnable);
                                assert!(state.dispatch_on(Worker::Source).is_none());
                            }
                            allow_save.send(()).unwrap();
                            31
                        };
                        drive_pinned_on(
                            Arc::clone(&foreground_queue), Worker::Foreground,
                            [None, None, None, Some(Computation::Stackless(Box::pin(ordinary)))],
                            [None, None, None, None], |_| {},
                        )
                    });
                    assert_ne!(source.thread().id(), destination.thread().id());
                    assert_ne!(foreground.thread().id(), source.thread().id());
                    assert_ne!(foreground.thread().id(), destination.thread().id());
                    assert_eq!(source.join().unwrap(), [None, None, Some(29), None]);
                    assert_eq!(destination.join().unwrap(), [None, Some(23), None, None]);
                    assert_eq!(foreground.join().unwrap(), [None, None, None, Some(31)]);
                });

                let state = queue.state.lock().unwrap();
                let lane = state.heavy_lane.as_ref().unwrap();
                assert_eq!((state.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, 25));
                assert!(!lane.clock_failed);
                assert_eq!(state.slots[FIRST].generation, 2);
                assert!(state.slots.iter().all(|slot| {
                    slot.permit.is_none() && slot.execution == Execution::Terminal
                }));
            }
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn clock_failure_drains_parked_pinned_fiber_while_peer_holds_its_grant() {
            use crate::heavy_policy::Policy;
            use std::num::{NonZeroU32, NonZeroU64};
            use std::sync::atomic::Ordering;

            const HEALTHY: usize = 0;
            const FAULTED: usize = 1;
            const FOREGROUND: usize = 2;
            const TIMEOUT: Duration = Duration::from_secs(5);
            thread_local! {
                static CPU_NS: Cell<Option<u64>> = const { Cell::new(Some(0)) };
            }
            fn clock() -> Option<u64> {
                CPU_NS.get()
            }
            struct Cleanup<'a>(&'a Cell<usize>);
            impl Drop for Cleanup<'_> {
                fn drop(&mut self) {
                    self.0.set(self.0.get() + 1);
                }
            }

            let quantum = NonZeroU64::new(10).unwrap();
            let mut state = State::new(0);
            let mut lane = checked_pinned_lane(Some(quantum), std::num::NonZeroU32::new(2).unwrap());
            lane.limit = 2.try_into().unwrap();
            lane.policy = Some(HeavyPolicy::new(
                Policy::FairShare(quantum),
                NonZeroU32::new(2).unwrap(),
                [(0, NonZeroU32::MIN), (1, NonZeroU32::MIN)].into_iter().collect(),
            ).unwrap());
            state.heavy_lane = Some(lane);
            state.admit_task(true);
            state.admit_task(true);
            state.admit();
            state.slots[FAULTED].worker = Worker::Destination;
            state.slots[FAULTED].policy_group = 1;
            state.slots[FOREGROUND].worker = Worker::Foreground;
            let queue = Queue::with_cpu_clock(state, Some(clock));
            let target = TaskCompletion { queue: Arc::clone(&queue), task: FAULTED };
            let (healthy_running, wait_healthy) = mpsc::channel();
            let (finish_healthy, wait_finish) = mpsc::channel();

            let drained = std::thread::scope(|scope| {
                let source_queue = Arc::clone(&queue);
                let source = scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&source_queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    CPU_NS.set(Some(100));
                    let fiber = Fiber::new(|| {
                        healthy_running.send(()).unwrap();
                        wait_finish.recv_timeout(TIMEOUT).unwrap();
                        CPU_NS.set(Some(107));
                        Some(23)
                    }).unwrap();
                    drive_pinned_on(
                        Arc::clone(&source_queue), Worker::Source,
                        [Some(Computation::Fiber(Box::pin(fiber))), None, None],
                        [None, None, None], |_| {},
                    )
                });

                let destination_queue = Arc::clone(&queue);
                let fault_target = target.clone();
                let destination = scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&destination_queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    wait_healthy.recv_timeout(TIMEOUT).unwrap();
                    let owner = std::thread::current().id();
                    let drops = Cell::new(0);
                    let fiber = Fiber::new(|| {
                        let _cleanup = Cleanup(&drops);
                        CPU_NS.set(None);
                        assert!(task_fiber_wait_cancel());
                        assert_eq!(std::thread::current().id(), owner);
                        None
                    }).unwrap();
                    let result = drive_pinned_on(
                        Arc::clone(&destination_queue), Worker::Destination,
                        [None, Some(Computation::Fiber(Box::pin(fiber))), None],
                        [None, Some(fault_target), None],
                        |interval| {
                            let state = destination_queue.state.lock().unwrap();
                            let lane = state.heavy_lane.as_ref().unwrap();
                            assert_eq!((lane.live, lane.charged_cpu_ns), (2, 0));
                            assert!(state.slots[interval.task].permit.is_some());
                            assert!(state.slots[HEALTHY].permit.unwrap().policy_grant.is_some());
                        },
                    );
                    assert_eq!(drops.get(), 1);
                    result
                });

                wait_for_pinned_probe(|| {
                    queue.destination_waiting.load(Ordering::Acquire)
                        && queue.state.lock().unwrap().heavy_lane.as_ref().unwrap().clock_failed
                });
                let drained = task_completion_is_ready(&target);
                if !drained {
                    // Recover the old behavior so the failing assertion can
                    // report a stranded waiter without hanging the threads.
                    assert!(request_admitted_task_cancel(&target));
                }
                let _execution = ExecutionGuard::enter().unwrap();
                let foreground = async {
                    let state = queue.state.lock().unwrap();
                    let lane = state.heavy_lane.as_ref().unwrap();
                    assert!((1..=2).contains(&lane.live));
                    assert_eq!(lane.charged_cpu_ns, 0);
                    assert!(state.slots[HEALTHY].permit.unwrap().policy_grant.is_some());
                    assert!(state.slots[FOREGROUND].permit.is_none());
                    assert!(!state.slots[FOREGROUND].cancel_requested);
                    drop(state);
                    // In the negative control, wait until recovered cleanup
                    // before allowing the independently measured grant to end.
                    wait_for_pinned_probe(|| task_completion_is_ready(&target));
                    finish_healthy.send(()).unwrap();
                    31
                };
                assert_eq!(drive_pinned_on(
                    Arc::clone(&queue), Worker::Foreground,
                    [None, None, Some(Computation::Stackless(Box::pin(foreground)))],
                    [None, None, None], |_| {},
                ), [None, None, Some(31)]);
                assert_eq!(source.join().unwrap(), [Some(23), None, None]);
                assert_eq!(destination.join().unwrap(), [None, None, None]);
                drained
            });

            assert!(drained, "clock failure stranded a saved cancellation waiter");
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!((state.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, 7));
            assert_eq!(state.slots[FAULTED].generation, 2);
            assert!(state.slots.iter().all(|slot| slot.permit.is_none()));
            let policy = lane.policy.as_ref().unwrap();
            assert_eq!(policy.committed_service(0), Some(7));
            assert_eq!(policy.committed_service(1), Some(0));
        }

        #[cfg(all(test, llmlang_heavy_policy_probe, llmlang_heavy_clock_measure))]
        include!("native_heavy_clock_probe.rs");

        #[cfg(all(test, llmlang_heavy_policy_probe))]
        fn wait_for_pinned_probe(mut predicate: impl FnMut() -> bool) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !predicate() {
                assert!(Instant::now() < deadline, "timed out waiting for pinned dispatch");
                std::hint::spin_loop();
            }
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn cancelled_secondary_pinned_fiber_cleans_up_before_releasing_its_permit() {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU64;
            use std::sync::atomic::Ordering;

            const PEER: usize = 0;
            const CANCELLED: usize = 1;
            const ORDINARY: usize = 2;

            thread_local! {
                static CPU_NS: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                Some(CPU_NS.get())
            }

            struct Cleanup<F: FnOnce()>(Option<F>);
            impl<F: FnOnce()> Drop for Cleanup<F> {
                fn drop(&mut self) {
                    self.0.take().unwrap()();
                }
            }

            let quantum = NonZeroU64::new(10).unwrap();
            let source_only = BTreeSet::from([Worker::Source as usize]);
            let both = BTreeSet::from([Worker::Source as usize, Worker::Destination as usize]);
            let mut state = State::new(0);
            state.policy_workers = Some(source_only.clone());
            state.heavy_lane = Some(HeavyLane {
                limit: std::num::NonZeroUsize::MIN,
                max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                quantum_cpu_ns: Some(quantum),
                live: 0,
                charged_cpu_ns: 0,
                clock_failed: false,
                drain_on_clock_failure: false,
                policy: Some(checked_pinned_policy(Policy::Uniform(quantum))),
            });
            state.admit_task(true);
            state.admit_task(true);
            state.admit();
            state.slots[PEER].worker = Worker::Destination;
            state.slots[ORDINARY].worker = Worker::Destination;
            let queue = Queue::with_cpu_clock(state, Some(clock));
            let target = TaskCompletion { queue: Arc::clone(&queue), task: CANCELLED };
            let (requested, start_destination) = mpsc::channel();
            let ordinary_waker = Mutex::new(None::<Waker>);

            std::thread::scope(|scope| {
                let source_queue = Arc::clone(&queue);
                let source_target = target.clone();
                let source_waker = &ordinary_waker;
                let both = &both;
                let source = scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&source_queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    let owner = std::thread::current().id();
                    let cleanup_count = Cell::new(0);
                    let fiber = Fiber::new(|| {
                        let _cleanup = Cleanup(Some(|| {
                            assert_eq!(std::thread::current().id(), owner);
                            assert!(!task_completion_is_ready(&source_target));
                            assert_eq!(cleanup_count.replace(cleanup_count.get() + 1), 0);
                            // Let the ordinary peer check the grant while this
                            // frame is still dropping. The other heavy body is
                            // now eligible but must wait for terminal commit.
                            source_queue.state.lock().unwrap().policy_workers = Some(both.clone());
                            source_waker.lock().unwrap().take().unwrap().wake();
                            wait_for_pinned_probe(|| {
                                let state = source_queue.state.lock().unwrap();
                                state.slots[ORDINARY].execution == Execution::Terminal
                                    && source_queue.destination_waiting.load(Ordering::Acquire)
                            });
                            CPU_NS.set(15);
                        }));
                        assert!(!task_fiber_cancel_current());
                        CPU_NS.set(11);
                        let switch = prepare_cpu_checkpoint().expect("due checked pause");
                        source_queue.state.lock().unwrap().policy_workers = Some(both.clone());
                        requested.send(()).unwrap();
                        wait_for_pinned_probe(|| source_queue.destination_waiting.load(Ordering::Acquire));
                        unsafe { park(switch) };
                        assert!(task_fiber_cancel_current());
                        None
                    }).unwrap();
                    let outcomes = drive_pinned_on(
                        Arc::clone(&source_queue), Worker::Source,
                        [None, Some(Computation::Fiber(Box::pin(fiber))), None],
                        [None, Some(source_target.clone()), None],
                        |interval| {
                            if interval.generation == 2 {
                                let state = source_queue.state.lock().unwrap();
                                assert_eq!(state.slots[CANCELLED].execution, Execution::Cleaning);
                                assert!(state.slots[CANCELLED].permit.is_some());
                                assert!(state.slots[PEER].permit.is_none());
                            }
                        },
                    );
                    assert_eq!(cleanup_count.get(), 1);
                    outcomes
                });

                let destination_queue = Arc::clone(&queue);
                let destination_waker = &ordinary_waker;
                let destination = scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&destination_queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    start_destination.recv_timeout(Duration::from_secs(5)).unwrap();
                    CPU_NS.set(100);
                    let fiber = Fiber::new(|| {
                        let state = destination_queue.state.lock().unwrap();
                        let lane = state.heavy_lane.as_ref().unwrap();
                        assert_eq!((lane.live, lane.charged_cpu_ns), (1, 15));
                        assert_eq!(state.slots[CANCELLED].execution, Execution::Terminal);
                        assert!(state.slots[CANCELLED].permit.is_none());
                        assert!(state.slots[PEER].permit.unwrap().policy_grant.is_some());
                        CPU_NS.set(107);
                        Some(23)
                    }).unwrap();
                    let mut requested_cancel = false;
                    let ordinary = poll_fn(|cx| {
                        if !requested_cancel {
                            assert!(request_admitted_task_cancel(&target));
                            assert!(!request_admitted_task_cancel(&target));
                            let mut state = destination_queue.state.lock().unwrap();
                            assert!(state.slots[CANCELLED].permit.unwrap().pause_requested);
                            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
                            assert_eq!(state.slots[PEER].execution, Execution::Runnable);
                            state.policy_workers = Some(source_only.clone());
                            *destination_waker.lock().unwrap() = Some(cx.waker().clone());
                            requested_cancel = true;
                            Poll::Pending
                        } else {
                            let state = destination_queue.state.lock().unwrap();
                            let lane = state.heavy_lane.as_ref().unwrap();
                            assert_eq!((lane.live, lane.charged_cpu_ns), (1, 11));
                            assert_eq!(state.slots[CANCELLED].generation, 2);
                            assert!(state.slots[CANCELLED].permit.unwrap().policy_grant.is_some());
                            assert_eq!(state.slots[PEER].execution, Execution::Runnable);
                            assert!(state.slots[PEER].permit.is_none());
                            Poll::Ready(31)
                        }
                    });
                    drive_pinned_on(
                        Arc::clone(&destination_queue), Worker::Destination,
                        [Some(Computation::Fiber(Box::pin(fiber))), None,
                         Some(Computation::Stackless(Box::pin(ordinary)))],
                        [None, None, None], |_| {},
                    )
                });

                assert_ne!(source.thread().id(), destination.thread().id());
                assert_eq!(source.join().unwrap(), [None, None, None]);
                assert_eq!(destination.join().unwrap(), [Some(23), None, Some(31)]);
            });
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(state.outstanding, 0);
            assert_eq!((lane.live, lane.charged_cpu_ns), (0, 22));
            assert!(state.slots.iter().all(|slot| slot.permit.is_none()));
            assert!(!lane.clock_failed);
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn pinned_shutdown_drains_live_queued_and_waiting_tasks() {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU64;
            use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
            use std::thread;

            const STARTED: usize = 0;
            const COLD: usize = 1;
            const WAITING: usize = 2;
            const TIMEOUT: Duration = Duration::from_secs(5);

            thread_local! {
                static CPU_NS: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                Some(CPU_NS.get())
            }

            struct Cleanup<'a> {
                task: &'a TaskCompletion,
                drops: &'a AtomicUsize,
                owner: thread::ThreadId,
            }

            impl Drop for Cleanup<'_> {
                fn drop(&mut self) {
                    assert_eq!(thread::current().id(), self.owner);
                    assert_eq!(task_current_cancel_requested(), Some(true));
                    let state = self.task.queue.state.lock().unwrap();
                    let slot = &state.slots[self.task.task];
                    let charge = match self.task.task {
                        STARTED => {
                            assert_eq!(slot.generation, 2);
                            assert!(matches!(slot.execution, Execution::Running { .. }));
                            4
                        }
                        COLD => {
                            assert_eq!(slot.generation, 1);
                            assert_eq!(slot.execution, Execution::Cleaning);
                            5
                        }
                        WAITING => {
                            assert_eq!(slot.generation, 2);
                            assert_eq!(slot.execution, Execution::Cleaning);
                            0
                        }
                        _ => unreachable!(),
                    };
                    if slot.heavy {
                        assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
                        assert!(slot.permit.unwrap().policy_grant.is_some());
                    } else {
                        assert!(slot.permit.is_none());
                    }
                    CPU_NS.set(CPU_NS.get() + charge);
                    assert_eq!(self.drops.fetch_add(1, Ordering::Relaxed), 0);
                }
            }

            struct NotifyCompletion(usize, mpsc::Sender<usize>);
            impl Wake for NotifyCompletion {
                fn wake(self: Arc<Self>) {
                    self.1.send(self.0).unwrap();
                }
            }

            let quantum = NonZeroU64::new(10).unwrap();
            let mut state = State::new(0);
            state.admission_open = true;
            state.policy_workers = Some(BTreeSet::from([Worker::Source as usize, Worker::Destination as usize]));
            state.heavy_lane = Some(HeavyLane {
                limit: std::num::NonZeroUsize::MIN,
                max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                quantum_cpu_ns: Some(quantum),
                live: 0,
                charged_cpu_ns: 0,
                clock_failed: false,
                drain_on_clock_failure: false,
                policy: Some(checked_pinned_policy(Policy::Uniform(quantum))),
            });
            state.admit_task(true);
            state.admit_task(true);
            state.admit();
            state.slots[COLD].worker = Worker::Destination;
            state.slots[WAITING].worker = Worker::Destination;
            let queue = Queue::with_cpu_clock(state, Some(clock));
            let views: [_; 3] = std::array::from_fn(|task| TaskCompletion { queue: Arc::clone(&queue), task });
            let drops: [_; 3] = std::array::from_fn(|_| AtomicUsize::new(0));
            let allow_park = AtomicBool::new(false);
            let (pause, pause_requested) = mpsc::channel();
            let (finished, completion_events) = mpsc::channel();
            let wakers: [_; 3] = std::array::from_fn(|task| Waker::from(Arc::new(NotifyCompletion(task, finished.clone()))));
            let mut waits = views.each_ref().map(|view| Box::pin(task_completion_wait(view)));
            for (wait, waker) in waits.iter_mut().zip(&wakers) {
                assert!(wait.as_mut().poll(&mut Context::from_waker(waker)).is_pending());
            }

            thread::scope(|scope| {
                let start_queue = Arc::clone(&queue);
                let started = &views[STARTED];
                let started_drops = &drops[STARTED];
                let park_allowed = &allow_park;
                let source = scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&start_queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    let fiber = Fiber::new(|| {
                        let _cleanup = Cleanup { task: started, drops: started_drops, owner: thread::current().id() };
                        CPU_NS.set(11);
                        let switch = prepare_cpu_checkpoint().expect("due checked pause");
                        pause.send(()).unwrap();
                        wait_for_pinned_probe(|| park_allowed.load(Ordering::Acquire));
                        unsafe { park(switch) };
                        assert!(task_fiber_cancel_current());
                        None
                    }).unwrap();
                    drive_pinned_on(
                        Arc::clone(&start_queue), Worker::Source,
                        [Some(Computation::Fiber(Box::pin(fiber))), None, None],
                        [Some(started.clone()), None, None], |_| {},
                    )
                });

                let _abort = AbortMovableDispatch(&queue);
                pause_requested.recv_timeout(TIMEOUT).unwrap();
                let end_queue = Arc::clone(&queue);
                let target_views = &views;
                let target_drops = &drops;
                let destination = scope.spawn(move || {
                    let _abort = AbortMovableDispatch(&end_queue);
                    let _execution = ExecutionGuard::enter().unwrap();
                    CPU_NS.set(100);
                    let owner = thread::current().id();
                    // The cold entry owns this capture before its body ever runs.
                    let capture = Cleanup { task: &target_views[COLD], drops: &target_drops[COLD], owner };
                    let cold = Fiber::new(move || {
                        drop(capture);
                        panic!("shutdown must not enter the cold heavy body");
                    }).unwrap();
                    let waiter = async {
                        let _cleanup = Cleanup { task: &target_views[WAITING], drops: &target_drops[WAITING], owner };
                        task_completion_wait(&target_views[STARTED]).await;
                        panic!("shutdown must retire the waiting future");
                    };
                    drive_pinned_on(
                        Arc::clone(&end_queue), Worker::Destination,
                        [None, Some(Computation::Fiber(Box::pin(cold))), Some(Computation::Stackless(Box::pin(waiter)))],
                        [None, None, None], |_| {},
                    )
                });

                wait_for_pinned_probe(|| {
                    let state = queue.state.lock().unwrap();
                    state.slots[WAITING].execution == Execution::Waiting
                        && queue.destination_waiting.load(Ordering::Acquire)
                });
                assert!(queue.cancel_admitted_tasks());
                assert!(!queue.cancel_admitted_tasks());
                // Shutdown must wake the idle dispatcher to retire the waiter,
                // even before the live heavy continuation acknowledges its pause.
                assert_eq!(completion_events.recv_timeout(TIMEOUT).unwrap(), WAITING);
                {
                    let state = queue.state.lock().unwrap();
                    assert!(!state.admission_open);
                    assert_eq!(state.outstanding, 2);
                    assert!(state.slots.iter().all(|slot| slot.cancel_requested));
                    assert!(state.slots[STARTED].permit.unwrap().pause_requested);
                    assert_eq!(state.slots[STARTED].completion_waiters.len(), 1);
                    assert_eq!(state.slots[COLD].execution, Execution::Runnable);
                    assert!(state.slots[COLD].permit.is_none());
                    assert_eq!(state.heavy_lane.as_ref().unwrap().charged_cpu_ns, 0);
                }
                allow_park.store(true, Ordering::Release);

                let mut remaining = [(); 2].map(|_| completion_events.recv_timeout(TIMEOUT).unwrap());
                remaining.sort_unstable();
                assert_eq!(remaining, [STARTED, COLD]);
                assert_ne!(source.thread().id(), destination.thread().id());
                assert_eq!(source.join().unwrap(), [None; 3]);
                assert_eq!(destination.join().unwrap(), [None; 3]);
            });

            for (wait, waker) in waits.iter_mut().zip(&wakers) {
                assert!(wait.as_mut().poll(&mut Context::from_waker(waker)).is_ready());
            }
            assert!(completion_events.try_recv().is_err());
            assert_eq!(drops.map(AtomicUsize::into_inner), [1; 3]);
            let state = queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(state.outstanding, 0);
            assert!(state.runnable.is_empty());
            assert_eq!((lane.live, lane.charged_cpu_ns), (0, 20));
            assert!(!lane.clock_failed);
            assert!(state.slots.iter().all(|slot| {
                slot.execution == Execution::Terminal && slot.permit.is_none() && slot.completion_waiters.is_empty()
            }));
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn pinned_runner_uses_opt_in_budget_and_preserves_default_handoff() {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU64;

            thread_local! {
                static NOW: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> { Some(NOW.get()) }

            let default_quantum = NonZeroU64::new(200_000).unwrap();
            let alternate_quantum = NonZeroU64::new(100_000).unwrap();
            let start = 31;
            let peer_cpu_ns = 1_000_000;
            for (policy, quantum, rotates) in [
                (None, default_quantum, true),
                (None, alternate_quantum, true),
                (Some(Policy::Uniform(alternate_quantum)), alternate_quantum, true),
                (Some(Policy::FairShare(default_quantum)), default_quantum, true),
                (Some(Policy::Fifo), default_quantum, false),
            ] {
                NOW.set(start);
                let first = task_cancel_new();
                let peer = task_cancel_new();
                let peer_ran = Cell::new(false);
                let budget = quantum.get();
                let outcome = unsafe {
                    run_checked_pair_with_clock(Some(quantum), || Some(clock), |lane| {
                        lane.policy = policy.map(checked_pinned_policy);
                    }, &first, || {
                        {
                            let context = ACTIVE_TASK.get().unwrap().as_ref();
                            // The ordinary peer must wait even under FIFO,
                            // which has no checkpoint-driven rotation.
                            assert!(context.queue.state.lock().unwrap().dispatch().is_none());
                        }
                        NOW.set(start + budget - 1);
                        assert!(!checked_cpu_checkpoint());
                        assert!(!peer_ran.get());

                        NOW.set(start + budget);
                        assert_eq!(checked_cpu_checkpoint(), rotates);
                        assert_eq!(peer_ran.get(), rotates);
                        if rotates {
                            // The ordinary peer ran on this same clock while the
                            // heavy interval was parked. A fresh interval starts
                            // when the heavy continuation regains the worker.
                            let resumed = start + budget + peer_cpu_ns;
                            assert_eq!(NOW.get(), resumed);
                            NOW.set(resumed + budget - 1);
                            assert!(!checked_cpu_checkpoint());
                        } else {
                            // FIFO suppresses rotation even with a lane budget.
                            NOW.set(start + budget + 1);
                            assert!(!checked_cpu_checkpoint());
                            assert!(!peer_ran.get());
                        }
                        Some(17)
                    }, &peer, async {
                        peer_ran.set(true);
                        NOW.set(NOW.get() + peer_cpu_ns);
                        if task_completion_is_ready(&task_completion(&first).unwrap()) { 23 } else { 29 }
                    })
                };
                assert_eq!(outcome, Some(TaskPairOutcomeI64 {
                    first: Some(17), second: Some(if rotates { 29 } else { 23 }),
                }));
                let completion = task_completion(&first).unwrap();
                let state = completion.queue.state.lock().unwrap();
                let lane = state.heavy_lane.as_ref().unwrap();
                let charged = if rotates { 2 * budget - 1 } else { budget + 1 };
                assert_eq!(lane.charged_cpu_ns, u128::from(charged));
                assert_eq!(lane.live, 0);
                if matches!(policy, Some(Policy::FairShare(_))) {
                    assert_eq!(lane.policy.as_ref().unwrap().committed_service(0), Some(charged.into()));
                }
            }
        }

        #[cfg(test)]
        #[test]
        fn native_cpu_checkpoint_runs_peer_and_resumes_pinned_stack() {
            use std::hint::black_box;

            let owner = std::thread::current().id();
            let peer_ran = Cell::new(false);
            let first = task_cancel_new();
            let peer = task_cancel_new();
            let result = unsafe {
                run_checked_pinned_pair_i64(200_000.try_into().unwrap(), &first, || {
                    let mut stack_value = 17_u64;
                    let stack_address = std::ptr::addr_of!(stack_value);
                    fiber_local_with_i64(|value| *value = 91).unwrap();
                    let slot = current_errno().unwrap();
                    // At this loop checkpoint only owned scalars and stable
                    // addresses are live. It bounds work even if the clock fails.
                    for iteration in 0..2_000_000 {
                        stack_value = black_box(stack_value).wrapping_add(1);
                        if iteration % 64 == 63 && checked_cpu_checkpoint() {
                            assert!(peer_ran.get());
                            assert_eq!(std::thread::current().id(), owner);
                            assert_eq!(std::ptr::addr_of!(stack_value), stack_address);
                            assert_eq!(stack_value, 18 + iteration);
                            assert_eq!(current_errno(), Some(slot));
                            assert_eq!(fiber_local_with_i64(|value| *value), Ok(91));
                            return Some(23);
                        }
                    }
                    None
                }, &peer, async {
                    assert_eq!(std::thread::current().id(), owner);
                    assert_eq!(fiber_local_with_i64(|value| *value), Ok(0));
                    peer_ran.set(true);
                    29
                })
            };
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(23), second: Some(29) }));
            let completion = task_completion(&first).unwrap();
            let state = completion.queue.state.lock().unwrap();
            assert!(state.heavy_lane.as_ref().unwrap().charged_cpu_ns >= 200_000);
            assert_eq!(state.slots[completion.task].generation, 2);
        }

        #[cfg(test)]
        #[test]
        fn checked_checkpoint_defers_in_forbidden_contexts_and_charges_cancel_cleanup() {
            thread_local! {
                static NOW: Cell<u64> = const { Cell::new(10) };
                static READS: Cell<usize> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                READS.set(READS.get() + 1);
                Some(NOW.get())
            }
            struct Cleanup<'a>(&'a Cell<usize>);
            impl Drop for Cleanup<'_> {
                fn drop(&mut self) {
                    assert!(current_errno().is_some());
                    NOW.set(NOW.get() + 3);
                    self.0.set(self.0.get() + 1);
                }
            }

            let first = task_cancel_new();
            let peer = task_cancel_new();
            let drops = Cell::new(0);
            assert!(!unsafe { checked_cpu_checkpoint() });
            let result = unsafe {
                run_checked_pair_with_clock(Some(10.try_into().unwrap()), || Some(clock), |_| {}, &first, || {
                    let _cleanup = Cleanup(&drops);
                    NOW.set(20);
                    let reads = READS.get();
                    {
                        let context = ACTIVE_TASK.get().unwrap().as_ref();
                        let active = context.heavy_dispatch.get().unwrap();
                        context.heavy_dispatch.set(Some(Interval { task: active.task + 1, ..active }));
                        assert!(!checked_cpu_checkpoint());
                        context.heavy_dispatch.set(Some(active));
                    }
                    {
                        let _foreign = enter_foreign();
                        assert!(!checked_cpu_checkpoint());
                    }
                    assert_eq!(fiber_local_with_i64(|_| checked_cpu_checkpoint()), Ok(false));
                    assert_eq!(READS.get(), reads);
                    assert!(checked_cpu_checkpoint());
                    assert!(task_fiber_cancel_current());
                    NOW.set(1003);
                    None
                }, &peer, async {
                    assert_eq!(drops.get(), 0);
                    assert!(!checked_cpu_checkpoint());
                    NOW.set(1000);
                    assert!(task_cancel(&first));
                    31
                })
            };
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(31) }));
            assert_eq!(drops.get(), 1);
            assert_eq!(READS.get(), 6);
            let completion = task_completion(&first).unwrap();
            let state = completion.queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(lane.charged_cpu_ns, 16);
            assert_eq!(lane.live, 0);
            assert_eq!(state.slots[completion.task].execution, Execution::Terminal);
        }

        #[cfg(test)]
        #[test]
        fn failed_first_dispatch_sample_skips_the_cold_heavy_body() {
            thread_local! {
                static READS: Cell<usize> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                let index = READS.get();
                READS.set(index + 1);
                // The launcher probe is valid. The dispatch start is not.
                (index == 0).then_some(7)
            }
            struct Cleanup<'a>(&'a Cell<usize>);
            impl Drop for Cleanup<'_> {
                fn drop(&mut self) {
                    self.0.set(self.0.get() + 1);
                }
            }

            let first = task_cancel_new();
            let peer = task_cancel_new();
            let body_ran = Cell::new(false);
            let drops = Cell::new(0);
            let cleanup = Cleanup(&drops);
            let entered = &body_ran;
            let result = unsafe {
                run_checked_pair_with_clock(Some(10.try_into().unwrap()), || Some(clock), |_| {}, &first, move || {
                    let _cleanup = cleanup;
                    entered.set(true);
                    Some(3)
                }, &peer, async {
                    let completion = task_completion(&first).unwrap();
                    assert!(task_completion_is_ready(&completion));
                    assert_eq!(drops.get(), 1);
                    5
                })
            };
            assert!(result.is_none());
            assert!(!body_ran.get());
            assert_eq!(drops.get(), 1);
            assert_eq!(READS.get(), 2);
            assert!(task_completion_is_ready(&task_completion(&peer).unwrap()));
            assert!(!task_cancel(&first));
            let completion = task_completion(&first).unwrap();
            let state = completion.queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert!(lane.clock_failed);
            assert_eq!((state.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, 0));
            assert_eq!(state.slots[completion.task].generation, 1);
            assert!(state.slots[completion.task].permit.is_none());
        }

        #[cfg(all(test, llmlang_pinned_heavy_policy))]
        #[test]
        fn backward_saved_sample_drains_cancelled_fiber_without_reviving_grant() {
            use crate::heavy_policy::{Policy, PolicyError};
            thread_local! {
                static READS: Cell<usize> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                let index = READS.get();
                READS.set(index + 1);
                // Admission, start, due checkpoint, backward handoff
                // sample, and the attempted sample for the drain epoch.
                [Some(0), Some(10), Some(20), Some(19), Some(40)].get(index).copied().flatten()
            }
            struct Cleanup<'a>(&'a TaskCancel, &'a Cell<usize>);
            impl Drop for Cleanup<'_> {
                fn drop(&mut self) {
                    let completion = task_completion(self.0).unwrap();
                    assert_eq!(completion.matches_current_task(), Some(true));
                    assert!(!task_completion_is_ready(&completion));
                    let state = completion.queue.state.lock().unwrap();
                    let lane = state.heavy_lane.as_ref().unwrap();
                    let slot = &state.slots[completion.task];
                    assert!(lane.clock_failed);
                    assert_eq!((lane.live, lane.charged_cpu_ns), (1, 0));
                    assert_eq!(slot.generation, 2);
                    assert!(slot.permit.is_some());
                    self.1.set(self.1.get() + 1);
                }
            }

            let first = task_cancel_new();
            let peer = task_cancel_new();
            let owner = std::thread::current().id();
            let drops = Cell::new(0);
            let old_epoch = Cell::new(None);
            let old_grant = Cell::new(None);
            let quantum = 10.try_into().unwrap();
            let result = unsafe {
                run_checked_pair_with_clock(Some(quantum), || Some(clock), |lane| {
                    lane.policy = Some(checked_pinned_policy(Policy::FairShare(quantum)));
                }, &first, || {
                    let _cleanup = Cleanup(&first, &drops);
                    let target = task_completion(&first).unwrap();
                    {
                        let state = target.queue.state.lock().unwrap();
                        let slot = &state.slots[target.task];
                        old_epoch.set(Some(slot.interval(target.task)));
                        old_grant.set(slot.permit.unwrap().policy_grant);
                    }
                    assert!(checked_cpu_checkpoint());
                    assert_eq!(std::thread::current().id(), owner);
                    assert!(task_fiber_cancel_current());
                    assert!(!checked_cpu_checkpoint());
                    {
                        let mut state = target.queue.state.lock().unwrap();
                        let stale = old_epoch.get().unwrap();
                        assert!(!state.wake(stale));
                        assert!(state.commit_dispatch(stale, DispatchEnd::Quantum, None, Some(120)).is_none());
                        let lane = state.heavy_lane.as_ref().unwrap();
                        assert_eq!((lane.live, lane.charged_cpu_ns), (1, 0));
                    }
                    None
                }, &peer, async {
                    let target = task_completion(&first).unwrap();
                    let state = target.queue.state.lock().unwrap();
                    let lane = state.heavy_lane.as_ref().unwrap();
                    let policy = lane.policy.as_ref().unwrap();
                    assert!(lane.clock_failed);
                    assert_eq!((lane.live, lane.charged_cpu_ns), (0, 0));
                    assert_eq!(state.slots[target.task].execution, Execution::Runnable);
                    assert_eq!(policy.quantum_expired(old_grant.get().unwrap(), 20), Err(PolicyError::UnknownGrant));
                    assert_eq!(policy.committed_service(0), Some(0));
                    drop(state);
                    assert!(task_cancel(&first));
                    assert!(!task_cancel(&first));
                    assert!(target.queue.cancel_admitted_tasks());
                    assert!(!target.queue.cancel_admitted_tasks());
                    5
                })
            };
            assert!(result.is_none());
            assert_eq!(drops.get(), 1);
            assert_eq!(READS.get(), 5);
            assert!(task_completion_is_ready(&task_completion(&peer).unwrap()));
            let target = task_completion(&first).unwrap();
            let state = target.queue.state.lock().unwrap();
            assert_eq!(state.slots[target.task].execution, Execution::Terminal);
            assert_eq!(state.slots[target.task].generation, 2);
            assert!(state.slots[target.task].permit.is_none());
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!((state.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, 0));
            assert_eq!(lane.policy.as_ref().unwrap().committed_service(0), Some(0));
        }

        #[cfg(all(test, llmlang_pinned_heavy_policy))]
        #[test]
        fn backward_cpu_sample_at_resume_drains_without_charging_the_new_grant() {
            use crate::heavy_policy::Policy;

            thread_local! {
                static READS: Cell<usize> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                let index = READS.get();
                READS.set(index + 1);
                // Admission, start, due checkpoint, valid handoff, then a
                // backward resume sample and a potential cleanup sample.
                [0, 10, 20, 21, 5, 45].get(index).copied()
            }
            struct Cleanup<'a>(&'a Cell<usize>);
            impl Drop for Cleanup<'_> {
                fn drop(&mut self) {
                    self.0.set(self.0.get() + 1);
                }
            }

            let first = task_cancel_new();
            let peer = task_cancel_new();
            let owner = std::thread::current().id();
            let resumed_on_owner = Cell::new(false);
            let observed_cancel = Cell::new(false);
            let drops = Cell::new(0);
            let quantum = 10.try_into().unwrap();
            let result = unsafe {
                run_checked_pair_with_clock(Some(quantum), || Some(clock), |lane| {
                    lane.policy = Some(checked_pinned_policy(Policy::FairShare(quantum)));
                }, &first, || {
                    let _cleanup = Cleanup(&drops);
                    assert!(checked_cpu_checkpoint());
                    resumed_on_owner.set(std::thread::current().id() == owner);
                    observed_cancel.set(task_fiber_cancel_current());
                    None
                }, &peer, async {
                    assert!(task_cancel(&first));
                    5
                })
            };

            assert_eq!(result, None);
            assert!(resumed_on_owner.get());
            assert!(observed_cancel.get());
            assert_eq!(drops.get(), 1);
            assert_eq!(READS.get(), 5);
            assert!(task_completion_is_ready(&task_completion(&peer).unwrap()));
            let target = task_completion(&first).unwrap();
            let state = target.queue.state.lock().unwrap();
            let slot = &state.slots[target.task];
            assert_eq!(slot.execution, Execution::Terminal);
            assert_eq!(slot.generation, 2);
            assert!(slot.permit.is_none());
            let lane = state.heavy_lane.as_ref().unwrap();
            assert!(lane.clock_failed);
            assert_eq!((state.outstanding, lane.live, lane.charged_cpu_ns), (0, 0, 11));
            assert_eq!(lane.policy.as_ref().unwrap().committed_service(0), Some(11));
        }

        #[cfg(test)]
        #[test]
        fn failed_cpu_sample_after_saved_handoff_drains_the_pinned_pair() {
            thread_local! {
                static READS: Cell<u64> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                let index = READS.get();
                READS.set(index + 1);
                (index != 3).then_some(index * 10)
            }

            let first = task_cancel_new();
            let peer = task_cancel_new();
            let peer_ran = Cell::new(false);
            let resumed = Cell::new(false);
            let result = unsafe {
                run_checked_pair_with_clock(Some(10.try_into().unwrap()), || Some(clock), |_| {}, &first, || {
                    assert!(checked_cpu_checkpoint());
                    assert!(peer_ran.get());
                    assert!(!checked_cpu_checkpoint());
                    resumed.set(true);
                    Some(3)
                }, &peer, async {
                    peer_ran.set(true);
                    5
                })
            };
            assert_eq!(result, None);
            assert!(resumed.get());
            let completion = task_completion(&first).unwrap();
            let state = completion.queue.state.lock().unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert!(lane.clock_failed);
            assert_eq!(lane.charged_cpu_ns, 0);
            assert_eq!(lane.live, 0);
            assert_eq!(state.outstanding, 0);
        }

        #[cfg(test)]
        #[test]
        fn pinned_fiber_completion_wait_observes_deadline_readiness_and_forced_yield() {
            use FiberCompletionWaitOutcome::{Ready, TimedOut};

            fn generation() -> u64 {
                let context = unsafe { ACTIVE_TASK.get().unwrap().as_ref() };
                context.queue.state.lock().unwrap().slots[context.task].generation
            }

            let fiber = task_cancel_new();
            let peer = task_cancel_new();
            let result = task_run_cancellable_fiber_pair_i64(
                &fiber,
                || {
                    let completion = task_completion(&peer).unwrap();
                    let first = generation();
                    assert_eq!(task_fiber_wait_completion_for(&completion, 0, true), TimedOut);
                    assert_eq!(generation(), first);
                    assert_eq!(task_fiber_wait_completion_for(&completion, 5000, false), Ready);
                    assert_eq!(generation(), first + 1);
                    assert_eq!(task_fiber_wait_completion_for(&completion, 0, true), Ready);
                    assert_eq!(generation(), first + 2);
                    assert_eq!(task_fiber_wait_completion_for(&completion, 0, false), Ready);
                    assert_eq!(generation(), first + 2);
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    Some(7)
                },
                &peer,
                async {
                    let completion = task_completion(&peer).unwrap();
                    let state = completion.queue.state.lock().unwrap();
                    assert_eq!(state.slots[completion.task].completion_waiters.len(), 1);
                    assert_eq!(state.timers.len(), 1);
                    11
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(7), second: Some(11) }));
        }

        #[cfg(test)]
        #[test]
        fn cancelling_pinned_completion_wait_keeps_the_target_result() {
            let fiber = task_cancel_new();
            let peer = task_cancel_new();
            let result = task_run_cancellable_fiber_pair_i64(
                &fiber,
                || {
                    let completion = task_completion(&peer).unwrap();
                    assert_eq!(task_fiber_wait_completion_for(&completion, 5000, false),
                        FiberCompletionWaitOutcome::Cancelled);
                    let state = completion.queue.state.lock().unwrap();
                    assert!(state.timers.is_empty());
                    assert!(state.slots[completion.task].completion_waiters.is_empty());
                    drop(state);
                    assert!(task_fiber_cancel_current());
                    None
                },
                &peer,
                async {
                    assert!(task_cancel(&fiber));
                    43
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(43) }));
        }
    }

    #[cfg(all(test, llmlang_stackful))]
    #[allow(unused_imports)]
    pub(crate) use pinned_fiber::run_checked_movable_handoff_test;

    #[cfg(llmlang_stackful)]
    #[allow(unused_imports)]
    pub(crate) use pinned_fiber::{checked_cpu_checkpoint, run_checked_pinned_pair_i64};

    #[cfg(all(llmlang_stackful, llmlang_pinned_heavy_policy))]
    pub(crate) use pinned_fiber::run_checked_pinned_pair_with_policy_i64;

    #[cfg(all(test, llmlang_stackful, llmlang_heavy_policy_probe))]
    #[allow(unused_imports)]
    pub(crate) use pinned_fiber::run_checked_two_pinned_with_clock;

    #[cfg(llmlang_stackful)]
    pub use pinned_fiber::{task_fiber_cancel_current, task_fiber_wait_cancel,
        task_fiber_wait_cancel_forced, task_fiber_wait_completion_for, task_fiber_yield,
        task_fiber_offload_with_errno_i64, task_fiber_sleep_for,
        task_fiber_switch_worker, task_fiber_return_worker, task_run_cancellable_fiber_pair_i64,
        task_request_movable_fiber_cancel, task_request_movable_fiber_cancel_after_return,
        task_run_cancellable_movable_fiber_i64,
        task_run_cancellable_movable_fiber_pair_i64, task_run_fiber_pair_i64, task_run_movable_fiber_i64,
        task_run_movable_fiber_with_peer_i64,
        MovableFiberCancel, MovableFiberCancelRequest};

    fn mark_voluntary_yield() {
        if let Some(context) = ACTIVE_TASK.get() {
            // The dispatch guard retains this task context until the poll returns.
            unsafe { context.as_ref() }.dispatch_end.set(DispatchEnd::Yield);
        }
    }

    pub async fn task_yield() {
        let mut first = true;
        poll_fn(|context| {
            if std::mem::take(&mut first) {
                mark_voluntary_yield();
                context.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
        .await;
    }

    // Private observer installed only by the hosted stream adapter. The
    // observer follows the saved frame across handoffs. It must not enter
    // the queue, call user code or retain the active context.
    pub(crate) enum Boundary { Enter, Suspend, Cleanup }
    type Observer = Box<dyn FnMut(usize, Boundary) + Send>;

    struct MovableTask<'a, T> {
        observer: Option<Observer>,
        computation: Pin<Box<dyn Future<Output = T> + Send + 'a>>,
        errno: Box<UnsafeCell<i32>>,
        locals: TaskLocals,
        deferred_exit: Poll<Option<T>>,
        receipt: Option<mpsc::SyncSender<Option<T>>>,
    }

    impl<'a, T> MovableTask<'a, T> {
        fn new(computation: impl Future<Output = T> + Send + 'a) -> Self {
            Self {
                observer: None,
                computation: Box::pin(computation),
                errno: Box::new(UnsafeCell::new(0)),
                locals: TaskLocals::default(),
                deferred_exit: Poll::Pending,
                receipt: None,
            }
        }
    }

    struct AbortMovableDispatch<'a>(&'a Queue);

    impl Drop for AbortMovableDispatch<'_> {
        fn drop(&mut self) {
            if std::thread::panicking() {
                self.0.state.lock().unwrap().dispatch_aborted = true;
                self.0.changed.notify_all();
            }
        }
    }

    // The probe owns the only destination store. A native frame reaches it
    // only after the source dispatcher has returned from the checked park.
    #[cfg(all(test, llmlang_stackful))]
    struct PrivateStackfulHandoff<'store, 'frame, T> {
        destination: &'store Arc<Queue>,
        store: &'store Mutex<Vec<Option<MovableTask<'frame, T>>>>,
    }

    #[cfg(all(test, llmlang_stackful))]
    impl<'frame, T> PrivateStackfulHandoff<'_, 'frame, T> {
        fn commit(
            &self, home: &Arc<Queue>, state: &mut State, interval: Interval,
            saved: MovableTask<'frame, T>,
        ) {
            assert!(!Arc::ptr_eq(home, self.destination));
            assert!(!state.timers.values().any(|&timer| timer == interval));
            let slot = state.running_slot(interval);
            assert!(!slot.heavy && !slot.cancel_requested && slot.blocking.is_none());
            assert!(slot.transferred_to.is_none());
            assert_eq!(slot.execution, Execution::Running { pending_wake: true });
            let generation = slot.generation.checked_add(1).expect("source epoch");

            let mut owner = self.destination.state.lock().unwrap();
            let mut store = self.store.lock().unwrap();
            assert!(owner.slots.is_empty() && store.is_empty());
            assert!(owner.admission_open && !owner.dispatch_aborted);
            store.push(Some(saved));
            owner.admit();
            owner.slots[0].worker = Worker::Destination;
            owner.admission_open = false;

            // The explicit park already made the destination runnable.
            // Consume its source self-wake and invalidate that interval.
            slot.execution = Execution::Running { pending_wake: false };
            state.finish_pending(interval, DispatchEnd::Wait, None, None);
            let slot = &mut state.slots[interval.task];
            slot.generation = generation;
            slot.transferred_to = Some(TaskCompletion {
                queue: Arc::clone(self.destination),
                task: 0,
            });
            drop(owner);
            home.changed.notify_all();
            self.destination.changed.notify_all();
        }
    }

    fn drive_movable<T: Copy>(
        queue: &Arc<Queue>,
        tasks: &Mutex<Vec<Option<MovableTask<'_, T>>>>,
        worker: Worker,
        blocking_pool: Option<Rc<OnceCell<BlockingPool>>>,
        cancellable_fiber: bool,
        complete: impl FnMut(usize, T),
    ) {
        drive_movable_with_handoff(queue, tasks, worker, blocking_pool, cancellable_fiber, complete,
            #[cfg(all(test, llmlang_stackful))]
            None,
        );
    }

    fn drive_movable_with_handoff<'frame, T: Copy>(
        queue: &Arc<Queue>,
        tasks: &Mutex<Vec<Option<MovableTask<'frame, T>>>>,
        worker: Worker,
        blocking_pool: Option<Rc<OnceCell<BlockingPool>>>,
        cancellable_fiber: bool,
        mut complete: impl FnMut(usize, T),
        #[cfg(all(test, llmlang_stackful))]
        handoff: Option<&PrivateStackfulHandoff<'_, 'frame, T>>,
    ) {
        let _abort_on_panic = AbortMovableDispatch(queue);
        let placement = match worker {
            Worker::Source => Placement::Source,
            Worker::Destination => Placement::Destination,
            #[cfg(all(test, llmlang_heavy_policy_probe))]
            Worker::Foreground => unreachable!("the pinned probe has no movable foreground worker"),
        };
        while let Some(interval) = queue.next_on(worker) {
            let MovableTask { mut computation, errno, locals, deferred_exit, receipt, mut observer } =
                tasks.lock().unwrap()[interval.task].take().expect("runnable task owns a frame");
            let context = TaskContext {
                dispatch_end: Cell::new(DispatchEnd::Wait),
                #[cfg(llmlang_stackful)]
                heavy_dispatch: Cell::new(None),
                errno: TaskErrno::Movable(errno),
                locals,
                placement: Cell::new(if interval.returned_to_source { Placement::ReturnedSource } else { placement }),
                blocking: blocking_pool.as_ref().map(|pool| BlockingContext {
                    queue: Arc::downgrade(queue),
                    task: interval.task,
                    pool: Rc::clone(pool),
                }),
                queue: Arc::clone(queue),
                task: interval.task,
                #[cfg(llmlang_stackful)]
                cancellation: (cancellable_fiber && (worker == Worker::Destination || interval.returned_to_source))
                    .then(|| TaskCompletion {
                    queue: Arc::clone(queue), task: interval.task,
                }),
            };
            let waker = Waker::from(Arc::new(Registration {
                queue: Arc::downgrade(queue),
                interval,
            }));
            let active = context.enter();
            if let Some(record) = &mut observer { record(interval.task, Boundary::Enter); }
            let outcome = match deferred_exit {
                Poll::Ready(_) => deferred_exit,
                // A suspended fiber observes cancellation on its own stack and returns through its frames.
                Poll::Pending if interval.cancel_requested && !cancellable_fiber => Poll::Ready(None),
                Poll::Pending => computation.as_mut().poll(&mut Context::from_waker(&waker)).map(Some),
            };
            let mut state = queue.state.lock().unwrap();
            if let Poll::Ready(value) = outcome {
                if !state.running_slot(interval).blocking_pending() {
                    assert!(state.cleanup_when_settled(interval));
                    drop(state);
                    drop(computation);
                    context.locals.clear();
                    #[cfg(test)]
                    {
                        assert!(context.locals.slots.borrow().is_empty());
                        assert_eq!(
                            queue.state.lock().unwrap().slots[interval.task].execution,
                            Execution::Cleaning,
                        );
                    }
                    if let Some(record) = &mut observer { record(interval.task, Boundary::Cleanup); }
                    drop(active);
                    drop(context);
                    // The claim is ready before observers can see the terminal state.
                    let value = if let Some(receipt) = receipt {
                        assert!(!matches!(receipt.try_send(value), Err(mpsc::TrySendError::Full(_))));
                        None
                    } else {
                        value
                    };
                    queue.settle(interval, None);
                    if let Some(value) = value {
                        complete(interval.task, value);
                    }
                    continue;
                }
            }

            if let Some(record) = &mut observer { record(interval.task, Boundary::Suspend); }
            drop(active);
            let end = context.dispatch_end.get();
            let TaskErrno::Movable(errno) = context.errno else {
                unreachable!("movable task owns its errno slot");
            };
            let move_to = if outcome.is_pending() {
                match context.placement.get() {
                    Placement::Transfer if !state.running_slot(interval).cancel_requested => Some(Worker::Destination),
                    #[cfg(all(test, llmlang_stackful))]
                    Placement::CheckedStackfulTransfer if !state.running_slot(interval).cancel_requested =>
                        Some(Worker::Destination),
                    // A request racing the committed return follows the current scheduler owner.
                    Placement::Returning => Some(Worker::Source),
                    _ => None,
                }
            } else {
                None
            };
            // Publish the frame before releasing its dispatch right, retaining a decided exit
            // when a discarded receipt future leaves the foreign call running.
            let saved = MovableTask {
                observer,
                computation,
                errno,
                locals: context.locals,
                deferred_exit: outcome,
                receipt,
            };
            #[cfg(all(test, llmlang_stackful))]
            if let Some(handoff) = handoff.filter(|_| {
                context.placement.get() == Placement::CheckedStackfulTransfer
                    && move_to == Some(Worker::Destination)
            }) {
                assert!(cancellable_fiber && worker == Worker::Source && end == DispatchEnd::Wait);
                handoff.commit(queue, &mut state, interval, saved);
                return;
            }
            tasks.lock().unwrap()[interval.task] = Some(saved);
            match outcome {
                Poll::Ready(_) => assert!(!state.cleanup_when_settled(interval)),
                Poll::Pending => {
                    state.finish_pending(interval, end, move_to, None);
                    let notify = move_to.is_some() || state.heavy_lane.is_some();
                    drop(state);
                    if notify {
                        queue.changed.notify_all();
                    }
                }
            }
        }
    }

    struct MovableAdmission<'a> {
        target: &'a std::sync::OnceLock<TaskCompletion>,
        publish: Option<mpsc::Sender<TaskCompletion>>,
    }

    fn run_movable<'a, T: Copy + Send, const N: usize>(
        prepare: impl FnOnce() -> Option<[MovableTask<'a, T>; N]>,
        check_destination: Option<fn() -> bool>,
        allow_destination_offload: bool,
        admission: Option<MovableAdmission<'_>>,
    ) -> Option<[T; N]> {
        let _execution = ExecutionGuard::enter()?;
        if admission.as_ref().is_some_and(|admission| N != 1 || admission.target.get().is_some()) {
            return None;
        }
        let tasks = prepare()?;
        let queue = Queue::new(N);
        let tasks = Mutex::new(tasks.into_iter().map(Some).collect());
        std::thread::scope(|scope| {
            let cancellable_fiber = admission.is_some();
            let (destination_admission, source_admission) = match check_destination {
                Some(check) => {
                    let (send, receive) = std::sync::mpsc::sync_channel(0);
                    (Some((check, send)), Some(receive))
                }
                None => (None, None),
            };
            let (queue, tasks) = (&queue, &tasks);
            let worker = std::thread::Builder::new()
                .spawn_scoped(scope, move || {
                    let _execution = ExecutionGuard::enter().expect("fresh destination worker");
                    if let Some((check, send)) = destination_admission {
                        let admitted = check();
                        if send.send(admitted).is_err() || !admitted {
                            return [None; N];
                        }
                    }
                    let mut results = [None; N];
                    let blocking_pool = allow_destination_offload.then(|| Rc::new(OnceCell::new()));
                    drive_movable(queue, tasks, Worker::Destination, blocking_pool, cancellable_fiber,
                        |task, value| results[task] = Some(value));
                    results
                })
                .ok()?;
            if source_admission.is_some_and(|receive| !receive.recv().unwrap_or(false)) {
                return None;
            }
            if let Some(admission) = admission {
                let completion = TaskCompletion { queue: Arc::clone(queue), task: 0 };
                if admission.target.set(completion.clone()).is_err()
                    || admission.publish.is_some_and(|publish| publish.send(completion).is_err())
                {
                    // The destination has no runnable right and must leave without running a frame.
                    queue.state.lock().unwrap().dispatch_aborted = true;
                    queue.changed.notify_all();
                    return None;
                }
            }
            let mut source = [None; N];
            drive_movable(queue, tasks, Worker::Source, None, cancellable_fiber,
                |task, value| source[task] = Some(value));
            let destination = worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            Some(std::array::from_fn(|task| source[task].or(destination[task])
                .expect("graceful drain settles every admitted task")))
        })
    }

    pub fn task_run_movable_i64<F: Future<Output = i64> + Send>(computation: F) -> Option<i64> {
        run_movable(|| Some([MovableTask::new(computation)]), None, false, None).map(|[value]| value)
    }

    pub fn task_run_movable_pair_i64<'a>(
        first: impl Future<Output = i64> + Send + 'a,
        second: impl Future<Output = i64> + Send + 'a,
    ) -> Option<TaskPairI64> {
        let [first, second] = run_movable(
            || Some([MovableTask::new(first), MovableTask::new(second)]),
            None,
            true,
            None,
        )?;
        Some(TaskPairI64 { first, second })
    }

    pub struct MovableScope<'a> {
        queue: &'a Arc<Queue>,
        tasks: &'a Mutex<Vec<Option<MovableTask<'static, i64>>>>,
    }

    impl Drop for MovableScope<'_> {
        fn drop(&mut self) {
            // On unwind, cancel children before the enclosing thread scope joins them.
            if std::thread::panicking() {
                task_cancel_movable_scope(self);
            } else {
                task_close_movable_admission(self);
            }
        }
    }

    pub fn task_submit_movable_i64(
        scope: &MovableScope<'_>,
        computation: impl Future<Output = i64> + Send + 'static,
    ) -> bool {
        submit_movable(scope, computation, None, None).is_some()
    }

    fn submit_movable(
        scope: &MovableScope<'_>,
        computation: impl Future<Output = i64> + Send + 'static,
        receipt: Option<mpsc::SyncSender<Option<i64>>>,
        observer: Option<Observer>,
    ) -> Option<usize> {
        let task = {
            let mut state = scope.queue.state.lock().unwrap();
            if !state.admission_open || state.dispatch_aborted {
                return None;
            }
            // Publish the frame before making the task runnable under the state lock.
            let task = state.slots.len();
            scope.tasks.lock().unwrap().push(Some(MovableTask {
                receipt,
                observer,
                ..MovableTask::new(computation)
            }));
            state.admit();
            task
        };
        scope.queue.changed.notify_all();
        Some(task)
    }

    pub struct MovableChildI64<'scope> {
        completion: TaskCompletion,
        receipt: Option<mpsc::Receiver<Option<i64>>>,
        _scope: std::marker::PhantomData<&'scope ()>,
    }

    #[derive(Debug, PartialEq, Eq)]
    pub struct TaskAlreadyJoined;

    pub fn task_submit_movable_child_i64<'scope>(
        scope: &'scope MovableScope<'_>,
        computation: impl Future<Output = i64> + Send + 'static,
    ) -> Option<MovableChildI64<'scope>> {
        submit_observed(scope, computation, None)
    }

    pub(crate) fn submit_observed<'scope>(
        scope: &'scope MovableScope<'_>,
        computation: impl Future<Output = i64> + Send + 'static,
        observer: Option<Observer>,
    ) -> Option<MovableChildI64<'scope>> {
        let (send, receipt) = mpsc::sync_channel(1);
        let task = submit_movable(scope, computation, Some(send), observer)?;
        Some(MovableChildI64 {
            completion: TaskCompletion { queue: Arc::clone(scope.queue), task },
            receipt: Some(receipt),
            _scope: std::marker::PhantomData,
        })
    }

    pub fn task_movable_child_completion(child: &MovableChildI64<'_>) -> TaskCompletion {
        child.completion.clone()
    }

    pub fn task_cancel_movable_child_i64(child: &MovableChildI64<'_>) -> bool {
        request_admitted_task_cancel(&child.completion)
    }

    pub fn task_take_movable_result_i64(
        child: &mut MovableChildI64<'_>,
    ) -> Result<Option<Option<i64>>, TaskAlreadyJoined> {
        if !task_completion_is_ready(&child.completion) {
            return Ok(None);
        }
        // A publisher may still own its sender after terminal publication.
        // Consumption belongs to this handle, independent of sender lifetime.
        let receipt = child.receipt.take().ok_or(TaskAlreadyJoined)?;
        match receipt.try_recv() {
            Ok(value) => Ok(Some(value)),
            Err(mpsc::TryRecvError::Disconnected) => Err(TaskAlreadyJoined),
            Err(mpsc::TryRecvError::Empty) => unreachable!("terminal child published its receipt"),
        }
    }

    pub fn task_close_movable_admission(scope: &MovableScope<'_>) -> bool {
        let was_open = std::mem::take(&mut scope.queue.state.lock().unwrap().admission_open);
        if was_open {
            scope.queue.changed.notify_all();
        }
        was_open
    }

    pub fn task_cancel_movable_scope(scope: &MovableScope<'_>) -> bool {
        scope.queue.cancel_admitted_tasks()
    }

    pub fn task_run_movable_scope_i64(body: impl FnOnce(&MovableScope<'_>) -> i64) -> Option<i64> {
        run_dynamic_scope(false, body)
    }

    // The hosted read executor opts into a lazy blocking pool. Ordinary
    // movable scopes keep their original admission and offload behavior.
    pub(crate) fn task_run_movable_io_scope_i64(body: impl FnOnce(&MovableScope<'_>) -> i64) -> Option<i64> {
        run_dynamic_scope(true, body)
    }

    pub(crate) fn movable_slot(child: &MovableChildI64<'_>) -> usize {
        child.completion.task
    }

    pub(crate) fn movable_awaiting_offload(child: &MovableChildI64<'_>) -> bool {
        let state = child.completion.queue.state.lock().unwrap();
        let slot = &state.slots[child.completion.task];
        slot.execution == Execution::Waiting && slot.blocking_pending()
    }

    fn run_dynamic_scope(offload: bool, body: impl FnOnce(&MovableScope<'_>) -> i64) -> Option<i64> {
        let _execution = ExecutionGuard::enter()?;
        let queue = Queue::with_state(State { admission_open: true, ..State::new(0) });
        let tasks = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            let admission = MovableScope { queue: &queue, tasks: &tasks };
            let spawn = |worker| {
                let admission_queue = &queue;
                let admitted_tasks = &tasks;
                std::thread::Builder::new().spawn_scoped(scope, move || {
                    let _execution = ExecutionGuard::enter().expect("fresh task worker");
                    let pool = offload.then(|| Rc::new(OnceCell::new()));
                    drive_movable(admission_queue, admitted_tasks, worker, pool, false, |_, _| {});
                })
            };
            let source = spawn(Worker::Source).ok()?;
            let destination = spawn(Worker::Destination).ok()?;
            let result = body(&admission);
            task_close_movable_admission(&admission);
            for worker in [source, destination] {
                worker.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            }
            Some(result)
        })
    }

    pub async fn task_switch_worker() -> bool {
        // Retain queue allocation identity without keeping a completed
        // queue alive. Slot indices are never recycled within this queue.
        let mut requested: Option<(Weak<Queue>, usize, usize)> = None;
        poll_fn(|poll| {
            let Some(context) = ACTIVE_TASK.get() else {
                return Poll::Ready(false);
            };
            let context = unsafe { context.as_ref() };
            if FOREIGN.get() || task_has_local_borrow(context) {
                return Poll::Ready(false);
            }
            let placement = &context.placement;
            if let Some((queue, task, slot)) = &requested {
                if queue.as_ptr() != Arc::as_ptr(&context.queue) || *task != context.task
                    || *slot != context.errno.get().addr()
                {
                    return Poll::Ready(false);
                }
                return match placement.get() {
                    Placement::Transfer => Poll::Pending,
                    other => Poll::Ready(other == Placement::Destination),
                };
            }
            if placement.get() != Placement::Source {
                return Poll::Ready(false);
            }
            requested = Some((Arc::downgrade(&context.queue), context.task, context.errno.get().addr()));
            placement.set(Placement::Transfer);
            poll.waker().wake_by_ref();
            Poll::Pending
        })
        .await
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn worker_switch_is_bound_to_the_requesting_task_and_slot() {
            // Drive the future directly to inject wrong dispatcher contexts.
            // Use the same stable errno allocation except for the errno case.
            for fault in ["queue", "task", "source", "errno", "none"] {
                let mut owner = TaskContext {
                    dispatch_end: Cell::new(DispatchEnd::Wait),
                    #[cfg(llmlang_stackful)]
                    heavy_dispatch: Cell::new(None),
                    errno: TaskErrno::Movable(Box::new(UnsafeCell::new(73))),
                    locals: TaskLocals::default(),
                    queue: Queue::new(2),
                    task: 0,
                    #[cfg(llmlang_stackful)]
                    cancellation: None,
                    blocking: None,
                    placement: Cell::new(Placement::Source),
                };
                let mut request = std::pin::pin!(task_switch_worker());
                let mut poll = Context::from_waker(Waker::noop());
                let active = owner.enter();
                assert!(request.as_mut().poll(&mut poll).is_pending());
                assert!(owner.placement.get() == Placement::Transfer);
                drop(active);
                assert!(current_errno().is_none());
                owner.placement.set(Placement::Destination);
                match fault {
                    "queue" => owner.queue = Queue::new(2),
                    "task" => owner.task = 1,
                    "source" => owner.placement.set(Placement::Source),
                    "errno" => owner.errno = TaskErrno::Movable(Box::new(UnsafeCell::new(73))),
                    _ => (),
                }
                let expected = owner.placement.get();
                let active = owner.enter();
                assert_eq!(request.as_mut().poll(&mut poll), Poll::Ready(fault == "none"), "{fault}");
                assert!(owner.placement.get() == expected);
                drop(active);
                assert!(current_errno().is_none());
            }
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn cancelled_source_resume_is_not_a_successful_worker_switch() {
            // Inject the recorded request at the scheduler boundary. Public
            // external requesters still wait for the specified handoff.
            let origin = std::thread::current().id();
            let control = Arc::new(MovableFiberCancel::default());
            let admitted = Arc::clone(&control);
            let result = unsafe {
                task_run_cancellable_movable_fiber_i64(&control, move || {
                    let target = admitted.completion().unwrap();
                    let slot = current_errno().unwrap();
                    *slot = 61;
                    let address = slot.addr();
                    assert!(request_admitted_task_cancel(&target));
                    assert!(!request_admitted_task_cancel(&target));
                    let moved = task_fiber_switch_worker();
                    assert_eq!(origin, std::thread::current().id());
                    assert_eq!(current_errno().unwrap().addr(), address);
                    assert_eq!(*current_errno().unwrap(), 61);
                    assert!(!task_completion_is_ready(&target));
                    assert_eq!(task_current_cancel_requested(), Some(true));
                    Some(i64::from(moved))
                })
            };
            assert_eq!(result, Some(Some(0)));
            assert!(task_completion_is_ready(&control.completion().unwrap()));
            assert!(current_errno().is_none());
        }

        // The lease is the only owner of the detached frame. The original
        // scope keeps its slot and receipt until the destination has cleaned up.
        struct SavedDispatchLease<'scope> {
            home: &'scope Arc<Queue>,
            home_interval: Interval,
            destination: Arc<Queue>,
            frame: MovableTask<'static, i64>,
            receipt: mpsc::SyncSender<Option<i64>>,
        }

        impl<'scope> SavedDispatchLease<'scope> {
            fn poll_and_commit(scope: &'scope MovableScope<'_>) -> (Self, Waker) {
                // The source selects and polls its own frame. This control
                // admits a single pending poll with no other active work.
                let home = scope.queue;
                let interval = home.next().expect("source dispatch");
                let waker = Waker::from(Arc::new(Registration {
                    queue: Arc::downgrade(home),
                    interval,
                }));
                let mut frame = scope.tasks.lock().unwrap()[interval.task].take().unwrap();
                assert!(frame.computation.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
                let destination = Queue::new(1);
                let mut state = home.state.lock().unwrap();
                let slot = state.running_slot(interval);
                assert!(matches!(slot.execution, Execution::Running { pending_wake: false }));
                assert!(!slot.heavy && !slot.cancel_requested && slot.blocking.is_none());
                assert!(slot.transferred_to.is_none());
                let generation = interval.generation.checked_add(1).unwrap();
                let receipt = frame.receipt.take().expect("original scope receipt");
                state.finish_pending(interval, DispatchEnd::Wait, None, None);
                let slot = &mut state.slots[interval.task];
                slot.generation = generation;
                slot.transferred_to = Some(TaskCompletion {
                    queue: Arc::clone(&destination),
                    task: 0,
                });
                let home_interval = slot.interval(interval.task);
                (Self { home, home_interval, destination, frame, receipt }, waker)
            }

            fn drive(self) {
                let Self { home, home_interval, destination, mut frame, receipt } = self;
                let (send, result) = mpsc::sync_channel(1);
                frame.receipt = Some(send);
                let store = Mutex::new(vec![Some(frame)]);
                drive_movable(&destination, &store, Worker::Source, None, false, |_, _| {
                    unreachable!("destination uses its receipt");
                });
                // The destination driver has dropped the frame, cleared its
                // locals, sent its receipt and settled its own slot.
                let value = result.try_recv().expect("destination settled the continuation");
                {
                    let mut state = home.state.lock().unwrap();
                    let slot = state.dispatch_slot(home_interval).expect("original slot");
                    assert_eq!(slot.execution, Execution::Waiting);
                    assert!(slot.transferred_to.is_some());
                    slot.execution = Execution::Cleaning;
                }
                receipt.try_send(value).unwrap();
                home.settle(home_interval, None);
                home.state.lock().unwrap().slots[home_interval.task].transferred_to = None;
            }
        }

        #[test]
        fn checked_saved_dispatch_handoff_preserves_the_original_child() {
            const TIMEOUT: Duration = Duration::from_secs(5);

            struct Cleanup {
                completion: TaskCompletion,
                started: mpsc::Sender<std::thread::ThreadId>,
                release: mpsc::Receiver<()>,
            }

            impl Drop for Cleanup {
                fn drop(&mut self) {
                    assert!(!task_completion_is_ready(&self.completion));
                    self.started.send(std::thread::current().id()).unwrap();
                    self.release.recv_timeout(TIMEOUT).expect("release cleanup");
                    assert!(!task_completion_is_ready(&self.completion));
                }
            }

            let home = Queue::with_state(State { admission_open: true, ..State::new(0) });
            let home_store = Mutex::new(Vec::new());
            let scope = MovableScope { queue: &home, tasks: &home_store };
            let (poll_report, polls) = mpsc::channel();
            let (cleanup, cleanup_started) = mpsc::channel();
            let (release, cleanup_release) = mpsc::channel();
            let mut child = task_submit_movable_child_i64(&scope, {
                let home_view = TaskCompletion { queue: Arc::clone(&home), task: 0 };
                async move {
                    let guard = Box::new(Cleanup {
                        completion: home_view,
                        started: cleanup,
                        release: cleanup_release,
                    });
                    let mut poll_count = 0;
                    poll_fn(move |_| {
                        poll_count += 1;
                        poll_report.send((
                            poll_count, std::thread::current().id(), (&*guard as *const Cleanup) as usize,
                        )).unwrap();
                        Poll::<i64>::Pending
                    }).await
                }
            }).unwrap();
            let completion = task_movable_child_completion(&child);
            assert!(task_close_movable_admission(&scope));

            let home_task = completion.task;
            let (lease, old_wake) = SavedDispatchLease::poll_and_commit(&scope);
            let (1, source_worker, address) = polls.recv_timeout(TIMEOUT).unwrap() else {
                panic!("source must save the first poll");
            };
            assert!(!Arc::ptr_eq(&home, &lease.destination));

            std::thread::scope(|threads| {
                let destination = Arc::clone(&lease.destination);
                let _abort_on_panic = AbortMovableDispatch(&destination);
                threads.spawn(move || lease.drive());
                let (2, destination_worker, resumed_address) = polls.recv_timeout(TIMEOUT).unwrap() else {
                    panic!("destination must resume the saved poll state");
                };
                assert_ne!(source_worker, destination_worker);
                assert_eq!(resumed_address, address);
                old_wake.wake_by_ref();
                old_wake.wake_by_ref();
                {
                    let mut state = home.state.lock().unwrap();
                    assert!(state.dispatch().is_none());
                    assert_eq!(state.outstanding, 1);
                }
                assert!(home_store.lock().unwrap()[home_task].is_none());

                // A real completion wait registers against the original slot.
                // Its cancellation must leave the moved producer untouched.
                let waiter = task_cancel_new();
                let canceller = task_cancel_new();
                assert_eq!(
                    task_run_cancellable_pair_i64(&waiter, async {
                        task_completion_wait(&completion).await;
                        99
                    }, &canceller, async {
                        task_yield().await;
                        assert_eq!(home.state.lock().unwrap().slots[home_task].completion_waiters.len(), 1);
                        assert!(task_cancel(&waiter));
                        11
                    }),
                    Some(TaskPairOutcomeI64 { first: None, second: Some(11) }),
                );
                assert!(home.state.lock().unwrap().slots[home_task].completion_waiters.is_empty());
                assert!(!task_completion_is_ready(&completion));
                assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));

                assert!(task_cancel_movable_child_i64(&child));
                assert_eq!(cleanup_started.recv_timeout(TIMEOUT).unwrap(), destination_worker);
                assert!(!task_cancel_movable_child_i64(&child));
                assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
                release.send(()).unwrap();
                assert_eq!(task_completion_block_for(&completion, 5_000), Some(true));
            });

            assert_eq!(task_take_movable_result_i64(&mut child), Ok(Some(None)));
            assert_eq!(task_take_movable_result_i64(&mut child), Err(TaskAlreadyJoined));
            assert!(!task_cancel_movable_child_i64(&child));
            assert!(matches!(cleanup_started.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
            assert!(matches!(polls.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
            assert!(home.next().is_none());
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn movable_peer_runs_on_destination_before_deep_fiber_resumes() {
            thread_local! {
                static WORKER_VALUE: Cell<i64> = const { Cell::new(0) };
            }

            #[inline(never)]
            fn worker_value() -> i64 {
                WORKER_VALUE.with(Cell::get)
            }

            #[inline(never)]
            fn descend(
                depth: i64,
                source: std::thread::ThreadId,
                arrival: &Mutex<Option<(std::thread::ThreadId, usize)>>,
            ) -> i64 {
                let mut value = depth;
                let address = std::ptr::from_mut(std::hint::black_box(&mut value)).addr();
                let result = if depth != 0 {
                    descend(depth - 1, source, arrival)
                } else {
                    assert_eq!(std::thread::current().id(), source);
                    assert_eq!(worker_value(), 11);
                    let errno = current_errno().unwrap();
                    assert_eq!(unsafe { errno.replace(37) }, 0);
                    let local = fiber_local_with_i64(|slot| {
                        assert_eq!(*slot, 0);
                        *slot = 43;
                        std::ptr::from_mut(slot).addr()
                    }).unwrap();
                    assert!(task_fiber_switch_worker());
                    let destination = std::thread::current().id();
                    assert_ne!(destination, source);
                    let (peer_worker, peer_errno) = arrival.lock().unwrap().expect("peer arrived first");
                    assert_eq!(destination, peer_worker);
                    assert_ne!(errno.addr(), peer_errno);
                    assert_eq!(worker_value(), 77);
                    assert_eq!(current_errno(), Some(errno));
                    assert_eq!(unsafe { *errno }, 37);
                    assert_eq!(fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)),
                        Ok((local, 43)));
                    7
                };
                assert_eq!(std::ptr::from_mut(std::hint::black_box(&mut value)).addr(), address);
                result + value
            }

            let source = std::thread::current().id();
            WORKER_VALUE.with(|value| value.set(11));
            let arrival = Arc::new(Mutex::new(None));
            let fiber_arrival = Arc::clone(&arrival);
            let result = unsafe { task_run_movable_fiber_with_peer_i64(
                move || Some(descend(4, source, &fiber_arrival)),
                async move {
                    assert_eq!(std::thread::current().id(), source);
                    assert_eq!(worker_value(), 11);
                    let errno = {
                        let errno = current_errno().unwrap();
                        assert_eq!(errno.replace(23), 0);
                        errno.addr()
                    };
                    fiber_local_with_i64(|slot| {
                        assert_eq!(*slot, 0);
                        *slot = 53;
                    }).unwrap();
                    assert!(task_switch_worker().await);
                    let destination = std::thread::current().id();
                    assert_ne!(destination, source);
                    assert_eq!(worker_value(), 0);
                    let observed_errno = current_errno().unwrap();
                    assert_eq!(observed_errno.addr(), errno);
                    assert_eq!(*observed_errno, 23);
                    assert_eq!(fiber_local_with_i64(|slot| *slot), Ok(53));
                    WORKER_VALUE.with(|value| value.set(77));
                    *arrival.lock().unwrap() = Some((destination, errno));
                    31
                },
            ) };
            assert_eq!(result, Some(TaskPairI64 { first: 17, second: 31 }));
            assert_eq!(worker_value(), 11);
            assert_eq!(current_errno(), None);
        }

        #[test]
        fn movable_child_consumption_does_not_wait_for_sender_drop() {
            let result = task_run_movable_scope_i64(|scope| {
                let mut child = task_submit_movable_child_i64(scope, async { 41 }).unwrap();
                let view = task_movable_child_completion(&child);
                let deadline = Instant::now() + Duration::from_secs(5);
                while !task_completion_is_ready(&view) {
                    assert!(Instant::now() < deadline);
                    std::thread::yield_now();
                }
                // Reproduce the transfer publisher paused just after settle.
                let (publisher, receiver) = mpsc::sync_channel(1);
                publisher.send(child.receipt.replace(receiver).unwrap().try_recv().unwrap()).unwrap();
                assert_eq!(task_take_movable_result_i64(&mut child), Ok(Some(Some(41))));
                assert_eq!(task_take_movable_result_i64(&mut child), Err(TaskAlreadyJoined));
                assert!(task_completion_is_ready(&view));
                drop(publisher);
                7
            });
            assert_eq!(result, Some(7));
        }

        #[test]
        fn movable_child_publishes_one_result_after_cleanup_and_a_cancelled_receipt() {
            struct Cleanup {
                started: mpsc::Sender<()>,
                finish: mpsc::Receiver<()>,
            }

            impl Drop for Cleanup {
                fn drop(&mut self) {
                    let slot = current_errno().expect("cleanup uses the active task");
                    assert_eq!(unsafe { *slot }, 37);
                    self.started.send(()).unwrap();
                    self.finish.recv_timeout(Duration::from_secs(5)).unwrap();
                }
            }

            fn wait_ready(view: &TaskCompletion) {
                let deadline = Instant::now() + Duration::from_secs(5);
                while !task_completion_is_ready(view) {
                    assert!(Instant::now() < deadline);
                    std::thread::yield_now();
                }
            }

            let (started, cleaning) = mpsc::channel();
            let (release, finish) = mpsc::channel();
            let (entered, waiting) = mpsc::channel();
            let result = task_run_movable_scope_i64(|scope| {
                let mut completed = task_submit_movable_child_i64(scope, async move {
                    unsafe { *current_errno().unwrap() = 37 };
                    let current = {
                        let context = unsafe { ACTIVE_TASK.get().unwrap().as_ref() };
                        TaskCompletion { queue: Arc::clone(&context.queue), task: context.task }
                    };
                    assert_eq!(task_completion_block_for(&current, 0), None);
                    assert!(task_switch_worker().await);
                    assert_eq!(task_completion_block_for(&current, 0), None);
                    let _cleanup = Cleanup { started, finish };
                    41
                }).unwrap();
                let first_view = task_movable_child_completion(&completed);
                let second_view = task_movable_child_completion(&completed);
                cleaning.recv_timeout(Duration::from_secs(5)).unwrap();
                assert!(!task_completion_is_ready(&first_view));
                assert_eq!(task_take_movable_result_i64(&mut completed), Ok(None));
                let (timed_out, timeout_observed) = mpsc::channel();
                let observer_view = first_view.clone();
                let observer = std::thread::spawn(move || {
                    let foreign = enter_foreign();
                    assert_eq!(task_completion_block_for(&observer_view, 0), None);
                    drop(foreign);
                    assert_eq!(task_completion_block_for(&observer_view, 0), Some(false));
                    let earliest = Instant::now() + Duration::from_millis(1);
                    assert_eq!(task_completion_block_for(&observer_view, 1), Some(false));
                    assert!(Instant::now() >= earliest);
                    timed_out.send(()).unwrap();
                    assert_eq!(task_completion_block_for(&observer_view, 5_000), Some(true));
                    assert_eq!(task_completion_block_for(&observer_view, 0), Some(true));
                });
                timeout_observed.recv_timeout(Duration::from_secs(5)).unwrap();
                release.send(()).unwrap();
                observer.join().unwrap();
                assert!(task_completion_is_ready(&second_view));
                assert_eq!(task_take_movable_result_i64(&mut completed), Ok(Some(Some(41))));
                assert_eq!(task_take_movable_result_i64(&mut completed), Err(TaskAlreadyJoined));
                assert!(task_completion_is_ready(&first_view));

                let mut cancelled = task_submit_movable_child_i64(scope, async move {
                    assert!(task_switch_worker().await);
                    entered.send(()).unwrap();
                    std::future::pending::<i64>().await
                }).unwrap();
                let cancelled_view = task_movable_child_completion(&cancelled);
                waiting.recv_timeout(Duration::from_secs(5)).unwrap();
                assert_eq!(task_take_movable_result_i64(&mut cancelled), Ok(None));
                assert!(task_cancel_movable_scope(scope));
                wait_ready(&cancelled_view);
                assert_eq!(task_take_movable_result_i64(&mut cancelled), Ok(Some(None)));
                assert_eq!(task_take_movable_result_i64(&mut cancelled), Err(TaskAlreadyJoined));
                assert!(task_submit_movable_child_i64(scope, async { 57 }).is_none());
                7
            });
            assert_eq!(result, Some(7));
        }

        #[test]
        fn native_local_i64_survives_handoff_and_is_private_to_the_task() {
            thread_local! {
                static WORKER_VALUE: Cell<i64> = const { Cell::new(0) };
            }

            fn location_and_value() -> (usize, i64) {
                fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)).unwrap()
            }

            async fn nested() -> (usize, i64) {
                task_yield().await;
                location_and_value()
            }

            struct AtDrop {
                expected: (usize, i64),
                owner: std::thread::ThreadId,
            }

            impl Drop for AtDrop {
                fn drop(&mut self) {
                    assert_eq!(std::thread::current().id(), self.owner);
                    assert_eq!(location_and_value(), self.expected);
                }
            }

            assert_eq!(fiber_local_with_i64(|_| ()), Err(FiberLocalError::NoTask));
            WORKER_VALUE.set(11);
            let source = std::thread::current().id();
            let result = task_run_movable_pair_i64(async move {
                assert_eq!(std::thread::current().id(), source);
                let address = fiber_local_with_i64(|slot| {
                    assert_eq!(*slot, 0);
                    assert_eq!(fiber_local_with_i64(|_| ()), Err(FiberLocalError::AlreadyBorrowed));
                    let mut transfer = std::pin::pin!(task_switch_worker());
                    assert!(matches!(
                        transfer.as_mut().poll(&mut Context::from_waker(Waker::noop())),
                        Poll::Ready(false)
                    ));
                    *slot = 43;
                    std::ptr::from_mut(slot).addr()
                }).unwrap();
                let expected = (address, 43);
                assert_eq!(nested().await, expected);
                assert!(task_switch_worker().await);
                let destination = std::thread::current().id();
                assert_ne!(destination, source);
                assert_eq!(WORKER_VALUE.replace(19), 0);
                assert_eq!(nested().await, expected);
                let _frame = AtDrop { expected, owner: destination };
                let receipt = task_offload_i64(|| {
                    assert_eq!(fiber_local_with_i64(|_| ()), Err(FiberLocalError::NoTask));
                    7i64
                }).await.unwrap();
                assert_eq!(WORKER_VALUE.get(), 19);
                assert_eq!(location_and_value(), expected);
                assert_eq!(task_local_with_i64(|slot| *slot), Ok(43));
                receipt.value
            }, async move {
                let key = fiber_local_with_i64(|slot| {
                    assert_eq!(*slot, 0);
                    *slot = 57;
                    std::ptr::from_mut(slot).addr()
                }).unwrap();
                assert_eq!(nested().await, (key, 57));
                assert_eq!(std::thread::current().id(), source);
                assert_eq!(WORKER_VALUE.get(), 11);
                8
            });
            assert_eq!(result, Some(TaskPairI64 { first: 7, second: 8 }));
            assert_eq!(fiber_local_with_i64(|_| ()), Err(FiberLocalError::NoTask));
            assert_eq!(WORKER_VALUE.get(), 11);
        }

        #[test]
        fn native_local_i64_keys_keep_distinct_borrows_and_addresses_after_handoff() {
            use FiberLocalI64Key::{Primary, Secondary};

            fn observe(key: FiberLocalI64Key) -> (usize, i64) {
                fiber_local_with_key_i64(key, |slot| (std::ptr::from_mut(slot).addr(), *slot))
                    .unwrap()
            }

            let source = std::thread::current().id();
            let result = task_run_movable_pair_i64(async {
                let (primary, secondary) = fiber_local_with_key_i64(Primary, |first| {
                    assert_eq!(*first, 0);
                    assert_eq!(fiber_local_with_i64(|_| ()), Err(FiberLocalError::AlreadyBorrowed));
                    *first = 43;
                    let second = fiber_local_with_key_i64(Secondary, |slot| {
                        assert_eq!(*slot, 0);
                        assert_eq!(
                            fiber_local_with_key_i64(Secondary, |_| ()),
                            Err(FiberLocalError::AlreadyBorrowed),
                        );
                        *slot = 57;
                        std::ptr::from_mut(slot).addr()
                    }).unwrap();
                    (std::ptr::from_mut(first).addr(), second)
                }).unwrap();
                assert_ne!(primary, secondary);
                fiber_local_with_key_i64(Secondary, |_| {
                    let mut transfer = std::pin::pin!(task_switch_worker());
                    assert_eq!(
                        transfer.as_mut().poll(&mut Context::from_waker(Waker::noop())),
                        Poll::Ready(false),
                    );
                }).unwrap();
                assert!(task_switch_worker().await);
                assert_ne!(std::thread::current().id(), source);
                assert_eq!(observe(Primary), (primary, 43));
                assert_eq!(observe(Secondary), (secondary, 57));
                7
            }, async {
                assert_eq!(observe(Primary).1, 0);
                assert_eq!(observe(Secondary).1, 0);
                8
            });
            assert_eq!(result, Some(TaskPairI64 { first: 7, second: 8 }));
            assert_eq!(fiber_local_with_key_i64(Secondary, |_| ()), Err(FiberLocalError::NoTask));
        }

        #[test]
        fn native_local_i64_teardown_prevents_reinitialization() {
            let result = task_run_pair_i64(async {
                fiber_local_with_i64(|slot| *slot = 17).unwrap();
                fiber_local_with_key_i64(FiberLocalI64Key::Secondary, |slot| *slot = 21).unwrap();
                let context = unsafe { ACTIVE_TASK.get().unwrap().as_ref() };
                context.locals.clear();
                assert!(context.locals.slots.borrow().is_empty());
                assert_eq!(fiber_local_with_i64(|_| ()), Err(FiberLocalError::TearingDown));
                assert_eq!(
                    fiber_local_with_key_i64(FiberLocalI64Key::Secondary, |_| ()),
                    Err(FiberLocalError::TearingDown),
                );
                7
            }, async {
                assert_eq!(fiber_local_with_i64(|slot| *slot), Ok(0));
                8
            });
            assert_eq!(result, Some(TaskPairI64 { first: 7, second: 8 }));
        }

        #[test]
        fn typed_task_locals_destroy_in_reverse_successful_initialization_order() {
            use std::thread;

            struct DropProbe {
                id: u8,
                worker: thread::ThreadId,
                trace: Arc<Mutex<Vec<u8>>>,
            }

            impl Drop for DropProbe {
                fn drop(&mut self) {
                    assert_eq!(thread::current().id(), self.worker);
                    assert_eq!(unsafe { *current_errno().unwrap() }, 37);
                    assert_eq!(FIRST.with(|_| ()), Err(FiberLocalError::TearingDown));
                    assert_eq!(SECOND.with(|_| ()), Err(FiberLocalError::TearingDown));
                    assert_eq!(UNUSED.with(|_| ()), Err(FiberLocalError::TearingDown));
                    self.trace.lock().unwrap().push(self.id);
                }
            }

            struct First(Option<DropProbe>);
            struct Second(u32, Option<DropProbe>);

            static FIRST: FiberLocalKey<First> = FiberLocalKey::new(|| {
                assert_eq!(FIRST.with(|_| ()), Err(FiberLocalError::AlreadyBorrowed));
                assert_eq!(SECOND.with(|value| value.0), Ok(5));
                First(None)
            });
            static SECOND: FiberLocalKey<Second> = FiberLocalKey::new(|| Second(5, None));
            static UNUSED: FiberLocalKey<u32> = FiberLocalKey::new(|| panic!("unused key initialized"));

            assert_eq!(FIRST.with(|_| ()), Err(FiberLocalError::NoTask));
            let trace = Arc::new(Mutex::new(Vec::new()));
            let drops = Arc::clone(&trace);
            let source = thread::current().id();
            let result = task_run_movable_pair_i64(async move {
                let addresses = FIRST.with(|first| {
                    SECOND.with(|second| {
                        second.0 = 11;
                        [std::ptr::from_mut(first).addr(), std::ptr::from_mut(second).addr()]
                    }).unwrap()
                }).unwrap();
                assert!(task_switch_worker().await);
                let destination = thread::current().id();
                assert_ne!(destination, source);
                unsafe { current_errno().unwrap().write(37) };
                FIRST.with(|value| {
                    assert_eq!(std::ptr::from_mut(value).addr(), addresses[0]);
                    value.0 = Some(DropProbe { id: 1, worker: destination, trace: Arc::clone(&drops) });
                }).unwrap();
                SECOND.with(|value| {
                    assert_eq!((std::ptr::from_mut(value).addr(), value.0), (addresses[1], 11));
                    value.1 = Some(DropProbe { id: 2, worker: destination, trace: Arc::clone(&drops) });
                }).unwrap();
                7
            }, async {
                assert_eq!(SECOND.with(|value| (value.0, value.1.is_none())), Ok((5, true)));
                assert_eq!(FIRST.with(|value| value.0.is_none()), Ok(true));
                8
            });
            assert_eq!(result, Some(TaskPairI64 { first: 7, second: 8 }));
            assert_eq!(*trace.lock().unwrap(), [1, 2]);
            assert_eq!(FIRST.with(|_| ()), Err(FiberLocalError::NoTask));
        }

        #[test]
        fn typed_task_locals_are_destroyed_before_cancelled_completion() {
            struct Probe {
                completion: TaskCompletion,
                drops: Arc<std::sync::atomic::AtomicUsize>,
            }

            static KEY: FiberLocalKey<Option<Probe>> = FiberLocalKey::new(|| None);

            impl Drop for Probe {
                fn drop(&mut self) {
                    assert!(!task_completion_is_ready(&self.completion));
                    assert_eq!(KEY.with(|_| ()), Err(FiberLocalError::TearingDown));
                    assert_eq!(unsafe { *current_errno().unwrap() }, 41);
                    self.drops.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }

            let target = task_cancel_new();
            let peer = task_cancel_new();
            let drops = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let result = task_run_cancellable_pair_i64(&target, async {
                unsafe { current_errno().unwrap().write(41) };
                KEY.with(|value| *value = Some(Probe {
                    completion: task_completion(&target).unwrap(),
                    drops: Arc::clone(&drops),
                })).unwrap();
                task_yield().await;
                panic!("cancelled frame must settle without resuming");
            }, &peer, async {
                let completion = task_completion(&target).unwrap();
                assert!(task_cancel(&target));
                task_completion_wait(&completion).await;
                assert_eq!(drops.load(std::sync::atomic::Ordering::Relaxed), 1);
                13
            });
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(13) }));
        }

        #[test]
        fn movable_scope_cancellation_waits_for_a_running_poll_and_cleans_a_parked_child() {
            use FiberLocalI64Key::{Primary, Secondary};
            use std::sync::atomic::{AtomicUsize, Ordering};
            use std::thread;

            struct Frame {
                drops: Arc<AtomicUsize>,
                owner: thread::ThreadId,
                address: usize,
                errno: i32,
                primary: (usize, i64),
                secondary: (usize, i64),
                view: TaskCompletion,
            }

            impl Frame {
                fn new(drops: Arc<AtomicUsize>, errno: i32) -> Self {
                    let slot = current_errno().expect("active task");
                    unsafe { *slot = errno };
                    let init = |key, initial| fiber_local_with_key_i64(key, |value| {
                        *value = initial;
                        (std::ptr::from_mut(value).addr(), *value)
                    }).unwrap();
                    let primary = init(Primary, i64::from(errno));
                    let secondary = init(Secondary, -i64::from(errno));
                    assert_ne!(primary.0, secondary.0);
                    let context = unsafe { ACTIVE_TASK.get().unwrap().as_ref() };
                    let view = TaskCompletion { queue: Arc::clone(&context.queue), task: context.task };
                    Self {
                        drops,
                        owner: thread::current().id(),
                        address: slot.addr(),
                        errno,
                        primary,
                        secondary,
                        view,
                    }
                }
            }

            impl Drop for Frame {
                fn drop(&mut self) {
                    assert!(!task_completion_is_ready(&self.view));
                    let slot = current_errno().expect("cleanup uses the active task");
                    assert_eq!(thread::current().id(), self.owner);
                    assert_eq!(slot.addr(), self.address);
                    assert_eq!(unsafe { *slot }, self.errno);
                    let observe = |key| fiber_local_with_key_i64(key, |value| {
                        (std::ptr::from_mut(value).addr(), *value)
                    });
                    assert_eq!(observe(Primary), Ok(self.primary));
                    assert_eq!(observe(Secondary), Ok(self.secondary));
                    self.drops.fetch_add(1, Ordering::Relaxed);
                }
            }

            let parked_drops = Arc::new(AtomicUsize::new(0));
            let running_drops = Arc::new(AtomicUsize::new(0));
            let (started, running) = mpsc::channel();
            let (release, proceed) = mpsc::channel();
            let timeout = Duration::from_secs(5);
            let result = task_run_movable_scope_i64(|scope| {
                let parked_probe = Arc::clone(&parked_drops);
                let mut parked = task_submit_movable_child_i64(scope, async move {
                    let mut frame = Frame::new(parked_probe, 47);
                    assert!(task_switch_worker().await);
                    assert_ne!(thread::current().id(), frame.owner);
                    frame.owner = thread::current().id();
                    task_sleep_for(u32::MAX).await;
                    panic!("cancelled destination sleep resumed");
                }).unwrap();
                let parked_view = task_movable_child_completion(&parked);
                let deadline = Instant::now() + timeout;
                loop {
                    let state = scope.queue.state.lock().unwrap();
                    let slot = &state.slots[parked_view.task];
                    if slot.execution == Execution::Waiting {
                        assert!(slot.worker == Worker::Destination);
                        assert_eq!(state.timers.len(), 1);
                        let timer = state.timers.values().next().unwrap();
                        assert_eq!(timer.task, parked_view.task);
                        assert_eq!(timer.generation, slot.generation);
                        break;
                    }
                    drop(state);
                    assert!(Instant::now() < deadline);
                    thread::yield_now();
                }
                let running_probe = Arc::clone(&running_drops);
                assert!(task_submit_movable_i64(scope, async move {
                    let _frame = Frame::new(running_probe, 51);
                    started.send(()).unwrap();
                    proceed.recv_timeout(timeout).unwrap();
                    task_switch_worker().await;
                    panic!("cancellation before handoff skips the next poll");
                }));
                running.recv_timeout(timeout).unwrap();
                assert!(task_submit_movable_i64(scope, async {
                    panic!("cancellation before dispatch skips the cold body");
                }));
                assert_eq!(running_drops.load(Ordering::Relaxed), 0);
                assert!(task_close_movable_admission(scope));
                assert!(task_cancel_movable_scope(scope));
                assert!(!task_cancel_movable_scope(scope));
                assert!(!task_close_movable_admission(scope));
                assert!(!task_submit_movable_i64(scope, async { panic!("closed scope") }));
                assert_eq!(running_drops.load(Ordering::Relaxed), 0);
                release.send(()).unwrap();
                let deadline = Instant::now() + timeout;
                while !task_completion_is_ready(&parked_view) {
                    assert!(Instant::now() < deadline);
                    thread::yield_now();
                }
                assert!(scope.queue.state.lock().unwrap().timers.is_empty());
                assert_eq!(parked_drops.load(Ordering::Relaxed), 1);
                assert_eq!(task_take_movable_result_i64(&mut parked), Ok(Some(None)));
                13
            });
            assert_eq!(result, Some(13));
            assert_eq!(parked_drops.load(Ordering::Relaxed), 1);
            assert_eq!(running_drops.load(Ordering::Relaxed), 1);
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn returned_fiber_observes_one_cancellation_and_cleans_up_on_its_origin() {
            struct Cleanup {
                source: std::thread::ThreadId,
                view: TaskCompletion,
                local: usize,
                trace: Arc<Mutex<Vec<&'static str>>>,
            }

            impl Drop for Cleanup {
                fn drop(&mut self) {
                    assert_eq!(std::thread::current().id(), self.source);
                    assert!(!task_completion_is_ready(&self.view));
                    assert_eq!(unsafe { *current_errno().unwrap() }, 67);
                    assert_eq!(fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)),
                        Ok((self.local, 79)));
                    self.trace.lock().unwrap().push("cleanup");
                }
            }

            let source = std::thread::current().id();
            let trace = Arc::new(Mutex::new(Vec::new()));
            let captured = Arc::clone(&trace);
            let control = Arc::new(MovableFiberCancel::default());
            let owner = Arc::clone(&control);
            let (send_return, receive_return) = mpsc::channel();
            std::thread::scope(|scope| {
                let requester = scope.spawn(move || {
                    let request: MovableFiberCancelRequest = receive_return.recv().unwrap();
                    assert!(request.request_when_returned());
                    assert!(!request.request_when_returned());
                    assert!(!request.request_when_handed_off());
                });
                let result = unsafe { task_run_cancellable_movable_fiber_i64(&control, move || {
                    let view = owner.completion().unwrap();
                    let local = fiber_local_with_i64(|slot| {
                        *slot = 79;
                        std::ptr::from_mut(slot).addr()
                    }).unwrap();
                    *current_errno().unwrap() = 67;
                    let _cleanup = Cleanup {
                        source, view: view.clone(), local, trace: captured,
                    };
                    assert!(!owner.request_after_handoff());
                    assert!(task_fiber_switch_worker());
                    assert_ne!(std::thread::current().id(), source);
                    let stale = view.queue.state.lock().unwrap().slots[view.task].interval(view.task);
                    send_return.send(owner.requester().unwrap()).unwrap();
                    assert!(task_fiber_return_worker());
                    assert_eq!(std::thread::current().id(), source);
                    assert!(!task_fiber_switch_worker());
                    {
                        let mut state = view.queue.state.lock().unwrap();
                        let slot = &state.slots[view.task];
                        assert_ne!(slot.generation, stale.generation);
                        assert_eq!(slot.execution, Execution::Running { pending_wake: false });
                        assert!(!state.wake(stale));
                        assert_eq!(state.slots[view.task].execution, Execution::Running { pending_wake: false });
                    }
                    assert!(task_fiber_wait_cancel());
                    assert!(task_fiber_cancel_current());
                    None
                }) };
                assert_eq!(result, Some(None));
                requester.join().unwrap();
            });
            assert_eq!(&*trace.lock().unwrap(), &["cleanup"]);
            assert!(task_completion_is_ready(&control.completion().unwrap()));
            assert!(!control.request_after_handoff());
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn movable_fiber_returns_once_with_its_stack_and_task_locals() {
            let source = std::thread::current().id();
            let cleanup = Arc::new(Mutex::new(Vec::new()));
            let observer = Arc::clone(&cleanup);
            let result = unsafe { task_run_movable_fiber_i64(move || {
                struct Cleanup(Arc<Mutex<Vec<std::thread::ThreadId>>>);
                impl Drop for Cleanup {
                    fn drop(&mut self) {
                        assert_eq!(unsafe { *current_errno().unwrap() }, 31);
                        self.0.lock().unwrap().push(std::thread::current().id());
                    }
                }
                let _cleanup = Cleanup(observer);
                let mut value = 17i64;
                let address = std::ptr::from_mut(std::hint::black_box(&mut value)).addr();
                let errno = current_errno().unwrap();
                *errno = 31;
                let local = fiber_local_with_i64(|slot| {
                    *slot = 43;
                    std::ptr::from_mut(slot).addr()
                }).unwrap();
                assert!(!task_fiber_return_worker());
                assert!(task_fiber_switch_worker());
                assert_ne!(std::thread::current().id(), source);
                fiber_local_with_i64(|slot| {
                    assert_eq!((std::ptr::from_mut(slot).addr(), *slot), (local, 43));
                    assert!(!task_fiber_return_worker());
                    *slot = 47;
                }).unwrap();
                {
                    let _foreign = enter_foreign();
                    assert!(!task_fiber_return_worker());
                }
                assert!(task_fiber_return_worker());
                assert_eq!(std::thread::current().id(), source);
                assert!(task_fiber_yield());
                assert_eq!(std::thread::current().id(), source);
                assert_eq!(current_errno(), Some(errno));
                assert_eq!(*errno, 31);
                assert_eq!(std::ptr::from_mut(std::hint::black_box(&mut value)).addr(), address);
                assert_eq!(fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)),
                    Ok((local, 47)));
                assert!(!task_fiber_switch_worker());
                assert!(!task_fiber_return_worker());
                Some(value)
            }) };
            assert_eq!(result, Some(17));
            assert_eq!(*cleanup.lock().unwrap(), [source]);
            assert_eq!(current_errno(), None);
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn movable_fiber_switches_once_with_task_errno_and_recursive_frames() {
            struct Frame<'a>(u8, &'a Mutex<Vec<(u8, std::thread::ThreadId)>>);
            impl Drop for Frame<'_> {
                fn drop(&mut self) {
                    assert_eq!(unsafe { *current_errno().expect("active cleanup errno") }, 37);
                    self.1.lock().unwrap().push((self.0, std::thread::current().id()));
                }
            }
            #[inline(never)]
            fn descend(depth: u8, drops: &Mutex<Vec<(u8, std::thread::ThreadId)>>) -> i64 {
                let _frame = Frame(depth, drops);
                if depth != 0 {
                    return descend(depth - 1, drops) + i64::from(depth);
                }
                let source = std::thread::current().id();
                let errno = current_errno().unwrap();
                unsafe { *errno = 37 };
                let local_address = fiber_local_with_i64(|slot| {
                    *slot = 43;
                    std::ptr::from_mut(slot).addr()
                }).unwrap();
                let second_address = fiber_local_with_key_i64(FiberLocalI64Key::Secondary, |slot| {
                    *slot = 53;
                    assert!(!task_fiber_yield());
                    assert!(!task_fiber_switch_worker());
                    std::ptr::from_mut(slot).addr()
                }).unwrap();
                assert_ne!(local_address, second_address);
                for _ in 0..2 {
                    assert!(task_fiber_yield());
                    assert_eq!(std::thread::current().id(), source);
                    assert_eq!(current_errno(), Some(errno));
                    assert_eq!(unsafe { *errno }, 37);
                }
                assert!(task_fiber_switch_worker());
                assert_eq!(
                    fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)),
                    Ok((local_address, 43)),
                );
                assert_eq!(
                    fiber_local_with_key_i64(FiberLocalI64Key::Secondary, |slot| {
                        (std::ptr::from_mut(slot).addr(), *slot)
                    }),
                    Ok((second_address, 53)),
                );
                let destination = std::thread::current().id();
                assert_ne!(destination, source);
                for _ in 0..2 {
                    assert!(task_fiber_yield());
                    assert_eq!(std::thread::current().id(), destination);
                    assert_eq!(current_errno(), Some(errno));
                    assert_eq!(unsafe { *errno }, 37);
                }
                assert!(!task_fiber_switch_worker());
                7
            }

            let source = std::thread::current().id();
            let drops = Arc::new(Mutex::new(Vec::new()));
            let captured = Arc::clone(&drops);
            let result = unsafe { task_run_movable_fiber_i64(move || Some(descend(3, &captured))) };
            assert_eq!(result, Some(13));
            let drops = drops.lock().unwrap();
            let destination = drops[0].1;
            assert_ne!(destination, source);
            assert_eq!(&*drops, &[(0, destination), (1, destination), (2, destination), (3, destination)]);
            assert_eq!(current_errno(), None);
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn pinned_fiber_sleep_checks_context_and_waits_for_the_deadline() {
            assert!(!task_fiber_sleep_for(0));
            let owner = std::thread::current().id();
            let result = task_run_fiber_pair_i64(|| {
                let foreign = enter_foreign();
                assert!(!task_fiber_sleep_for(0));
                drop(foreign);
                assert_eq!(fiber_local_with_i64(|_| task_fiber_sleep_for(0)), Ok(false));
                assert!(task_fiber_sleep_for(0));
                let start = Instant::now();
                assert!(task_fiber_sleep_for(2));
                assert!(start.elapsed() >= Duration::from_millis(2));
                assert_eq!(std::thread::current().id(), owner);
                let context = unsafe { ACTIVE_TASK.get().unwrap().as_ref() };
                assert!(context.queue.state.lock().unwrap().timers.is_empty());
                Some(13)
            }, async { 17 });
            assert_eq!(result, Some(TaskPairI64 { first: 13, second: 17 }));
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn cancelled_movable_sleep_rechecks_an_early_wake_and_removes_its_timer() {
            fn armed_timer(view: &TaskCompletion, after: u64) -> ((Instant, u64), Interval) {
                let limit = Instant::now() + Duration::from_secs(5);
                loop {
                    let state = view.queue.state.lock().unwrap();
                    let slot = &state.slots[view.task];
                    assert_ne!(slot.execution, Execution::Terminal, "fiber sleep returned before cancellation");
                    if slot.execution == Execution::Waiting && slot.generation > after {
                        assert!(slot.worker == Worker::Destination);
                        assert_eq!(state.timers.len(), 1);
                        let (&key, &interval) = state.timers.iter().next().unwrap();
                        assert_eq!(interval, slot.interval(view.task));
                        return (key, interval);
                    }
                    drop(state);
                    assert!(Instant::now() < limit, "destination did not park with its timer armed");
                    std::thread::yield_now();
                }
            }

            let source = std::thread::current().id();
            let control = Arc::new(MovableFiberCancel::default());
            let (arrived, destination_arrived) = mpsc::sync_channel(0);
            std::thread::scope(|scope| {
                let requester_control = Arc::clone(&control);
                let requester = scope.spawn(move || {
                    destination_arrived.recv_timeout(Duration::from_secs(5)).unwrap();
                    let view = requester_control.completion().unwrap();
                    let (key, interval) = armed_timer(&view, 0);
                    assert!(view.queue.state.lock().unwrap().wake(interval));
                    view.queue.changed.notify_all();
                    let (rearmed, _) = armed_timer(&view, interval.generation);
                    assert_eq!(rearmed, key);
                    assert!(requester_control.request_after_handoff());
                });
                let entry_control = Arc::clone(&control);
                let entry = move || {
                    let view = entry_control.completion().unwrap();
                    let errno = current_errno().unwrap();
                    unsafe { *errno = 47 };
                    assert!(task_fiber_switch_worker());
                    let destination = std::thread::current().id();
                    assert_ne!(destination, source);
                    arrived.send(()).unwrap();
                    assert!(!task_fiber_sleep_for(u32::MAX));
                    assert_eq!(std::thread::current().id(), destination);
                    assert_eq!(current_errno(), Some(errno));
                    assert_eq!(unsafe { *errno }, 47);
                    assert!(!task_fiber_sleep_for(0));
                    assert!(view.queue.state.lock().unwrap().timers.is_empty());
                    assert!(!task_completion_is_ready(&view));
                    assert!(task_fiber_cancel_current());
                    None
                };
                let outcome = unsafe { task_run_cancellable_movable_fiber_i64(&control, entry) };
                requester.join().unwrap();
                assert_eq!(outcome, Some(None));
            });
            let view = control.completion().unwrap();
            assert!(task_completion_is_ready(&view));
            assert!(view.queue.state.lock().unwrap().timers.is_empty());
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn cancelled_movable_fiber_releases_its_frames_before_the_ready_view() {
            type Drops = Mutex<Vec<(u8, std::thread::ThreadId)>>;

            struct Frame<'a> {
                depth: u8,
                errno: *mut i32,
                view: &'a TaskCompletion,
                drops: &'a Drops,
            }

            impl Drop for Frame<'_> {
                fn drop(&mut self) {
                    assert!(!task_completion_is_ready(self.view));
                    assert_eq!(current_errno(), Some(self.errno));
                    assert_eq!(unsafe { *self.errno }, 41);
                    assert_eq!(fiber_local_with_i64(|slot| *slot), Ok(73));
                    self.drops.lock().unwrap().push((self.depth, std::thread::current().id()));
                }
            }

            #[inline(never)]
            fn descend(
                depth: u8, errno: *mut i32, view: &TaskCompletion, drops: &Drops,
                arrived: &mpsc::SyncSender<std::thread::ThreadId>,
            ) -> Option<i64> {
                let _frame = Frame { depth, errno, view, drops };
                if depth != 0 {
                    return Some(descend(depth - 1, errno, view, drops, arrived)? + i64::from(depth));
                }
                let source = std::thread::current().id();
                assert!(task_fiber_switch_worker());
                let destination = std::thread::current().id();
                assert_ne!(destination, source);
                assert_eq!(current_errno(), Some(errno));
                assert_eq!(fiber_local_with_i64(|slot| {
                    assert!(!task_fiber_wait_cancel());
                    assert!(!task_fiber_wait_cancel_forced());
                    assert!(!task_fiber_yield());
                    *slot
                }), Ok(73));
                arrived.send(destination).unwrap();
                assert!(task_fiber_wait_cancel_forced());
                assert!(task_fiber_cancel_current());
                None
            }

            let control = Arc::new(MovableFiberCancel::default());
            let drops = Arc::new(Drops::default());
            let (arrived, destination) = mpsc::sync_channel(0);
            let (result, destination) = std::thread::scope(|scope| {
                let requester_control = Arc::clone(&control);
                let requester = scope.spawn(move || {
                    let destination = destination.recv().unwrap();
                    let view = requester_control.completion().unwrap();
                    let deadline = Instant::now() + Duration::from_secs(5);
                    loop {
                        if view.queue.state.lock().unwrap().slots[view.task].execution == Execution::Waiting {
                            break;
                        }
                        assert!(Instant::now() < deadline, "destination did not park");
                        std::thread::yield_now();
                    }
                    assert!(!task_completion_is_ready(&view));
                    assert!(requester_control.request_after_handoff());
                    assert!(!requester_control.request_after_handoff());
                    destination
                });
                assert!(control.completion().is_none());
                assert!(!control.request_after_handoff());
                let entry_control = Arc::clone(&control);
                let entry_drops = Arc::clone(&drops);
                let entry = move || {
                    let view = entry_control.completion().unwrap();
                    assert!(!entry_control.request_after_handoff());
                    assert!(!task_fiber_wait_cancel());
                    let errno = current_errno().unwrap();
                    unsafe { *errno = 41 };
                    fiber_local_with_i64(|slot| {
                        assert_eq!(*slot, 0);
                        *slot = 73;
                        assert!(!task_fiber_switch_worker());
                    }).unwrap();
                    descend(3, errno, &view, &entry_drops, &arrived)
                };
                let result = unsafe { task_run_cancellable_movable_fiber_i64(&control, entry) };
                (result, requester.join().unwrap())
            });
            assert_eq!(result, Some(None));
            assert_eq!(&*drops.lock().unwrap(), &[(0, destination), (1, destination), (2, destination), (3, destination)]);
            assert!(task_completion_is_ready(&control.completion().unwrap()));
            assert!(!control.request_after_handoff());
            assert_eq!(current_errno(), None);
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn owned_movable_cancel_request_waits_for_handoff_or_settlement() {
            for transfer in [false, true] {
                let control = Arc::new(MovableFiberCancel::default());
                assert!(control.requester().is_none());
                let (send_request, receive_request) = mpsc::channel::<MovableFiberCancelRequest>();
                let (requesters_started, source_can_continue) = mpsc::sync_channel(0);
                let (outcome, accepted) = std::thread::scope(|scope| {
                    let requesters = scope.spawn(move || {
                        let request = receive_request.recv().unwrap();
                        let parallel_request = request.clone();
                        std::thread::scope(|scope| {
                            let parallel = scope.spawn(move || parallel_request.request_when_handed_off());
                            requesters_started.send(()).unwrap();
                            usize::from(request.request_when_handed_off())
                                + usize::from(parallel.join().unwrap())
                        })
                    });
                    let entry_control = Arc::clone(&control);
                    let entry = move || {
                        let request = entry_control.requester().unwrap();
                        assert!(!request.request_when_handed_off());
                        send_request.send(request).unwrap();
                        source_can_continue.recv().unwrap();
                        if !transfer {
                            return Some(19);
                        }
                        assert!(task_fiber_switch_worker());
                        assert!(!entry_control.requester().unwrap().request_when_handed_off());
                        assert!(task_fiber_wait_cancel());
                        assert!(task_fiber_cancel_current());
                        None
                    };
                    let outcome = unsafe { task_run_cancellable_movable_fiber_i64(&control, entry) };
                    (outcome, requesters.join().unwrap())
                });
                assert_eq!(accepted, usize::from(transfer));
                assert_eq!(outcome, Some(if transfer { None } else { Some(19) }));
                assert!(task_completion_is_ready(&control.completion().unwrap()));
                assert!(!task_request_movable_fiber_cancel(&control.requester().unwrap()));
            }
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn movable_fiber_ready_wait_can_skip_or_force_a_destination_yield() {
            type Trace = Mutex<Vec<(&'static str, std::thread::ThreadId)>>;

            #[inline(never)]
            fn worker_id() -> std::thread::ThreadId {
                std::thread::current().id()
            }

            fn generation(view: &TaskCompletion) -> u64 {
                let state = view.queue.state.lock().unwrap();
                let slot = &state.slots[view.task];
                assert!(slot.worker == Worker::Destination);
                assert!(slot.cancel_requested);
                slot.generation
            }

            struct Frame<'a> {
                trace: &'a Trace,
                view: &'a TaskCompletion,
                errno: *mut i32,
                local: (usize, i64),
            }

            impl Drop for Frame<'_> {
                fn drop(&mut self) {
                    assert!(!task_completion_is_ready(self.view));
                    assert_eq!(current_errno(), Some(self.errno));
                    assert_eq!(unsafe { *self.errno }, 31);
                    assert_eq!(
                        fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)),
                        Ok(self.local),
                    );
                    self.trace.lock().unwrap().push(("cleanup", worker_id()));
                }
            }

            let source = worker_id();
            for force_yield in [false, true] {
                let control = Arc::new(MovableFiberCancel::default());
                let trace = Arc::new(Trace::default());
                let (arrived, destination_running) = mpsc::channel();
                let (requested, request_ready) = mpsc::channel();
                let (outcome, requester) = std::thread::scope(|scope| {
                    let requester_control = Arc::clone(&control);
                    let requester_trace = Arc::clone(&trace);
                    let requester = scope.spawn(move || {
                        destination_running.recv().unwrap();
                        let worker = worker_id();
                        requester_trace.lock().unwrap().push(("request", worker));
                        assert!(requester_control.request_after_handoff());
                        requested.send(()).unwrap();
                        worker
                    });
                    let fiber_control = Arc::clone(&control);
                    let fiber_trace = Arc::clone(&trace);
                    let entry = move || {
                        let view = fiber_control.completion().unwrap();
                        let errno = current_errno().unwrap();
                        unsafe { *errno = 31 };
                        let local = fiber_local_with_i64(|slot| {
                            *slot = 73;
                            (std::ptr::from_mut(slot).addr(), *slot)
                        }).unwrap();
                        let _frame = Frame { trace: &fiber_trace, view: &view, errno, local };
                        fiber_trace.lock().unwrap().push(("source", worker_id()));
                        assert!(task_fiber_switch_worker());
                        let destination = worker_id();
                        fiber_trace.lock().unwrap().push(("destination", destination));
                        arrived.send(()).unwrap();
                        // Test coordination puts the same ready predicate in both paths.
                        request_ready.recv().unwrap();
                        let before = generation(&view);
                        let foreign = enter_foreign();
                        assert!(!task_fiber_wait_cancel_forced());
                        drop(foreign);
                        assert_eq!(generation(&view), before);
                        fiber_trace.lock().unwrap().push(("ready", worker_id()));
                        if force_yield {
                            assert!(task_fiber_wait_cancel_forced());
                            fiber_trace.lock().unwrap().push(("resumed", worker_id()));
                        } else {
                            assert!(task_fiber_wait_cancel());
                        }
                        assert_eq!(generation(&view), before + u64::from(force_yield));
                        assert_eq!(current_errno(), Some(errno));
                        assert_eq!(
                            fiber_local_with_i64(|slot| (std::ptr::from_mut(slot).addr(), *slot)),
                            Ok(local),
                        );
                        assert!(!task_fiber_switch_worker());
                        assert!(task_fiber_cancel_current());
                        fiber_trace.lock().unwrap().push(("observed", worker_id()));
                        None
                    };
                    let outcome = unsafe { task_run_cancellable_movable_fiber_i64(&control, entry) };
                    (outcome, requester.join().unwrap())
                });
                assert_eq!(outcome, Some(None));
                assert!(task_completion_is_ready(&control.completion().unwrap()));
                let mut trace = trace.lock().unwrap();
                trace.push(("terminal", worker_id()));
                let destination = trace[1].1;
                assert_ne!(destination, source);
                assert_ne!(requester, source);
                assert_ne!(requester, destination);
                let mut expected = vec![
                    ("source", source), ("destination", destination), ("request", requester),
                    ("ready", destination),
                ];
                if force_yield {
                    expected.push(("resumed", destination));
                }
                expected.extend([("observed", destination), ("cleanup", destination), ("terminal", source)]);
                assert_eq!(*trace, expected);
            }
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn scoped_movable_fiber_requester_does_not_run_on_refused_admission() {
            let _execution = ExecutionGuard::enter().unwrap();
            let outcome = unsafe {
                task_run_cancellable_movable_fiber_pair_i64(
                    || panic!("refused entry started"),
                    |_| panic!("request borrowed before admission"),
                )
            };
            assert_eq!(outcome, None);
        }


        #[cfg(llmlang_stackful)]
        #[test]
        fn pinned_fiber_yields_to_the_stackless_peer() {
            let phase = Cell::new(0);
            let result = task_run_fiber_pair_i64(|| {
                assert_eq!(phase.replace(1), 0);
                assert!(task_fiber_yield());
                assert_eq!(phase.replace(3), 2);
                Some(17)
            }, async {
                assert_eq!(phase.replace(2), 1);
                task_yield().await;
                assert_eq!(phase.get(), 3);
                23
            });
            assert_eq!(result, Some(TaskPairI64 { first: 17, second: 23 }));
            assert!(!task_fiber_yield());
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn pinned_fiber_cancellation_releases_frames_on_the_owner_before_settlement() {
            struct FrameDrop<'a> {
                depth: u8,
                address: *mut i32,
                owner: std::thread::ThreadId,
                drops: &'a std::cell::RefCell<Vec<u8>>,
                control: &'a TaskCancel,
            }

            impl Drop for FrameDrop<'_> {
                fn drop(&mut self) {
                    assert_eq!(std::thread::current().id(), self.owner);
                    assert_eq!(current_errno(), Some(self.address));
                    assert_eq!(unsafe { *self.address }, 37);
                    assert!(!task_completion_is_ready(&task_completion(self.control).unwrap()));
                    self.drops.borrow_mut().push(self.depth);
                }
            }

            fn descend(guard: FrameDrop<'_>, parked: &Cell<bool>) -> Option<i64> {
                if guard.depth > 0 {
                    return Some(descend(FrameDrop { depth: guard.depth - 1, ..guard }, parked)? + 1);
                }
                parked.set(true);
                assert!(task_fiber_wait_cancel());
                assert!(task_fiber_cancel_current());
                None
            }

            let first = task_cancel_new();
            let second = task_cancel_new();
            let owner = std::thread::current().id();
            let fiber_errno = Cell::new(std::ptr::null_mut());
            let parked = Cell::new(false);
            let drops = std::cell::RefCell::new(Vec::new());
            let result = task_run_cancellable_fiber_pair_i64(&first, || {
                assert!(!task_fiber_cancel_current());
                let address = current_errno().unwrap();
                unsafe { *address = 37 };
                fiber_errno.set(address);
                descend(FrameDrop { depth: 3, address, owner, drops: &drops, control: &first }, &parked)
            }, &second, async {
                assert_eq!(std::thread::current().id(), owner);
                assert!(parked.get());
                let address = current_errno().unwrap();
                assert_ne!(address, fiber_errno.get());
                unsafe { *address = 51 };
                assert!(drops.borrow().is_empty());
                let completion = task_completion(&first).unwrap();
                assert!(!task_completion_is_ready(&completion));
                assert!(task_cancel(&first));
                assert!(!task_cancel(&first));
                assert!(!task_completion_is_ready(&completion));
                task_yield().await;
                assert_eq!(&*drops.borrow(), &[0, 1, 2, 3]);
                assert!(task_completion_is_ready(&completion));
                assert_eq!(current_errno(), Some(address));
                assert_eq!(unsafe { *address }, 51);
                23
            });
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(23) }));
            assert_eq!(&*drops.borrow(), &[0, 1, 2, 3]);
            assert_eq!(current_errno(), None);
        }

        #[cfg(llmlang_stackful)]
        #[test]
        fn pinned_fiber_skips_pre_cancelled_body_and_can_return_after_a_request() {
            struct Capture<'a>(&'a Cell<u8>);

            impl Drop for Capture<'_> {
                fn drop(&mut self) {
                    assert!(current_errno().is_some());
                    self.0.set(self.0.get() + 1);
                }
            }

            let first = task_cancel_new();
            let second = task_cancel_new();
            let dropped = Cell::new(0);
            let capture = Capture(&dropped);
            assert!(task_cancel(&first));
            let result = task_run_cancellable_fiber_pair_i64(&first, move || {
                drop(capture);
                panic!("pre-cancelled fiber ran");
            }, &second, async {
                assert_eq!(dropped.get(), 1);
                23
            });
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(23) }));
            assert_eq!(dropped.get(), 1);

            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_fiber_pair_i64(&first, || {
                assert!(task_fiber_wait_cancel());
                Some(17)
            }, &second, async {
                assert!(task_cancel(&first));
                23
            });
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(17), second: Some(23) }));
        }

        #[test]
        fn movable_scope_drains_admitted_work_and_drops_refused_work_in_producer() {
            use std::sync::atomic::{AtomicUsize, Ordering};
            use std::thread;

            struct Frame {
                drops: Arc<AtomicUsize>,
                errno: Option<i32>,
            }

            impl Drop for Frame {
                fn drop(&mut self) {
                    assert_eq!(current_errno().map(|slot| unsafe { *slot }), self.errno);
                    self.drops.fetch_add(1, Ordering::Relaxed);
                }
            }

            let producer = thread::current().id();
            let dropped = Arc::new(AtomicUsize::new(0));
            let result = task_run_movable_scope_i64(|scope| {
                let accepted = Frame { drops: Arc::clone(&dropped), errno: Some(19) };
                assert!(task_submit_movable_i64(scope, async move {
                    assert_ne!(thread::current().id(), producer);
                    let frame = accepted;
                    let source = thread::current().id();
                    unsafe { *current_errno().unwrap() = 19 };
                    assert!(task_switch_worker().await);
                    assert_ne!(thread::current().id(), source);
                    task_yield().await;
                    drop(frame);
                    5
                }));
                let deadline = Instant::now() + Duration::from_secs(5);
                while scope.queue.state.lock().unwrap().outstanding != 0 {
                    assert!(Instant::now() < deadline);
                    thread::yield_now();
                }
                assert_eq!(dropped.load(Ordering::Relaxed), 1);
                assert!(task_submit_movable_i64(scope, async { 9 }));
                assert!(task_close_movable_admission(scope));
                assert!(!task_close_movable_admission(scope));
                let refused = Frame { drops: Arc::clone(&dropped), errno: None };
                assert!(!task_submit_movable_i64(scope, async move {
                    drop(refused);
                    panic!("closed admission never polls a refused future");
                }));
                7
            });
            assert_eq!(result, Some(7));
            assert_eq!(dropped.load(Ordering::Relaxed), 2);
            assert_eq!(task_run_movable_scope_i64(|_| 11), Some(11));
        }

        #[test]
        fn movable_scope_admission_races_cancel_and_join_without_losing_owned_frames() {
            use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
            use std::sync::Barrier;

            #[derive(Default)]
            struct Trace {
                polls: AtomicU8,
                task_drops: AtomicU8,
                producer_drops: AtomicU8,
            }

            struct Frame(Arc<Trace>);

            impl Drop for Frame {
                fn drop(&mut self) {
                    let drops = if current_errno().is_some() {
                        &self.0.task_drops
                    } else {
                        &self.0.producer_drops
                    };
                    drops.fetch_add(1, Relaxed);
                }
            }

            let submissions = (0..32).map(|_| Arc::new(Trace::default())).collect::<Vec<_>>();
            let start = Barrier::new(3);
            let admitted = task_run_movable_scope_i64(|scope| {
                std::thread::scope(|producers| {
                    let submit = |batch: &[Arc<Trace>]| {
                        start.wait();
                        batch.iter().map(|trace| {
                            let frame = Frame(Arc::clone(trace));
                            task_submit_movable_i64(scope, async move {
                                frame.0.polls.fetch_add(1, Relaxed);
                                assert!(task_run_movable_scope_i64(|_| panic!("reentrant executor")).is_none());
                                task_switch_worker().await;
                                drop(frame);
                                1
                            })
                        }).collect::<Vec<_>>()
                    };
                    let (first, second) = submissions.split_at(submissions.len() / 2);
                    let first = producers.spawn(move || submit(first));
                    let second = producers.spawn(move || submit(second));
                    start.wait();
                    assert!(task_cancel_movable_scope(scope));
                    assert!(!task_cancel_movable_scope(scope));
                    let admitted = first.join().unwrap().into_iter().chain(second.join().unwrap());
                    for (trace, accepted) in submissions.iter().zip(admitted) {
                        assert_eq!(trace.producer_drops.load(Relaxed), u8::from(!accepted));
                    }
                });
                7
            });
            assert_eq!(admitted, Some(7));
            for trace in &submissions {
                let task_drops = trace.task_drops.load(Relaxed);
                assert_eq!(trace.producer_drops.load(Relaxed) + task_drops, 1);
                assert!(trace.polls.load(Relaxed) <= task_drops);
            }
        }

        #[test]
        fn movable_scope_releases_both_dispatchers_when_a_poll_panics() {
            for transfer in [false, true] {
                let panic = std::panic::catch_unwind(|| {
                    task_run_movable_pair_i64(async {
                        if transfer {
                            assert!(task_switch_worker().await);
                        }
                        panic!("movable task failed");
                    }, std::future::pending());
                });
                assert_eq!(
                    panic.unwrap_err().downcast_ref::<&str>(),
                    Some(&"movable task failed"),
                );
            }
        }

        #[test]
        fn movable_task_hands_off_one_running_right_and_the_same_errno_slot() {
            use std::sync::atomic::{AtomicUsize, Ordering};
            use std::thread;

            thread_local! {
                static WORKER_TLS: Cell<i32> = const { Cell::new(0) };
            }

            struct Frame<'a>(&'a AtomicUsize);
            impl Drop for Frame<'_> {
                fn drop(&mut self) {
                    let slot = current_errno().expect("cleanup uses the active task slot");
                    assert_eq!(unsafe { *slot }, 91);
                    assert_eq!(WORKER_TLS.get(), 44);
                    self.0.fetch_add(1, Ordering::Relaxed);
                }
            }

            let source = thread::current().id();
            let dropped = AtomicUsize::new(0);
            let mut work = Box::pin(async {
                let _frame = Frame(&dropped);
                assert_eq!(thread::current().id(), source);
                assert_eq!(WORKER_TLS.get(), 17);
                let address = {
                    let slot = current_errno().unwrap();
                    assert_eq!(unsafe { *slot }, 0);
                    unsafe { *slot = 91 };
                    slot.addr()
                };
                assert!(task_switch_worker().await);
                let destination = thread::current().id();
                assert_ne!(destination, source);
                assert_eq!(WORKER_TLS.replace(44), 0);
                let slot = current_errno().unwrap();
                assert_eq!(slot.addr(), address);
                assert_eq!(unsafe { *slot }, 91);
                assert!(!task_switch_worker().await);
                task_yield().await;
                assert_eq!(thread::current().id(), destination);
                91
            });
            let mut polls = 0;
            let mut stale: Option<Waker> = None;
            WORKER_TLS.set(17);
            let result = task_run_movable_i64(poll_fn(|context| {
                polls += 1;
                if polls == 1 {
                    stale = Some(context.waker().clone());
                    context.waker().wake_by_ref();
                    context.waker().wake_by_ref();
                } else {
                    stale.as_ref().unwrap().wake_by_ref();
                }
                work.as_mut().poll(context)
            }));
            assert_eq!(result, Some(91));
            assert_eq!(polls, 3);
            assert_eq!(dropped.load(Ordering::Relaxed), 1);
            assert_eq!(WORKER_TLS.get(), 17);
            assert!(current_errno().is_none());
            assert_eq!(task_run_movable_i64(async { 25 }), Some(25));
            assert_eq!(
                task_run_pair_i64(async { i64::from(task_switch_worker().await) }, async { 3 }),
                Some(TaskPairI64 { first: 0, second: 3 }),
            );
        }

        #[test]
        fn offload_admission_is_limited_to_the_fixed_pair_destination() {
            async fn check_refused() -> i64 {
                assert!(task_switch_worker().await);
                assert!(task_offload_i64(|| 1i64).await.is_none());
                17
            }

            assert_eq!(task_run_movable_i64(check_refused()), Some(17));
            let (done, completion) = mpsc::channel();
            assert_eq!(task_run_movable_scope_i64(|scope| {
                assert!(task_submit_movable_i64(scope, async move {
                    let result = check_refused().await;
                    done.send(result).unwrap();
                    result
                }));
                23
            }), Some(23));
            assert_eq!(completion.try_recv().unwrap(), 17);
        }

        #[test]
        fn movable_ready_frame_retains_a_discarded_offload_receipt_through_cancel() {
            use std::sync::atomic::{AtomicBool, Ordering};
            use std::time::Duration;

            struct Frame {
                settled: Arc<AtomicBool>,
                dropped: Arc<AtomicBool>,
            }

            impl Drop for Frame {
                fn drop(&mut self) {
                    assert!(self.settled.load(Ordering::Acquire));
                    assert!(current_errno().is_some());
                    self.dropped.store(true, Ordering::Release);
                }
            }

            let settled = Arc::new(AtomicBool::new(false));
            let dropped = Arc::new(AtomicBool::new(false));
            let (release, gate) = mpsc::channel();
            let (returning, returned) = mpsc::channel();
            let frame = Frame { settled: Arc::clone(&settled), dropped: Arc::clone(&dropped) };
            let peer_dropped = Arc::clone(&dropped);
            let mut work = Box::pin(async move {
                assert!(task_switch_worker().await);
                let mut offload = Box::pin(task_offload_i64(move || {
                    gate.recv_timeout(Duration::from_secs(5)).unwrap();
                    settled.store(true, Ordering::Release);
                    -1
                }));
                poll_fn(|context| {
                    assert!(offload.as_mut().poll(context).is_pending());
                    Poll::Ready(())
                })
                .await;
                drop(offload);
                let context = unsafe { ACTIVE_TASK.get().unwrap().as_ref() };
                returning.send((Arc::clone(&context.queue), context.task)).unwrap();
                17
            });
            let result = task_run_movable_pair_i64(poll_fn(move |context| {
                let _frame = &frame;
                work.as_mut().poll(context)
            }), async move {
                let deadline = Instant::now() + Duration::from_secs(5);
                let (queue, task) = loop {
                    if let Ok(placement) = returned.try_recv() {
                        break placement;
                    }
                    assert!(Instant::now() < deadline);
                    task_yield().await;
                };
                loop {
                    let waiting_for_receipt = {
                        let mut state = queue.state.lock().unwrap();
                        let slot = &state.slots[task];
                        let pending = slot.execution == Execution::Waiting && slot.blocking_pending();
                        if pending {
                            // Model a cancellation request behind the already decided exit.
                            assert_eq!(state.request_cancel(task), Some(false));
                        }
                        pending
                    };
                    if waiting_for_receipt {
                        break;
                    }
                    assert!(Instant::now() < deadline);
                    task_yield().await;
                }
                assert!(!peer_dropped.load(Ordering::Acquire));
                release.send(()).unwrap();
                23
            });
            assert_eq!(result, Some(TaskPairI64 { first: 17, second: 23 }));
            assert!(dropped.load(Ordering::Acquire));
        }

        #[test]
        fn cancelled_offload_waits_for_worker_settlement() {
            use std::sync::atomic::{AtomicBool, Ordering};
            use std::time::{Duration, Instant};

            struct Frame<'a> {
                settled: Arc<AtomicBool>,
                dropped: &'a Cell<bool>,
            }
            impl Drop for Frame<'_> {
                fn drop(&mut self) {
                    assert!(self.settled.load(Ordering::Acquire));
                    self.dropped.set(true);
                }
            }

            let first = task_cancel_new();
            let second = task_cancel_new();
            let entered = Arc::new(AtomicBool::new(false));
            let settled = Arc::new(AtomicBool::new(false));
            let (release, gate) = mpsc::channel();
            let dropped = Cell::new(false);
            let frame = Frame { settled: Arc::clone(&settled), dropped: &dropped };
            let worker_entered = Arc::clone(&entered);
            let outcomes = task_run_cancellable_pair_i64(&first, async move {
                let _frame = frame;
                let _ = task_offload_i64(move || {
                    worker_entered.store(true, Ordering::Release);
                    gate.recv_timeout(Duration::from_secs(5)).unwrap();
                    settled.store(true, Ordering::Release);
                    -1
                }).await;
                panic!("cancelled task should only settle");
            }, &second, async {
                let deadline = Instant::now() + Duration::from_secs(5);
                while !entered.load(Ordering::Acquire) {
                    assert!(Instant::now() < deadline);
                    task_yield().await;
                }
                assert!(task_cancel(&first));
                task_yield().await;
                assert!(!dropped.get());
                release.send(()).unwrap();
                17
            });
            assert_eq!(outcomes, Some(TaskPairOutcomeI64 { first: None, second: Some(17) }));
            assert!(dropped.get());
        }

        #[test]
        fn stale_receipt_does_not_finish_a_later_offload() {
            let mut state = State::new(1);
            let interval = state.dispatch().unwrap();
            let earlier = state.start_blocking(interval.task).unwrap();
            state.finish_blocking(interval.task, earlier, None);
            assert_eq!(state.blocking_receipt(interval.task, earlier), Poll::Ready(None));
            let current = state.start_blocking(interval.task).unwrap();
            assert_ne!(earlier, current);
            assert!(!state.finish_blocking(interval.task, earlier, None));
            assert_eq!(state.blocking_receipt(interval.task, current), Poll::Pending);
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn dispatcher_keeps_live_grant_and_lifts_affinity_ineligible_group_on_return() {
            use crate::heavy_policy::Policy;
            use std::num::{NonZeroU32, NonZeroU64};

            let mut state = heavy_dispatch_state();
            let lane = state.heavy_lane.as_mut().unwrap();
            lane.policy = Some(HeavyPolicy::new(
                Policy::FairShare(NonZeroU64::new(10).unwrap()),
                // Exercise the dispatcher ceiling independently of policy capacity.
                NonZeroU32::new(2).unwrap(),
                [(0, NonZeroU32::MIN), (1, NonZeroU32::new(3).unwrap())].into_iter().collect(),
            ).unwrap());
            state.slots[1].policy_group = 1;
            let both = [Worker::Source as usize, Worker::Destination as usize].into_iter().collect();
            let source_only = [Worker::Source as usize].into_iter().collect();
            let first = state.dispatch_policy_on(Worker::Source, &both).unwrap();
            assert!(state.start_cpu(first, Some(0)));
            assert!(state.request_quantum_pause(first, Some(10)));
            assert!(state.dispatch_policy_on(Worker::Destination, &both).is_none());
            assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, Some(10)).is_some());

            let next = state.dispatch_policy_on(Worker::Source, &source_only).unwrap();
            assert!(state.start_cpu(next, Some(100)));
            assert!(state.request_quantum_pause(next, Some(110)));
            assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, Some(120)).is_none());
            assert!(state.commit_dispatch(next, DispatchEnd::Quantum, None, Some(120)).is_some());
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(lane.policy.as_ref().unwrap().committed_service(1), Some(0));
            assert_eq!(lane.charged_cpu_ns, 30);

            let returned = state.dispatch_policy_on(Worker::Destination, &both).unwrap();
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(lane.policy.as_ref().unwrap().committed_service(1), Some(90));
            assert_eq!(lane.charged_cpu_ns, 30);
            // This worker has its own clock origin, below the source's
            // last finish. Only samples from the same worker are ordered.
            assert!(state.start_cpu(returned, Some(0)));
            state.begin_cleanup(returned);
            assert!(state.commit_dispatch(returned, DispatchEnd::Terminal, None, Some(13)).is_some());
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(lane.policy.as_ref().unwrap().committed_service(1), Some(103));
            assert_eq!(lane.charged_cpu_ns, 43);
            assert_eq!(lane.live, 0);

            let failed = state.dispatch_policy_on(Worker::Source, &source_only).unwrap();
            assert!(state.start_cpu(failed, Some(400)));
            assert!(state.request_quantum_pause(failed, Some(411)));
            let token = state.slots[failed.task].permit.unwrap().policy_grant.unwrap();
            assert!(state.commit_dispatch(failed, DispatchEnd::Quantum, None, None).is_some());
            let lane = state.heavy_lane.as_ref().unwrap();
            assert!(lane.clock_failed);
            assert_eq!(lane.live, 0);
            assert_eq!(lane.charged_cpu_ns, 43);
            let policy = lane.policy.as_ref().unwrap();
            assert_eq!(policy.committed_service(0), Some(30));
            assert_eq!(policy.quantum_expired(token, 11), Err(crate::heavy_policy::PolicyError::UnknownGrant));
        }

        fn heavy_dispatch_state() -> State {
            let mut state = State::new(0);
            state.heavy_lane = Some(HeavyLane {
                limit: 1.try_into().unwrap(),
                max_outstanding: std::num::NonZeroU32::new(2).unwrap(),
                quantum_cpu_ns: Some(10.try_into().unwrap()),
                live: 0,
                charged_cpu_ns: 0,
                clock_failed: false,
                drain_on_clock_failure: false,
                #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
                policy: None,
            });
            state.admit_task(true);
            state.admit_task(true);
            state.slots[1].worker = Worker::Destination;
            state
        }

        #[derive(Default)]
        struct FakeCpuClock(Cell<u64>);

        impl FakeCpuClock {
            fn sample(&self) -> Option<u64> {
                Some(self.0.get())
            }

            fn advance(&self, cpu_ns: u64) {
                self.0.set(self.0.get() + cpu_ns);
            }
        }

        #[test]
        fn heavy_shutdown_before_first_dispatch_closes_admission() {
            let mut state = heavy_dispatch_state();
            state.heavy_lane.as_mut().unwrap().max_outstanding = std::num::NonZeroU32::new(3).unwrap();
            state.admission_open = true;
            let queue = Queue::with_state(state);
            assert!(queue.cancel_admitted_tasks());
            assert!(!queue.cancel_admitted_tasks());
            let mut state = queue.state.lock().unwrap();
            assert!(state.try_admit_task(true).is_none());
            assert_eq!(state.outstanding, 2);
            for worker in [Worker::Destination, Worker::Source] {
                let i = state.dispatch_on(worker).unwrap();
                assert!(i.cancel_requested);
                assert!(state.start_cpu(i, Some(20)));
                state.begin_cleanup(i);
                state.settle(i, Some(23));
                assert!(state.try_admit_task(true).is_none());
            }
            assert_eq!(state.outstanding, 0);
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!((lane.live, lane.charged_cpu_ns), (0, 6));
        }

        #[test]
        fn heavy_lane_excludes_ordinary_poll_and_cleanup_on_same_worker() {
            let mut state = heavy_dispatch_state();
            state.admit();
            state.runnable.swap(0, 2);
            let ordinary = state.dispatch().unwrap();
            assert!(!ordinary.heavy);
            assert!(state.dispatch().is_none());
            let other = state.dispatch_on(Worker::Destination).unwrap();
            assert!(state.start_cpu(other, Some(1)));
            assert!(state.request_quantum_pause(other, Some(11)));
            state.finish_pending(other, DispatchEnd::Quantum, None, Some(12));
            state.begin_cleanup(ordinary);
            assert!(state.dispatch().is_none());
            state.settle(ordinary, None);
            assert_eq!(state.dispatch().unwrap().task, 0);
        }

        #[cfg(llmlang_heavy_policy_probe)]
        #[test]
        fn heavy_fair_share_excludes_peer_occupied_workers_until_handoff() {
            use crate::heavy_policy::Policy;
            use std::num::NonZeroU32;
            let mut state = heavy_dispatch_state();
            state.policy_workers = Some([Worker::Source as usize, Worker::Destination as usize]
                .into_iter().collect());
            state.heavy_lane.as_mut().unwrap().policy = Some(HeavyPolicy::new(
                Policy::FairShare(10.try_into().unwrap()), NonZeroU32::MIN,
                [(0, NonZeroU32::MIN), (1, NonZeroU32::MIN)].into_iter().collect(),
            ).unwrap());
            state.slots[1].policy_group = 1;
            state.admit();
            state.slots[2].worker = Worker::Destination;
            state.runnable.swap(1, 2);
            let peer = state.dispatch_on(Worker::Destination).unwrap();
            assert_eq!(peer.task, 2);
            for start in [0, 20] {
                let i = state.dispatch().unwrap();
                assert!(state.start_cpu(i, Some(start)));
                assert!(state.request_quantum_pause(i, Some(start + 10)));
                state.finish_pending(i, DispatchEnd::Quantum, None, Some(start + 20));
                if start == 0 {
                    state.begin_cleanup(peer);
                }
            }
            state.settle(peer, None);
            let resumed = state.dispatch_on(Worker::Destination).unwrap();
            assert_eq!(resumed.task, 1);
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(lane.policy.as_ref().unwrap().committed_service(1), Some(40));
            assert_eq!((lane.charged_cpu_ns, lane.live), (40, 1));
            assert!(state.start_cpu(resumed, Some(0)));
            state.begin_cleanup(resumed);
            state.settle(resumed, Some(4));
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!((lane.charged_cpu_ns, lane.live), (44, 0));
            assert_eq!(lane.policy.as_ref().unwrap().committed_service(1), Some(44));
        }

        #[test]
        fn heavy_capacity_reopens_only_after_terminal_cleanup() {
            let mut state = heavy_dispatch_state();
            state.admission_open = true;
            for worker in [Worker::Source, Worker::Destination] {
                let running = state.dispatch_on(worker).unwrap();
                assert!(state.start_cpu(running, Some(10)));
                state.finish_pending(running, DispatchEnd::Wait, None, Some(12));
            }
            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 0);
            assert!(state.try_admit_task(true).is_none());
            assert!(state.runnable.is_empty());
            assert_eq!(state.request_cancel(0), Some(true));
            assert!(state.try_admit_task(true).is_none());
            let cleanup = state.dispatch().unwrap();
            assert!(state.start_cpu(cleanup, Some(50)));
            state.begin_cleanup(cleanup);
            assert!(state.try_admit_task(true).is_none());
            assert_eq!((state.outstanding, state.slots.len()), (2, 2));
            state.settle(cleanup, Some(57));
            state.admit();
            assert_eq!(state.try_admit_task(true), Some(()));
            assert!(state.try_admit_task(true).is_none());
            assert_eq!((state.outstanding, state.slots.len()), (3, 4));
            assert_eq!(state.runnable, [2, 3]);
            assert_eq!(state.heavy_lane.unwrap().charged_cpu_ns, 11);
        }

        #[test]
        fn heavy_invalid_or_closed_lane_refuses_admission_without_enqueuing() {
            let mut state = State::new(0);
            assert!(state.try_admit_task(true).is_none());
            let mut lane = heavy_dispatch_state().heavy_lane.unwrap();
            lane.limit = 3.try_into().unwrap();
            state.heavy_lane = Some(lane);
            assert!(state.try_admit_task(true).is_none());
            assert!(state.slots.is_empty() && state.runnable.is_empty());
            state.heavy_lane.as_mut().unwrap().limit = 1.try_into().unwrap();
            state.try_admit_task(true).unwrap();
            let active = state.dispatch().unwrap();
            assert!(state.try_admit_task(true).is_none());
            state.admission_open = true;
            assert!(!state.start_cpu(active, None));
            assert!(state.try_admit_task(true).is_none());
            assert_eq!(state.outstanding, 1);
            assert_eq!(state.heavy_lane.unwrap().live, 1);
        }

        #[test]
        fn heavy_unstarted_or_misclassified_sample_cannot_fault_or_rotate_a_grant() {
            let mut state = heavy_dispatch_state();
            let first = state.dispatch().unwrap();
            assert!(!state.request_quantum_pause(first, None));
            assert!(!state.heavy_lane.as_ref().unwrap().clock_failed);
            let ordinary = Interval { heavy: false, ..first };
            assert!(!state.start_cpu(ordinary, None));
            assert!(state.start_cpu(first, Some(30)));
            assert!(!state.request_quantum_pause(ordinary, Some(60)));
            assert!(!state.request_quantum_pause(first, Some(39)));
            assert!(state.request_quantum_pause(first, Some(40)));
            let wrong = Interval { worker: Worker::Destination, ..first };
            assert!(state.commit_dispatch(wrong, DispatchEnd::Quantum, None, Some(45)).is_none());
            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
            assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, Some(42)).is_some());
            assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, Some(45)).is_none());
            assert_eq!(state.heavy_lane.unwrap().charged_cpu_ns, 12);
        }

        #[test]
        fn heavy_busy_worker_cannot_take_a_second_slot_or_ordinary_work() {
            for drain in [false, true] {
                let mut state = heavy_dispatch_state();
                state.heavy_lane.as_mut().unwrap().limit = 2.try_into().unwrap();
                state.heavy_lane.as_mut().unwrap().max_outstanding = std::num::NonZeroU32::new(3).unwrap();
                state.admit_task(true);
                state.admit();
                let first = state.dispatch().unwrap();
                assert!(state.start_cpu(first, Some(100)));
                assert!(state.request_quantum_pause(first, Some(110)));
                assert_eq!(state.request_cancel(first.task), Some(false));
                let lane = state.heavy_lane.as_mut().unwrap();
                lane.clock_failed = drain;
                lane.drain_on_clock_failure = drain;
                assert!(state.dispatch().is_none());
                let second = state.dispatch_on(Worker::Destination).unwrap();
                assert_eq!(state.heavy_lane.as_ref().unwrap().live, 2);
                assert_eq!(state.start_cpu(second, Some(0)), !drain);
                assert!(state.dispatch().is_none());
                assert_eq!(state.runnable.len(), 2);
                assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, Some(113)).is_some());
                let third = state.dispatch().unwrap();
                assert_eq!(third.task, 2);
                assert_eq!(state.start_cpu(third, Some(200)), !drain);
                state.begin_cleanup(third);
                assert!(state.dispatch().is_none());
                assert!(state.commit_dispatch(third, DispatchEnd::Terminal, None, Some(205)).is_some());
                assert_eq!(state.dispatch().unwrap().task, 3);
                assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
                state.begin_cleanup(second);
                assert!(state.commit_dispatch(second, DispatchEnd::Terminal, None, Some(10)).is_some());
                let lane = state.heavy_lane.unwrap();
                assert_eq!(lane.live, 0);
                assert_eq!(lane.clock_failed, drain);
                assert_eq!(lane.charged_cpu_ns, if drain { 13 } else { 28 });
            }
        }

        #[test]
        fn heavy_pause_keeps_grant_through_wake_and_cancel() {
            // Both orderings linearize under the same state lock in production.
            for cancel_first in [false, true] {
                let mut state = heavy_dispatch_state();
                let clock = FakeCpuClock::default();
                let first = state.dispatch().unwrap();
                assert!(state.dispatch_on(Worker::Destination).is_none());
                assert!(state.start_cpu(first, clock.sample()));

                clock.advance(9);
                assert!(!state.request_quantum_pause(first, clock.sample()));
                assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, clock.sample()).is_none());
                clock.advance(1);
                assert!(state.request_quantum_pause(first, clock.sample()));
                assert!(!state.request_quantum_pause(first, clock.sample()));
                if cancel_first {
                    assert_eq!(state.request_cancel(first.task), Some(false));
                }
                assert!(!state.wake(first));
                assert!(!state.wake(first));
                if !cancel_first {
                    assert_eq!(state.request_cancel(first.task), Some(false));
                }
                assert_eq!(state.request_cancel(first.task), None);
                assert!(state.dispatch_on(Worker::Destination).is_none());
                assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);

                clock.advance(4);
                assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, clock.sample()).is_some());
                assert!(state.commit_dispatch(first, DispatchEnd::Quantum, None, clock.sample()).is_none());
                let peer = state.dispatch_on(Worker::Destination).unwrap();
                assert!(state.start_cpu(peer, clock.sample()));
                assert!(state.dispatch().is_none());
                assert_eq!(state.runnable.iter().copied().collect::<Vec<_>>(), [first.task]);

                clock.advance(2);
                state.begin_cleanup(peer);
                assert!(state.dispatch().is_none());
                assert!(state.commit_dispatch(peer, DispatchEnd::Terminal, None, clock.sample()).is_some());
                let cleanup = state.dispatch().unwrap();
                assert!(cleanup.cancel_requested);
                assert_ne!(cleanup.generation, first.generation);
                assert!(state.start_cpu(cleanup, clock.sample()));
                assert!(!state.request_quantum_pause(first, None));
                assert!(state.commit_dispatch(first, DispatchEnd::Wait, None, None).is_none());
                assert!(!state.wake(first));
                assert!(state.commit_dispatch(cleanup, DispatchEnd::Terminal, None, clock.sample()).is_none());
                state.begin_cleanup(cleanup);
                assert!(state.commit_dispatch(first, DispatchEnd::Terminal, None, None).is_none());
                clock.advance(3);
                assert!(state.commit_dispatch(cleanup, DispatchEnd::Terminal, None, clock.sample()).is_some());
                assert!(state.commit_dispatch(cleanup, DispatchEnd::Terminal, None, clock.sample()).is_none());
                let lane = state.heavy_lane.unwrap();
                assert_eq!(lane.live, 0);
                assert_eq!(lane.charged_cpu_ns, 19);
                assert!(!lane.clock_failed);
                assert_eq!(state.outstanding, 0);
            }
        }

        #[test]
        fn heavy_wait_releases_after_handoff_and_reacquires_for_cancelled_cleanup() {
            let mut state = heavy_dispatch_state();
            state.admit();
            let clock = FakeCpuClock::default();
            let first = state.dispatch().unwrap();
            assert!(state.start_cpu(first, clock.sample()));
            // An ordinary dispatch on an eligible worker does not need a heavy grant.
            state.slots[2].worker = Worker::Destination;
            let ordinary = state.dispatch_on(Worker::Destination).unwrap();
            assert_eq!(ordinary.task, 2);
            state.begin_cleanup(ordinary);
            state.settle(ordinary, None);

            clock.advance(2);
            let wrong_worker = Interval { worker: Worker::Destination, ..first };
            assert!(!state.request_quantum_pause(wrong_worker, None));
            assert!(state.commit_dispatch(wrong_worker, DispatchEnd::Wait, None, None).is_none());
            assert!(state.dispatch_on(Worker::Destination).is_none());
            assert!(state.commit_dispatch(first, DispatchEnd::Wait, None, clock.sample()).is_some());
            assert_eq!(state.slots[first.task].execution, Execution::Waiting);
            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 0);

            // Time spent parked is excluded, even when the same worker resumes the task.
            clock.advance(100);
            assert_eq!(state.request_cancel(first.task), Some(true));
            assert!(!state.wake(first));
            let resumed = state.dispatch().unwrap();
            assert!(resumed.cancel_requested);
            assert!(state.start_cpu(resumed, clock.sample()));
            assert!(state.dispatch_on(Worker::Destination).is_none());
            clock.advance(4);
            state.begin_cleanup(resumed);
            assert!(state.commit_dispatch(resumed, DispatchEnd::Terminal, None, clock.sample()).is_some());
            assert_eq!(state.heavy_lane.as_ref().unwrap().charged_cpu_ns, 6);
            assert!(state.dispatch_on(Worker::Destination).is_some());
        }

        #[test]
        fn heavy_clock_failure_keeps_the_live_grant_until_dispatcher_return() {
            let mut state = heavy_dispatch_state();
            let first = state.dispatch().unwrap();
            assert!(state.start_cpu(first, Some(20)));
            assert!(!state.request_quantum_pause(first, Some(19)));
            assert!(state.heavy_lane.as_ref().unwrap().clock_failed);
            assert_eq!(state.heavy_lane.as_ref().unwrap().live, 1);
            assert!(state.dispatch_on(Worker::Destination).is_none());
            state.begin_cleanup(first);
            assert!(state.commit_dispatch(first, DispatchEnd::Terminal, None, Some(21)).is_some());
            let lane = state.heavy_lane.as_ref().unwrap();
            assert_eq!(lane.live, 0);
            assert_eq!(lane.charged_cpu_ns, 0);
            assert!(state.dispatch_on(Worker::Destination).is_none());
        }

        #[test]
        fn early_late_duplicate_and_stale_wakes() {
            let mut state = State::new(2);
            let first = state.dispatch().unwrap();
            assert!(!state.wake(first));
            assert!(!state.wake(first));
            state.finish_pending(first, DispatchEnd::Wait, None, None);
            let second = state.dispatch().unwrap();
            state.finish_pending(second, DispatchEnd::Wait, None, None);
            let resumed = state.dispatch().unwrap();
            assert_eq!(resumed.task, first.task);
            assert!(!state.wake(first));
            assert!(state.wake(second));
            assert!(!state.wake(second));
            state.finish_pending(resumed, DispatchEnd::Wait, None, None);
            let next = state.dispatch().unwrap();
            assert_eq!(next.task, second.task);
            assert!(!state.wake(second));
            state.begin_cleanup(next);
            state.settle(next, None);
            assert!(!state.wake(next));
            assert!(state.dispatch().is_none());
            assert!(state.wake(resumed));
            let final_interval = state.dispatch().unwrap();
            state.begin_cleanup(final_interval);
            state.settle(final_interval, None);
            assert_eq!(state.outstanding, 0);
            assert!(state.dispatch().is_none());
        }

        #[test]
        fn ready_result_cannot_be_requeued() {
            let mut state = State::new(1);
            let interval = state.dispatch().unwrap();
            state.wake(interval);
            state.begin_cleanup(interval);
            state.settle(interval, None);
            assert!(!state.wake(interval));
            assert_eq!(state.outstanding, 0);
            assert!(state.dispatch().is_none());
        }

        #[test]
        fn completion_wait_rechecks_readiness_and_replaces_the_old_waker() {
            use std::sync::atomic::{AtomicUsize, Ordering};

            struct Probe(Arc<Queue>, AtomicUsize);
            impl Wake for Probe {
                fn wake(self: Arc<Self>) {
                    assert!(self.0.state.try_lock().is_ok());
                    self.1.fetch_add(1, Ordering::Relaxed);
                }
            }

            let queue = Queue::new(1);
            let interval = queue.next().unwrap();
            let view = TaskCompletion {
                queue: Arc::clone(&queue),
                task: interval.task,
            };
            let mut wait = std::pin::pin!(task_completion_wait(&view));
            let first = Arc::new(Probe(Arc::clone(&queue), AtomicUsize::new(0)));
            let old_waker = Waker::from(Arc::clone(&first));
            assert!(wait.as_mut().poll(&mut Context::from_waker(&old_waker)).is_pending());
            old_waker.wake_by_ref();

            let current = Arc::new(Probe(Arc::clone(&queue), AtomicUsize::new(0)));
            let new_waker = Waker::from(Arc::clone(&current));
            queue.state.lock().unwrap().begin_cleanup(interval);
            let mut context = Context::from_waker(&new_waker);
            assert!(wait.as_mut().poll(&mut context).is_pending());
            queue.settle(interval, None);
            assert_eq!(first.1.load(Ordering::Relaxed), 1);
            assert_eq!(current.1.load(Ordering::Relaxed), 1);
            assert!(wait.as_mut().poll(&mut context).is_ready());
            assert!(std::pin::pin!(task_completion_wait(&view)).poll(&mut context).is_ready());
        }

        #[test]
        fn cancelling_completion_waiter_detaches_it_and_leaves_result_with_executor() {
            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async {
                    task_yield().await;
                    let completion = task_completion(&first).unwrap();
                    let waiter_count = || {
                        completion.queue.state.lock().unwrap().slots[completion.task]
                            .completion_waiters
                            .len()
                    };
                    assert_eq!(waiter_count(), 1);
                    assert!(task_cancel(&second));
                    task_yield().await;
                    assert_eq!(waiter_count(), 0);
                    14
                },
                &second,
                async {
                    task_completion_wait(&task_completion(&first).unwrap()).await;
                    99
                },
            );
            assert_eq!(
                result,
                Some(TaskPairOutcomeI64 {
                    first: Some(14),
                    second: None,
                })
            );
        }

        #[test]
        fn completion_deadline_rechecks_a_ready_target_before_expiration() {
            let queue = Queue::new(2);
            let waiter = queue.next().unwrap();
            let view = TaskCompletion {
                queue: Arc::clone(&queue),
                task: 1,
            };
            let expires = Instant::now() + Duration::from_secs(60);
            let mut wait = CompletionWait {
                completion: &view,
                registration: None,
                deadline: Some(TaskDeadline {
                    queue: Arc::clone(&queue),
                    task: waiter.task,
                    expires,
                    timer: None,
                }),
            };
            let context = Context::from_waker(Waker::noop());
            assert_eq!(wait.poll(&context, || expires), Poll::Ready(false));
            assert!(wait.poll(&context, Instant::now).is_pending());
            let mut state = queue.state.lock().unwrap();
            state.finish_pending(waiter, DispatchEnd::Wait, None, None);
            let target = state.dispatch().unwrap();
            assert!(state.wake(waiter));
            let resumed = state.dispatch().unwrap();
            assert_ne!(resumed.generation, waiter.generation);
            drop(state);
            assert!(wait.poll(&context, Instant::now).is_pending());
            let mut state = queue.state.lock().unwrap();
            state.finish_pending(resumed, DispatchEnd::Wait, None, None);
            state.wake_expired(expires);
            assert!(state.timers.is_empty());
            assert_eq!(state.dispatch().unwrap().task, waiter.task);
            state.begin_cleanup(target);
            assert_eq!(state.settle(target, None).len(), 1);
            drop(state);
            assert_eq!(wait.poll(&context, || expires), Poll::Ready(true));
        }

        #[test]
        fn timed_completion_wait_parks_until_the_executor_deadline() {
            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async {
                    let completion = task_completion(&second).unwrap();
                    assert!(!task_completion_wait_for(&completion, 10).await);
                    assert!(!task_completion_is_ready(&completion));
                    14
                },
                &second,
                async {
                    let completion = task_completion(&first).unwrap();
                    task_completion_wait(&completion).await;
                    assert!(task_completion_wait_for(&completion, 0).await);
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    99
                },
            );
            assert_eq!(
                result,
                Some(TaskPairOutcomeI64 {
                    first: Some(14),
                    second: Some(99)
                })
            );
        }

        #[test]
        fn cancelling_timed_wait_removes_its_timer_and_keeps_the_target_result() {
            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async {
                    task_completion_wait_for(&task_completion(&second).unwrap(), 60_000).await;
                    panic!("cancelled waiter resumed");
                },
                &second,
                async {
                    let completion = task_completion(&first).unwrap();
                    assert_eq!(completion.queue.state.lock().unwrap().timers.len(), 1);
                    assert!(task_cancel(&first));
                    task_yield().await;
                    assert!(task_completion_is_ready(&completion));
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    99
                },
            );
            assert_eq!(
                result,
                Some(TaskPairOutcomeI64 {
                    first: None,
                    second: Some(99)
                })
            );
        }

        #[test]
        fn serialized_local_executor_runs_a_peer_while_a_task_sleeps() {
            async fn trace_polls(
                task: impl Future<Output = i64>,
                name: &'static str,
                active: &Cell<bool>,
                trace: &RefCell<Vec<(&'static str, Poll<()>)>>,
            ) -> i64 {
                let mut task = std::pin::pin!(task);
                poll_fn(|context| {
                    assert!(!active.replace(true), "local task polls overlapped");
                    let result = task.as_mut().poll(context);
                    assert!(active.replace(false));
                    trace.borrow_mut().push((name, result.map(|_| ())));
                    result
                })
                .await
            }

            let sleeper = task_cancel_new();
            let peer = task_cancel_new();
            let active = Cell::new(false);
            let trace = RefCell::new(Vec::new());
            let result = task_run_cancellable_pair_i64(
                &sleeper,
                trace_polls(
                    async {
                        task_sleep_for(0).await;
                        task_sleep_for(u32::MAX).await;
                        panic!("cancelled sleeper resumed");
                    },
                    "sleeper",
                    &active,
                    &trace,
                ),
                &peer,
                trace_polls(
                    async {
                        let completion = task_completion(&sleeper).unwrap();
                        assert!(!task_completion_is_ready(&completion));
                        assert_eq!(completion.queue.state.lock().unwrap().timers.len(), 1);
                        assert!(task_cancel(&sleeper));
                        task_completion_wait(&completion).await;
                        assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                        41
                    },
                    "peer",
                    &active,
                    &trace,
                ),
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(41) }));
            assert!(!active.get());
            assert_eq!(trace.into_inner(), [
                ("sleeper", Poll::Pending),
                ("peer", Poll::Pending),
                ("peer", Poll::Ready(())),
            ]);
        }

        #[test]
        fn task_mutex_rechecks_a_false_wake_and_releases_a_cancelled_owner() {
            let mutex = task_mutex_i64(7);
            let owner = task_cancel_new();
            let peer = task_cancel_new();
            let acquired = Cell::new(false);
            let result = task_run_cancellable_pair_i64(
                &owner,
                async {
                    let mut guard = mutex.lock().await;
                    guard.with(|value| *value = 17);
                    task_yield().await;
                    assert_eq!(mutex.waiters.borrow().len(), 1);
                    mutex.wake_next();
                    task_yield().await;
                    assert_eq!(mutex.waiters.borrow().len(), 1);
                    assert!(!acquired.get());
                    assert!(mutex.value.try_borrow_mut().is_err());
                    assert!(task_cancel(&owner));
                    task_yield().await;
                    panic!("cancelled owner resumed");
                },
                &peer,
                async {
                    task_mutex_with_i64(&mutex, |value| {
                        acquired.set(true);
                        assert!(task_completion_is_ready(&task_completion(&owner).unwrap()));
                        assert_eq!(*value, 17);
                        *value = 29;
                        31
                    }).await
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(31) }));
            assert!(mutex.waiters.borrow().is_empty());
            assert_eq!(*mutex.value.borrow(), 29);
        }

        #[test]
        fn task_mutex_cancelled_front_waiter_wakes_its_successor() {
            use std::sync::atomic::{AtomicUsize, Ordering};

            struct CountWake(AtomicUsize);
            impl Wake for CountWake {
                fn wake(self: Arc<Self>) {
                    self.0.fetch_add(1, Ordering::Relaxed);
                }
            }

            let mutex = TaskMutexI64::new(47);
            let mut initial = TaskMutexAcquireI64 { mutex: &mutex, waiter: None };
            let ready = Context::from_waker(Waker::noop());
            let Poll::Ready(guard) = initial.poll(&ready) else {
                panic!("an unlocked mutex must be ready");
            };
            let first_wakes = Arc::new(CountWake(AtomicUsize::new(0)));
            let second_wakes = Arc::new(CountWake(AtomicUsize::new(0)));
            let first_waker = Waker::from(Arc::clone(&first_wakes));
            let second_waker = Waker::from(Arc::clone(&second_wakes));
            let first_context = Context::from_waker(&first_waker);
            let second_context = Context::from_waker(&second_waker);
            let mut first = TaskMutexAcquireI64 { mutex: &mutex, waiter: None };
            let mut second = TaskMutexAcquireI64 { mutex: &mutex, waiter: None };
            assert!(first.poll(&first_context).is_pending());
            assert!(second.poll(&second_context).is_pending());

            drop(guard);
            assert_eq!(first_wakes.0.load(Ordering::Relaxed), 1);
            assert_eq!(second_wakes.0.load(Ordering::Relaxed), 0);
            let mut newcomer = TaskMutexAcquireI64 { mutex: &mutex, waiter: None };
            assert!(newcomer.poll(&ready).is_pending());
            drop(first);
            assert_eq!(second_wakes.0.load(Ordering::Relaxed), 1);
            let Poll::Ready(mut guard) = second.poll(&second_context) else {
                panic!("the successor must acquire the released payload");
            };
            guard.with(|value| assert_eq!(*value, 47));
            drop(newcomer);
            drop(guard);
            assert!(mutex.waiters.borrow().is_empty());
        }

        #[test]
        fn task_condition_rechecks_the_predicate_after_a_false_notification() {
            let condition = TaskConditionI64::new(0);
            let checks = Cell::new(0);
            let consumed = Cell::new(false);
            let result = task_run_pair_i64(
                condition.wait_while(
                    |value| {
                        assert!(condition.mutex.value.try_borrow_mut().is_err());
                        checks.set(checks.get() + 1);
                        *value == 0
                    },
                    |value| {
                        consumed.set(true);
                        std::mem::take(value)
                    },
                ),
                async {
                    assert_eq!(checks.get(), 1);
                    assert_eq!(condition.waiters.borrow().len(), 1);
                    condition.notify_all();
                    task_yield().await;
                    assert_eq!(checks.get(), 2);
                    assert!(!consumed.get());
                    assert_eq!(condition.waiters.borrow().len(), 1);
                    condition.with(|value| { *value = 47; 0 }).await;
                    condition.notify_all();
                    53
                },
            );
            assert_eq!(result, Some(TaskPairI64 { first: 47, second: 53 }));
            assert_eq!(checks.get(), 3);
            assert!(consumed.get());
            assert_eq!(*condition.mutex.value.borrow(), 0);
            assert!(condition.waiters.borrow().is_empty());
        }

        #[test]
        fn task_condition_cancel_after_notify_leaves_the_payload() {
            let condition = TaskConditionI64::new(0);
            let waiter = task_cancel_new();
            let publisher = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &waiter,
                condition.wait_while(|value| *value == 0, |_| panic!("cancelled waiter consumed work")),
                &publisher,
                async {
                    assert_eq!(condition.waiters.borrow().len(), 1);
                    let completion = task_completion(&waiter).unwrap();
                    condition.with(|value| { *value = 61; 0 }).await;
                    condition.notify_all();
                    assert!(task_cancel(&waiter));
                    task_completion_wait(&completion).await;
                    assert!(condition.waiters.borrow().is_empty());
                    assert!(condition.mutex.waiters.borrow().is_empty());
                    condition.wait_while(|value| *value == 0, std::mem::take).await
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(61) }));
            assert_eq!(*condition.mutex.value.borrow(), 0);
        }

        #[test]
        fn task_condition_keeps_early_notifications_and_removes_pending_listeners() {
            let condition = TaskConditionI64::new(0);
            let mut context = Context::from_waker(Waker::noop());
            let mut pending = condition.listen();
            let mut unpolled = condition.listen();
            let mut cancelled = condition.listen();
            assert!(Pin::new(&mut pending).poll(&mut context).is_pending());
            assert!(Pin::new(&mut cancelled).poll(&mut context).is_pending());
            drop(cancelled);
            assert_eq!(condition.waiters.borrow().len(), 2);

            condition.notify_all();
            assert!(Pin::new(&mut pending).poll(&mut context).is_ready());
            assert!(Pin::new(&mut unpolled).poll(&mut context).is_ready());
            assert!(condition.waiters.borrow().is_empty());

            let mut later = condition.listen();
            assert!(Pin::new(&mut later).poll(&mut context).is_pending());
            drop(later);
            assert!(condition.waiters.borrow().is_empty());
        }

        #[test]
        fn task_condition_notify_one_skips_an_unsatisfied_waiter_in_fifo_order() {
            let condition = task_condition_i64(0);
            let mut context = Context::from_waker(Waker::noop());
            let mut first = Box::pin(task_condition_wait_while_i64(
                &condition, |value| *value != 7, |_| panic!("the first predicate was unsatisfied"),
            ));
            let mut second = Box::pin(task_condition_wait_while_i64(
                &condition, |value| *value == 0, std::mem::take,
            ));
            assert!(first.as_mut().poll(&mut context).is_pending());
            assert!(second.as_mut().poll(&mut context).is_pending());
            let mut publisher = Box::pin(task_condition_with_i64(&condition, |value| { *value = 9; 9 }));
            assert_eq!(publisher.as_mut().poll(&mut context), Poll::Ready(9));

            task_condition_notify_one_i64(&condition);
            assert!(second.as_mut().poll(&mut context).is_pending());
            assert!(first.as_mut().poll(&mut context).is_pending());
            assert_eq!(second.as_mut().poll(&mut context), Poll::Ready(9));
            assert_eq!(*condition.mutex.value.borrow(), 0);
            assert_eq!(condition.waiters.borrow().len(), 1);
            drop(first);
            assert!(condition.waiters.borrow().is_empty());
        }

        #[test]
        fn task_condition_notify_one_transfers_on_cancel_before_lock_reacquisition() {
            let condition = task_condition_i64(0);
            let mut context = Context::from_waker(Waker::noop());
            let mut first = Box::pin(task_condition_wait_while_i64(
                &condition, |value| *value == 0, |_| panic!("cancelled listener consumed work"),
            ));
            let mut second = Box::pin(task_condition_wait_while_i64(
                &condition, |value| *value == 0, std::mem::take,
            ));
            assert!(first.as_mut().poll(&mut context).is_pending());
            assert!(second.as_mut().poll(&mut context).is_pending());
            let mut lock = Box::pin(condition.mutex.lock());
            let Poll::Ready(mut guard) = lock.as_mut().poll(&mut context) else {
                panic!("both listeners release the guard while parked");
            };
            guard.with(|value| *value = 13);
            task_condition_notify_one_i64(&condition);
            assert!(first.as_mut().poll(&mut context).is_pending());
            assert_eq!(condition.mutex.waiters.borrow().len(), 1);
            drop(first);
            assert!(condition.mutex.waiters.borrow().is_empty());
            assert!(second.as_mut().poll(&mut context).is_pending());
            assert_eq!(condition.mutex.waiters.borrow().len(), 1);
            assert_eq!(guard.with(|value| *value), 13);
            drop(guard);
            assert_eq!(second.as_mut().poll(&mut context), Poll::Ready(13));
            assert!(condition.mutex.waiters.borrow().is_empty());
            assert!(condition.waiters.borrow().is_empty());
        }

        #[test]
        fn task_condition_notify_one_never_credits_a_later_listener() {
            let condition = task_condition_i64(0);
            let mut context = Context::from_waker(Waker::noop());
            task_condition_notify_one_i64(&condition);
            let mut first = condition.listen();
            assert!(Pin::new(&mut first).poll(&mut context).is_pending());
            task_condition_notify_one_i64(&condition);
            let mut later = condition.listen();
            assert!(Pin::new(&mut first).poll(&mut context).is_ready());
            drop(first);
            assert!(Pin::new(&mut later).poll(&mut context).is_pending());
            task_condition_notify_all_i64(&condition);
            assert!(Pin::new(&mut later).poll(&mut context).is_ready());
            assert!(condition.waiters.borrow().is_empty());
        }

        #[test]
        fn channel_send_and_sender_closure_wake_the_receiver() {
            let TaskChannelI64 { mut sender, mut receiver } = task_channel_i64();
            let result = task_run_pair_i64(
                async move {
                    assert_eq!(task_channel_receive_i64(&mut receiver).await, Some(41));
                    assert_eq!(
                        task_channel_receive_for_i64(&mut receiver, u32::MAX).await,
                        TaskChannelReceiveOutcomeI64::Closed,
                    );
                    43
                },
                async move {
                    assert_eq!(task_channel_send_i64(&mut sender, 41, 0).await, Ok(()));
                    task_yield().await;
                    47
                },
            );
            assert_eq!(result, Some(TaskPairI64 { first: 43, second: 47 }));
        }

        #[derive(Debug)]
        struct OwnedChannelToken<'a> {
            value: Box<i64>,
            drops: &'a Cell<usize>,
        }

        impl<'a> OwnedChannelToken<'a> {
            fn new(value: i64, drops: &'a Cell<usize>) -> Self {
                Self { value: Box::new(value), drops }
            }
        }

        impl Drop for OwnedChannelToken<'_> {
            fn drop(&mut self) {
                self.drops.set(self.drops.get() + 1);
            }
        }

        #[test]
        fn owned_channel_try_send_returns_the_value_and_wakes_only_on_delivery() {
            use std::sync::atomic::{AtomicUsize, Ordering};

            struct CountWake(AtomicUsize);

            impl Wake for CountWake {
                fn wake(self: Arc<Self>) {
                    self.0.fetch_add(1, Ordering::Relaxed);
                }
            }

            let buffered_drops = Cell::new(0);
            let unsent_drops = Cell::new(0);
            let value = OwnedChannelToken::new(7, &buffered_drops);
            let unsent = OwnedChannelToken::new(13, &unsent_drops);
            let value_address = std::ptr::from_ref(value.value.as_ref());
            let unsent_address = std::ptr::from_ref(unsent.value.as_ref());
            let TaskChannel { mut sender, mut receiver } = TaskChannel::new();
            let wakes = Arc::new(CountWake(AtomicUsize::new(0)));
            let waker = Waker::from(Arc::clone(&wakes));
            let mut context = Context::from_waker(&waker);
            let mut waiting = Box::pin(receiver.receive());
            assert!(waiting.as_mut().poll(&mut context).is_pending());

            sender.try_send(value).unwrap();
            assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
            let Err(TaskChannelTrySendError::Full(returned)) = sender.try_send(unsent) else {
                panic!("a full channel must return the unsent token");
            };
            assert!(std::ptr::eq(returned.value.as_ref(), unsent_address));
            assert_eq!(wakes.0.load(Ordering::Relaxed), 1);

            let Poll::Ready(Some(delivered)) = waiting.as_mut().poll(&mut context) else {
                panic!("the receiver must read the delivered token");
            };
            assert!(std::ptr::eq(delivered.value.as_ref(), value_address));
            drop(waiting);
            assert!(receiver.close().is_none());
            let Err(TaskChannelTrySendError::Closed(returned)) = sender.try_send(returned) else {
                panic!("a closed channel must return the unsent token");
            };
            assert!(std::ptr::eq(returned.value.as_ref(), unsent_address));
            assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
            assert_eq!((buffered_drops.get(), unsent_drops.get()), (0, 0));
            drop((delivered, returned));
            assert_eq!((buffered_drops.get(), unsent_drops.get()), (1, 1));
        }

        #[test]
        fn owned_channel_timeout_returns_the_original_allocation() {
            let buffered_drops = Cell::new(0);
            let timed_out_drops = Cell::new(0);
            let token = OwnedChannelToken::new(17, &timed_out_drops);
            let original = std::ptr::from_ref(token.value.as_ref());
            let TaskChannel { mut sender, mut receiver } = TaskChannel::new();
            let sending = task_cancel_new();
            let receiving = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &sending,
                async {
                    sender.send(OwnedChannelToken::new(11, &buffered_drops), 0).await.unwrap();
                    let Err(TaskChannelSendError::TimedOut(returned)) = sender.send(token, 10).await else {
                        panic!("a timed-out send must return its unsent token");
                    };
                    assert!(std::ptr::eq(returned.value.as_ref(), original));
                    assert_eq!(timed_out_drops.get(), 0);
                    drop(returned);
                    17
                },
                &receiving,
                async {
                    let completion = task_completion(&sending).unwrap();
                    task_completion_wait(&completion).await;
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    let retained = receiver.receive().await.unwrap();
                    assert_eq!(*retained.value, 11);
                    assert_eq!(buffered_drops.get(), 0);
                    assert!(receiver.close().is_none());
                    11
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(17), second: Some(11) }));
            assert_eq!((buffered_drops.get(), timed_out_drops.get()), (1, 1));
        }

        #[test]
        fn owned_channel_close_returns_the_pending_and_buffered_allocations() {
            let buffered_drops = Cell::new(0);
            let closed_drops = Cell::new(0);
            let buffered = OwnedChannelToken::new(23, &buffered_drops);
            let pending = OwnedChannelToken::new(29, &closed_drops);
            let buffered_address = std::ptr::from_ref(buffered.value.as_ref());
            let pending_address = std::ptr::from_ref(pending.value.as_ref());
            let TaskChannel { mut sender, mut receiver } = TaskChannel::new();
            let result = task_run_pair_i64(
                async {
                    sender.send(buffered, 0).await.unwrap();
                    let Err(TaskChannelSendError::Closed(returned)) = sender.send(pending, u32::MAX).await else {
                        panic!("closing the receiver must return the pending token");
                    };
                    assert!(std::ptr::eq(returned.value.as_ref(), pending_address));
                    assert_eq!(closed_drops.get(), 0);
                    29
                },
                async {
                    assert!(receiver.slot.borrow().sender_waker.is_some());
                    let reclaimed = receiver.close().unwrap();
                    assert!(std::ptr::eq(reclaimed.value.as_ref(), buffered_address));
                    assert_eq!(buffered_drops.get(), 0);
                    assert!(receiver.close().is_none());
                    23
                },
            );
            assert_eq!(result, Some(TaskPairI64 { first: 29, second: 23 }));
            assert_eq!((buffered_drops.get(), closed_drops.get()), (1, 1));
        }

        #[test]
        fn owned_channel_cancel_after_wake_drops_only_the_unsent_token() {
            let buffered_drops = Cell::new(0);
            let cancelled_drops = Cell::new(0);
            let TaskChannel { mut sender, mut receiver } = TaskChannel::new();
            let sending = task_cancel_new();
            let receiving = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &sending,
                async {
                    sender.send(OwnedChannelToken::new(31, &buffered_drops), 0).await.unwrap();
                    let _ = sender.send(OwnedChannelToken::new(37, &cancelled_drops), u32::MAX).await;
                    panic!("cancelled send resumed");
                },
                &receiving,
                async {
                    let completion = task_completion(&sending).unwrap();
                    assert_eq!(completion.queue.state.lock().unwrap().timers.len(), 1);
                    let retained = receiver.receive().await.unwrap();
                    assert_eq!(*retained.value, 31);
                    assert!(task_cancel(&sending));
                    task_completion_wait(&completion).await;
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    assert!(receiver.slot.borrow().sender_waker.is_none());
                    assert_eq!((buffered_drops.get(), cancelled_drops.get()), (0, 1));
                    assert!(receiver.close().is_none());
                    31
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(31) }));
            assert_eq!((buffered_drops.get(), cancelled_drops.get()), (1, 1));
        }

        #[test]
        fn channel_timeout_returns_undelivered_value_and_keeps_buffer() {
            let TaskChannelI64 { mut sender, mut receiver } = task_channel_i64();
            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async move {
                    assert_eq!(task_channel_send_i64(&mut sender, 7, 0).await, Ok(()));
                    assert_eq!(
                        task_channel_send_i64(&mut sender, 9, 10).await,
                        Err(TaskChannelSendErrorI64::TimedOut(9)),
                    );
                    11
                },
                &second,
                async {
                    let completion = task_completion(&first).unwrap();
                    task_completion_wait(&completion).await;
                    assert!(receiver.slot.borrow().sender_waker.is_none());
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    assert_eq!(task_channel_receive_i64(&mut receiver).await, Some(7));
                    assert_eq!(task_channel_receive_i64(&mut receiver).await, None);
                    13
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(11), second: Some(13) }));
        }

        #[test]
        fn channel_vacancy_wins_over_the_send_deadline() {
            let TaskChannelI64 { mut sender, mut receiver } = task_channel_i64();
            let queue = Queue::new(1);
            let interval = queue.next().unwrap();
            sender.slot.borrow_mut().value = Some(7);
            let before = Instant::now();
            let expires = before + Duration::from_secs(1);
            let context = Context::from_waker(Waker::noop());
            let mut send = TaskChannelSend {
                sender: &mut sender,
                value: Some(9),
                deadline: TaskDeadline {
                    queue: Arc::clone(&queue),
                    task: interval.task,
                    expires,
                    timer: None,
                },
            };
            assert!(send.poll(&context, before).is_pending());
            let mut receive = TaskChannelReceive { receiver: &mut receiver, deadline: None };
            assert_eq!(receive.poll(&context, Instant::now), Poll::Ready(TaskChannelReceiveOutcomeI64::Value(7)));
            assert_eq!(send.poll(&context, expires), Poll::Ready(Ok(())));
            drop(send);
            assert!(queue.state.lock().unwrap().timers.is_empty());
            assert_eq!(receive.poll(&context, Instant::now), Poll::Ready(TaskChannelReceiveOutcomeI64::Value(9)));
        }

        #[test]
        fn channel_receive_prefers_a_buffered_value_and_then_closure_to_timeout() {
            use TaskChannelReceiveOutcome::{Closed, Value};
            let TaskChannelI64 { sender, mut receiver } = task_channel_i64();
            let queue = Queue::new(1);
            let interval = queue.next().unwrap();
            let before = Instant::now();
            let expires = before + Duration::from_secs(1);
            let context = Context::from_waker(Waker::noop());
            let deadline = || TaskDeadline {
                queue: Arc::clone(&queue),
                task: interval.task,
                expires,
                timer: None,
            };
            let mut receive = TaskChannelReceive {
                receiver: &mut receiver, deadline: Some(deadline()),
            };
            assert!(receive.poll(&context, || before).is_pending());
            sender.slot.borrow_mut().value = Some(19);
            drop(sender);
            assert_eq!(receive.poll(&context, || expires), Poll::Ready(Value(19)));
            drop(receive);
            assert!(queue.state.lock().unwrap().timers.is_empty());
            let mut closed = TaskChannelReceive {
                receiver: &mut receiver, deadline: Some(deadline()),
            };
            assert_eq!(closed.poll(&context, || expires), Poll::Ready(Closed));
        }

        #[test]
        fn channel_receive_parks_until_the_executor_deadline() {
            use TaskChannelReceiveOutcome::TimedOut;
            let TaskChannelI64 { mut sender, mut receiver } = task_channel_i64();
            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async {
                    assert_eq!(task_channel_receive_for_i64(&mut receiver, 10).await, TimedOut);
                    11
                },
                &second,
                async {
                    let completion = task_completion(&first).unwrap();
                    task_completion_wait(&completion).await;
                    assert!(sender.slot.borrow().receiver_waker.is_none());
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    assert_eq!(task_channel_send_i64(&mut sender, 19, 0).await, Ok(()));
                    23
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(11), second: Some(23) }));
            assert_eq!(task_channel_close_i64(&mut receiver), Some(19));
        }

        #[test]
        fn channel_receiver_close_wakes_pending_send_and_reclaims_buffer() {
            let TaskChannelI64 { mut sender, mut receiver } = task_channel_i64();
            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async move {
                    assert_eq!(task_channel_send_i64(&mut sender, 7, 0).await, Ok(()));
                    assert_eq!(
                        task_channel_send_i64(&mut sender, 9, u32::MAX).await,
                        Err(TaskChannelSendErrorI64::Closed(9)),
                    );
                    17
                },
                &second,
                async {
                    let completion = task_completion(&first).unwrap();
                    let wake = receiver.slot.borrow().sender_waker.clone().unwrap();
                    wake.wake();
                    task_yield().await;
                    assert!(receiver.slot.borrow().sender_waker.is_some());
                    assert_eq!(task_channel_close_i64(&mut receiver), Some(7));
                    assert_eq!(task_channel_receive_i64(&mut receiver).await, None);
                    task_completion_wait(&completion).await;
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    19
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(17), second: Some(19) }));
        }

        #[test]
        fn channel_cancellation_removes_pending_send_and_receive() {
            let TaskChannelI64 { mut sender, mut receiver } = task_channel_i64();
            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async {
                    assert_eq!(task_channel_send_i64(&mut sender, 7, 0).await, Ok(()));
                    let _ = task_channel_send_i64(&mut sender, 9, u32::MAX).await;
                    panic!("cancelled sender resumed");
                },
                &second,
                async {
                    let completion = task_completion(&first).unwrap();
                    assert!(receiver.slot.borrow().sender_waker.is_some());
                    assert_eq!(completion.queue.state.lock().unwrap().timers.len(), 1);
                    // Free capacity and wake the sender, then cancel before its next poll.
                    assert_eq!(task_channel_receive_i64(&mut receiver).await, Some(7));
                    assert!(task_cancel(&first));
                    task_completion_wait(&completion).await;
                    assert!(receiver.slot.borrow().sender_waker.is_none());
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    assert!(receiver.slot.borrow().value.is_none());
                    23
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(23) }));

            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async {
                    let _ = task_channel_receive_for_i64(&mut receiver, u32::MAX).await;
                    panic!("cancelled receiver resumed");
                },
                &second,
                async {
                    let completion = task_completion(&first).unwrap();
                    assert!(sender.slot.borrow().receiver_waker.is_some());
                    assert_eq!(completion.queue.state.lock().unwrap().timers.len(), 1);
                    assert!(task_cancel(&first));
                    task_completion_wait(&completion).await;
                    assert!(sender.slot.borrow().receiver_waker.is_none());
                    assert!(completion.queue.state.lock().unwrap().timers.is_empty());
                    assert_eq!(task_channel_send_i64(&mut sender, 29, 0).await, Ok(()));
                    31
                },
            );
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: None, second: Some(31) }));
            assert_eq!(task_channel_close_i64(&mut receiver), Some(29));
        }

        #[test]
        fn external_wake_after_park_and_false_notifications() {
            let queue = Queue::new(1);
            let interval = queue.next().unwrap();
            queue.state.lock().unwrap().finish_pending(interval, DispatchEnd::Wait, None, None);
            queue.changed.notify_one();
            let remote_queue = Arc::downgrade(&queue);
            let worker = std::thread::spawn(move || {
                let waker = Waker::from(Arc::new(Registration {
                    queue: remote_queue,
                    interval,
                }));
                waker.wake_by_ref();
                waker.wake_by_ref();
            });
            let resumed = queue.next().unwrap();
            assert_eq!(resumed.task, interval.task);
            assert_ne!(resumed.generation, interval.generation);
            worker.join().unwrap();
            {
                let mut state = queue.state.lock().unwrap();
                state.begin_cleanup(resumed);
                state.settle(resumed, None);
            }
            assert!(queue.next().is_none());
        }

        #[test]
        fn pending_future_resumes_on_owner_after_remote_wake() {
            use std::sync::atomic::{AtomicBool, Ordering};
            let owner = std::thread::current().id();
            let ready = Arc::new(AtomicBool::new(false));
            let (send, receive) = std::sync::mpsc::channel::<Waker>();
            let published = Arc::clone(&ready);
            let worker = std::thread::spawn(move || {
                let waker = receive.recv().unwrap();
                published.store(true, Ordering::Release);
                waker.wake();
            });
            let pending = poll_fn(|context| {
                assert_eq!(std::thread::current().id(), owner);
                if ready.load(Ordering::Acquire) {
                    Poll::Ready(41)
                } else {
                    send.send(context.waker().clone()).unwrap();
                    Poll::Pending
                }
            });
            let result = task_run_pair_i64(pending, async {
                assert_eq!(std::thread::current().id(), owner);
                51
            });
            assert_eq!(
                result,
                Some(TaskPairI64 {
                    first: 41,
                    second: 51
                })
            );
            worker.join().unwrap();
        }

        #[test]
        fn errno_stays_with_each_task_through_yield_and_cleanup() {
            struct CheckCleanup {
                address: *mut i32,
                value: i32,
            }

            impl Drop for CheckCleanup {
                fn drop(&mut self) {
                    assert_eq!(current_errno(), Some(self.address));
                    assert_eq!(unsafe { *self.address }, self.value);
                }
            }

            async fn nested(address: *mut i32) {
                assert_eq!(current_errno(), Some(address));
                task_yield().await;
                assert_eq!(current_errno(), Some(address));
            }

            async fn check(value: i32, sibling: &Cell<Option<*mut i32>>) -> i64 {
                let address = current_errno().unwrap();
                assert_eq!(unsafe { *address }, 0);
                if let Some(other) = sibling.replace(Some(address)) {
                    assert_ne!(other, address);
                }
                let cleanup = CheckCleanup { address, value };
                unsafe {
                    *address = value;
                }
                nested(address).await;
                assert_eq!(unsafe { *address }, value);
                drop(cleanup);
                i64::from(value)
            }

            let addresses = Cell::new(None);
            assert!(current_errno().is_none());
            assert_eq!(
                task_run_pair_i64(check(9, &addresses), check(11, &addresses)),
                Some(TaskPairI64 {
                    first: 9,
                    second: 11
                }),
            );
            assert!(current_errno().is_none());

            let first = task_cancel_new();
            let second = task_cancel_new();
            let result = task_run_cancellable_pair_i64(
                &first,
                async {
                    let address = current_errno().unwrap();
                    let _cleanup = CheckCleanup { address, value: 27 };
                    unsafe {
                        *address = 27;
                    }
                    task_yield().await;
                    panic!("cancelled computation resumed")
                },
                &second,
                async {
                    assert_eq!(unsafe { *current_errno().unwrap() }, 0);
                    assert!(task_cancel(&first));
                    7
                },
            );
            assert_eq!(
                result,
                Some(TaskPairOutcomeI64 {
                    first: None,
                    second: Some(7)
                })
            );
            assert!(current_errno().is_none());
        }

        #[test]
        fn pre_cancelled_frame_only_drops_its_capture() {
            struct Capture<'a>(&'a Cell<u64>);
            impl Drop for Capture<'_> {
                fn drop(&mut self) {
                    self.0.set(self.0.get() + 1);
                }
            }

            let first = task_cancel_new();
            let second = task_cancel_new();
            let dropped = Cell::new(0);
            let capture = Capture(&dropped);
            assert!(task_cancel(&first));
            let result = task_run_cancellable_pair_i64(
                &first,
                async move {
                    drop(capture);
                    panic!("pre-cancelled body ran")
                },
                &second,
                async {
                    assert_eq!(dropped.get(), 1);
                    9
                },
            );
            assert_eq!(
                result,
                Some(TaskPairOutcomeI64 {
                    first: None,
                    second: Some(9)
                })
            );
            assert!(!task_cancel(&first));
            assert!(!task_cancel(&second));
            assert!(!task_cancel_requested(&second));
        }

        #[test]
        fn parked_frame_settles_after_cancellation_and_drop() {
            struct Parked<'a> {
                control: &'a TaskCancel,
                entered: &'a Cell<bool>,
                dropped: &'a Cell<bool>,
            }
            impl Future for Parked<'_> {
                type Output = i64;
                fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<i64> {
                    assert!(!self.entered.replace(true));
                    Poll::Pending
                }
            }
            impl Drop for Parked<'_> {
                fn drop(&mut self) {
                    let completion = task_completion(self.control).unwrap();
                    assert!(!task_completion_is_ready(&completion));
                    assert!(!self.dropped.replace(true));
                }
            }

            let first = task_cancel_new();
            let second = task_cancel_new();
            assert!(task_completion(&first).is_none());
            assert!(task_completion(&second).is_none());
            let (entered, dropped) = (Cell::new(false), Cell::new(false));
            let parked = Parked {
                control: &first,
                entered: &entered,
                dropped: &dropped,
            };
            let result = task_run_cancellable_pair_i64(&first, parked, &second, async {
                assert!(entered.get());
                let completion = task_completion(&first).unwrap();
                let observer = completion.clone();
                assert!(!task_completion_is_ready(&completion));
                assert!(task_cancel(&first));
                assert!(!task_cancel(&first));
                assert!(!task_completion_is_ready(&observer));
                assert!(!dropped.get());
                task_completion_wait(&completion).await;
                assert!(dropped.get());
                assert!(task_completion_is_ready(&completion));
                assert!(task_completion_is_ready(&observer));
                11
            });
            assert_eq!(
                result,
                Some(TaskPairOutcomeI64 {
                    first: None,
                    second: Some(11)
                })
            );
            assert!(task_completion_is_ready(&task_completion(&first).unwrap()));
            assert!(task_completion_is_ready(&task_completion(&second).unwrap()));
        }

        #[test]
        fn request_during_cleanup_keeps_the_return_value() {
            struct Ready<'a>(&'a TaskCancel, &'a Cell<bool>);
            impl Future for Ready<'_> {
                type Output = i64;
                fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<i64> {
                    Poll::Ready(22)
                }
            }
            impl Drop for Ready<'_> {
                fn drop(&mut self) {
                    assert!(task_cancel(self.0));
                    assert!(!task_cancel(self.0));
                    self.1.set(true);
                }
            }

            let first = task_cancel_new();
            let second = task_cancel_new();
            let dropped = Cell::new(false);
            assert_eq!(
                task_run_cancellable_pair_i64(&first, async { 0 }, &first, async { 1 }),
                None
            );
            let result =
                task_run_cancellable_pair_i64(&first, Ready(&first, &dropped), &second, async {
                    assert!(dropped.get());
                    assert!(task_cancel_requested(&first));
                    assert!(task_cancel(&second));
                    33
                });
            assert_eq!(
                result,
                Some(TaskPairOutcomeI64 {
                    first: Some(22),
                    second: Some(33)
                })
            );
            let fresh = task_cancel_new();
            assert_eq!(
                task_run_cancellable_pair_i64(&fresh, async { 8 }, &second, async { 9 }),
                None
            );
            assert!(fresh.target.get().is_none());
        }

        #[test]
        fn completed_frame_is_dropped_before_next_dispatch() {
            struct Ready<'a>(&'a Cell<bool>);
            impl Future for Ready<'_> {
                type Output = i64;
                fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<i64> {
                    Poll::Ready(11)
                }
            }
            impl Drop for Ready<'_> {
                fn drop(&mut self) {
                    self.0.set(true);
                }
            }
            let dropped = Cell::new(false);
            let result = task_run_pair_i64(Ready(&dropped), async {
                assert!(dropped.get());
                22
            });
            assert_eq!(
                result,
                Some(TaskPairI64 {
                    first: 11,
                    second: 22
                })
            );
        }

        #[test]
        fn drop_and_foreign_guards_preserve_execution_boundary() {
            struct CheckDrop<'a>(&'a Cell<u64>);
            impl Drop for CheckDrop<'_> {
                fn drop(&mut self) {
                    self.0.set(self.0.get() + 1);
                }
            }

            let dropped = Cell::new(0);
            let owned = CheckDrop(&dropped);
            let cold = async move {
                drop(owned);
                1
            };
            assert_eq!(dropped.get(), 0);
            let foreign = enter_foreign();
            let nested = enter_foreign();
            drop(nested);
            assert_eq!(task_run_pair_i64(cold, async { 2 }), None);
            assert_eq!(dropped.get(), 1);
            drop(foreign);
            let Some(result) = task_run_pair_i64(
                async {
                    let local = CheckDrop(&dropped);
                    task_yield().await;
                    assert_eq!(task_run_pair_i64(async { 4 }, async { 5 }), None);
                    drop(local);
                    8
                },
                async { 3 },
            ) else {
                panic!("ordinary entry must run")
            };
            assert_eq!(
                result,
                TaskPairI64 {
                    first: 8,
                    second: 3
                }
            );
            assert_eq!(dropped.get(), 2);
        }
    }
}
