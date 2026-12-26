// Private pure comparison. No descriptors, foreign writes or socket calls.
fn main() {
    let address = sockaddr_in_loopback(0);
    let size = sockaddr_in_size().unwrap();
    assert_eq!(size, 16);
    assert_eq!(size as usize, std::mem::size_of_val(&address));
    assert_eq!((address.family, address.port), (2, 0));
    assert_eq!(address.address.to_le_bytes(), [127, 0, 0, 1]);
    for raw in [i64::MIN, -4095, -4, -1, 0, 1, i64::MAX] {
        for reported in [i32::MIN, -1, 0, 1, 15, 16, 17, i32::MAX] {
            let length = guard(raw, reported);
            for client in [-1, 0, 2] {
                for server in [-1, 0, 3] {
                    let expected = if length == 0 || client < 0 { 1 } else if server < 0 { 2 } else { 3 };
                    assert_eq!(depth(raw, reported, client, server), expected);
                }
            }
            for mask in 0..16 {
                let close = |bit: i32| if mask & bit != 0 { -5 } else { 0 };
                let observed = status(raw, reported, mask & 8 == 0, close(4), close(2), close(1));
                assert_eq!(observed, i32::from(length == 0 || mask != 0));
            }
            assert_eq!(length, if raw == 0 && reported == size as i32 { 16 } else { 0 });
        }
    }
}
