// Exercise both families against one restored provider selection.
fn main() {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::PermissionsExt;
    let file = std::fs::File::create_new("descriptor").unwrap();
    unsafe {
        let slot = errno_location().unwrap();
        errno_set(177).unwrap();
        let fd = file.as_raw_fd();
        let copy = dup(fd).unwrap();
        assert!(copy >= 0 && copy != fd);
        assert_eq!(lseek(copy, 37, 0).unwrap(), 37);
        assert_eq!(lseek(fd, 0, 1).unwrap(), 37);
        assert_eq!(dup3(fd, copy, 0x80000).unwrap(), copy);
        assert_eq!(ftruncate(copy, 41).unwrap(), 0);
        assert_eq!(fchmod(copy, 0xabcd_0180).unwrap(), 0);
        assert_eq!(fsync(copy).unwrap(), 0);
        assert_eq!(file.metadata().unwrap().len(), 41);
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(close(copy).unwrap(), 0);
        assert_eq!(errno_get().unwrap(), 177);
        assert_eq!(dup3(fd, fd, 0).unwrap(), -1);
        assert_eq!(errno_get().unwrap(), 22);
        assert_eq!(lseek(fd, 0, 1).unwrap(), 37);
        assert_eq!(errno_get().unwrap(), 22);

        macro_rules! bad_fd {
            ($call:expr) => {{
                errno_set(177).unwrap();
                assert_eq!($call.unwrap(), -1);
                assert_eq!(errno_get().unwrap(), 9);
            }};
        }
        bad_fd!(dup(-1));
        bad_fd!(dup3(-1, 211, 0));
        bad_fd!(ftruncate(-1, 0));
        bad_fd!(fchmod(-1, 0));
        bad_fd!(fsync(-1));
        bad_fd!(close(-1));
        bad_fd!(lseek(-1, 0, 0));
        let mut buffer = [0xa5; 44];
        let n = errno_message(errno_get().unwrap() as i64, &mut buffer).unwrap() as usize;
        assert_eq!(&buffer[..n], b"Error: Kernel(Errno(9))\n");
        assert_eq!(buffer[n], 0xa5);
        assert_eq!(slot, errno_location().unwrap());
        assert_eq!(*slot, 9);
    }
}
