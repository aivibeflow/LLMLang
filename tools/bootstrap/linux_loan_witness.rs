// Compiled with the recovered syscall and errno exports in a fresh directory.
use checked::{openat, read, write, Failure::*};
use std::{io::Write, os::fd::AsRawFd, ptr};

#[test]
fn reject_invalid_owners_before_syscall() {
    errno_set(711).unwrap();
    let mut buf = [0u8; 16];
    let p = buf.as_mut_ptr();
    let other = [0u8; 16];
    for n in [0, 1] {
        assert_eq!(read(-1, ptr::null_mut(), n, &mut buf, 0), Err(Null));
        assert_eq!(write(-1, ptr::null(), n, &buf, 0), Err(Null));
    }
    assert_eq!(read(-1, p, 17, &mut buf, 0), Err(Extent));
    assert_eq!(read(-1, p, 3, &mut buf, 1), Err(Address));
    assert_eq!(write(-1, other.as_ptr(), 1, &buf, 0), Err(Address));
    assert_eq!(openat(-100, ptr::null(), 0, 0, &buf, 0), Err(Null));
    assert_eq!(openat(-100, p, 0, 0, &buf[..7], 0), Err(Extent));
    let plain = [1; 16];
    assert_eq!(
        openat(-100, plain.as_ptr(), 0, 0, &plain, 0),
        Err(Terminator)
    );
    assert_eq!(errno_get().unwrap(), 711);
    assert_eq!(buf, [0; 16]);
}

#[test]
fn exclusive_create_and_reopen() {
    use std::os::unix::fs::PermissionsExt;
    // Relative to the fresh private test directory. Only the prefix through
    // NUL is part of the name. The seven readable padding bytes remain live.
    let name = b":loan.data\0ABCDEFG";
    let ptr = name[1..].as_ptr();
    let create = || openat(-100, ptr, 1 | 64 | 128 | 0x80000, 0x12340180, name, 1).unwrap();
    errno_set(91).unwrap();
    let out = create();
    assert!(out >= 0);
    assert_eq!(errno_get().unwrap(), 91);
    assert_eq!(create(), -1);
    assert_eq!(errno_get().unwrap(), 17);
    let source = b"!!abcdef??";
    assert_eq!(write(out, source[2..].as_ptr(), 6, source, 2), Ok(6));
    assert_eq!(write(out, source[10..].as_ptr(), 0, source, 10), Ok(0));
    assert_eq!(errno_get().unwrap(), 17);
    assert_eq!(close(out).unwrap(), 0);
    assert_eq!(std::fs::read("loan.data").unwrap(), b"abcdef");
    assert_eq!(
        std::fs::metadata("loan.data").unwrap().permissions().mode() & 0o077,
        0
    );
    let input = openat(-100, ptr, 0x80000, 0, name, 1).unwrap();
    assert!(input >= 0);
    let mut dst = [0xa5; 18];
    assert_eq!(read(input, dst[18..].as_mut_ptr(), 0, &mut dst, 18), Ok(0));
    assert_eq!(read(input, dst[3..].as_mut_ptr(), 10, &mut dst, 3), Ok(6));
    let mut expected = [0xa5; 18];
    expected[3..9].copy_from_slice(b"abcdef");
    assert_eq!(dst, expected);
    assert_eq!(read(input, dst[9..].as_mut_ptr(), 4, &mut dst, 9), Ok(0));
    assert_eq!(dst, expected);
    assert_eq!(errno_get().unwrap(), 17);
    assert_eq!(close(input).unwrap(), 0);
    assert_eq!(read(-1, dst[2..].as_mut_ptr(), 4, &mut dst, 2), Ok(-1));
    assert_eq!(errno_get().unwrap(), 9);
    assert_eq!(&dst[..2], &expected[..2]);
    assert_eq!(&dst[6..], &expected[6..]);
    errno_set(92).unwrap();
    assert_eq!(write(-1, source.as_ptr(), 2, source, 0), Ok(-1));
    assert_eq!(errno_get().unwrap(), 9);
}

#[test]
fn retry_does_not_consume_failed_loan() {
    use std::os::unix::net::UnixStream;
    let (mut tx, rx) = UnixStream::pair().unwrap();
    rx.set_nonblocking(true).unwrap();
    let mut bytes = [7; 12];
    let fd = rx.as_raw_fd();
    assert_eq!(read(fd, bytes[4..].as_mut_ptr(), 6, &mut bytes, 4), Ok(-1));
    assert_eq!(errno_get().unwrap(), 11);
    assert_eq!((&bytes[..4], &bytes[10..]), (&[7; 4][..], &[7; 2][..]));
    bytes[4..10].fill(0xdb);
    tx.write_all(b"abc").unwrap();
    assert_eq!(read(fd, bytes[4..].as_mut_ptr(), 6, &mut bytes, 4), Ok(3));
    assert_eq!(&bytes[4..7], b"abc");
    assert_eq!(&bytes[7..10], &[0xdb; 3]);
    assert_eq!(errno_get().unwrap(), 11);
}

