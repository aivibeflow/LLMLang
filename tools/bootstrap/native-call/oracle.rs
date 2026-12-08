fn main() {
    assert_eq!(scalar(9, 20), Some(12));
    assert_eq!(scalar(30, -7), Some(-36));
    assert_eq!(scalar(-1, i32::MAX), None);
    assert_eq!(scalar(0, i32::MAX), None);
}
