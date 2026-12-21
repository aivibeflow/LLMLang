use llmlang_native::{
    __append_symbol as append, __convert_symbol as convert, __reserve_symbol as reserve,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    ptr,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const ONE_OUTPUT_BOUND: usize = 164_931;
const PAIR_BOUND: usize = 2 * ONE_OUTPUT_BOUND;
const SUCCESS_CAPACITY: usize = 9;
const ERROR: u8 = 0xA5;
static FIRST_OUTPUT: [u8; ONE_OUTPUT_BOUND] = [b'a'; ONE_OUTPUT_BOUND];
static SECOND_OUTPUT: [u8; ONE_OUTPUT_BOUND] = [b'b'; ONE_OUTPUT_BOUND];
static MODE: AtomicUsize = AtomicUsize::new(0);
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
    MODE.store(1, Relaxed);
    let denied = reserve(PAIR_BOUND as u64, ERROR);
    MODE.store(0, Relaxed);
    assert!(matches!(denied, Ok(Err(ERROR))));
    assert_eq!(DENIED.load(Relaxed), 1);
    assert_eq!(ALLOCATIONS.swap(0, Relaxed), 1);

    MODE.store(2, Relaxed);
    let overflow = reserve(u64::MAX, ERROR + 1);
    let zero = reserve(0, ERROR);
    MODE.store(0, Relaxed);
    assert!(matches!(overflow, Ok(Err(0xA6))));
    let Ok(Ok(empty)) = zero else {
        panic!("empty reservation failed")
    };
    assert!(matches!(convert(empty), Ok(text) if text.is_empty()));
    assert_eq!(ALLOCATIONS.swap(0, Relaxed), 0);

    let Ok(Ok(mut output)) = reserve(SUCCESS_CAPACITY as u64, ERROR) else {
        panic!("small reservation failed");
    };
    MODE.store(2, Relaxed);
    let initial = append(&mut output, b"header");
    let declined = append(&mut output, b"overflow");
    let suffix = append(&mut output, b"end");
    let rendered = convert(output);
    MODE.store(0, Relaxed);
    assert_eq!(ALLOCATIONS.load(Relaxed), 0);
    assert_eq!((initial, declined, suffix), (Ok(true), Ok(false), Ok(true)));
    assert!(matches!(rendered, Ok(text) if text == "headerend"));

    MODE.store(2, Relaxed);
    let full = reserve(PAIR_BOUND as u64, ERROR);
    MODE.store(0, Relaxed);
    assert_eq!(ALLOCATIONS.swap(0, Relaxed), 1);
    let Ok(Ok(mut output)) = full else {
        panic!("bounded reservation failed")
    };
    MODE.store(2, Relaxed);
    let first = append(&mut output, &FIRST_OUTPUT);
    let second = append(&mut output, &SECOND_OUTPUT);
    let excess = append(&mut output, b"\0");
    let rendered = convert(output);
    MODE.store(0, Relaxed);
    assert_eq!(ALLOCATIONS.load(Relaxed), 0);
    assert_eq!((first, second, excess), (Ok(true), Ok(true), Ok(false)));
    let Ok(text) = rendered else {
        panic!("bounded output was not valid UTF-8")
    };
    let (left, right) = text.as_bytes().split_at(ONE_OUTPUT_BOUND);
    assert_eq!((left, right), (&FIRST_OUTPUT[..], &SECOND_OUTPUT[..]));
}
