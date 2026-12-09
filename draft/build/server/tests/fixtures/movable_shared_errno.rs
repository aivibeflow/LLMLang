use __llmlang_local_tasks::{
    current_errno, enter_foreign, task_cancel, task_cancel_checkpoint, task_cancel_new,
    task_completion_is_ready, task_fiber_cancel_current, task_run_cancellable_pair_i64,
    task_fiber_offload_with_errno_i64, task_fiber_switch_worker, task_fiber_yield,
    task_offload_with_errno_i64, task_run_cancellable_movable_fiber_i64,
    task_run_movable_fiber_i64, task_run_movable_pair_i64, task_switch_worker, task_yield,
    BlockingResultI64, MovableFiberCancel, TaskCompletion, TaskPairI64, TaskPairOutcomeI64,
};
use std::future::{poll_fn, Future};
use std::io::{Read, Write};
use std::os::{fd::AsRawFd, unix::net::UnixStream};
use std::sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc, Arc};
use std::task::Poll;
use std::time::{Duration, Instant};

extern "C" {
    fn __llmlang_context_v1_errno_location() -> *mut i32;
    fn __llmlang_context_v1_thread_errno_slot() -> *mut i32;
    fn probe_delegated_errno(destination: i32) -> i32;
    fn probe_delegated_blocking_read(fd: i32) -> i32;
    fn probe_shared_errno(expected: i32, expected_error: i32) -> u64;
    fn probe_migrated_io(expected: i32, worker_errno: i32) -> u64;
    fn probe_foreign_handoff(
        slot: u64, expected: i32, callback: extern "C" fn(u64, i32) -> i32,
    ) -> i32;
    fn handoff_worker_id(unused: i32) -> i32;
    fn handoff_tls_exchange(value: i32) -> i32;
}

fn worker_id() -> i32 {
    let _foreign = enter_foreign();
    unsafe { handoff_worker_id(0) }
}

fn worker_tls_exchange(value: i32) -> i32 {
    let _foreign = enter_foreign();
    unsafe { handoff_tls_exchange(value) }
}

fn observe(expected: i32, expected_error: i32) -> u64 {
    let _foreign = enter_foreign();
    unsafe { probe_shared_errno(expected, expected_error) }
}

fn observe_migrated_io(expected: i32, worker_errno: i32) -> u64 {
    let _foreign = enter_foreign();
    unsafe { probe_migrated_io(expected, worker_errno) }
}

// Each observation resolves the Rust context on its current OS thread.
#[inline(never)]
fn task_errno() -> (u64, i32) {
    let slot = current_errno().expect("task selected its errno slot");
    (slot.addr() as u64, unsafe { slot.read() })
}

fn set_errno(value: i32) {
    let _foreign = enter_foreign();
    unsafe { __llmlang_context_v1_errno_location().write(value) };
}

extern "C" fn try_suspend_from_foreign(_slot: u64, _expected: i32) -> i32 {
    i32::from(task_fiber_yield() || task_fiber_switch_worker())
}

extern "C" fn reenter_foreign_probe(slot: u64, expected: i32) -> i32 {
    let inner = {
        let _foreign = enter_foreign();
        unsafe { probe_foreign_handoff(slot, expected, try_suspend_from_foreign) }
    };
    if inner != 1 {
        return -1;
    }
    // The inner guard has dropped, but its enclosing C frame is still live.
    try_suspend_from_foreign(slot, expected)
}

fn check_foreign_handoff_is_refused(slot: u64, expected: i32) {
    let _foreign = enter_foreign();
    assert_eq!(unsafe { probe_foreign_handoff(slot, expected, reenter_foreign_probe) }, 1);
}

fn thread_errno_slot() -> *mut i32 {
    unsafe { __llmlang_context_v1_thread_errno_slot() }
}

