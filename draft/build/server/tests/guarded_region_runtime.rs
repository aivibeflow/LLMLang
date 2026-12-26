//! Focused observations against the native runtime used by generated code.
include!("../../../src/server/native_region_runtime.rs");

#[cfg(test)]
#[test]
fn failed_transfer_releases_writer_without_publishing_partial_debit_or_journal() {
    use __llmlang_region::{admit, checked_add, read, update};
    let initial = (100i64, 50i64, 0i64, 0i64, 0i64);
    let region = admit::<_, 3, 7>(
        initial,
        |_| true,
        |a, b| {
            a.2 == 0 && b.2 == 1 && b.3 > 0 && b.3 == b.4 && a.0 - b.0 == b.3 && b.1 - a.1 == b.4
        },
    )
    .unwrap();
    for mode in 0..4 {
        assert_eq!(
            update(&region, 25, |draft, n| {
                draft.0 -= n;
                draft.2 = 1;
                draft.3 = n;
                if mode == 0 {
                    return Some(false);
                }
                if mode == 1 {
                    checked_add(i64::MAX, n)?;
                }
                draft.1 += n;
                if mode == 3 {
                    draft.4 = n;
                }
                Some(true)
            }),
            mode == 3
        );
        assert_eq!(
            read(&region, |s| *s),
            if mode == 3 {
                (75, 75, 1, 25, 25)
            } else {
                initial
            }
        );
    }
}
