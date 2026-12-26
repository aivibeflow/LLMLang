use llmlang_native::{__convert as convert, __render as render, __reserve as reserve};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    ptr,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const SINGLE: u64 = 164_931;
const PAIR: u64 = SINGLE * 2;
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
        if mode == 1 && layout.size() == PAIR as usize && layout.align() == 1 {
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
    let mut corpus: &[u8] = include_bytes!("renderer-expectations.bin");
    let mut count = 0;
    while !corpus.is_empty() {
        let header = &corpus[..8];
        let len = u16::from_le_bytes(header[..2].try_into().unwrap()) as usize;
        let expected_len = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        let (frame, rest) = corpus[8..].split_at(len);
        let (expected, rest) = rest.split_at(expected_len);
        let Ok(Ok(owner)) = reserve(SINGLE, 2) else {
            panic!("reservation failed")
        };
        match render(frame, header[2] != 0, header[3], owner) {
            Ok(Ok(owner)) if !expected.is_empty() => {
                let Ok(output) = convert(owner) else {
                    panic!("expected complete byte output")
                };
                assert_eq!(output.as_slice(), expected, "rendering case {count}");
            }
            Ok(Err(1)) if expected.is_empty() => {}
            _ => panic!("unexpected rendering outcome at case {count}"),
        }
        count += 1;
        corpus = rest;
    }
    assert_eq!(count, __CASE_COUNT);

    let data = b"LSW\0c\0\0\0\0";
    let one = __PAIR_EXPECTED;
    MODE.store(1, Relaxed);
    let failed = reserve(PAIR, 19);
    let mut entries = 0;
    let failure = match failed {
        Ok(Ok(owner)) => {
            entries += 1;
            let _ = render(data, false, 255, owner);
            None
        }
        Ok(Err(status)) => Some(status),
        Err(_) => None,
    };
    MODE.store(0, Relaxed);
    assert_eq!(failure, Some(19));
    assert_eq!(entries, 0);
    assert_eq!(DENIED.swap(0, Relaxed), 1);
    assert_eq!(ALLOCATIONS.swap(0, Relaxed), 1);

    let Ok(Ok(owner)) = reserve(PAIR, 2) else {
        panic!("pair reservation failed")
    };
    MODE.store(2, Relaxed);
    let first = render(data, false, 255, owner);
    let second = match first {
        Ok(Ok(owner)) => render(data, false, 255, owner),
        _ => panic!("first render failed"),
    };
    let Ok(Ok(owner)) = second else {
        panic!("second render failed")
    };
    let output = convert(owner);
    MODE.store(0, Relaxed);
    let Ok(bytes) = output else {
        panic!("expected paired byte output")
    };
    let (first, second) = bytes.split_at(one.len());
    assert_eq!((first, second), (&one[..], &one[..]));
    assert_eq!(ALLOCATIONS.load(Relaxed), 0);

    let Ok(Ok(short)) = reserve(SINGLE - 1, 2) else {
        panic!("short reservation failed")
    };
    assert!(matches!(render(data, false, 255, short), Ok(Err(2))));
    let Ok(Ok(owner)) = reserve(PAIR, 2) else {
        panic!("fresh reservation failed")
    };
    let Ok(Ok(owner)) = render(data, false, 255, owner) else {
        panic!("first render failed")
    };
    assert!(matches!(
        render(b"LSW\0~\0\0\0\0", false, 255, owner),
        Ok(Err(1))
    ));
}
