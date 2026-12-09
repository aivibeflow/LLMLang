use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
#[cfg(not(llmlang_package_enums))]
use llmlang_native::{FileAccess, FileCreation, IoError, OpenOptions, ReadOutcome, SeekFrom, TransferError};
#[cfg(not(llmlang_raw_syscalls))]
use llmlang_native::File;
use FileAccess::*;
use FileCreation::*;
use IoError::*;
use ReadOutcome::*;

#[cfg(not(llmlang_uninstrumented_syscalls))]
extern "C" {
    fn script_io(operation: i32, path: *const std::ffi::c_char, failure: i32);
    fn script_calls() -> i32;
    #[cfg(llmlang_raw_syscalls)]
    fn script_close_failed() -> i32;
}

fn options(access: FileAccess, creation: FileCreation) -> OpenOptions {
    OpenOptions { access, creation, truncate: false, append: false }
}

fn file(path: &[u8], options: OpenOptions) -> File {
    match open(path, options) {
        Ok(file) => file,
        Err(error) => panic!("open failed with {error:?}"),
    }
}

fn transfer(result: Result<(), TransferError>) -> Result<(), (IoError, u64)> {
    result.map_err(|error| (error.cause, error.transferred))
}

#[cfg(llmlang_uninstrumented_syscalls)]
fn check_stdio() {
    let mut input = stdin().unwrap();
    let mut output = stdout().unwrap();
    let untouched = [0xa5u8; 127];
    let mut buffer = untouched;
    assert_eq!(read(&mut output, &mut buffer), Err(InvalidAccess));
    assert_eq!(write(&mut input, b"x"), Err(InvalidAccess));
    assert_eq!(seek(&mut input, SeekFrom::Current(0)), Err(Unsupported));
    assert_eq!(read(&mut input, &mut buffer[..0]), Ok(EmptyRequest));
    assert_eq!(buffer, untouched);
    loop {
        buffer = untouched;
        match read(&mut input, &mut buffer).unwrap() {
            Bytes(count) => {
                let count = count as usize;
                assert!(count > 0);
                assert_eq!(buffer[count..], untouched[count..]);
                let bytes = &buffer[..count];
                let written = write(&mut output, bytes).unwrap() as usize;
                assert_eq!(transfer(write_all(&mut output, &bytes[written..])), Ok(()));
            }
            Eof => {
                assert_eq!(buffer, untouched);
                break;
            }
            EmptyRequest => panic!("nonempty read returned EmptyRequest"),
        }
    }
    assert_eq!(close(input), Ok(()));
    assert_eq!(close(output), Ok(()));
    let mut diagnostic = stderr().unwrap();
    assert_eq!(transfer(write_all(&mut diagnostic, b"diagnostic\n")), Ok(()));
    drop(diagnostic);
    assert!(stdin().is_ok());
    assert!(stdout().is_ok());
    assert!(stderr().is_ok());
}

#[cfg(all(llmlang_uninstrumented_syscalls, target_os = "linux"))]
fn check_short_stdin(cause: IoError) {
    let mut input = stdin().unwrap();
    let mut buffer = [0xa5; 6];
    let (first_cause, progress) = transfer(read_exact(&mut input, &mut buffer[1..5])).unwrap_err();
    assert_eq!(first_cause, cause);
    assert_eq!(progress, 2);
    assert_eq!(buffer, [0xa5, 0, 0xff, 0xa5, 0xa5, 0xa5]);
    let (next_cause, progress) = transfer(read_exact(&mut input, &mut buffer[3..5])).unwrap_err();
    assert_eq!(next_cause, cause);
    assert_eq!(progress, 0);
    assert_eq!(buffer, [0xa5, 0, 0xff, 0xa5, 0xa5, 0xa5]);
    assert_eq!(close(input), Ok(()));
}

