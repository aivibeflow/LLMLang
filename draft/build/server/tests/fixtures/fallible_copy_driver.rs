use std::{
    alloc::{GlobalAlloc, Layout, System},
    ptr,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const ONE_OUTPUT_BOUND: usize = 164_931;
const PAIR_BOUND: usize = 2 * ONE_OUTPUT_BOUND;
const ERROR: u8 = 0xA5;
static FIRST_OUTPUT: [u8; ONE_OUTPUT_BOUND] = [b'a'; ONE_OUTPUT_BOUND];
static MODE: AtomicUsize = AtomicUsize::new(0);
static RELEASES: AtomicUsize = AtomicUsize::new(0);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static DENIED: AtomicUsize = AtomicUsize::new(0);

struct Observer;

unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mode = MODE.load(Relaxed);
        if mode != 0 {
            ALLOCATIONS.fetch_add(1, Relaxed);
        }
        if mode == 1 && layout.size() == PAIR_BOUND && layout.align() == 1 {
            DENIED.fetch_add(1, Relaxed);
            return ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if MODE.load(Relaxed) != 0 {
            RELEASES.fetch_add(1, Relaxed);
        }
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if MODE.load(Relaxed) != 0 {
            ALLOCATIONS.fetch_add(1, Relaxed);
        }
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static OBSERVER: Observer = Observer;

fn main() {
    use llmlang_native::__copy_symbol as copy;
    for input in [&[][..], &[0, 255, 7, 0][..], &FIRST_OUTPUT[..]] {
        for spare in [0, 1, 64, ONE_OUTPUT_BOUND] {
            let capacity = input.len() + spare;
            MODE.store(2, Relaxed);
            let output = copy(input, spare as u64, ERROR).unwrap().unwrap();
            MODE.store(0, Relaxed);
            assert_eq!(output, input);
            assert!(output.capacity() >= capacity);
            if !input.is_empty() {
                assert_ne!(output.as_ptr(), input.as_ptr());
            }
            assert_eq!(ALLOCATIONS.swap(0, Relaxed), usize::from(capacity != 0));
            assert_eq!(RELEASES.load(Relaxed), 0);
            MODE.store(2, Relaxed);
            drop(output);
            MODE.store(0, Relaxed);
            assert_eq!(RELEASES.swap(0, Relaxed), usize::from(capacity != 0));
        }
        MODE.store(2, Relaxed);
        let refused = copy(input, u64::MAX, 17);
        MODE.store(0, Relaxed);
        assert!(matches!(refused, Ok(Err(17))));
        assert_eq!(ALLOCATIONS.swap(0, Relaxed), 0);
        assert_eq!(RELEASES.swap(0, Relaxed), 0);
    }
    MODE.store(1, Relaxed);
    let denied = copy(&FIRST_OUTPUT, ONE_OUTPUT_BOUND as u64, ERROR);
    MODE.store(0, Relaxed);
    assert!(matches!(denied, Ok(Err(ERROR))));
    assert_eq!(DENIED.swap(0, Relaxed), 1);
    assert_eq!(ALLOCATIONS.swap(0, Relaxed), 1);
    assert_eq!(RELEASES.swap(0, Relaxed), 0);
    assert!(FIRST_OUTPUT.iter().all(|byte| *byte == b'a'));
    assert_eq!(copy(b"retry", 0, 0).unwrap().unwrap(), b"retry");
}
