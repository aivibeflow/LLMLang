// Host-only observations at the integer ABI. No File owner crosses this boundary.
use std::os::fd::AsRawFd;
fn main() {
    extern "C" {
        fn close(fd: i32) -> i32;
        fn lseek(fd: i32, delta: i64, origin: i32) -> i64;
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    let a = std::fs::File::create_new("a").unwrap();
    let b = std::fs::File::create_new("b").unwrap();
    let src = a.as_raw_fd();
    let peer = b.as_raw_fd();
    unsafe {
        errno_set(313).unwrap();
        let dst = dup(peer).unwrap();
        assert!(dst >= 0 && dst != src && dst != peer);
        assert_eq!(errno_get().unwrap(), 313);
        assert_eq!(fcntl(dst, 1), 0);
        assert_eq!(lseek(dst, 11, 0), 11);
        assert_eq!(lseek(peer, 0, 1), 11);
        assert_eq!(lseek(src, 3, 0), 3);
        for (source, target, flags, expected) in
            [(src, src, 0, 22), (src, dst, 1, 22), (-1, dst, 0, 9)]
        {
            errno_set(313).unwrap();
            assert_eq!(dup3(source, target, flags).unwrap(), -1);
            assert_eq!(errno_get().unwrap(), expected);
            assert_eq!(lseek(src, 0, 1), 3);
            assert_eq!(lseek(dst, 0, 1), 11);
        }
        for flags in [0x80000, 0] {
            errno_set(313).unwrap();
            assert_eq!(dup3(src, dst, flags).unwrap(), dst);
            assert_eq!(errno_get().unwrap(), 313);
            assert_eq!(fcntl(dst, 1), i32::from(flags != 0));
            assert_eq!(lseek(dst, 0, 1), 3);
            assert_eq!(lseek(peer, 0, 1), 11);
        }
        assert_eq!(lseek(dst, 4, 1), 7);
        assert_eq!(lseek(src, 0, 1), 7);
        assert_eq!(close(dst), 0);
        assert_eq!(lseek(src, 0, 1), 7);
        assert_eq!(dup(-1).unwrap(), -1);
        assert_eq!(errno_get().unwrap(), 9);
    }
}