#[cfg(all(llmlang_uninstrumented_syscalls, target_os = "linux"))]
fn check_shared_stdio_position() {
    let mut input = stdin().unwrap();
    let mut output = stdout().unwrap();
    let mut bytes = [0; 2];
    assert_eq!(seek(&mut input, SeekFrom::Current(0)), Ok(1));
    assert_eq!(transfer(read_exact(&mut input, &mut bytes)), Ok(()));
    assert_eq!(&bytes, b"BC");
    assert_eq!(seek(&mut output, SeekFrom::Current(0)), Ok(3));
    assert_eq!(transfer(write_all(&mut output, b"xy")), Ok(()));
    assert_eq!(close(output), Ok(()));
    assert_eq!(seek(&mut input, SeekFrom::Current(0)), Ok(5));
    assert_eq!(transfer(read_exact(&mut input, &mut bytes[..1])), Ok(()));
    assert_eq!(bytes[0], b'-');
    drop(input);
    let mut inherited = stdin().unwrap();
    assert_eq!(seek(&mut inherited, SeekFrom::Current(0)), Ok(6));
    assert_eq!(read(&mut inherited, &mut bytes), Ok(Eof));
}

#[cfg(all(llmlang_uninstrumented_syscalls, target_os = "linux"))]
fn stdio_file_descriptors() -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;

    let expected = std::fs::metadata("/proc/self/fd/0").unwrap();
    let mut descriptors: Vec<_> = std::fs::read_dir("/proc/self/fd").unwrap().filter_map(|entry| {
        let entry = entry.unwrap();
        let actual = entry.path().metadata().ok()?;
        (actual.dev() == expected.dev() && actual.ino() == expected.ino())
            .then(|| entry.file_name().to_str().unwrap().parse().unwrap())
    }).collect();
    descriptors.sort_unstable();
    descriptors
}

#[cfg(all(llmlang_uninstrumented_syscalls, target_os = "linux"))]
fn check_stdio_close_on_exec(control: u32) {
    use std::os::unix::process::CommandExt;

    assert_eq!(stdio_file_descriptors(), [0, 1, 2, control]);
    let owned = (stdin().unwrap(), stdout().unwrap(), stderr().unwrap());
    let descriptors = stdio_file_descriptors();
    assert_eq!(descriptors.len(), 7);
    assert!(descriptors.contains(&control));
    let error = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--stdio-after-exec").arg(control.to_string()).exec();
    drop(owned);
    panic!("re-exec failed: {error}");
}

