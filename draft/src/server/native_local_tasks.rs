// Hosted local execution of cold stackless computations.

mod __llmlang_local_tasks {
    use std::cell::{Cell, OnceCell, UnsafeCell};
    use std::collections::{BTreeMap, VecDeque};
    use std::future::{poll_fn, Future};
    use std::pin::Pin;
    use std::ptr::NonNull;
    use std::sync::{Arc, Condvar, Mutex, Weak};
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

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Execution {
        Runnable,
        Running { pending_wake: bool },
        Waiting,
        Cleaning,
        Terminal,
    }

    struct Slot {
        generation: u64,
        execution: Execution,
        cancel_requested: bool,
        completion_waiters: BTreeMap<u64, Waker>,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct Interval {
        task: usize,
        generation: u64,
        cancel_requested: bool,
    }

    struct State {
        slots: Vec<Slot>,
        runnable: VecDeque<usize>,
        outstanding: usize,
        next_completion_wait: u64,
        timers: BTreeMap<(Instant, u64), Interval>,
        next_timer: u64,
    }

    impl State {
        fn new(count: usize) -> Self {
            Self {
                slots: (0..count)
                    .map(|_| Slot {
                        generation: 0,
                        execution: Execution::Runnable,
                        cancel_requested: false,
                        completion_waiters: BTreeMap::new(),
                    })
                    .collect(),
                runnable: (0..count).collect(),
                outstanding: count,
                next_completion_wait: 0,
                timers: BTreeMap::new(),
                next_timer: 0,
            }
        }

        fn dispatch(&mut self) -> Option<Interval> {
            let task = self.runnable.pop_front()?;
            let slot = &mut self.slots[task];
            assert_eq!(slot.execution, Execution::Runnable);
            slot.generation = slot
                .generation
                .checked_add(1)
                .expect("wait generation exhausted");
            slot.execution = Execution::Running {
                pending_wake: false,
            };
            Some(Interval {
                task,
                generation: slot.generation,
                cancel_requested: slot.cancel_requested,
            })
        }

        // Return whether a parked task became newly runnable.
        fn wake(&mut self, interval: Interval) -> bool {
            let slot = &mut self.slots[interval.task];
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
            slot.cancel_requested = true;
            if slot.execution == Execution::Waiting {
                slot.execution = Execution::Runnable;
                self.runnable.push_back(task);
                return Some(true);
            }
            Some(false)
        }

        fn running_slot(&mut self, interval: Interval) -> &mut Slot {
            let slot = &mut self.slots[interval.task];
            assert_eq!(slot.generation, interval.generation);
            assert!(matches!(slot.execution, Execution::Running { .. }));
            slot
        }

        fn finish_pending(&mut self, interval: Interval) {
            let slot = self.running_slot(interval);
            let requeue = slot.cancel_requested
                || slot.execution == (Execution::Running { pending_wake: true });
            slot.execution = if requeue {
                Execution::Runnable
            } else {
                Execution::Waiting
            };
            if requeue {
                self.runnable.push_back(interval.task);
            }
        }

        fn begin_cleanup(&mut self, interval: Interval) {
            self.running_slot(interval).execution = Execution::Cleaning;
        }

        fn settle(&mut self, interval: Interval) -> BTreeMap<u64, Waker> {
            let slot = &mut self.slots[interval.task];
            assert_eq!(slot.generation, interval.generation);
            assert_eq!(slot.execution, Execution::Cleaning);
            slot.execution = Execution::Terminal;
            self.outstanding -= 1;
            std::mem::take(&mut slot.completion_waiters)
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
    }

    impl Queue {
        fn new(count: usize) -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new(State::new(count)),
                changed: Condvar::new(),
            })
        }

        fn next(&self) -> Option<Interval> {
            let mut state = self.state.lock().unwrap();
            loop {
                if !state.timers.is_empty() {
                    state.wake_expired(Instant::now());
                }
                if let Some(interval) = state.dispatch() {
                    return Some(interval);
                }
                if state.outstanding == 0 {
                    return None;
                }
                state = if let Some((&(deadline, _), _)) = state.timers.first_key_value() {
                    self.changed
                        .wait_timeout(state, deadline.saturating_duration_since(Instant::now()))
                        .unwrap()
                        .0
                } else {
                    self.changed.wait(state).unwrap()
                };
            }
        }

