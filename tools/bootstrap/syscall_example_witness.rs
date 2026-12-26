// The driver imports only the exports of the cold, pinned Linux builds.
#[cfg(diagnostic)]
fn diagnostic(errno: i64) -> Vec<u8> {
    let mut dst = [0xa5; 27];
    let n = errno_message(errno, &mut dst).unwrap() as usize;
    assert!(n > 0 && n <= dst.len());
    assert!(dst[n..].iter().all(|x| *x == 0xa5));
    dst[..n].to_vec()
}

#[cfg(diagnostic)]
fn main() {
    use std::io::Read;
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    assert_eq!(input.len(), 4095 * 8);
    for (idx, record) in input.chunks_exact(8).enumerate() {
        let errno = i64::from_le_bytes(record.try_into().unwrap());
        assert_eq!(errno, idx as i64 + 1);
        let bytes = format!("Error: Kernel(Errno({errno}))\n");
        assert_eq!(diagnostic(errno), bytes.as_bytes());
        let mut short = [0xa5; 27];
        assert_eq!(
            errno_message(errno, &mut short[..bytes.len() - 1]).unwrap(),
            0
        );
        assert_eq!(short, [0xa5; 27]);
    }
}
#[cfg(steps)]
fn main() {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    for errno in 1..=4095 {
        let n = diagnostic_errno(-errno).unwrap();
        assert_eq!(n, errno);
        stdout.write_all(&n.to_le_bytes()).unwrap();
    }
    for raw in [i64::MIN, -4096, 0, 1, i64::MAX] {
        assert_eq!(diagnostic_errno(raw).unwrap(), 0);
    }
    for limit in [19, 8192, 16384, i64::MAX] {
        for count in [i64::MIN, -4095, -4, -1, 0, 1, 2, limit, i64::MAX] {
            let expected = if count == -4 {
                -4
            } else if (0..=limit).contains(&count) {
                count
            } else {
                -1
            };
            assert_eq!(read_window(count, limit).unwrap(), expected);
            for sent in [-1, 0, 1, limit - 1, limit] {
                let expected = if sent < 0 || sent >= limit {
                    -1
                } else if count == -4 {
                    sent
                } else if count > 0 && count <= limit - sent {
                    sent + count
                } else {
                    -1
                };
                assert_eq!(advance(sent, limit, count).unwrap(), expected);
            }
        }
    }
    for out in [-9, 0, 1] {
        for input in [-5, 0, 1] {
            for transfer in [-28, 0, 1] {
                let expected = if transfer != 0 {
                    transfer
                } else if out < 0 {
                    out
                } else {
                    input
                };
                assert_eq!(copy_result(transfer, out, input).unwrap(), expected);
                for ok in [true, false] {
                    assert_eq!(
                        tcp_result(ok, out, input, transfer).unwrap(),
                        i64::from(!ok || out < 0 || input < 0 || transfer < 0)
                    );
                    assert_eq!(
                        pipe_result(ok, out, input).unwrap(),
                        i64::from(!ok || out != 0 || input != 0)
                    );
                }
            }
        }
    }
    for low in 0..=65535i64 {
        let events = i64::from(low as i16);
        assert_eq!(
            pipe_exchange(0, 1, 1, events, 1, 120).unwrap(),
            events & 1 != 0
        );
        for status in [low, low - 65536, low + i64::from(i32::MIN)] {
            let expected = if status & 127 == 0 {
                (status >> 8) & 255
            } else {
                1
            };
            assert_eq!(wait_result(7, 7, status).unwrap(), expected);
        }
    }
    for pos in 0..6 {
        let mut a = [0, 1, 1, 1, 1, 120];
        a[pos] = -2;
        assert!(!pipe_exchange(a[0], a[1], a[2], a[3], a[4], a[5]).unwrap());
    }
    assert_eq!(wait_result(7, -4, 0).unwrap(), -1);
    assert_eq!(wait_result(7, 8, 0).unwrap(), 1);
    assert_eq!(wait_result(7, 7, 23 << 8).unwrap(), 23);
}
#[cfg(network)]
fn main() {
    assert_eq!(sockaddr_in_size().unwrap(), 16);
    let a = sockaddr_in_loopback(0);
    assert_eq!(
        (a.family, a.port, a.address.to_le_bytes()),
        (2, 0, [127, 0, 0, 1])
    );
}
