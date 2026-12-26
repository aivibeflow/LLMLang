// The MCP harness links these checks against the cold native exports.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

struct Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static RELEASES: AtomicUsize = AtomicUsize::new(0);
static DENY: AtomicBool = AtomicBool::new(false);

#[global_allocator]
static ALLOCATOR: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, SeqCst);
        if DENY.load(SeqCst) {
            std::ptr::null_mut()
        } else {
            System.alloc(layout)
        }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        RELEASES.fetch_add(1, SeqCst);
        System.dealloc(ptr, layout)
    }
}

#[cfg(diagnostic)]
fn main() {
    let mut values = vec![i64::MIN, i64::MAX, i64::MIN + 1, -1, 0, 1];
    for power in 0..=18 {
        let n = 10i64.pow(power);
        for magnitude in (n - 1)..=(n + 1) {
            values.extend([magnitude, -magnitude]);
        }
    }
    for n in values {
        let expected = format!("Error: Kernel(Errno({n}))\n");
        assert!(expected.len() <= 43);
        for size in 0..=44 {
            let mut dst = [0xa5; 48];
            let mut oracle = dst;
            let length = if expected.len() <= size {
                expected.len()
            } else {
                0
            };
            oracle[2..2 + length].copy_from_slice(&expected.as_bytes()[..length]);
            let before = CALLS.load(SeqCst);
            let count = errno_message(n, &mut dst[2..2 + size]).unwrap();
            assert_eq!(CALLS.load(SeqCst), before);
            assert_eq!(count as usize, length);
            assert_eq!(dst, oracle);
        }
    }
}

#[cfg(not(diagnostic))]
fn main() {
    for values in [
        vec![],
        vec![vec![]],
        vec![vec![], vec![]],
        vec![vec![], vec![0, 255, 9], vec![]],
        vec![vec![7; 4096], vec![8; 9]],
    ] {
        let original = values.clone();
        for separator in 0..=255 {
            let expected = values.join(&separator);
            for spare in [0, 1, 17] {
                let before = CALLS.load(SeqCst);
                let releases = RELEASES.load(SeqCst);
                let owner = join(&values, separator, spare).unwrap().unwrap();
                let actual = observe(owner).unwrap();
                assert_eq!(
                    CALLS.load(SeqCst) - before,
                    usize::from(expected.len() + spare as usize != 0)
                );
                assert_eq!(actual, expected);
                assert!(actual.capacity() >= actual.len() + spare as usize);
                assert_eq!(RELEASES.load(SeqCst), releases);
                drop(actual);
                assert_eq!(
                    RELEASES.load(SeqCst) - releases,
                    usize::from(expected.len() + spare as usize != 0)
                );
            }
        }
        assert_eq!(values, original);
    }
    let values = [vec![1, 2], vec![3]];
    let empty = [vec![], vec![]];
    DENY.store(true, SeqCst);
    let before = CALLS.load(SeqCst);
    let releases = RELEASES.load(SeqCst);
    let overflow = join(&values, 0, u64::MAX).unwrap();
    let separator_overflow = join(&empty, 0, u64::MAX).unwrap();
    let impossible = join(&[], 0, u64::MAX).unwrap();
    let refusal = join(&values, 0, 1).unwrap();
    DENY.store(false, SeqCst);
    assert_eq!(CALLS.load(SeqCst) - before, 1);
    assert!(matches!(overflow, Err(1)) && matches!(separator_overflow, Err(1)));
    assert!(matches!(impossible, Err(2)) && matches!(refusal, Err(2)));
    assert_eq!(RELEASES.load(SeqCst), releases);
    let retry = join(&values, 0, 1).unwrap().unwrap();
    assert_eq!(observe(retry).unwrap(), [1, 2, 0, 3]);
    assert_eq!(RELEASES.load(SeqCst) - releases, 1);
    assert_eq!(values, [vec![1, 2], vec![3]]);
}
