// Observe a single exact-size allocation denial in the stock Linux process.
// The marker distinguishes the intended denial from an unrelated error exit.
use std::{
    ffi::{c_char, c_int, c_void},
    sync::atomic::{AtomicBool, Ordering},
};

extern "C" {
    fn __libc_malloc(size: usize) -> *mut c_void;
    fn __libc_realloc(allocation: *mut c_void, size: usize) -> *mut c_void;
    fn getenv(name: *const c_char) -> *const c_char;
    fn write(fd: c_int, bytes: *const u8, count: usize) -> isize;
}

static DENIED: AtomicBool = AtomicBool::new(false);

unsafe fn matches_size(size: usize, mut cursor: *const c_char) -> bool {
    if !cursor.is_null() {
        let mut target = 0_usize;
        while let digit @ b'0'..=b'9' = *cursor as u8 {
            let Some(next) = target
                .checked_mul(10)
                .and_then(|n| n.checked_add((digit - b'0').into()))
            else {
                return false;
            };
            target = next;
            cursor = cursor.add(1);
        }
        return target != 0 && *cursor == 0 && target == size;
    }
    false
}

unsafe fn deny(size: usize) -> bool {
    if matches_size(size, getenv(c"LLMLANG_TEST_DENY_BYTES".as_ptr()))
        && !DENIED.swap(true, Ordering::Relaxed)
    {
        let marker = b"launcher reservation denied\n";
        write(2, marker.as_ptr(), marker.len());
        return true;
    }
    false
}

#[no_mangle]
unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    if deny(size) {
        return std::ptr::null_mut();
    }
    let pointer = __libc_malloc(size);
    #[cfg(trace_echo)]
    if !pointer.is_null() && matches_size(size, getenv(c"LLMLANG_TEST_WATCH_BYTES".as_ptr())) {
        WATCH.store(pointer, Ordering::Relaxed);
        write(2, b"reserved\n".as_ptr(), 9);
    }
    pointer
}

#[no_mangle]
unsafe extern "C" fn realloc(allocation: *mut c_void, size: usize) -> *mut c_void {
    #[cfg(trace_echo)]
    if !allocation.is_null() && allocation == WATCH.load(Ordering::Relaxed) {
        write(2, b"resized\n".as_ptr(), 8);
    }
    if !getenv(c"LLMLANG_TEST_DENY_RESIZE".as_ptr()).is_null() && deny(size) {
        std::ptr::null_mut()
    } else {
        __libc_realloc(allocation, size)
    }
}

// Observe only the selected output size. A resize or a second matching
// allocation changes the marker stream and fails the test.
#[cfg(trace_echo)]
static WATCH: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

#[cfg(trace_echo)]
#[no_mangle]
unsafe extern "C" fn free(pointer: *mut c_void) {
    extern "C" {
        fn __libc_free(pointer: *mut c_void);
    }
    if !pointer.is_null()
        && WATCH
            .compare_exchange(
                pointer,
                std::ptr::null_mut(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            )
            .is_ok()
    {
        write(2, b"released\n".as_ptr(), 9);
    }
    __libc_free(pointer)
}
