// Local predicates only. Foreign status and release facts are supplied.
fn main() {
    assert!(pair_prefix(0, 8, true).unwrap());
    for (status, bytes, released) in [
        (-14, 4, true),
        (-4, 8, true),
        (0, 7, true),
        (0, 9, true),
        (0, 8, false),
        (1, 8, true),
    ] {
        assert!(!pair_prefix(status, bytes, released).unwrap());
    }
    assert!(pair_fields(0, i32::MAX).unwrap());
    for (r, w) in [(5, 5), (-1, 4), (4, -1)] {
        assert!(!pair_fields(r, w).unwrap());
    }
    assert!(poll_frame(3, 3, 1, 6, 2, true).unwrap());
    for (fd, events, start, size, done) in [
        (4, 1, 6, 2, true),
        (3, 0, 6, 2, true),
        (3, 1, 4, 2, true),
        (3, 1, 6, 1, true),
        (3, 1, 6, 2, false),
    ] {
        assert!(!poll_frame(3, fd, events, start, size, done).unwrap());
    }
    assert!(poll_continue(false, 10, 0, 0).unwrap());
    for (phase, timeout, result, mask) in [
        (false, 10, -4, 0),
        (false, 10, 1, 1),
        (true, 1000, -4, 1),
        (true, 1000, 0, 0),
        (true, 10, 1, 1),
        (true, 1000, 1, 8),
    ] {
        assert!(!poll_continue(phase, timeout, result, mask).unwrap());
    }
    for mask in [i16::MIN, -1, 0, 1, 3, 9, i16::MAX] {
        assert_eq!(poll_continue(true, 1000, 1, mask).unwrap(), mask & 1 != 0);
    }
    for (created, passed, out, input, exit) in [
        (-24, true, 0, 0, 1),
        (0, false, 0, 0, 1),
        (0, true, -4, 0, 1),
        (0, true, 0, -4, 1),
        (0, true, -4, -4, 1),
        (0, true, 0, 0, 0),
    ] {
        assert_eq!(finish(created, passed, out, input).unwrap(), exit);
    }
}
