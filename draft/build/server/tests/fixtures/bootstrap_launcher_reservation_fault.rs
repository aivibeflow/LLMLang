// Observe a single exact-size allocation denial in the stock Linux process.
// The marker distinguishes the intended denial from an unrelated error exit.
use std::{
    ffi::{c_char, c_int, c_void},
    sync::atomic::{AtomicBool, Ordering},
};

extern "C" {
    fn __libc_malloc(size: usize) -> *mut c_void;
    fn getenv(name: *const c_char) -> *const c_char;
    fn write(fd: c_int, bytes: *const u8, count: usize) -> isize;
}

static DENIED: AtomicBool = AtomicBool::new(false);

#[no_mangle]
unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    let mut cursor = getenv(c"LLMLANG_TEST_DENY_BYTES".as_ptr());
    if !cursor.is_null() {
        let mut target = 0_usize;
        while let digit @ b'0'..=b'9' = *cursor as u8 {
            let Some(next) = target
                .checked_mul(10)
                .and_then(|n| n.checked_add((digit - b'0').into()))
            else {
                return __libc_malloc(size);
            };
            target = next;
            cursor = cursor.add(1);
        }
        if target != 0 && *cursor == 0 && target == size && !DENIED.swap(true, Ordering::Relaxed) {
            let marker = b"launcher reservation denied\n";
            write(2, marker.as_ptr(), marker.len());
            return std::ptr::null_mut();
        }
    }
    __libc_malloc(size)
}
