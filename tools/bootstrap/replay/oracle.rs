fn main() {
    assert_eq!(scalar(5, 6), Some(48));
    assert_eq!(scalar(-2, 0), Some(-2));
    assert_eq!(scalar(i32::MAX, -2), None);
    assert_eq!(scalar(i32::MAX - 1, 0), None);
}
