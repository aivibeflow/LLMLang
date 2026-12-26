// Private observation root appended after the unchanged renderer and providers.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering::Relaxed};

const HEADER: usize = 49;
const GROWTH: usize = 98;
static WATCH: AtomicBool = AtomicBool::new(false);
static DENY_ONCE: AtomicBool = AtomicBool::new(false);
static HEADER_POINTER: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());
static CAPTURES: AtomicUsize = AtomicUsize::new(0);
static GROWTHS: AtomicUsize = AtomicUsize::new(0);

extern "C" {
    fn write(fd: std::ffi::c_int, bytes: *const u8, count: usize) -> isize;
}

// Fixed event bytes and a raw write avoid re-entering the allocator hook.
fn event(bytes: &'static [u8]) {
    let _ = unsafe { write(2, bytes.as_ptr(), bytes.len()) };
}

struct ObserverAllocator;

unsafe impl GlobalAlloc for ObserverAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if WATCH.load(Relaxed)
            && layout.size() == HEADER
            && layout.align() == 1
            && !pointer.is_null()
            && HEADER_POINTER
                .compare_exchange(ptr::null_mut(), pointer, Relaxed, Relaxed)
                .is_ok()
        {
            CAPTURES.fetch_add(1, Relaxed);
            event(b"observed header allocation: 49 align=1\n");
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        let _ = HEADER_POINTER.compare_exchange(pointer, ptr::null_mut(), Relaxed, Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if WATCH.load(Relaxed)
            && layout.size() == HEADER
            && layout.align() == 1
            && size == GROWTH
            && HEADER_POINTER
                .compare_exchange(pointer, ptr::null_mut(), Relaxed, Relaxed)
                .is_ok()
        {
            WATCH.store(false, Relaxed);
            GROWTHS.fetch_add(1, Relaxed);
            event(b"observed header-pointer growth: 49->98 align=1\n");
            if DENY_ONCE.swap(false, Relaxed) {
                event(b"synthetically denied exactly one growth\n");
                return ptr::null_mut();
            }
        }
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static OBSERVER_ALLOCATOR: ObserverAllocator = ObserverAllocator;

fn main() {
    let mut args = std::env::args();
    let mode = args.nth(1).expect("observation mode");
    assert!(args.next().is_none());
    let (frame, helper, expected) = match mode.as_str() {
        "allow" | "deny" => (CASE_FRAME, false, EXPECTED_ORDINARY),
        "guard" => (&CASE_FRAME[..8], false, EXPECTED_GUARD),
        "alternate_header" => (CASE_FRAME, true, EXPECTED_HELPER),
        _ => panic!("unknown observation mode"),
    };
    DENY_ONCE.store(mode != "allow", Relaxed);
    event(b"enter exact guarded renderer\n");
    WATCH.store(true, Relaxed);
    let result = llmlang_source_fdf7a01c0ebfc89ade78d867b0b9ffbfe17ce8ea8915d6af9b28e7e9a16ef0c9(
        frame, helper, 2,
    );
    WATCH.store(false, Relaxed);

    let still_armed = DENY_ONCE.swap(false, Relaxed);
    let captured = CAPTURES.load(Relaxed);
    let grown = GROWTHS.load(Relaxed);
    assert_ne!(mode, "deny", "a denied path left the renderer");
    let actual = result.expect("guarded renderer returned a checked Rust error");
    assert_eq!(actual.as_slice(), expected);
    if mode == "allow" {
        assert_eq!((captured, grown, still_armed), (1, 1, false));
    } else {
        assert_eq!((captured, grown, still_armed), (0, 0, true));
    }
    println!(
        "returned: bytes={} captures={captured} growths={grown} armed={still_armed}",
        actual.len()
    );
}
