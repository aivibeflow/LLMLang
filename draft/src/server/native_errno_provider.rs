// Shared Linux x86-64 errno context for generated hosted artifacts.
use std::cell::{Cell, UnsafeCell};

thread_local! {
    static THREAD_ERRNO: UnsafeCell<i32> = const { UnsafeCell::new(0) };
    static TASK_ERRNO: Cell<*mut i32> = const { Cell::new(std::ptr::null_mut()) };
}

#[no_mangle]
pub extern "C" fn __llmlang_context_v1_swap_errno(slot: *mut i32) -> *mut i32 {
    TASK_ERRNO.replace(slot)
}

#[no_mangle]
pub extern "C" fn __llmlang_context_v1_task_errno_slot() -> *mut i32 {
    TASK_ERRNO.get()
}

#[no_mangle]
pub extern "C" fn __llmlang_context_v1_thread_errno_slot() -> *mut i32 {
    THREAD_ERRNO.with(UnsafeCell::get)
}

// Shared-context ABI used by independently linked observers.
#[no_mangle]
pub extern "C" fn __llmlang_context_v1_errno_location() -> *mut i32 {
    let task = __llmlang_context_v1_task_errno_slot();
    if task.is_null() {
        __llmlang_context_v1_thread_errno_slot()
    } else {
        task
    }
}