fn wait_for_delegated_read(worker: i32, fd: i32) {
    let path = format!("/proc/self/task/{worker}/syscall");
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let syscall = std::fs::read_to_string(&path).unwrap();
        let mut fields = syscall.split_whitespace();
        if fields.next() == Some("0") && fields.next()
            .and_then(|field| field.strip_prefix("0x"))
            .and_then(|hex| i32::from_str_radix(hex, 16).ok()) == Some(fd)
        {
            return;
        }
        assert!(Instant::now() < deadline, "blocking worker did not enter read");
        std::thread::yield_now();
    }
}

struct LiveRead {
    socket: UnixStream,
    completion: TaskCompletion,
    returned: Arc<AtomicBool>,
    cleanups: Arc<AtomicUsize>,
    destination: i32,
    task_slot: u64,
}

impl Drop for LiveRead {
    fn drop(&mut self) {
        assert!(self.returned.load(Ordering::Acquire));
        assert!(!task_completion_is_ready(&self.completion));
        assert_eq!(worker_id(), self.destination);
        assert_eq!(observe(73, 0), self.task_slot);
        assert_eq!(self.cleanups.fetch_add(1, Ordering::AcqRel), 0);
    }
}

fn check_cancellation_during_delegated_read(source: i32, source_slot: u64) {
    let control = Arc::new(MovableFiberCancel::default());
    let cleanups = Arc::new(AtomicUsize::new(0));
    let returned = Arc::new(AtomicBool::new(false));
    let (reader, mut writer) = UnixStream::pair().unwrap();
    let (entered, running) = mpsc::channel();
    std::thread::scope(|scope| {
        let requester_control = Arc::clone(&control);
        let requester_cleanups = Arc::clone(&cleanups);
        let requester_returned = Arc::clone(&returned);
        let requester = scope.spawn(move || {
            let (worker, destination, fd) = running.recv_timeout(Duration::from_secs(4)).unwrap();
            assert_ne!(worker, source);
            assert_ne!(worker, destination);
            wait_for_delegated_read(worker, fd);
            let completion = requester_control.completion().unwrap();
            assert!(requester_control.request_after_handoff());
            assert!(!requester_control.request_after_handoff());
            assert!(!task_completion_is_ready(&completion));
            assert!(!requester_returned.load(Ordering::Acquire));
            assert_eq!(requester_cleanups.load(Ordering::Acquire), 0);
            writer.write_all(b"Q").unwrap();
            writer
        });
        let entry_control = Arc::clone(&control);
        let entry_cleanups = Arc::clone(&cleanups);
        let outcome = unsafe {
            task_run_cancellable_movable_fiber_i64(&control, move || {
                assert_eq!(worker_id(), source);
                set_errno(73);
                let task_slot = observe(73, 0);
                assert_ne!(task_slot, source_slot);
                assert!(task_fiber_switch_worker());
                let destination = worker_id();
                assert_ne!(destination, source);
                assert_eq!(observe(73, 0), task_slot);
                let resource = LiveRead {
                    socket: reader,
                    completion: entry_control.completion().unwrap(),
                    returned: Arc::clone(&returned),
                    cleanups: entry_cleanups,
                    destination,
                    task_slot,
                };
                let fd = resource.socket.as_raw_fd();
                let receipt = task_fiber_offload_with_errno_i64(move || {
                    entered.send((worker_id(), destination, fd)).unwrap();
                    let result = probe_delegated_blocking_read(fd);
                    assert_eq!(result, 1);
                    returned.store(true, Ordering::Release);
                    i64::from(result)
                }, thread_errno_slot);
                assert_eq!(receipt, None);
                assert!(task_fiber_cancel_current());
                assert_eq!(observe(73, 0), task_slot);
                None
            })
        };
        assert_eq!(outcome, Some(None));
        let mut writer = requester.join().unwrap();
        writer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        assert_eq!(writer.read(&mut [0]).unwrap(), 0);
    });
    assert!(task_completion_is_ready(&control.completion().unwrap()));
    assert_eq!(cleanups.load(Ordering::Acquire), 1);
    assert_eq!(observe(87, 0), source_slot);
}

