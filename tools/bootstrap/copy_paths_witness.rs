// Private Linux x86_64 witness. No application publication or inferred loan.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{c_char, CString};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

extern "C" {
    fn exact_open(path: *const c_char, output: bool) -> i64;
    fn exact_close(fd: u32) -> i64;
    fn fcntl(fd: i32, command: i32, ...) -> i32;
}

// Observe the actual allocation returned by each conversion, including the
// vector inside NulError. The two input arrays reside on the stack.
static OWNERS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static RELEASES: AtomicUsize = AtomicUsize::new(0);
struct Observe;
#[global_allocator]
static ALLOC: Observe = Observe;
unsafe impl GlobalAlloc for Observe {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 { System.alloc(layout) }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        for (index, slot) in OWNERS.iter().enumerate() {
            if slot.compare_exchange(ptr as usize, 0, SeqCst, SeqCst).is_ok() {
                // Single threaded. Low digit is the most recent drop.
                RELEASES.store(RELEASES.load(SeqCst) * 10 + index + 1, SeqCst);
            }
        }
        System.dealloc(ptr, layout)
    }
}

fn convert(index: usize, bytes: &[u8]) -> Result<CString, Vec<u8>> {
    let result = selected_convert(bytes).unwrap().map_err(|error| {
        assert_eq!(bytes.iter().position(|b| *b == 0), Some(error.nul_position()));
        error.into_vec()
    });
    let address = match &result {
        Ok(s) => { assert_eq!(s.to_bytes(), bytes); s.as_ptr() as usize }
        Err(v) => { assert_eq!(v, bytes); v.as_ptr() as usize }
    };
    assert_ne!(address, 0);
    assert_eq!(OWNERS[index].swap(address, SeqCst), 0);
    result
}

fn open(index: usize, path: &CString) -> i64 {
    assert_eq!(OWNERS[index].load(SeqCst), path.as_ptr() as usize);
    assert_eq!(RELEASES.load(SeqCst), 0);
    let fd = unsafe { exact_open(path.as_ptr(), index == 1) };
    if fd >= 0 {
        assert_eq!(unsafe { fcntl(fd as i32, 1) }, 1); // FD_CLOEXEC
    }
    fd
}

fn close(fd: i64) -> i64 {
    assert_eq!(RELEASES.load(SeqCst), 0);
    let status = unsafe { exact_close(u32::try_from(fd).unwrap()) };
    assert_eq!(status, 0);
    assert_eq!(unsafe { fcntl(fd as i32, 1) }, -1);
    assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));
    status
}

fn acquire(args: &[&[u8]], continuation: Option<i64>) -> i64 {
    if args.len() != 2 { return 2; }
    let source = match convert(0, args[0]) { Ok(path) => path, Err(_) => return 2 };
    let destination = match convert(1, args[1]) { Ok(path) => path, Err(_) => return 2 };
    let input = open(0, &source);
    if input < 0 { return input; }
    let output = open(1, &destination);
    if output < 0 {
        close(input);
        return output;
    }
    assert_ne!(input, output);
    let continuation = continuation.unwrap_or_else(|| copy(input, output));
    let output_closed = close(output);
    let input_closed = close(input);
    // Inject close statuses only after both real releases and EBADF checks.
    let output_closed = match MODE.get() { OutputError | WriteError => -5, _ => output_closed };
    let input_closed = match MODE.get() { InputError | OutputError | WriteError => -9, _ => input_closed };
    if continuation != 0 { return continuation; }
    if output_closed < 0 { return output_closed; }
    input_closed
}

