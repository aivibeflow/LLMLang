// These are synthetic observations, not evidence for issuing a kernel loan.
fn main() {
    for capacity in [19, 8192, 16384] {
        assert_eq!(send_extent(capacity, 7, 4, true).unwrap(), 3);
        assert_eq!(send_extent(capacity, capacity + 1, 0, true).unwrap(), 0);
        assert_eq!(send_extent(capacity, 7, 0, false).unwrap(), 0);
        assert_eq!(send_extent(capacity, 7, 7, true).unwrap(), 0);
    }
    for (start, raw, stored, done, expected) in [
        (0, 6, 6, true, 6),
        (6, -4, 0, true, 6),
        (6, 13, 13, true, 19),
        (6, 13, 12, true, -1),
        (6, 13, 13, false, -1),
        (6, 14, 14, true, -1),
        (6, 0, 0, true, -1),
        (6, -4, 0, false, -1),
        (19, 1, 1, true, -1),
    ] {
        assert_eq!(receive_end(start, raw, stored, done).unwrap(), expected);
    }
    for (input, output, closed, result) in [
        (-2, 0, false, -2),
        (7, -17, true, -17),
        (7, -17, false, 0),
        (7, 8, true, 0),
    ] {
        assert_eq!(copy_open_error(input, output, closed).unwrap(), result);
    }
    assert!(endpoint_frame(0, 16, 16, 16, 4, true).unwrap());
    for (raw, n, m, k, done) in [
        (-14, 16, 16, 4, true),
        (0, 17, 16, 4, true),
        (0, 12, 12, 4, true),
        (0, 16, 15, 4, true),
        (0, 16, 16, 3, true),
        (0, 16, 16, 4, false),
    ] {
        assert!(!endpoint_frame(raw, 16, n, m, k, done).unwrap());
    }
    let local = u32::from_le_bytes([127, 0, 0, 1]);
    assert!(loopback_fields(2, 45123u16.to_be(), local, 0, 0).unwrap());
    assert!(!loopback_fields(2, 0, local, 0, 0).unwrap());
    assert!(!loopback_fields(2, 1, local.swap_bytes(), 0, 0).unwrap());
    assert!(!loopback_fields(2, 1, local, 0, 1).unwrap());
    for word in [-4095, -4, 0, 2147483647] {
        assert_eq!(socket_word(word).unwrap(), word as i32);
    }
    assert_eq!(socket_word(4294967296).unwrap(), -1);
    for (listener, client, server, depth) in [
        (-1, -1, -1, 0),
        (0, -1, -1, 1),
        (3, 4, -1, 2),
        (3, 4, 5, 3),
        (3, 4, 4, 0),
        (3, -1, 5, 0),
    ] {
        assert_eq!(cleanup_depth(listener, client, server).unwrap(), depth);
    }
}