        fn settle(&self, interval: Interval) {
            let waiters = self.state.lock().unwrap().settle(interval);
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

    pub fn task_completion(control: &TaskCancel) -> Option<TaskCompletion> {
        control.target.get().cloned()
    }

    pub fn task_completion_is_ready(completion: &TaskCompletion) -> bool {
        completion.queue.state.lock().unwrap().slots[completion.task].execution
            == Execution::Terminal
    }

    struct CompletionWait<'a> {
        completion: &'a TaskCompletion,
        registration: Option<u64>,
        deadline: Option<CompletionDeadline>,
    }

    struct CompletionDeadline {
        queue: Arc<Queue>,
        task: usize,
        expires: Instant,
        timer: Option<u64>,
    }

    impl CompletionDeadline {
        fn arm(&mut self) {
            let mut state = self.queue.state.lock().unwrap();
            let slot = &state.slots[self.task];
            let interval = Interval {
                task: self.task,
                generation: slot.generation,
                cancel_requested: slot.cancel_requested,
            };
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
    }

    impl Drop for CompletionDeadline {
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

    pub async fn task_completion_wait(completion: &TaskCompletion) {
        let mut wait = CompletionWait {
            completion,
            registration: None,
            deadline: None,
        };
        poll_fn(|context| wait.poll(context, Instant::now)).await;
    }

    pub async fn task_completion_wait_for(completion: &TaskCompletion, timeout_ms: u32) -> bool {
        let context = ACTIVE_TASK
            .get()
            .expect("timed wait requires the local executor");
        // The active interval guard keeps the context alive during this poll.
        let context = unsafe { context.as_ref() };
        let mut wait = CompletionWait {
            completion,
            registration: None,
            deadline: Some(CompletionDeadline {
                queue: Arc::clone(&context.queue),
                task: context.task,
                expires: Instant::now() + Duration::from_millis(u64::from(timeout_ms)),
                timer: None,
            }),
        };
        poll_fn(|context| wait.poll(context, Instant::now)).await
    }

    pub fn task_cancel(control: &TaskCancel) -> bool {
        if control.requested.get() {
            return false;
        }
        if let Some(target) = control.target.get() {
            let queue = &target.queue;
            let enqueued = queue.state.lock().unwrap().request_cancel(target.task);
            let Some(enqueued) = enqueued else {
                return false;
            };
            if enqueued {
                queue.changed.notify_one();
            }
        }
        control.requested.set(true);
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
                    queue.changed.notify_one();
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
        errno: UnsafeCell<i32>,
        queue: Arc<Queue>,
        task: usize,
        #[cfg(llmlang_stackful)]
        cancellation: Option<TaskCompletion>,
    }

    struct ActiveTask<'a> {
        previous: Option<NonNull<TaskContext>>,
        _context: &'a TaskContext,
    }

    impl TaskContext {
        fn enter(&self) -> ActiveTask<'_> {
            ActiveTask {
                previous: ACTIVE_TASK.replace(Some(NonNull::from(self))),
                _context: self,
            }
        }
    }

