fn main() {
    let cases = [i32::MIN, -1, 0, 8, 9, 1283, 1284, 1285, i32::MAX];
    for length in cases {
        for capacity in cases {
            assert_eq!(scalar(length, capacity), Some(i32::from(length <= capacity)));
        }
    }
}
