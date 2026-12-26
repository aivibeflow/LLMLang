use llmlang_native::{
    __append_symbol as append, __array_symbol as array, __forward_symbol as forward,
    __pop_symbol as pop, __reserve_symbol as reserve, __reverse_symbol as reverse,
    __vector_symbol as vector,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const CAP: usize = 137;
static ALLOC: AtomicUsize = AtomicUsize::new(0);
static FREE: AtomicUsize = AtomicUsize::new(0);
struct Observer;
unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == CAP && layout.align() == 1 {
            ALLOC.fetch_add(1, Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if layout.size() == CAP && layout.align() == 1 {
            FREE.fetch_add(1, Relaxed);
        }
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static OBSERVER: Observer = Observer;

fn check(cursor: impl Iterator<Item = u8>, expected: &[u8], steps: usize) {
    let mut cursor = std::hint::black_box(cursor);
    for i in 0..steps {
        assert_eq!(cursor.next(), expected.get(i).copied());
    }
    assert_eq!(FREE.load(Relaxed), 0);
    drop(cursor);
    assert_eq!(ALLOC.swap(0, Relaxed), 1);
    assert_eq!(FREE.swap(0, Relaxed), 1);
}

fn main() {
    assert!(matches!(reserve(u64::MAX, 7), Ok(Err(7))));
    let mut fixed = array().unwrap();
    assert_eq!(fixed.by_ref().take(3).collect::<Vec<_>>(), [4, 255, 0]);
    assert_eq!(fixed.next(), None);
    assert_eq!(fixed.next(), None);
    // A native consumer may abandon its cursor on unwind. The admitted
    // language bodies themselves contain no panic or callback edge.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for backwards in [true, false] {
        let aborted = std::panic::catch_unwind(|| {
            let mut owner = reserve(CAP as u64, 7).unwrap().unwrap();
            assert_eq!(append(&mut owner, &[1, 2, 3]), Ok(true));
            if backwards {
                let mut cursor = reverse(owner).unwrap();
                assert_eq!(cursor.next(), Some(3));
                std::panic::panic_any(7u8);
            } else {
                let mut cursor = forward(owner).unwrap();
                assert_eq!(cursor.next(), Some(1));
                std::panic::panic_any(7u8);
            }
        });
        assert_eq!(aborted.unwrap_err().downcast_ref::<u8>(), Some(&7));
        assert_eq!(ALLOC.swap(0, Relaxed), 1);
        assert_eq!(FREE.swap(0, Relaxed), 1);
    }
    std::panic::set_hook(hook);
    for steps in 0..=6 {
        for bytes in [&[][..], &[0, 255, 42][..]] {
            let mut items = Vec::with_capacity(CAP);
            items.extend_from_slice(bytes);
            check(vector(items).unwrap(), bytes, steps);
            for backwards in [true, false] {
                let mut owner = reserve(CAP as u64, 7).unwrap().unwrap();
                assert_eq!(pop(&mut owner), Ok(None));
                assert_eq!(append(&mut owner, bytes), Ok(true));
                assert_eq!(append(&mut owner, &[1; CAP + 1]), Ok(false));
                assert_eq!(append(&mut owner, &[99]), Ok(true));
                assert_eq!(pop(&mut owner), Ok(Some(99)));
                if backwards {
                    let expected = if bytes.is_empty() {
                        &[][..]
                    } else {
                        &[42, 255, 0][..]
                    };
                    check(reverse(owner).unwrap(), expected, steps);
                } else {
                    check(forward(owner).unwrap(), bytes, steps);
                }
            }
        }
    }
}
