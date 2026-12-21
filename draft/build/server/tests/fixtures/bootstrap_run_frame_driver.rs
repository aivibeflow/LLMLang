use llmlang_native::__frame as run_frame;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    ffi::OsString,
    ptr,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

static DENY_SIZE: AtomicUsize = AtomicUsize::new(0);
static DENIALS: AtomicUsize = AtomicUsize::new(0);

struct Fault;

unsafe impl GlobalAlloc for Fault {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() == 1 && DENY_SIZE.load(Relaxed) == layout.size() {
            DENIALS.fetch_add(1, Relaxed);
            return ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Fault = Fault;

fn descriptors() -> Vec<OsString> {
    let mut names: Vec<_> = std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    names
}

fn main() {
    let denial = std::env::args()
        .nth(1)
        .map(|arg| arg.parse::<usize>().unwrap());
    let before = descriptors();
    if let Some(denial) = denial {
        DENY_SIZE.store(denial, Relaxed);
    }
    let result = run_frame();
    DENY_SIZE.store(0, Relaxed);
    assert_eq!(descriptors(), before, "frame leaked a File descriptor");
    assert_eq!(DENIALS.load(Relaxed), usize::from(denial.is_some()));
    std::process::exit(i32::from(result.expect("frame returned an outer error")));
}
