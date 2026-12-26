// The formatter and the control library are standalone rlibs. Pass the
// actual formatted lengths between them without performing a kernel write.
#[cfg(formatter)]
fn main() {
    for n in [1i64, 4, 9, 10, 28, 99, 100, 999, 1000, 4095] {
        let mut bytes = [0xa5; 27];
        let count = errno_message(n, &mut bytes).unwrap() as usize;
        assert_eq!(
            &bytes[..count],
            format!("Error: Kernel(Errno({n}))\n").as_bytes()
        );
        assert!(bytes[count..].iter().all(|b| *b == 0xa5));
        println!("{} {}", -n, count);
    }
}

#[cfg(control)]
fn main() {
    let mut seen = 0;
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (word, used) = line.split_once(' ').unwrap();
        let raw = word.parse::<i64>().unwrap();
        let n = used.parse::<i64>().unwrap();
        assert_eq!(diagnostic_bytes(raw).unwrap(), n);
        assert_eq!(diagnostic_fd(raw, n).unwrap(), 2);
        for wrong in [-1, 0, n - 1, n + 1, i64::MAX] {
            assert_eq!(diagnostic_fd(raw, wrong).unwrap(), -1);
        }
        seen += 1;
    }
    assert_eq!(seen, 10);
    for raw in [i64::MIN, -4096, 0, 1, i64::MAX] {
        assert_eq!(diagnostic_bytes(raw).unwrap(), 0);
        assert_eq!(diagnostic_fd(raw, 0).unwrap(), -1);
    }
    for (count, sent, written, expected) in [
        (-4, 0, 0, -4),
        (0, 0, 0, 0),
        (8193, 0, 1, -1),
        (8192, 8191, 1, 8192),
        (5, 1, -4, 1),
        (5, 1, 0, -1),
        (5, 1, 5, -1),
        (5, 1, 2, 3),
    ] {
        assert_eq!(echo_prefix(count, sent, written).unwrap(), expected);
    }
    for (transfer, output, input, result) in [
        (0, 0, 0, 0),
        (-28, 0, 0, 1),
        (1, 0, 0, 1),
        (0, -9, 0, 1),
        (0, 0, -9, 1),
    ] {
        assert_eq!(copy_exit(transfer, output, input).unwrap(), result);
    }
    for (events, out, input, code) in [(1, 0, 0, 0), (2, 0, 0, 1), (1, -9, 0, 1), (1, 0, -9, 1)] {
        assert_eq!(
            pipe_exit(0, 1, 1, events, 1, 120, out, input).unwrap(),
            code
        );
    }
    for (child, waited, status, code) in [
        (-1, 0, 0, 1),
        (0, 0, 0, -2),
        (7, -4, 0, -1),
        (7, 8, 0, 1),
        (7, 7, 9, 1),
        (7, 7, 23 << 8, 23),
    ] {
        assert_eq!(wait_step(child, waited, status).unwrap(), code);
    }
    for (ok, s, c, l, code) in [
        (true, 0, 0, 0, 0),
        (false, 0, 0, 0, 1),
        (true, -9, 0, 0, 1),
        (true, 0, -9, 0, 1),
        (true, 0, 0, -9, 1),
    ] {
        assert_eq!(tcp_exit(ok, s, c, l).unwrap(), code);
    }
}
