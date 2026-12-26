// Private Linux observation. The harness records the selected constructor's
// owner address and inserts the exact scoped preparation from the replay.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{c_char, CString, NulError};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

extern "C" {
    fn exact_open(path: *const c_char) -> i64;
    fn exact_close(fd: u32) -> i64;
}
struct Observer;
#[global_allocator]
static ALLOCATOR: Observer = Observer;
static OWNER: AtomicUsize = AtomicUsize::new(0);
static EVENTS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        EVENTS.fetch_add(1, SeqCst);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        EVENTS.fetch_add(1, SeqCst);
        let _ = OWNER.compare_exchange(ptr as usize, 0, SeqCst, SeqCst);
        System.dealloc(ptr, layout)
    }
}

fn CONSTRUCTOR(path: &[u8]) -> Result<Result<CString, NulError>, ()> {
    let result = selected_convert(path).unwrap();
    match &result {
        Ok(value) => {
            assert_eq!(value.as_bytes(), path);
            assert_eq!(OWNER.swap(value.as_ptr() as usize, SeqCst), 0);
        }
        Err(error) => assert_eq!(Some(error.nul_position()), path.iter().position(|b| *b == 0)),
    }
    Ok(result)
}

#[derive(Debug, PartialEq)]
enum ERROR {
    InvalidInput,
}

fn attempt(path: &[u8]) -> Result<Result<i64, ERROR>, ()> {
    // PREPARE
    assert_eq!(OWNER.load(SeqCst), 0);
    assert_eq!(native_path.to_bytes_with_nul(), b"input\0");
    assert_eq!(native_path.as_ptr().cast::<u8>(), reserved.as_ptr());
    let before = EVENTS.load(SeqCst);
    // The private bridge borrows the view only during this call.
    let fd = unsafe { exact_open(native_path.as_ptr()) };
    if fd >= 0 {
        assert_eq!(unsafe { exact_close(u32::try_from(fd).unwrap()) }, 0);
    }
    assert_eq!(before, EVENTS.load(SeqCst));
    Ok(Ok(fd))
}

fn main() {
    for invalid in [b"".as_slice(), b"in\0ut", b"input\0", b"inputx", b"inpu", b"inpux", b"\xff"] {
        assert_eq!(attempt(invalid), Ok(Err(ERROR::InvalidInput)));
        assert_eq!(OWNER.load(SeqCst), 0);
    }
    assert_eq!(attempt(b"input"), Ok(Ok(-2)));
    std::fs::write("input", b"sample").unwrap();
    assert!(attempt(b"input").unwrap().unwrap() >= 0);
}
