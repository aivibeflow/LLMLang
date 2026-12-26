// Private, single-threaded PID 1 for the isolated comparison VM only.
// The host supplies the exact MCP exports and the checked adapter module.
use std::os::fd::{FromRawFd, IntoRawFd};
use std::os::unix::fs::MetadataExt;

unsafe extern "C" {
    fn mount(src: *const i8, dst: *const i8, fs: *const i8, flags: u64, data: *const u8) -> i32;
    fn statfs(path: *const i8, result: *mut u64) -> i32;
    fn uname(result: *mut u8) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}

const N: usize = 16384;
const CREATE: i32 = 0o2000301;
const OPEN: i32 = 0o2000000;
const MAGIC: u64 = 0x858458f6;
const NAME: &[u8] = b"bounded\0abcdefg";

// No console, I/O privilege, shared filesystem or network required.
fn finish(code: u64, fs: u64, mask: u64) -> ! {
    unsafe {
        core::arch::asm!("2: pause", "jmp 2b",
            in("r12") 0x4c4c4d4c414e4701u64, in("r13") code, in("r14") fs, in("r15") mask,
            options(noreturn))
    }
}

fn open(path: &[u8], flags: i32, mode: u32) -> Option<i32> {
    let end = path.iter().position(|b| *b == 0)?;
    let name = std::str::from_utf8(&path[..end]).ok()?;
    if !matches!((flags, mode), (CREATE, 0o600) | (OPEN, 0))
        || matches!(name, "" | "." | "..")
        || name.contains('/')
        || end > 255
        || path.len() != end + 8
    {
        return None;
    }
    Some(checked::openat(-100, path.as_ptr(), flags, mode, path, 0).unwrap())
}

// The descriptor originates only from successful private-directory openat.
// Check its object and access again before every use. No descriptor cloning.
fn applicable(fd: i32, dev: u64, access: i32, n: usize) -> bool {
    if fd < 0 || n > N || unsafe { fcntl(fd, 1) } != 1 {
        return false;
    }
    let flags = unsafe { fcntl(fd, 3) };
    if flags < 0 || flags & !0o100000 != access {
        return false;
    }
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    let meta = file.metadata();
    let _ = file.into_raw_fd();
    meta.is_ok_and(|m| m.is_file() && m.dev() == dev && m.nlink() == 1)
}

fn main() {
    if std::process::id() != 1 {
        std::process::exit(2);
    }
    std::panic::set_hook(Box::new(|_| finish(2, 0, 0)));
    let mut fs = [0u64; 32];
    let mut mask = 0u64;
    macro_rules! check {
        ($e:expr) => {
            if !$e {
                finish(line!() as u64, fs[0], mask);
            }
        };
    }
    let mut uts = [0u8; 390];
    check!(unsafe { uname(uts.as_mut_ptr()) } == 0 && &uts[130..137] == b"6.12.0\0");
    if unsafe { std::arch::x86_64::__cpuid_count(7, 0).edx } & 16 == 0 {
        finish(1, 0, 0);
    }
    let old = std::fs::metadata("/test").unwrap().dev();
    let ram = c"ramfs".as_ptr();
    check!(
        unsafe {
            mount(
                ram,
                c"/test".as_ptr(),
                ram,
                14,
                c"mode=0700".as_ptr().cast(),
            )
        } == 0
    );
    std::env::set_current_dir("/test").unwrap();
    let dir = std::fs::metadata(".").unwrap();
    let dev = dir.dev();
    check!(dev != old && dir.mode() & 0o777 == 0o700);
    check!(unsafe { statfs(c".".as_ptr(), fs.as_mut_ptr()) } == 0 && fs[0] == MAGIC);
    mask |= 1;

    errno_set(713).unwrap();
    check!(open(NAME, CREATE, 0).is_none() && open(NAME, OPEN, 0o600).is_none());
    check!(open(NAME, CREATE & !0o200, 0o600).is_none());
    for bad in [
        b"..\0abcdefg".as_slice(),
        b"a/b\0abcdefg",
        b"x\0abcdef",
        b"\0abcdefg",
    ] {
        check!(open(bad, OPEN, 0).is_none());
    }
    let mut long = [b'x'; 264];
    long[256] = 0;
    check!(open(&long, OPEN, 0).is_none() && errno_get().unwrap() == 713);
    let out = open(NAME, CREATE, 0o600).unwrap();
    check!(out >= 0 && errno_get().unwrap() == 713);
    check!(open(NAME, CREATE, 0o600) == Some(-1) && errno_get().unwrap() == 17);
    mask |= 2;

    check!(!applicable(out, dev, 0, 1) && !applicable(out, dev, 1, N + 1));
    check!(!applicable(-1, dev, 1, 1) && !applicable(out, old, 1, 1));
    let bytes = std::array::from_fn::<_, N, _>(|i| (i ^ (i >> 8)) as u8);
    check!(applicable(out, dev, 1, 0));
    check!(checked::write(out, bytes[N..].as_ptr(), 0, &bytes, N) == Ok(0));
    check!(applicable(out, dev, 1, N));
    check!(checked::write(out, bytes.as_ptr(), N as u64, &bytes, 0) == Ok(N as i64));
    check!(errno_get().unwrap() == 17 && close(out).unwrap() == 0);
    mask |= 4;

    let input = open(NAME, OPEN, 0).unwrap();
    check!(input >= 0 && !applicable(input, dev, 1, 1));
    let mut dst = [0xa5; N + 2];
    for (start, count, expected) in [(1, 0, 0), (1, 7, 7), (8, N - 6, N - 7), (N + 1, 1, 0)] {
        check!(applicable(input, dev, 0, count));
        check!(
            checked::read(
                input,
                dst[start..].as_mut_ptr(),
                count as u64,
                &mut dst,
                start
            ) == Ok(expected as i64)
        );
        let end = start + expected;
        check!(dst[0] == 0xa5 && dst[1..end] == bytes[..end - 1]);
        check!(dst[end..].iter().all(|b| *b == 0xa5));
    }
    check!(errno_get().unwrap() == 17 && close(input).unwrap() == 0);
    mask |= 8;
    let input = open(NAME, OPEN, 0).unwrap();
    check!(applicable(input, dev, 0, N));
    dst.fill(0x77);
    check!(checked::read(input, dst[1..].as_mut_ptr(), N as u64, &mut dst, 1) == Ok(N as i64));
    check!(dst[0] == 0x77 && dst[N + 1] == 0x77 && dst[1..=N] == bytes);
    check!(close(input).unwrap() == 0);
    mask |= 16;
    long[255] = 0;
    let last = open(&long[..263], CREATE, 0o600).unwrap();
    check!(applicable(last, dev, 1, 0) && close(last).unwrap() == 0);
    check!(errno_get().unwrap() == 17);
    finish(0, fs[0], mask | 32)
}
