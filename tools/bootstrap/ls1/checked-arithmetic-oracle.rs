fn main() {
    assert_eq!(scalar(11, 3), Some(-47));
    assert_eq!(scalar(-2, 3), Some(5));
    assert_eq!(scalar(i32::MIN, 0), None);
    assert_eq!(scalar(1, i32::MAX), None);
    assert_eq!(scalar(1_000_000_000, 0), None);
}
