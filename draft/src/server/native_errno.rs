// Library output linked as Rust code owns a private hosted context.
#[cfg(not(llmlang_shared_context))]
std::thread_local! {
    static LLMLANG_ERRNO: core::cell::UnsafeCell<i32> = const { core::cell::UnsafeCell::new(0) };
}

#[cfg(not(llmlang_shared_context))]
fn __llmlang_task_errno_slot() -> *mut i32 {
    __llmlang_task_errno().unwrap_or(core::ptr::null_mut())
}

#[cfg(not(llmlang_shared_context))]
fn __llmlang_thread_errno_slot() -> *mut i32 {
    LLMLANG_ERRNO.with(core::cell::UnsafeCell::get)
}

#[cfg(llmlang_shared_context)]
fn __llmlang_task_errno_slot() -> *mut i32 {
    extern "C" {
        fn __llmlang_context_v1_task_errno_slot() -> *mut i32;
    }
    unsafe { __llmlang_context_v1_task_errno_slot() }
}

#[cfg(llmlang_shared_context)]
fn __llmlang_thread_errno_slot() -> *mut i32 {
    extern "C" {
        fn __llmlang_context_v1_thread_errno_slot() -> *mut i32;
    }
    unsafe { __llmlang_context_v1_thread_errno_slot() }
}
