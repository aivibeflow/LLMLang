// Included only in the temporary U135 migration test binary.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

struct Meter;
#[global_allocator]
static ALLOCATOR: Meter = Meter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add(bytes: usize) {
    let live = LIVE.fetch_add(bytes, SeqCst) + bytes;
    PEAK.fetch_max(live, SeqCst);
}

// Safety: forward the original pointers, layouts and sizes to System,
// accounting only successful allocations. The hooks never allocate.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() {
            add(layout.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc_zeroed(layout);
        if !p.is_null() {
            add(layout.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), SeqCst);
        System.dealloc(p, layout);
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let out = System.realloc(p, layout, size);
        if !out.is_null() {
            if size >= layout.size() {
                add(size - layout.size());
            } else {
                LIVE.fetch_sub(layout.size() - size, SeqCst);
            }
        }
        out
    }
}

fn reset_peak() -> usize {
    let start = LIVE.load(SeqCst);
    PEAK.store(start, SeqCst);
    start
}

fn control() {
    let start = reset_peak();
    let held = std::hint::black_box(vec![0u8; 1 << 20]);
    assert_eq!(PEAK.load(SeqCst), start + held.len());
    drop(held);
    assert_eq!(reset_peak(), start);
    assert_eq!(PEAK.load(SeqCst), start);
}
