// The host loader supplies a distinct slot for each OS thread using this artifact.
std::thread_local! {
    static LLMLANG_ERRNO: core::cell::UnsafeCell<i32> = const { core::cell::UnsafeCell::new(0) };
}

fn __llmlang_errno_location() -> *mut i32 {
    __llmlang_task_errno().unwrap_or_else(|| LLMLANG_ERRNO.with(core::cell::UnsafeCell::get))
}