#[test]
fn slot_cannot_also_supply_shared_input() {
    errno_set(53).unwrap();
    let slot = errno_location().unwrap();
    // The verified fallback slot is initialized and thread-local. Keep this
    // shared borrow only for the address check, with no intervening store.
    let view = unsafe { std::slice::from_raw_parts(slot.cast::<u8>(), 4) };
    assert_eq!(write(-1, view.as_ptr(), 4, view, 0), Err(SlotAlias));
    assert_eq!(errno_get().unwrap(), 53);
}

#[test]
fn short_path_boundary() {
    let mut bytes = [1; 264];
    bytes[256] = 0;
    assert_eq!(
        openat(-100, bytes.as_ptr(), 0, 0, &bytes, 0),
        Err(Terminator)
    );
    bytes[255] = 0;
    assert_eq!(
        openat(-100, bytes.as_ptr(), 0, 0, &bytes[..262], 0),
        Err(Extent)
    );
}

#[test]
fn nonblocking_partial_progress_reborrows_only_the_suffix() {
    use std::os::unix::net::UnixStream;
    let (tx, rx) = UnixStream::pair().unwrap();
    tx.set_nonblocking(true).unwrap();
    rx.set_nonblocking(true).unwrap();
    let count = 4 * 1024 * 1024;
    let owner = (0..count + 6).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    let mut received = vec![0xcc; count + 6];
    let mut sent = 0;
    let mut copied = 0;
    let mut calls = 0;
    errno_set(44).unwrap();
    while sent < count {
        let start = sent + 3;
        let n = write(
            tx.as_raw_fd(),
            owner[start..].as_ptr(),
            (count - sent) as u64,
            &owner,
            start,
        )
        .unwrap();
        assert!(n > 0 && n as usize <= count - sent);
        sent += n as usize;
        calls += 1;
        while copied < sent {
            let dst = copied + 3;
            let k = read(
                rx.as_raw_fd(),
                received[dst..].as_mut_ptr(),
                (sent - copied) as u64,
                &mut received,
                dst,
            )
            .unwrap();
            assert!(k > 0 && k as usize <= sent - copied);
            copied += k as usize;
        }
    }
    assert!(
        calls > 1,
        "fixture requires a Unix stream send buffer below 4 MiB"
    );
    assert_eq!(errno_get().unwrap(), 44);
    assert_eq!(&received[..3], &[0xcc; 3]);
    assert_eq!(&received[3..count + 3], &owner[3..count + 3]);
    assert_eq!(&received[count + 3..], &[0xcc; 3]);
}

// Exercise the proposed flags without mode truncation. The host filesystem
// and kernel are observations only. No descriptor class follows from this.
#[test]
fn bounded_regular_file_round_trip() {
    const N: usize = 16384;
    let name = b"bounded.data\0abcdefg";
    let source = std::array::from_fn::<_, N, _>(|i| (i ^ (i >> 8)) as u8);
    errno_set(713).unwrap();
    let out = openat(-100, name.as_ptr(), 0o2000301, 0o600, name, 0).unwrap();
    assert!(out >= 0);
    assert_eq!(write(out, source.as_ptr(), N as u64, &source, 0), Ok(N as i64));
    assert_eq!(close(out).unwrap(), 0);
    let input = openat(-100, name.as_ptr(), 0o2000000, 0, name, 0).unwrap();
    assert!(input >= 0);
    let mut dst = [0xa5; N + 2];
    let mut progress = 0;
    while progress < N {
        let start = 1 + progress;
        let count = (N - progress) as u64;
        let k = read(input, dst[start..].as_mut_ptr(), count, &mut dst, start).unwrap();
        assert!(k > 0 && k as u64 <= count);
        progress += k as usize;
        assert_eq!(&dst[1..1 + progress], &source[..progress]);
        assert_eq!(dst[0], 0xa5);
        assert!(dst[1 + progress..].iter().all(|&b| b == 0xa5));
    }
    assert_eq!(close(input).unwrap(), 0);
    assert_eq!(errno_get().unwrap(), 713);
}