    impl Drop for ActiveTask<'_> {
        fn drop(&mut self) {
            ACTIVE_TASK.set(self.previous);
        }
    }

    pub fn current_errno() -> Option<*mut i32> {
        ACTIVE_TASK.get().map(|context| {
            // The interval guard retains the task context on this OS thread
            // until the poll and any terminal cleanup finish.
            unsafe { context.as_ref().errno.get() }
        })
    }

    pub struct ForeignGuard(bool);

    pub fn enter_foreign() -> ForeignGuard {
        ForeignGuard(FOREIGN.replace(true))
    }

    impl Drop for ForeignGuard {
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
        if std::ptr::eq(first_control, second_control)
            || first_control.target.get().is_some()
            || second_control.target.get().is_some()
        {
            return None;
        }
        let queue = Queue::new(2);
        // Controls are local to the dispatcher thread. Both are validated before
        // either is attached or either future is polled.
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
        let mut tasks = [Some(first), Some(second)];
        // Each live context stays at a fixed address until its task settles.
        let mut contexts = Box::new([0, 1].map(|task| Some(TaskContext {
            errno: UnsafeCell::new(0),
            queue: Arc::clone(&queue),
            task,
            #[cfg(llmlang_stackful)]
            cancellation: None,
        })));
        let resume_live_first = cooperative_first.is_some();
        #[cfg(llmlang_stackful)]
        {
            contexts[0].as_mut().unwrap().cancellation = cooperative_first;
        }
        let mut results = [None; 2];
        while let Some(interval) = queue.next() {
            let task = &mut tasks[interval.task];
            let context = &mut contexts[interval.task];
            let active = context.as_ref().expect("runnable task has a context").enter();
            // A started fiber must leave its own stack through ordinary returns.
            let resume_for_cleanup = resume_live_first && interval.task == 0 && interval.generation > 1;
            let outcome = if interval.cancel_requested && !resume_for_cleanup {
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
                    queue.state.lock().unwrap().begin_cleanup(interval);
                    drop(task.take());
                    drop(active);
                    drop(context.take());
                    results[interval.task] = value;
                    queue.settle(interval);
                }
                Poll::Pending => {
                    drop(active);
                    queue.state.lock().unwrap().finish_pending(interval);
                }
            }
        }
        let [first, second] = results;
        TaskPairOutcomeI64 { first, second }
    }

    #[cfg(llmlang_stackful)]
    mod pinned_fiber {
        use super::*;
        use crate::native_fiber_stack::{__llmlang_fiber_switch, Context as FiberContext, Stack};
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

        pub fn task_fiber_yield() -> bool {
            let switch = ACTIVE_FIBER.get();
            if switch.is_null() || FOREIGN.get() {
                return false;
            }
            unsafe {
                (*switch).waker.as_ref().expect("active fiber waker").wake_by_ref();
                park(switch);
            }
            true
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

        pub fn task_fiber_wait_cancel() -> bool {
            loop {
                match active_cancel_request() {
                    Some(true) => return true,
                    Some(false) => unsafe { park(ACTIVE_FIBER.get()) },
                    None => return false,
                }
            }
        }

        pub fn task_fiber_cancel_current() -> bool {
            active_cancel_request() == Some(true)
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
    }

    #[cfg(llmlang_stackful)]
    pub use pinned_fiber::{task_fiber_cancel_current, task_fiber_wait_cancel, task_fiber_yield,
        task_run_cancellable_fiber_pair_i64, task_run_fiber_pair_i64};

    pub async fn task_yield() {
        let mut first = true;
        poll_fn(|context| {
            if std::mem::take(&mut first) {
                context.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
        .await;
    }

    #[cfg(test)]
    mod tests {
        use super::*;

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
        fn early_late_duplicate_and_stale_wakes() {
            let mut state = State::new(2);
            let first = state.dispatch().unwrap();
            assert!(!state.wake(first));
            assert!(!state.wake(first));
            state.finish_pending(first);
            let second = state.dispatch().unwrap();
            state.finish_pending(second);
            let resumed = state.dispatch().unwrap();
            assert_eq!(resumed.task, first.task);
            assert!(!state.wake(first));
            assert!(state.wake(second));
            assert!(!state.wake(second));
            state.finish_pending(resumed);
            let next = state.dispatch().unwrap();
            assert_eq!(next.task, second.task);
            assert!(!state.wake(second));
            state.begin_cleanup(next);
            state.settle(next);
            assert!(!state.wake(next));
            assert!(state.dispatch().is_none());
            assert!(state.wake(resumed));
            let final_interval = state.dispatch().unwrap();
            state.begin_cleanup(final_interval);
            state.settle(final_interval);
            assert_eq!(state.outstanding, 0);
            assert!(state.dispatch().is_none());
        }

        #[test]
        fn ready_result_cannot_be_requeued() {
            let mut state = State::new(1);
            let interval = state.dispatch().unwrap();
            state.wake(interval);
            state.begin_cleanup(interval);
            state.settle(interval);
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
            queue.settle(interval);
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
                deadline: Some(CompletionDeadline {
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
            state.finish_pending(waiter);
            let target = state.dispatch().unwrap();
            assert!(state.wake(waiter));
            let resumed = state.dispatch().unwrap();
            assert_ne!(resumed.generation, waiter.generation);
            drop(state);
            assert!(wait.poll(&context, Instant::now).is_pending());
            let mut state = queue.state.lock().unwrap();
            state.finish_pending(resumed);
            state.wake_expired(expires);
            assert!(state.timers.is_empty());
            assert_eq!(state.dispatch().unwrap().task, waiter.task);
            state.begin_cleanup(target);
            assert_eq!(state.settle(target).len(), 1);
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
        fn external_wake_after_park_and_false_notifications() {
            let queue = Queue::new(1);
            let interval = queue.next().unwrap();
            queue.state.lock().unwrap().finish_pending(interval);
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
                state.settle(resumed);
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
