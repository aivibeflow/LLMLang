use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
static EVENTS: AtomicUsize = AtomicUsize::new(0);
struct Observer;
#[global_allocator]
static ALLOCATOR: Observer = Observer;
unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        EVENTS.fetch_add(1, SeqCst);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        EVENTS.fetch_add(1, SeqCst);
        System.dealloc(ptr, layout)
    }
}
fn main() {
    let mut checked = 0usize;
    let before = EVENTS.load(SeqCst);
    let mut run = |bytes: &[u8], expected: bool| {
        assert_eq!(test(std::hint::black_box(bytes)).unwrap(), expected);
        checked += 1;
    };
    let mut storage = [0xffu8; 130];
    for len in 0..=129 {
        let slice = &mut storage[1..1 + len];
        slice.fill(0xff);
        run(slice, false);
        if let Some(last) = slice.last_mut() {
            *last = 0;
            run(slice, len == WIDTH);
        }
    }
    let mut fixed = [0u8; WIDTH];
    for value in 1..=255u8 {
        fixed.fill(value);
        fixed[WIDTH - 1] = 0;
        run(&fixed, true);
        for i in 0..WIDTH - 1 {
            fixed[i] = 0;
            run(&fixed, false);
            fixed[i] = value;
        }
        fixed[WIDTH - 1] = value;
        run(&fixed, false);
    }
    assert_eq!(before, EVENTS.load(SeqCst));
    assert_eq!(checked, 259 + 255 * (WIDTH + 1));
    println!("{checked}");
}
