use __llmlang_local_tasks::{
    current_errno, enter_foreign, task_fiber_switch_worker, task_fiber_yield,
    task_run_movable_fiber_i64,
};

extern "C" {
    fn __llmlang_context_v1_errno_location() -> *mut i32;
    fn probe_shared_errno(expected: i32, expected_error: i32) -> u64;
    fn probe_migrated_io(expected: i32, worker_errno: i32) -> u64;
    fn probe_foreign_handoff(attempt: extern "C" fn() -> i32) -> i32;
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

extern "C" fn attempt_foreign_switch() -> i32 {
    i32::from(task_fiber_switch_worker())
}

fn check_foreign_handoff_is_refused() {
    let _foreign = enter_foreign();
    assert_eq!(unsafe { probe_foreign_handoff(attempt_foreign_switch) }, 1);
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

            check_foreign_handoff_is_refused();
            assert_eq!(worker_id(), source);
            assert!(task_fiber_switch_worker());

            let destination = worker_id();
            assert!(destination > 0);
            assert_ne!(destination, source);
            assert_eq!(worker_tls_exchange(44), 0);
            assert_eq!(task_errno(), (task_slot, 61));
            assert_eq!(observe(61, 0), task_slot);
            assert!(task_fiber_yield());
            assert_eq!(worker_id(), destination);
            assert_eq!(worker_tls_exchange(44), 44);

            assert_eq!(observe_migrated_io(61, 93), task_slot);
            assert_eq!(task_errno(), (task_slot, 9));
            assert!(!task_fiber_switch_worker());
            Some(9)
        })
    };
    assert_eq!(result, Some(9));
    assert_eq!(worker_id(), source);
    assert_eq!(worker_tls_exchange(17), 17);
    assert_eq!(observe(87, 0), source_slot);
}
