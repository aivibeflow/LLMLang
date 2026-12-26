// Local errno storage isolates the caller's mapping. It does not simulate
// thread/task selection or establish foreign-pointer retention properties.
type I32 = i32;
type I64 = i64;
type U8 = u8;
type U16 = u16;
type U32 = u32;
type U64 = u64;
type USize = usize;
type CMutPtr<T> = *mut T;
type CConstPtr<T> = *const T;

mod libc {
    thread_local! { static SLOT: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }; }
    pub fn errno_location() -> *mut i32 {
        SLOT.with(|cell| cell.as_ptr())
    }
    pub fn errno_set(value: i32) {
        SLOT.with(|cell| cell.set(value))
    }
}

fn main() {
    use std::ffi::CString;
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::args_os().nth(1).unwrap();
    let name = CString::new(path.as_encoded_bytes()).unwrap();
    let count = || std::fs::read_dir("/proc/self/fd").unwrap().count();
    let before = count();
    unsafe {
        let errno = libc::errno_location();
        libc::errno_set(77);
        // O_CREAT | O_EXCL | O_RDWR | O_CLOEXEC, in the private work directory.
        let fd = openat(-100, name.as_ptr().cast(), 0x800c2, 0o600);
        assert!(fd >= 0);
        assert_eq!(write(fd, b"abcd".as_ptr(), 4), 4);
        assert_eq!(pwrite64(fd, b"xy".as_ptr(), 2, 1), 2);
        let mut dst = [0xa5; 8];
        assert_eq!(pread64(fd, dst[1..].as_mut_ptr(), 6, 0), 4);
        assert_eq!(&dst, b"\xa5axyd\xa5\xa5\xa5");
        assert_eq!(lseek(fd, 0, 1), 4);
        assert_eq!(ftruncate(fd, 3), 0);
        assert_eq!(fchmod(fd, 0o640), 0);
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(fsync(fd), 0);
        let other = dup(fd);
        assert!(other >= 0 && other != fd);
        assert_eq!(dup3(fd, other, 0x80000), other);
        assert_eq!(lseek(other, -1, 2), 2);
        assert_eq!(read(fd, dst.as_mut_ptr(), 1), 1);
        assert_eq!(dst[0], b'y');
        assert_eq!(close(other), 0);
        assert_eq!(truncate(name.as_ptr().cast(), 1), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"a");
        assert_eq!(close(fd), 0);
        assert_eq!(*errno, 77);

        let mut pair = [-1; 4];
        assert_eq!(pipe2(pair[1..].as_mut_ptr(), 0x80800), 0);
        assert_eq!((pair[0], pair[3]), (-1, -1));
        assert_eq!(read(pair[1], dst[1..].as_mut_ptr(), 2), -1);
        assert_eq!(*errno, 11);
        assert_eq!((dst[0], dst[3]), (b'y', b'y'));
        assert_eq!(write(pair[2], b"ok".as_ptr(), 2), 2);
        assert_eq!(close(pair[2]), 0);
        assert_eq!(read(pair[1], dst[1..].as_mut_ptr(), 2), 2);
        assert_eq!(&dst[1..3], b"ok");
        assert_eq!(read(pair[1], dst.as_mut_ptr(), 1), 0);
        assert_eq!(lseek(pair[1], 0, 1), -1);
        assert_eq!(*errno, 29);
        assert_eq!(close(pair[1]), 0);
        assert_eq!(pread64(-1, dst.as_mut_ptr(), 1, 0), -1);
        assert_eq!(*errno, 9);
        assert_eq!(close(-1), -1);
        assert_eq!(*errno, 9);
    }
    assert_eq!(count(), before);
}