fn check_discarded_offload_receipt(source: i32, source_slot: u64, drop_after_settlement: bool) {
    let result = task_run_movable_pair_i64(async move {
        assert_eq!(worker_id(), source);
        set_errno(73);
        let task_slot = observe(73, 0);
        assert_ne!(task_slot, 0);
        assert_ne!(task_slot, source_slot);
        assert!(task_switch_worker().await);
        let destination = worker_id();
        assert_ne!(destination, source);
        assert_eq!(observe(73, 0), task_slot);
        let original_fallback = unsafe { thread_errno_slot().replace(109) };

        let (reader, mut writer) = UnixStream::pair().unwrap();
        let descriptor = reader.as_raw_fd();
        let returned = Arc::new(AtomicBool::new(false));
        let returned_on_worker = Arc::clone(&returned);
        let mut abandoned = Box::pin(task_offload_with_errno_i64(move || {
            let blocking_worker = worker_id();
            assert_ne!(blocking_worker, source);
            assert_ne!(blocking_worker, destination);
            assert_eq!(unsafe { probe_delegated_blocking_read(descriptor) }, 1);
            returned_on_worker.store(true, Ordering::Release);
            1i64
        }, thread_errno_slot));
        let mut first_poll = true;
        poll_fn(|context| {
            if !first_poll {
                assert!(returned.load(Ordering::Acquire));
                return Poll::Ready(());
            }
            first_poll = false;
            assert!(abandoned.as_mut().poll(context).is_pending());
            if drop_after_settlement {
                writer.write_all(b"Q").unwrap();
                // The authentic completion wakes this task. Leave its receipt unread.
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        }).await;
        drop(abandoned);

        if !drop_after_settlement {
            let rejected = task_offload_with_errno_i64(
                || 123i64, thread_errno_slot,
            ).await;
            assert_eq!(rejected, None);
            assert!(!returned.load(Ordering::Acquire));
            writer.write_all(b"Q").unwrap();
        }

        let deadline = Instant::now() + Duration::from_secs(4);
        let replacement = loop {
            if let Some(receipt) = task_offload_with_errno_i64(move || {
                assert_ne!(worker_id(), source);
                i64::from(unsafe { probe_delegated_errno(destination) })
            }, thread_errno_slot).await {
                break receipt;
            }
            assert!(Instant::now() < deadline, "discarded receipt occupied the offload slot");
            task_yield().await;
        };
        assert!(returned.load(Ordering::Acquire));
        assert_eq!(replacement, BlockingResultI64 { value: -1, errno: 9 });
        assert_eq!(worker_id(), destination);
        assert_eq!(observe(73, 0), task_slot);
        set_errno(replacement.errno);
        assert_eq!(observe(9, 0), task_slot);
        assert_eq!(unsafe { thread_errno_slot().replace(original_fallback) }, 109);
        drop(reader);
        9
    }, async { 19 });
    assert_eq!(result, Some(TaskPairI64 { first: 9, second: 19 }));
    assert_eq!(worker_id(), source);
    assert_eq!(observe(87, 0), source_slot);
}

fn check_cancellation_before_receipt_take(source: i32, source_slot: u64) {
    let control = task_cancel_new();
    let peer = task_cancel_new();
    let outcome = task_run_cancellable_pair_i64(&control, async {
        assert_eq!(worker_id(), source);
        set_errno(73);
        let task_slot = observe(73, 0);
        assert_ne!(task_slot, 0);
        assert_ne!(task_slot, source_slot);

        let (reader, mut writer) = UnixStream::pair().unwrap();
        let descriptor = reader.as_raw_fd();
        let returned = Arc::new(AtomicBool::new(false));
        let returned_on_worker = Arc::clone(&returned);
        let mut offload = Box::pin(task_offload_with_errno_i64(move || {
            assert_ne!(worker_id(), source);
            assert_eq!(unsafe { probe_delegated_blocking_read(descriptor) }, 1);
            returned_on_worker.store(true, Ordering::Release);
            1i64
        }, thread_errno_slot));
        let mut started = false;
        let receipt = poll_fn(|context| {
            if !started {
                started = true;
                assert!(offload.as_mut().poll(context).is_pending());
                writer.write_all(b"Q").unwrap();
                return Poll::Pending;
            }
            // Completion dispatched this interval. Request cancellation before
            // polling the receipt, while the task still owns the running right.
            assert!(returned.load(Ordering::Acquire));
            assert!(task_cancel(&control));
            offload.as_mut().poll(context)
        }).await;
        assert!(receipt.is_none(), "cancellation exposed the ready C errno receipt");
        assert_eq!(observe(73, 0), task_slot);
        drop(reader);
        let _ = task_cancel_checkpoint().await;
        unreachable!("cancellation settles at the checkpoint");
    }, &peer, async {
        set_errno(89);
        assert_ne!(observe(89, 0), source_slot);
        19
    });
    assert_eq!(outcome, Some(TaskPairOutcomeI64 { first: None, second: Some(19) }));
    assert_eq!(worker_id(), source);
    assert_eq!(observe(87, 0), source_slot);
}

fn main() {
    let source = worker_id();
    assert!(source > 0);
    assert_eq!(worker_tls_exchange(17), 0);
    set_errno(87);
    let source_slot = observe(87, 0);
    assert_ne!(source_slot, 0);

    // Every C call returns before the checkpoint. Only scalar observations
    // are retained across the move.
    let result = unsafe {
        task_run_movable_fiber_i64(move || {
            assert_eq!(worker_id(), source);
            assert_eq!(worker_tls_exchange(17), 17);
            assert_eq!(task_errno().1, 0);
            set_errno(61);
            let task_slot = observe(61, 0);
            assert_ne!(task_slot, 0);
            assert_ne!(task_slot, source_slot);
            assert_eq!(task_errno(), (task_slot, 61));

            check_foreign_handoff_is_refused(task_slot, 61);
            assert_eq!(worker_id(), source);
            assert_eq!(task_fiber_offload_with_errno_i64(|| 1_i64, thread_errno_slot), None);
            assert!(task_fiber_switch_worker());

            let destination = worker_id();
            assert!(destination > 0);
            assert_ne!(destination, source);
            assert_eq!(worker_tls_exchange(44), 0);
            assert_eq!(task_errno(), (task_slot, 61));
            assert_eq!(observe(61, 0), task_slot);
            check_foreign_handoff_is_refused(task_slot, 61);
            assert!(task_fiber_yield());
            assert_eq!(worker_id(), destination);
            assert_eq!(worker_tls_exchange(44), 44);

            assert_eq!(observe_migrated_io(61, 93), task_slot);
            assert_eq!(task_errno(), (task_slot, 9));
            set_errno(61);
            {
                let _foreign = enter_foreign();
                assert_eq!(
                    task_fiber_offload_with_errno_i64(|| 1_i64, thread_errno_slot),
                    None,
                );
            }
            let receipt = task_fiber_offload_with_errno_i64(
                move || i64::from(probe_delegated_errno(destination)), thread_errno_slot,
            );
            assert_eq!(receipt, Some(BlockingResultI64 { value: -1, errno: 9 }));
            assert_eq!(worker_id(), destination);
            assert_eq!(observe(61, 0), task_slot);
            set_errno(receipt.unwrap().errno);
            assert_eq!(observe(9, 0), task_slot);
            assert!(!task_fiber_switch_worker());
            Some(9)
        })
    };
    assert_eq!(result, Some(9));
    assert_eq!(worker_id(), source);
    assert_eq!(worker_tls_exchange(17), 17);
    assert_eq!(observe(87, 0), source_slot);
    check_cancellation_during_delegated_read(source, source_slot);
    check_discarded_offload_receipt(source, source_slot, false);
    check_discarded_offload_receipt(source, source_slot, true);
    check_cancellation_before_receipt_take(source, source_slot);
}
