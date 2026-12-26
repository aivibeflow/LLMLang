include!("capacity.rs");
include!("stride.rs");
include!("signed_read.rs");
include!("layout.rs");
include!("stored.rs");

fn main() {
    for x in [i32::MIN, -1, 0, 1, 255, 256, i32::MAX] {
        for y in [i32::MIN, -1, 0, 1, 255, 256, i32::MAX] {
            assert_eq!(SELECTED_capacity(x, y), Some(i32::from(x <= y)));
            assert_eq!(SELECTED_stored(x, y), Some(i32::from(x < y)));
        }
    }
    let data = [0, 1, 127, 128, 255];
    for x in -1..=256 {
        assert_eq!(
            SELECTED_stride(x),
            Some(if (0..=255).contains(&x) {
                4 + x * 5
            } else {
                -1
            })
        );
        assert_eq!(
            SELECTED_signed_read(&data, x),
            Some(data.get(x as usize).copied().map_or(-1, i32::from))
        );
    }
    for count in 1..=256 {
        let n = 4 + 5 * count as usize;
        for length in [n - 1, n, n + 1] {
            assert_eq!(
                SELECTED_layout(&vec![0xab; length], count),
                Some(i32::from(length == n))
            );
        }
    }
    for count in [i32::MIN, 0, 257, i32::MAX] {
        assert_eq!(SELECTED_layout(&[], count), Some(0));
    }
}
