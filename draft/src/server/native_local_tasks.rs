// Hosted local execution of cold stackless computations.

mod __llmlang_local_tasks {
    use std::cell::{Cell, OnceCell, UnsafeCell};
    use std::collections::VecDeque;
    use std::future::{poll_fn, Future};
    use std::pin::Pin;
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::sync::{mpsc, Arc, Condvar, Mutex, Weak};
    use std::task::{Context, Poll, Wake, Waker};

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
        generation: u64,
        execution: Execution,
        cancel_requested: bool,
        blocking: Option<BlockingCall>,
        worker: Worker,
    }

    struct BlockingCall {
        invocation: u64,
        receipt: Option<Option<BlockingResultI64>>,
    }

    impl Slot {
        fn blocking_pending(&self) -> bool {
            self.blocking.as_ref().is_some_and(|call| call.receipt.is_none())
        }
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
        next_invocation: u64,
        dispatch_aborted: bool,
    }

    impl State {
        fn new(count: usize) -> Self {
            Self {
                slots: (0..count)
                    .map(|_| Slot {
                        generation: 0,
                        execution: Execution::Runnable,
                        cancel_requested: false,
                        blocking: None,
                        worker: Worker::Source,
                    })
                    .collect(),
                runnable: (0..count).collect(),
                outstanding: count,
                next_invocation: 0,
                dispatch_aborted: false,
            }
        }

        fn dispatch(&mut self) -> Option<Interval> {
            self.dispatch_on(Worker::Source)
        }

        fn dispatch_on(&mut self, worker: Worker) -> Option<Interval> {
            let index = self.runnable.iter().position(|&task| self.slots[task].worker == worker)?;
            let task = self.runnable.remove(index).expect("runnable index");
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
            if slot.execution == Execution::Waiting && !slot.blocking_pending() {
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
            let requeue = (slot.cancel_requested && !slot.blocking_pending())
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

        fn cleanup_when_settled(&mut self, interval: Interval) -> bool {
            let slot = self.running_slot(interval);
            if slot.blocking_pending() {
                slot.execution = Execution::Waiting;
                return false;
            }
            slot.blocking = None;
            self.begin_cleanup(interval);
            true
        }

        fn start_blocking(&mut self, task: usize) -> Option<u64> {
            let slot = &mut self.slots[task];
            if slot.blocking.is_some() || slot.cancel_requested
                || !matches!(slot.execution, Execution::Running { .. })
            {
                return None;
            }
            let invocation = self.next_invocation.checked_add(1)?;
            self.next_invocation = invocation;
            slot.blocking = Some(BlockingCall { invocation, receipt: None });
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
            call.receipt = Some(receipt);
            let interval = Interval {
                task, generation: slot.generation, cancel_requested: slot.cancel_requested,
            };
            self.wake(interval)
        }

        fn blocking_receipt(&mut self, task: usize, invocation: u64) -> Poll<Option<BlockingResultI64>> {
            let blocking = &mut self.slots[task].blocking;
            let call = blocking.as_mut()
                .filter(|call| call.invocation == invocation)
                .expect("current blocking invocation");
            let Some(receipt) = call.receipt.take() else {
                return Poll::Pending;
            };
            *blocking = None;
            Poll::Ready(receipt)
        }

        fn settle(&mut self, interval: Interval) {
            let slot = &mut self.slots[interval.task];
            assert_eq!(slot.generation, interval.generation);
            assert_eq!(slot.execution, Execution::Cleaning);
            slot.execution = Execution::Terminal;
            self.outstanding -= 1;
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
            self.next_on(Worker::Source)
        }

        fn next_on(&self, worker: Worker) -> Option<Interval> {
            let mut state = self.state.lock().unwrap();
            loop {
                if state.dispatch_aborted {
                    return None;
                }
                let ready = match worker {
                    Worker::Source => state.dispatch(),
                    Worker::Destination => state.dispatch_on(worker),
                };
                if let Some(interval) = ready {
                    return Some(interval);
                }
                if state.outstanding == 0 {
                    return None;
                }
                state = self.changed.wait(state).unwrap();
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

    #[derive(Default)]
    struct TaskContext {
        errno: TaskErrno,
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

    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    enum Placement {
        #[default]
        Local,
        Source,
        Transfer,
        Destination,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Worker {
        Source,
        Destination,
    }

    struct ActiveTask<'a> {
        previous: Option<NonNull<TaskContext>>,
        #[cfg(llmlang_shared_context)]
        previous_errno: *mut i32,
        _context: &'a TaskContext,
    }

    #[cfg(llmlang_shared_context)]
    extern "C" {
        fn __llmlang_context_v1_swap_errno(slot: *mut i32) -> *mut i32;
    }

    impl TaskContext {
        fn enter(&self) -> ActiveTask<'_> {
            ActiveTask {
                previous: ACTIVE_TASK.replace(Some(NonNull::from(self))),
                #[cfg(llmlang_shared_context)]
                // The guard retains the slot for the entire execution interval.
                previous_errno: unsafe { __llmlang_context_v1_swap_errno(self.errno.get()) },
                _context: self,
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

    type Computation<'a> = Pin<Box<dyn Future<Output = i64> + 'a>>;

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

    pub async fn task_offload_with_errno_i64<R: BlockingValue>(
        entry: impl FnOnce() -> R + Send + 'static,
        errno_location: fn() -> *mut i32,
    ) -> Option<BlockingResultI64> {
        if FOREIGN.get() {
            return None;
        }
        // The current interval owns the context until this poll returns.
        // Keep only owned handles across suspension.
        let (queue, task, invocation) = {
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
                let slot = errno_location();
                let previous = unsafe { slot.replace(0) };
                let receipt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let result = entry();
                    let errno = unsafe { *slot };
                    result.into_value().map(|value| BlockingResultI64 { value, errno })
                })).ok().flatten();
                unsafe { slot.write(previous) };
                if let Some(queue) = worker_queue.upgrade() {
                    if queue.state.lock().unwrap().finish_blocking(task, invocation, receipt) {
                        queue.changed.notify_one();
                    }
                }
            });
            if pool.sender.as_ref().unwrap().try_send(job).is_err() {
                queue.state.lock().unwrap().finish_blocking(task, invocation, None);
            }
            (queue, task, invocation)
        };
        poll_fn(|_| queue.state.lock().unwrap().blocking_receipt(task, invocation)).await
    }

    pub fn task_run_pair_i64<'a>(
        first: impl Future<Output = i64> + 'a,
        second: impl Future<Output = i64> + 'a,
    ) -> Option<TaskPairI64> {
        let _execution = ExecutionGuard::enter()?;
        let outcomes = drive_pair(Queue::new(2), [Box::pin(first), Box::pin(second)]);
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
        Some(drive_pair(queue, [Box::pin(first), Box::pin(second)]))
    }

    fn drive_pair(queue: Arc<Queue>, [first, second]: [Computation<'_>; 2]) -> TaskPairOutcomeI64 {
        let mut tasks = [Some(first), Some(second)];
        let blocking_pool = Rc::new(OnceCell::new());
        let contexts: Box<[TaskContext; 2]> = Box::new(std::array::from_fn(|task| TaskContext {
            blocking: Some(BlockingContext {
                queue: Arc::downgrade(&queue),
                task,
                pool: Rc::clone(&blocking_pool),
            }),
            ..TaskContext::default()
        }));
        let mut results = [None; 2];
        let mut pending_exit = [None; 2];
        while let Some(interval) = queue.next() {
            let task = &mut tasks[interval.task];
            let active = contexts[interval.task].enter();
            let outcome = if let Some(value) = pending_exit[interval.task].take() {
                Poll::Ready(value)
            } else if interval.cancel_requested {
                Poll::Ready(None)
            } else {
                let waker = Waker::from(Arc::new(Registration {
                    queue: Arc::downgrade(&queue),
                    interval,
                }));
                task.as_mut()
                    .expect("runnable task has a future")
                    .as_mut()
                    .poll(&mut Context::from_waker(&waker))
                    .map(Some)
            };
            match outcome {
                Poll::Ready(value) => {
                    if !queue.state.lock().unwrap().cleanup_when_settled(interval) {
                        pending_exit[interval.task] = Some(value);
                        continue;
                    }
                    drop(task.take());
                    drop(active);
                    results[interval.task] = value;
                    queue.state.lock().unwrap().settle(interval);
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

        #[derive(Default)]
        struct Switch {
            scheduler: FiberContext,
            fiber: FiberContext,
            waker: Option<Waker>,
            result: Option<i64>,
        }

        struct Frame<'a> {
            switch: Switch,
            entry: Option<Box<dyn FnOnce() -> i64 + 'a>>,
        }

        struct Fiber<'a> {
            frame: Box<UnsafeCell<Frame<'a>>>,
            _stack: Stack,
        }

        thread_local! {
            static ACTIVE_FIBER: Cell<*mut Switch> = const { Cell::new(std::ptr::null_mut()) };
        }

        impl<'a> Fiber<'a> {
            fn new(entry: impl FnOnce() -> i64 + 'a) -> io::Result<Self> {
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
            type Output = i64;

            fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<i64> {
                let switch = unsafe { &raw mut (*self.frame.get()).switch };
                assert!(unsafe { (*switch).result.is_none() });
                unsafe { (*switch).waker = Some(context.waker().clone()) };
                assert!(ACTIVE_FIBER.replace(switch).is_null());
                unsafe {
                    __llmlang_fiber_switch(
                        &raw mut (*switch).scheduler, &raw const (*switch).fiber,
                    );
                }
                ACTIVE_FIBER.set(std::ptr::null_mut());
                unsafe { (*switch).waker = None };
                unsafe { (*switch).result }.map_or(Poll::Pending, Poll::Ready)
            }
        }

        impl Drop for Fiber<'_> {
            fn drop(&mut self) {
                let frame = self.frame.get_mut();
                // Unmapping a suspended stack would skip its live Rust values.
                if frame.entry.is_none() && frame.switch.result.is_none() {
                    std::process::abort();
                }
            }
        }

        extern "C" fn enter(argument: *mut c_void) -> ! {
            let frame = argument.cast::<Frame<'_>>();
            let entry = unsafe { (*frame).entry.take() }.expect("cold fiber entry");
            let result = entry();
            unsafe {
                (*frame).switch.result = Some(result);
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

        pub fn task_run_fiber_pair_i64<'a>(
            first: impl FnOnce() -> i64 + 'a,
            second: impl Future<Output = i64> + 'a,
        ) -> Option<TaskPairI64> {
            let _execution = ExecutionGuard::enter()?;
            let fiber = Fiber::new(first).ok()?;
            let outcomes = drive_pair(Queue::new(2), [Box::pin(fiber), Box::pin(second)]);
            Some(TaskPairI64 { first: outcomes.first?, second: outcomes.second? })
        }
    }

    #[cfg(llmlang_stackful)]
    pub use pinned_fiber::{task_fiber_yield, task_run_fiber_pair_i64};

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

    struct MovableTask<'a> {
        computation: Pin<Box<dyn Future<Output = i64> + Send + 'a>>,
        errno: Box<UnsafeCell<i32>>,
    }

    impl<'a> MovableTask<'a> {
        fn new(computation: impl Future<Output = i64> + Send + 'a) -> Self {
            Self {
                computation: Box::pin(computation),
                errno: Box::new(UnsafeCell::new(0)),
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

    fn drive_movable<const N: usize>(
        queue: &Arc<Queue>,
        tasks: &Mutex<[Option<MovableTask<'_>>; N]>,
        worker: Worker,
    ) -> [Option<i64>; N] {
        let _abort_on_panic = AbortMovableDispatch(queue);
        let mut results = [None; N];
        let placement = match worker {
            Worker::Source => Placement::Source,
            Worker::Destination => Placement::Destination,
        };
        while let Some(interval) = queue.next_on(worker) {
            let MovableTask { mut computation, errno } = tasks.lock().unwrap()[interval.task]
                .take().expect("runnable task owns a frame");
            let context = TaskContext {
                errno: TaskErrno::Movable(errno),
                placement: Cell::new(placement),
                ..TaskContext::default()
            };
            let waker = Waker::from(Arc::new(Registration {
                queue: Arc::downgrade(queue),
                interval,
            }));
            let active = context.enter();
            match computation.as_mut().poll(&mut Context::from_waker(&waker)) {
                Poll::Ready(value) => {
                    queue.state.lock().unwrap().begin_cleanup(interval);
                    drop(computation);
                    drop(active);
                    queue.state.lock().unwrap().settle(interval);
                    queue.changed.notify_all();
                    results[interval.task] = Some(value);
                }
                Poll::Pending => {
                    drop(active);
                    let TaskErrno::Movable(errno) = context.errno else {
                        unreachable!("movable task owns its errno slot");
                    };
                    // Publish the parked frame before releasing its dispatch right.
                    tasks.lock().unwrap()[interval.task] = Some(MovableTask { computation, errno });
                    let transfer = context.placement.get() == Placement::Transfer;
                    {
                        let mut state = queue.state.lock().unwrap();
                        if transfer {
                            state.running_slot(interval).worker = Worker::Destination;
                        }
                        state.finish_pending(interval);
                    }
                    if transfer {
                        queue.changed.notify_all();
                    }
                }
            }
        }
        results
    }

    fn run_movable<const N: usize>(tasks: [MovableTask<'_>; N]) -> Option<[i64; N]> {
        let _execution = ExecutionGuard::enter()?;
        let queue = Queue::new(N);
        let tasks = Mutex::new(tasks.map(Some));
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .spawn_scoped(scope, || {
                    let _execution = ExecutionGuard::enter().expect("fresh destination worker");
                    drive_movable(&queue, &tasks, Worker::Destination)
                })
                .ok()?;
            let source = drive_movable(&queue, &tasks, Worker::Source);
            let destination = worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            Some(std::array::from_fn(|task| source[task].or(destination[task])
                .expect("graceful drain settles every admitted task")))
        })
    }

    pub fn task_run_movable_i64<F: Future<Output = i64> + Send>(computation: F) -> Option<i64> {
        run_movable([MovableTask::new(computation)]).map(|[value]| value)
    }

    pub fn task_run_movable_pair_i64<'a>(
        first: impl Future<Output = i64> + Send + 'a,
        second: impl Future<Output = i64> + Send + 'a,
    ) -> Option<TaskPairI64> {
        let [first, second] = run_movable([MovableTask::new(first), MovableTask::new(second)])?;
        Some(TaskPairI64 { first, second })
    }

    pub async fn task_switch_worker() -> bool {
        let mut requested = false;
        poll_fn(|poll| {
            let Some(context) = ACTIVE_TASK.get() else {
                return Poll::Ready(false);
            };
            if FOREIGN.get() {
                return Poll::Ready(false);
            }
            let placement = &unsafe { context.as_ref() }.placement;
            match placement.get() {
                Placement::Source => {
                    requested = true;
                    placement.set(Placement::Transfer);
                    poll.waker().wake_by_ref();
                    Poll::Pending
                }
                Placement::Destination => Poll::Ready(requested),
                Placement::Transfer => Poll::Pending,
                Placement::Local => Poll::Ready(false),
            }
        })
        .await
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
                17
            }, async {
                assert_eq!(phase.replace(2), 1);
                task_yield().await;
                assert_eq!(phase.get(), 3);
                23
            });
            assert_eq!(result, Some(TaskPairI64 { first: 17, second: 23 }));
            assert!(!task_fiber_yield());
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
                task_yield().await;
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
