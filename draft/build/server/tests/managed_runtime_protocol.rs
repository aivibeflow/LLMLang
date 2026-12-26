//! Unchecked observations of the same Rust file embedded by native builds.
#![allow(dead_code)]
include!("../../../src/server/native_region_runtime.rs");
use __llmlang_region::{admit, checked_add, read, update};
use std::{cell::Cell, panic::catch_unwind};

thread_local! {
    static SEEN: Cell<Option<(bool,bool)>> = const { Cell::new(None) };
}
fn observe(before: &bool, after: &bool) {
    SEEN.with(|s| assert_eq!(s.replace(Some((*before, *after))), None));
}

#[test]
fn conditional_publication() {
    assert!(admit::<_, 0, 0>(true, |_| false, |_, _| true).is_none());
    for old in [false, true] {
        for new in [false, true] {
            for decision in [None, Some(false), Some(true)] {
                for valid in [false, true] {
                    let validator: fn(&bool, &bool) -> bool = if valid {
                        |a, b| {
                            observe(a, b);
                            true
                        }
                    } else {
                        |a, b| {
                            observe(a, b);
                            false
                        }
                    };
                    let r = admit::<_, 0, 0>(old, |_| true, validator).unwrap();
                    let ok = update(&r, 7, |v, n| {
                        assert_eq!((*v, n), (old, 7));
                        *v = new;
                        assert_eq!(read(&r, |x| *x), old);
                        assert!(!update(&r, 0, |_, _| unreachable!()));
                        decision
                    });
                    let invoked = decision == Some(true);
                    assert_eq!(SEEN.with(Cell::take), invoked.then_some((old, new)));
                    assert_eq!(ok, invoked && valid);
                    let published = if ok { new } else { old };
                    assert_eq!(read(&r, |x| *x), published);
                    assert_eq!(update(&r, 0, |_, _| Some(true)), valid);
                    assert_eq!(SEEN.with(Cell::take), Some((published, published)));
                }
            }
        }
    }
}

#[test]
fn discard_and_reacquire_after_early_exit() {
    let r = admit::<_, 0, 0>(
        (100u64, 50u64),
        |_| true,
        |before, after| {
            assert_eq!(*before, (100, 50));
            assert_ne!(after.1, 51, "injected validation panic");
            after.0 + after.1 == 150
        },
    )
    .unwrap();
    assert!(!update(&r, 0, |v, _| {
        v.0 = 70;
        v.1 = checked_add(u64::MAX, 1)?;
        Some(true)
    }));
    assert!(catch_unwind(|| update(&r, 0, |v, _| {
        v.0 = 80;
        panic!("injected edit panic")
    }))
    .is_err());
    assert!(catch_unwind(|| update(&r, 0, |v, _| {
        *v = (99, 51);
        Some(true)
    }))
    .is_err());
    assert_eq!(read(&r, |x| *x), (100, 50));
    assert!(update(&r, 0, |v, _| {
        *v = (70, 80);
        Some(true)
    }));
    assert_eq!(read(&r, |x| *x), (70, 80));
}
