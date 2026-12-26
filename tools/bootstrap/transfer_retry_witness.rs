// Private Linux observation only. Linked names refer to the restored library.
extern "C" {
    fn getpid() -> i32;
    #[link_name = "write"]
    fn notify(fd: i32, bytes: *const u8, n: usize) -> isize;
    #[link_name = "read"]
    fn resume(fd: i32, bytes: *mut u8, n: usize) -> isize;
    fn signal(sig: i32, handler: usize) -> usize;
    fn siginterrupt(sig: i32, interrupt: i32) -> i32;
    fn setrlimit(resource: i32, limit: *const [u64; 2]) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}

extern "C" fn interrupt(_: i32) {}

fn flags(fd: i32) -> i32 {
    unsafe { fcntl(fd, 1) }
}

// Only async-signal-safe calls. The controller changes the soft limit
// between attempts while the File caller remains on its interrupted edge.
extern "C" fn raise_limit(_: i32) {
    unsafe {
        let id = getpid().to_ne_bytes();
        let mut ack = 0u8;
        if notify(2, id.as_ptr(), 4) == 4 {
            resume(0, &mut ack, 1);
        }
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap();
    if mode != "read" {
        let mut output = stdout().unwrap().unwrap();
        let fd = output.__llmlang_resource_get() as i32;
        // RLIMIT_FSIZE=2 and SIGXFSZ ignored, in this process only.
        unsafe {
            assert_ne!(signal(25, 1), usize::MAX);
            assert_eq!(setrlimit(1, &[2, 4]), 0);
            if mode == "inject" {
                assert_ne!(signal(10, raise_limit as usize), usize::MAX);
            }
        }
        let error = write_all(&mut output, b"abcdef").unwrap().unwrap_err();
        assert_eq!(
            (error.transferred, error.cause),
            (if mode == "inject" { 4 } else { 2 }, Cause::Other)
        );
        assert_eq!(flags(fd), 1);
        close(output).unwrap().unwrap();
        assert_eq!(flags(fd), -1);
        return;
    }

    let mut input = stdin().unwrap().unwrap();
    let fd = input.__llmlang_resource_get() as i32;
    unsafe {
        assert_ne!(signal(10, interrupt as usize), usize::MAX);
        assert_eq!(siginterrupt(10, 1), 0);
    }
    let mut dst = [0xa5; 8];
    let base = dst[1..7].as_ptr() as usize;
    let mut cursor = 0;
    println!("{fd} {base}");
    // Private caller. The selected File reader makes one raw call per
    // nonempty valid request. Only this caller interprets Interrupted.
    while cursor < 6 {
        let suffix = &mut dst[1 + cursor..7];
        let result = read(&mut input, suffix).unwrap();
        println!("{} {} {result:?}", cursor, suffix.len());
        match result {
            Ok(Outcome::Bytes(k)) => {
                assert!(k > 0 && k as usize <= suffix.len());
                cursor += k as usize;
            }
            Err(Cause::Interrupted) => continue,
            Ok(Outcome::Eof) => break,
            _ => panic!("unexpected read outcome"),
        }
    }
    assert_eq!(cursor, 4);
    assert_eq!(&dst[1..5], b"abcd");
    assert_eq!((dst[0], dst[7]), (0xa5, 0xa5));
    assert_eq!(flags(fd), 1);
    close(input).unwrap().unwrap();
    assert_eq!(flags(fd), -1);
}