fn main() {
    if let Some(expected) = std::env::args().nth(1) {
        let status = echo();
        assert_eq!(status, expected.parse::<i64>().unwrap());
        if status == -11 {
            assert_eq!(READS.load(SeqCst), 1);
            assert_eq!(WRITES.load(SeqCst), 2);
        }
        return;
    }
    fs::write("input", b"retained").unwrap();
    let count = || fs::read_dir("/proc/self/fd").unwrap().count();
    let before = count();
    let case = |args: &[&[u8]], status, expected, releases| {
        assert_eq!(acquire(args, Some(status)), expected);
        assert_eq!(RELEASES.swap(0, SeqCst), releases);
        assert!(OWNERS.iter().all(|x| x.load(SeqCst) == 0));
        assert_eq!(count(), before);
    };
    case(&[], 0, 2, 0);
    case(&[b"in\0put", b"output"], 0, 2, 1);
    case(&[b"input", b"out\0put"], 0, 2, 21);
    case(&[b"missing", b"output"], 0, -2, 21);
    assert!(!std::path::Path::new("output").exists());
    case(&[b"input", b"input"], 0, -17, 21);
    assert_eq!(fs::read("input").unwrap(), b"retained");
    case(&[b"input", b"output"], 0, 0, 21);
    case(&[b"input", b"second"], -5, -5, 21);
    for name in ["output", "second"] {
        assert_eq!(fs::metadata(name).unwrap().len(), 0);
    }

    let bytes: Vec<_> = (0..(2 * 16384 + 513)).map(|x| (x % 251) as u8).collect();
    fs::write("data", &bytes).unwrap();
    for (source, target, mode, status, complete) in [
        ("data", "bulk", Real, 0, true),
        (".", "directory", Real, -21, false),
        ("data", "retry", Retry, 0, true),
        ("data", "zero", Zero, 1, false),
        ("data", "errors", WriteError, -28, false),
        ("data", "both-close", OutputError, -5, true),
        ("data", "input-close", InputError, -9, true),
    ] {
        MODE.set(mode);
        READS.store(0, SeqCst);
        WRITES.store(0, SeqCst);
        assert_eq!(acquire(&[source.as_bytes(), target.as_bytes()], None), status);
        assert_eq!(RELEASES.swap(0, SeqCst), 21);
        assert!(OWNERS.iter().all(|x| x.load(SeqCst) == 0));
        assert_eq!(count(), before);
        let output = fs::read(target).unwrap();
        if complete { assert_eq!(output, bytes); } else { assert!(output.is_empty()); }
        if mode == Retry {
            assert_eq!(READS.load(SeqCst), 5);
            assert_eq!(WRITES.load(SeqCst), 5);
        }
    }
}

// Private shim. Only the injected outcomes below depart from the actual
// Linux providers. The short write case in echo_cases uses a real pipe.
const EINTR: i64 = 4;
#[derive(Clone, Copy, PartialEq)]
enum Mode { Real, Retry, Zero, WriteError, OutputError, InputError }
use Mode::*;
static READS: AtomicUsize = AtomicUsize::new(0);
static WRITES: AtomicUsize = AtomicUsize::new(0);
thread_local! { static MODE: std::cell::Cell<Mode> = const { std::cell::Cell::new(Real) }; }

mod syscalls {
    use super::*;
    extern "C" {
        fn exact_read(fd: u32, dst: *mut u8, n: usize) -> i64;
        fn exact_write(fd: u32, src: *const u8, n: usize) -> i64;
    }

    pub unsafe fn read(fd: u32, dst: &mut [u8], n: usize) -> i64 {
        assert_eq!(dst.len(), n);
        let call = READS.fetch_add(1, SeqCst);
        if MODE.get() == Retry && call == 0 { return -EINTR; }
        let mut prior = [0u8; 16384];
        prior[..n].copy_from_slice(dst);
        let count = exact_read(fd, dst.as_mut_ptr(), n);
        if count >= 0 {
            let k = count as usize;
            assert!(k <= n);
            assert_eq!(&dst[k..], &prior[k..n]);
        }
        count
    }

    pub unsafe fn write(fd: u32, src: &[u8], n: usize) -> i64 {
        assert_eq!(src.len(), n);
        assert_ne!(n, 0);
        let call = WRITES.fetch_add(1, SeqCst);
        let request = match MODE.get() {
            Retry if call == 1 => return -EINTR,
            Retry if call == 0 => 257, // deliberately cap one real write
            Zero => return 0,
            WriteError => return -28,
            _ => n,
        };
        assert!(request <= n);
        let written = exact_write(fd, src.as_ptr(), request);
        assert!(written <= request as i64);
        written
    }
}
