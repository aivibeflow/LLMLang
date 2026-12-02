// Library output linked as Rust code owns a private hosted context.
#[cfg(not(llmlang_shared_context))]
std::thread_local! {
    static LLMLANG_ERRNO: core::cell::UnsafeCell<i32> = const { core::cell::UnsafeCell::new(0) };
}

#[cfg(not(llmlang_shared_context))]
fn __llmlang_errno_location() -> *mut i32 {
    __llmlang_task_errno().unwrap_or_else(|| LLMLANG_ERRNO.with(core::cell::UnsafeCell::get))
}

#[cfg(llmlang_shared_context)]
fn __llmlang_errno_location() -> *mut i32 {
    extern "C" {
        fn __llmlang_context_v1_errno_location() -> *mut i32;
    }
    // The linked provider owns the current thread's context selector.
    unsafe { __llmlang_context_v1_errno_location() }
}
