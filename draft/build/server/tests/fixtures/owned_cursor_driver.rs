use llmlang_native::{
    __append_symbol as append, __array_symbol as array, __choose_symbol as choose,
    __forward_symbol as forward, __pop_symbol as pop, __reserve_symbol as reserve,
    __reverse_symbol as reverse, __transfer_symbol as transfer, __vector_symbol as vector,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const CAP: usize = 137;
static ALLOC: AtomicUsize = AtomicUsize::new(0);
static FREE: AtomicUsize = AtomicUsize::new(0);
// Two distinct reservation sizes identify the two owners. Record pointer
// identity and destruction order without allocating inside the allocator.
const LEFT: usize = 149;
const RIGHT: usize = 151;
static ADDR: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static EVENTS: AtomicUsize = AtomicUsize::new(0);
static DENY: AtomicUsize = AtomicUsize::new(0);

fn slot(layout: Layout) -> Option<usize> {
    match (layout.size(), layout.align()) {
        (LEFT, 1) => Some(0),
        (RIGHT, 1) => Some(1),
        _ => None,
    }
}

fn event(code: usize) {
    EVENTS
        .fetch_update(Relaxed, Relaxed, |v| {
            Some(v.wrapping_mul(10).wrapping_add(code))
        })
        .unwrap();
}

struct Observer;
unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == CAP && layout.align() == 1 {
            ALLOC.fetch_add(1, Relaxed);
        }
        if let Some(i) = slot(layout) {
            if i == 1 && DENY.swap(0, Relaxed) == 1 {
                event(9);
                return std::ptr::null_mut();
            }
            let ptr = unsafe { System.alloc(layout) };
            let prior = ADDR[i].swap(ptr as usize, Relaxed);
            event(if prior == 0 { i + 1 } else { 8 });
            return ptr;
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if layout.size() == CAP && layout.align() == 1 {
            FREE.fetch_add(1, Relaxed);
        }
        if let Some(i) = slot(layout) {
            let original = ADDR[i].swap(0, Relaxed);
            event(if original == pointer as usize {
                i + 3
            } else {
                8
            });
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

fn finished(events: usize) {
    assert_eq!(EVENTS.swap(0, Relaxed), events);
    assert!(ADDR.iter().all(|slot| slot.load(Relaxed) == 0));
}

fn check_exits() {
    // Events 1,2 allocate left/right. Events 3,4 release the same pointers.
    // Event 9 denies a reservation. Any pointer mismatch records 8.
    for left in [false, true] {
        for steps in 0..=5 {
            let mut a = reserve(LEFT as u64, 7).unwrap().unwrap();
            let mut b = reserve(RIGHT as u64, 7).unwrap().unwrap();
            assert_eq!(append(&mut a, &[0, 255, 1]), Ok(true));
            assert_eq!(append(&mut b, &[2, 3, 4]), Ok(true));
            let mut cursor = choose(a, b, left).unwrap();
            let expected = if left { [0, 255, 1] } else { [4, 3, 2] };
            for i in 0..steps {
                assert_eq!(cursor.next(), expected.get(i).copied());
            }
            assert_eq!(EVENTS.load(Relaxed), if left { 124 } else { 123 });
            drop(cursor);
            finished(if left { 1243 } else { 1234 });
        }
    }
    for (capacity, empty, cancel, deny, expected, events) in [
        (RIGHT as u64, false, true, false, Err(7), 1243),
        (RIGHT as u64, true, false, false, Err(7), 1243),
        (RIGHT as u64, false, false, true, Err(7), 193),
        (RIGHT as u64, false, true, true, Err(7), 193),
        (u64::MAX, false, false, false, Err(7), 13),
        (0, false, false, false, Err(255), 13),
        (RIGHT as u64, false, false, false, Ok(255), 1234),
    ] {
        let mut a = reserve(LEFT as u64, 7).unwrap().unwrap();
        if !empty {
            assert_eq!(append(&mut a, &[0, 1, 255]), Ok(true));
        }
        DENY.store(deny as usize, Relaxed);
        let result = transfer(a, capacity, 7, cancel).unwrap();
        assert_eq!(DENY.load(Relaxed), 0);
        let observed = result.map(|mut output| {
            assert_eq!(EVENTS.load(Relaxed), 123);
            let byte = pop(&mut output).unwrap().unwrap();
            assert_eq!(pop(&mut output), Ok(None));
            byte
        });
        assert_eq!(observed, expected);
        finished(events);
    }
}

fn main() {
    check_exits();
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
