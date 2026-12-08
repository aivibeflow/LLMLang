fn main() {
    for index in 0..=255 {
        assert_eq!(scalar(index), Some(4 + 5 * index), "index {index}");
    }

    for index in [i32::MIN, -256, -1, 256, 257, i32::MAX] {
        assert_eq!(scalar(index), Some(-1), "index {index}");
    }
}