fn main() {
    #[cfg(llmlang_uninstrumented_syscalls)]
    match std::env::args().nth(1).as_deref() {
        Some("--stdio") => {
            check_stdio();
            return;
        }
        #[cfg(target_os = "linux")]
        Some("--stdin-would-block") => {
            check_short_stdin(Other);
            return;
        }
        #[cfg(target_os = "linux")]
        Some("--stdin-eof") => {
            check_short_stdin(UnexpectedEof);
            return;
        }
        #[cfg(target_os = "linux")]
        Some("--stdio-shared-position") => {
            check_shared_stdio_position();
            return;
        }
        #[cfg(target_os = "linux")]
        Some("--stdio-close-on-exec") => {
            check_stdio_close_on_exec(std::env::args().nth(2).unwrap().parse().unwrap());
            return;
        }
        #[cfg(target_os = "linux")]
        Some("--stdio-after-exec") => {
            let control = std::env::args().nth(2).unwrap().parse().unwrap();
            assert_eq!(stdio_file_descriptors(), [0, 1, 2, control]);
            return;
        }
        #[cfg(target_os = "macos")]
        Some("--broken-stdout") => {
            let mut output = stdout().unwrap();
            assert_eq!(transfer(write_all(&mut output, b"test")), Err((Other, 0)));
            return;
        }
        Some("--invalid-stdin") => {
            assert_eq!(stdin().err(), Some(InvalidAccess));
            return;
        }
        Some("--invalid-stdout") => {
            assert_eq!(stdout().err(), Some(InvalidAccess));
            return;
        }
        Some("--invalid-stderr") => {
            assert_eq!(stderr().err(), Some(InvalidAccess));
            return;
        }
        _ => (),
    }
    #[cfg(not(target_os = "macos"))]
    let path = b"data-\xff";
    #[cfg(target_os = "macos")]
    let path = b"data";
    #[cfg(not(llmlang_uninstrumented_syscalls))]
    let c_path = b"data-\xff\0";
    assert_eq!(open(path, options(ReadOnly, OpenExisting)).err(), Some(NotFound));
    assert_eq!(open(b"nul\0path", options(ReadOnly, OpenExisting)).err(), Some(InvalidInput));
    assert_eq!(open(b".", options(ReadOnly, OpenExisting)).err(), Some(NotRegularFile));
    for access in [ReadOnly, WriteOnly, ReadWrite] {
        assert_eq!(open(b"fifo", options(access, OpenExisting)).err(), Some(NotRegularFile));
    }
    for creation in [OpenOrCreate, CreateNew] {
        assert_eq!(open(path, options(ReadOnly, creation)).err(), Some(InvalidInput));
    }
    for opts in [
        OpenOptions { truncate: true, ..options(ReadOnly, OpenExisting) },
        OpenOptions { append: true, ..options(ReadOnly, OpenExisting) },
    ] {
        assert_eq!(open(path, opts).err(), Some(InvalidInput));
    }
    let mut output = file(path, options(WriteOnly, CreateNew));
    assert_eq!(open(path, options(ReadWrite, CreateNew)).err(), Some(AlreadyExists));
    let mut buffer = [b'!'; 8];
    assert_eq!(read(&mut output, &mut []), Ok(EmptyRequest));
    assert_eq!(read(&mut output, &mut buffer), Err(InvalidAccess));
    assert_eq!(transfer(read_exact(&mut output, &mut [])), Ok(()));
    assert_eq!(write(&mut output, b"abc"), Ok(3));
    assert_eq!(transfer(write_all(&mut output, b"def")), Ok(()));
    assert_eq!(close(output), Ok(()));

    let mut input = file(path, options(ReadOnly, OpenExisting));
    assert_eq!(write(&mut input, b""), Ok(0));
    assert_eq!(transfer(write_all(&mut input, b"")), Ok(()));
    assert_eq!(write(&mut input, b"x"), Err(InvalidAccess));
    assert_eq!(transfer(write_all(&mut input, b"x")), Err((InvalidAccess, 0)));
    assert_eq!(seek(&mut input, SeekFrom::Current(0)), Ok(0));
    assert_eq!(read(&mut input, &mut buffer), Ok(Bytes(6)));
    assert_eq!(&buffer, b"abcdef!!");
    assert_eq!(read(&mut input, &mut buffer), Ok(Eof));
    assert_eq!(seek(&mut input, SeekFrom::End(-2)), Ok(4));
    buffer.fill(b'!');
    assert_eq!(transfer(read_exact(&mut input, &mut buffer)), Err((UnexpectedEof, 2)));
    assert_eq!(&buffer, b"ef!!!!!!");
    assert_eq!(seek(&mut input, SeekFrom::Start(20)), Ok(20));
    assert_eq!(seek(&mut input, SeekFrom::Start(u64::MAX)), Err(InvalidInput));
    assert_eq!(seek(&mut input, SeekFrom::Current(-21)), Err(InvalidInput));
    assert_eq!(seek(&mut input, SeekFrom::Current(0)), Ok(20));
    assert_eq!(close(input), Ok(()));
    let metadata = std::fs::metadata(std::ffi::OsStr::from_bytes(path)).unwrap();
    assert_eq!(metadata.len(), 6);
    assert_eq!(metadata.permissions().mode() & 0o777, 0o640);

    let mut output = file(path, OpenOptions { append: true, ..options(ReadWrite, OpenOrCreate) });
    assert_eq!(seek(&mut output, SeekFrom::Current(0)), Ok(0));
    assert_eq!(transfer(write_all(&mut output, b"gh")), Ok(()));
    assert_eq!(seek(&mut output, SeekFrom::Start(1)), Ok(1));
    assert_eq!(write(&mut output, b"ij"), Ok(2));
    assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
    assert_eq!(transfer(read_exact(&mut output, &mut buffer)), Ok(()));
    assert_eq!(&buffer, b"abcdefgh");

    #[cfg(not(llmlang_uninstrumented_syscalls))]
    {
        assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
        unsafe { script_io(1, c_path.as_ptr().cast(), 0) };
        assert_eq!(read(&mut output, &mut buffer), Err(Interrupted));
        assert_eq!(read(&mut output, &mut buffer), Ok(Bytes(2)));
        assert_eq!(&buffer[..2], b"ab");
        assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
        unsafe { script_io(1, c_path.as_ptr().cast(), 0) };
        assert_eq!(transfer(read_exact(&mut output, &mut buffer)), Ok(()));
        assert_eq!(&buffer, b"abcdefgh");
        assert_eq!(unsafe { script_calls() }, 3);
        assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
        unsafe { script_io(1, c_path.as_ptr().cast(), 5) }; // EIO is unmapped.
        buffer.fill(b'!');
        assert_eq!(transfer(read_exact(&mut output, &mut buffer)), Err((Other, 2)));
        assert_eq!(&buffer, b"ab!!!!!!");

        for (errno, cause) in [(0, WriteZero), (28, StorageFull), (122, StorageFull), (95, Unsupported), (5, Other)] {
            unsafe { script_io(2, c_path.as_ptr().cast(), errno) };
            assert_eq!(write(&mut output, b"1234"), Err(Interrupted));
            assert_eq!(transfer(write_all(&mut output, b"1234")), Err((cause, 2)));
            assert_eq!(unsafe { script_calls() }, 3);
        }
        assert_eq!(seek(&mut output, SeekFrom::Start(10)), Ok(10));
        let mut tail = [0; 10];
        assert_eq!(transfer(read_exact(&mut output, &mut tail)), Ok(()));
        assert_eq!(&tail, b"1212121212");
        unsafe { script_io(3, c_path.as_ptr().cast(), 4) };
        assert_eq!(close(output), Err(Interrupted));
        assert_eq!(unsafe { script_calls() }, 1);
    }
    #[cfg(all(llmlang_raw_syscalls, not(llmlang_uninstrumented_syscalls)))]
    {
        for errno in [4, 5] { // EINTR and EIO, after the kernel releases the descriptor.
            {
                let _owner = file(path, options(ReadOnly, OpenExisting));
                unsafe { script_io(3, c_path.as_ptr().cast(), errno) };
            }
            assert_eq!(unsafe { script_close_failed() }, 1, "close error was not injected");
            assert_eq!(unsafe { script_calls() }, 1, "implicit cleanup retried close");
        }

        unsafe { script_io(4, c_path.as_ptr().cast(), 5) };
        assert_eq!(open(path, options(ReadOnly, OpenExisting)).err(), Some(Other));
        assert_eq!(unsafe { script_calls() }, 2);
    }
    #[cfg(all(llmlang_uninstrumented_syscalls, target_os = "linux"))]
    {
        assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
        let full_path = std::fs::canonicalize(std::ffi::OsStr::from_bytes(path)).unwrap();
        let live_fds = || {
            std::fs::read_dir("/proc/self/fd").unwrap().filter(|entry| {
                std::fs::read_link(entry.as_ref().unwrap().path())
                    .is_ok_and(|target| target == full_path)
            }).count()
        };
        assert_eq!(live_fds(), 1);
        let moved = output;
        assert_eq!(live_fds(), 1);
        drop(moved);
        assert_eq!(live_fds(), 0);
    }

    #[cfg(all(llmlang_uninstrumented_syscalls, target_os = "macos"))]
    {
        drop(output);
        // The macOS harness caps the process at 128 descriptors.
        for _ in 0..256 {
            let moved = file(path, options(ReadOnly, OpenExisting));
            drop(moved);
        }
    }

    let mut output = file(path, OpenOptions { truncate: true, ..options(ReadWrite, OpenExisting) });
    assert_eq!(read(&mut output, &mut buffer), Ok(Eof));
    assert_eq!(close(output), Ok(()));
    let created = file(b"new", options(WriteOnly, OpenOrCreate));
    assert_eq!(close(created), Ok(()));
    #[cfg(llmlang_raw_syscalls)]
    {
        let bytes = [b'x'; 4097];
        let mut limited = file(b"limited", options(WriteOnly, CreateNew));
        assert_eq!(write(&mut limited, &bytes), Ok(4096));
        assert_eq!(close(limited), Ok(()));
        let mut limited = file(b"limited-all", options(WriteOnly, CreateNew));
        assert_eq!(transfer(write_all(&mut limited, &bytes)), Err((Other, 4096)));
        assert_eq!(close(limited), Ok(()));
    }
}
