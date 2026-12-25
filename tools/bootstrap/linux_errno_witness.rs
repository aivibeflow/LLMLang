// Linked by check_linux_errno.py against the recovered Linux library.
fn main() {
    use std::os::fd::IntoRawFd;
    let args: Vec<String> = std::env::args().collect();
    unsafe {
        if let Some(word) = args.get(1) {
            let raw: i64 = word.parse().unwrap();
            errno_set(177).unwrap();
            let result = lseek(-1, i64::MIN, -1).unwrap();
            let error = (-4095..=-1).contains(&raw);
            assert_eq!(result, if error { -1 } else { raw });
            assert_eq!(
                errno_get().unwrap(),
                if error { (-raw) as i32 } else { 177 }
            );
            return;
        }
        let p = errno_location().unwrap();
        assert!(!p.is_null());
        assert_eq!(*p, 0);
        *p = i32::MIN;
        assert_eq!(errno_get().unwrap(), i32::MIN);
        errno_set(i32::MAX).unwrap();
        assert_eq!(*p, i32::MAX);
        let address = p as usize;
        std::thread::spawn(move || {
            assert_ne!(errno_location().unwrap() as usize, address);
            assert_eq!(errno_get().unwrap(), 0);
            errno_set(1234).unwrap();
            assert_eq!(errno_get().unwrap(), 1234);
        })
        .join()
        .unwrap();
        assert_eq!(errno_get().unwrap(), i32::MAX);
        let fd = std::fs::File::open(&args[0]).unwrap().into_raw_fd();
        let offset = (1i64 << 34) + 19;
        assert_eq!(lseek(fd, offset, 0).unwrap(), offset);
        assert_eq!(lseek(fd, -17, 1).unwrap(), offset - 17);
        assert_eq!(*p, i32::MAX);
        assert_eq!(lseek(fd, -1, 0).unwrap(), -1);
        assert_eq!(*p, 22);
        assert_eq!(close(fd).unwrap(), 0);
        assert_eq!(*p, 22);
        assert_eq!(close(-1).unwrap(), -1);
        assert_eq!(*p, 9);
        let mut bytes = [0xa5; 44];
        let n = errno_message(errno_get().unwrap() as i64, &mut bytes).unwrap() as usize;
        assert_eq!(&bytes[..n], b"Error: Kernel(Errno(9))\n");
        assert_eq!(bytes[n], 0xa5);
        assert_eq!(errno_get().unwrap(), 9);
        assert_eq!(errno_location().unwrap(), p);
    }
    bounded_bytes();
}
