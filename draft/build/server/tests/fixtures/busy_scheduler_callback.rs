use __llmlang_local_tasks::{current_errno, task_run_pair_i64, task_yield, TaskPairI64};
use std::cell::Cell;
use std::future::{poll_fn, Future};

extern "C" {
    fn __llmlang_context_v1_errno_location() -> *mut i32;
    fn probe_busy_scheduler(slot: *mut i32, expected: i32, refuse_native: extern "C" fn() -> bool);
}

extern "C" fn refuse_native() -> bool {
    task_run_pair_i64(
        async { panic!("busy scheduler polled the first nested computation") },
        async { panic!("busy scheduler polled the second nested computation") },
    ).is_none()
}

struct Cleanup<'a> {
    count: &'a Cell<u32>,
    slot: &'a Cell<*mut i32>,
    phase: &'a Cell<u32>,
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        assert_eq!(self.phase.get(), 3);
        assert_eq!(current_errno(), Some(self.slot.get()));
        assert_eq!(unsafe { self.slot.get().read() }, 61);
        self.count.set(self.count.get() + 1);
    }
}

fn main() {
    let source_errno = unsafe { __llmlang_context_v1_errno_location() };
    unsafe { source_errno.write(87) };
    let slot = Cell::new(std::ptr::null_mut());
    let phase = Cell::new(0);
    let count = Cell::new(0);
    let cleanup = Cleanup { count: &count, slot: &slot, phase: &phase };
    let mut work = std::pin::pin!(async {
        let task_errno = current_errno().unwrap();
        assert_ne!(task_errno, source_errno);
        assert_eq!(unsafe { task_errno.replace(61) }, 0);
        slot.set(task_errno);
        unsafe { probe_busy_scheduler(task_errno, 61, refuse_native) };
        assert_eq!(current_errno(), Some(task_errno));
        assert_eq!(unsafe { task_errno.read() }, 61);
        assert_eq!(count.get(), 0);
        phase.set(1);
        task_yield().await;
        assert_eq!(phase.get(), 2);
        assert_eq!(current_errno(), Some(task_errno));
        assert_eq!(unsafe { task_errno.read() }, 61);
        assert_eq!(count.get(), 0);
        phase.set(3);
        7
    });
    let outcome = task_run_pair_i64(poll_fn(move |context| {
        let _owned = &cleanup;
        work.as_mut().poll(context)
    }), async {
        assert_eq!(phase.get(), 1);
        let peer_errno = current_errno().unwrap();
        assert_ne!(peer_errno, slot.get());
        assert_eq!(unsafe { peer_errno.replace(19) }, 0);
        assert_eq!(count.get(), 0);
        phase.set(2);
        11
    });
    assert_eq!(outcome, Some(TaskPairI64 { first: 7, second: 11 }));
    assert_eq!(count.get(), 1);
    assert_eq!(current_errno(), None);
    assert_eq!(unsafe { __llmlang_context_v1_errno_location() }, source_errno);
    assert_eq!(unsafe { source_errno.read() }, 87);
}
