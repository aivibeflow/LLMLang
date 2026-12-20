use llmlang_native::llmlang_source_9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc as append;
use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering::Relaxed};

const CAPACITY: usize = 32;
const ADDITIONAL: usize = 3;
const GROWTH: usize = 64;

static WATCHED: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());
static MATCHES: AtomicUsize = AtomicUsize::new(0);
static DENY_ONCE: AtomicBool = AtomicBool::new(false);

struct ProbeAllocator;

unsafe impl GlobalAlloc for ProbeAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if pointer == WATCHED.load(Relaxed)
            && layout.size() == CAPACITY
            && layout.align() == 1
            && size == GROWTH
        {
            MATCHES.fetch_add(1, Relaxed);
            if DENY_ONCE.swap(false, Relaxed) {
                return ptr::null_mut();
            }
        }
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static PROBE_ALLOCATOR: ProbeAllocator = ProbeAllocator;

fn main() {
    let mode = std::env::args().nth(1).expect("control mode");
    assert!(matches!(mode.as_str(), "inactive" | "empty" | "deny"));

    let mut output = vec![0xA5_u8; CAPACITY];
    assert_eq!(output.capacity(), CAPACITY);
    let bytes = [0, 0x17, 0xFF];
    let source = if mode == "empty" { &bytes[..0] } else { &bytes };
    WATCHED.store(output.as_mut_ptr(), Relaxed);
    DENY_ONCE.store(mode != "inactive", Relaxed);

    append(&mut output, source);

    WATCHED.store(ptr::null_mut(), Relaxed);
    let still_armed = DENY_ONCE.swap(false, Relaxed);
    let requests = MATCHES.load(Relaxed);
    assert!(mode != "deny", "the denied reservation returned");
    assert_eq!(&output[..CAPACITY], &[0xA5_u8; CAPACITY]);
    assert_eq!(&output[CAPACITY..], source);
    if mode == "empty" {
        assert_eq!(output.len(), CAPACITY);
        assert_eq!(requests, 0);
        assert!(still_armed);
    } else {
        assert_eq!(output.len(), CAPACITY + ADDITIONAL);
        assert_eq!(output.capacity(), GROWTH);
        assert_eq!(requests, 1);
        assert!(!still_armed);
    }
    println!(
        "returned: len={} requests={requests} armed={still_armed}",
        output.len()
    );
}
