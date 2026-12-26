// Pure decisions linked to the ordinary published helper. No foreign entry.
fn main() {
    for (word, pid) in [
        (i64::MIN, 0),
        (-1, 0),
        (0, 0),
        (1, 1),
        (2147483647, i32::MAX),
        (2147483648, 0),
    ] {
        assert_eq!(parent_pid(word).unwrap(), pid);
    }
    for word in [-4096, -4095, -4, -1, 0, 1] {
        assert_eq!(exec_error(word).unwrap(), (-4095..=-1).contains(&word));
    }
    assert!(retry_wait(-4, true, true).unwrap());
    for (waited, released, pending) in [
        (-4, false, true),
        (-4, true, false),
        (-10, true, true),
        (-14, true, true),
        (71, true, true),
    ] {
        assert!(!retry_wait(waited, released, pending).unwrap());
    }
    assert!(can_decode(71, 71, 4, true, true).unwrap());
    for (pid, word, n, done, same) in [
        (0, 0, 4, true, true),
        (71, 72, 4, true, true),
        (71, -4, 4, true, true),
        (71, 71, 0, true, true),
        (71, 71, 3, true, true),
        (71, 71, 4, false, true),
        (71, 71, 4, true, false),
    ] {
        assert!(!can_decode(pid, word, n, done, same).unwrap());
    }
    for status in [
        0,
        0x1700,
        0x7f00,
        0xff00,
        0x8b,
        0x137f,
        0x80,
        i32::MIN,
        i32::MAX,
        0xabcdef00u32 as i32,
    ] {
        let expected = if status & 127 == 0 {
            (status >> 8) & 255
        } else {
            1
        };
        assert_eq!(decode_status(71, status).unwrap(), i64::from(expected));
    }
}
