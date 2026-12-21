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

unsafe fn deny(size: usize) -> bool {
    let mut cursor = getenv(c"LLMLANG_TEST_DENY_BYTES".as_ptr());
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
        if target != 0 && *cursor == 0 && target == size && !DENIED.swap(true, Ordering::Relaxed) {
            let marker = b"launcher reservation denied\n";
            write(2, marker.as_ptr(), marker.len());
            return true;
        }
    }
    false
}

#[no_mangle]
unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    if deny(size) { std::ptr::null_mut() } else { __libc_malloc(size) }
}

#[no_mangle]
unsafe extern "C" fn realloc(allocation: *mut c_void, size: usize) -> *mut c_void {
    if !getenv(c"LLMLANG_TEST_DENY_RESIZE".as_ptr()).is_null() && deny(size) {
        std::ptr::null_mut()
    } else {
        __libc_realloc(allocation, size)
    }
}
