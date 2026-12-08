// Included in the generated translation unit for reachable Darwin I/O wrappers.
mod llmlang_darwin_io {
    use std::ffi::{c_char, CString};

    extern "C" {
        fn llmlang_darwin_open(path: *const c_char, flags: i32) -> isize;
        fn llmlang_darwin_stream(fd: i32) -> isize;
        fn llmlang_darwin_read(fd: i32, dst: *mut u8, len: usize) -> isize;
        fn llmlang_darwin_write(fd: i32, src: *const u8, len: usize) -> isize;
        fn llmlang_darwin_seek(fd: i32, offset: i64, origin: i32) -> isize;
        fn llmlang_darwin_close(fd: i32) -> isize;
    }

    pub unsafe fn open(path: &[u8], flags: i32) -> isize {
        let Ok(path) = CString::new(path) else { return -1 }; // InvalidInput
        unsafe { llmlang_darwin_open(path.as_ptr(), flags) }
    }

    pub unsafe fn stream(fd: i32) -> isize {
        unsafe { llmlang_darwin_stream(fd) }
    }

    pub unsafe fn read(fd: i32, dst: &mut [u8]) -> isize {
        unsafe { llmlang_darwin_read(fd, dst.as_mut_ptr(), dst.len()) }
    }

    pub unsafe fn write(fd: i32, src: &[u8]) -> isize {
        unsafe { llmlang_darwin_write(fd, src.as_ptr(), src.len()) }
    }

    pub unsafe fn seek(fd: i32, offset: i64, origin: i32) -> isize {
        unsafe { llmlang_darwin_seek(fd, offset, origin) }
    }

    pub unsafe fn close(fd: i32) -> isize {
        unsafe { llmlang_darwin_close(fd) }
    }
}
