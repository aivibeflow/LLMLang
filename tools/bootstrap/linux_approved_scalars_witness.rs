// Linked against a cold MCP-built libc. Injections only exercise adapter branches.
fn main() {
    use std::fs::File;
    use std::os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::PermissionsExt,
    };
    let args: Vec<_> = std::env::args().collect();
    unsafe {
        errno_set(177).unwrap();
        if args.len() == 3 {
            let raw: i64 = args[2].parse().unwrap();
            let result = match args[1].as_str() {
                "dup" => dup(-1),
                "dup3" => dup3(-1, 211, -1),
                "fsync" => fsync(-1),
                "fchmod" => fchmod(-1, 0xabcd_01a4),
                "ftruncate" => ftruncate(-1, i64::MIN),
                _ => unreachable!(),
            }
            .unwrap();
            assert_eq!(result, if raw < 0 { -1 } else { raw as i32 });
            assert_eq!(
                errno_get().unwrap(),
                if raw < 0 { -raw as i32 } else { 177 }
            );
            return;
        }
        let file = File::create_new("scalar-test-file").unwrap();
        let fd = file.as_raw_fd();
        let other = dup(fd).unwrap();
        assert!(other >= 0 && other != fd);
        assert_eq!(errno_get().unwrap(), 177);
        assert_eq!(dup3(fd, other, 0x80000).unwrap(), other);
        let copy = File::from_raw_fd(other);
        assert_eq!(errno_get().unwrap(), 177);
        assert_eq!(ftruncate(other, 37).unwrap(), 0);
        assert_eq!(file.metadata().unwrap().len(), 37);
        assert_eq!(errno_get().unwrap(), 177);
        assert_eq!(fchmod(fd, 0xabcd_0180).unwrap(), 0);
        assert_eq!(copy.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(errno_get().unwrap(), 177);
        assert_eq!(fsync(fd).unwrap(), 0);
        assert_eq!(errno_get().unwrap(), 177);
        macro_rules! bad_fd {
            ($call:expr) => {{
                errno_set(177).unwrap();
                assert_eq!($call.unwrap(), -1);
                assert_eq!(errno_get().unwrap(), 9);
            }};
        }
        bad_fd!(dup(-1));
        bad_fd!(dup3(-1, other, 0));
        bad_fd!(fsync(-1));
        bad_fd!(fchmod(-1, 0));
        bad_fd!(ftruncate(-1, 0));
    }
}
