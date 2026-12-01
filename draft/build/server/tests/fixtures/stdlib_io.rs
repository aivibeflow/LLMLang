use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
use llmlang_native::{File, FileAccess, FileCreation, IoError, OpenOptions, ReadOutcome, SeekFrom, TransferError};
use FileAccess::*;
use FileCreation::*;
use IoError::*;
use ReadOutcome::*;

extern "C" {
    fn script_io(operation: i32, path: *const std::ffi::c_char, failure: i32);
    fn script_calls() -> i32;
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

fn main() {
    let path = b"data-\xff";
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
    assert_eq!(read_exact(&mut output, &mut []), Ok(()));
    assert_eq!(write(&mut output, b"abc"), Ok(3));
    assert_eq!(write_all(&mut output, b"def"), Ok(()));
    assert_eq!(close(output), Ok(()));

    let mut input = file(path, options(ReadOnly, OpenExisting));
    assert_eq!(write(&mut input, b""), Ok(0));
    assert_eq!(write_all(&mut input, b""), Ok(()));
    assert_eq!(write(&mut input, b"x"), Err(InvalidAccess));
    assert_eq!(write_all(&mut input, b"x"), Err(TransferError { cause: InvalidAccess, transferred: 0 }));
    assert_eq!(seek(&mut input, SeekFrom::Current(0)), Ok(0));
    assert_eq!(read(&mut input, &mut buffer), Ok(Bytes(6)));
    assert_eq!(&buffer, b"abcdef!!");
    assert_eq!(read(&mut input, &mut buffer), Ok(Eof));
    assert_eq!(seek(&mut input, SeekFrom::End(-2)), Ok(4));
    buffer.fill(b'!');
    assert_eq!(read_exact(&mut input, &mut buffer), Err(TransferError { cause: UnexpectedEof, transferred: 2 }));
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
    assert_eq!(write_all(&mut output, b"gh"), Ok(()));
    assert_eq!(seek(&mut output, SeekFrom::Start(1)), Ok(1));
    assert_eq!(write(&mut output, b"ij"), Ok(2));
    assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
    assert_eq!(read_exact(&mut output, &mut buffer), Ok(()));
    assert_eq!(&buffer, b"abcdefgh");

    assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
    unsafe { script_io(1, c_path.as_ptr().cast(), 0) };
    assert_eq!(read(&mut output, &mut buffer), Err(Interrupted));
    assert_eq!(read(&mut output, &mut buffer), Ok(Bytes(2)));
    assert_eq!(&buffer[..2], b"ab");
    assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
    unsafe { script_io(1, c_path.as_ptr().cast(), 0) };
    assert_eq!(read_exact(&mut output, &mut buffer), Ok(()));
    assert_eq!(&buffer, b"abcdefgh");
    assert_eq!(unsafe { script_calls() }, 3);
    assert_eq!(seek(&mut output, SeekFrom::Start(0)), Ok(0));
    unsafe { script_io(1, c_path.as_ptr().cast(), 5) }; // EIO is unmapped.
    buffer.fill(b'!');
    assert_eq!(read_exact(&mut output, &mut buffer), Err(TransferError { cause: Other, transferred: 2 }));
    assert_eq!(&buffer, b"ab!!!!!!");

    for (errno, cause) in [(0, WriteZero), (28, StorageFull), (122, StorageFull), (95, Unsupported), (5, Other)] {
        unsafe { script_io(2, c_path.as_ptr().cast(), errno) };
        assert_eq!(write(&mut output, b"1234"), Err(Interrupted));
        assert_eq!(write_all(&mut output, b"1234"), Err(TransferError { cause, transferred: 2 }));
        assert_eq!(unsafe { script_calls() }, 3);
    }
    assert_eq!(seek(&mut output, SeekFrom::Start(10)), Ok(10));
    let mut tail = [0; 10];
    assert_eq!(read_exact(&mut output, &mut tail), Ok(()));
    assert_eq!(&tail, b"1212121212");
    unsafe { script_io(3, c_path.as_ptr().cast(), 4) };
    assert_eq!(close(output), Err(Interrupted));
    assert_eq!(unsafe { script_calls() }, 1);

    let mut output = file(path, OpenOptions { truncate: true, ..options(ReadWrite, OpenExisting) });
    assert_eq!(read(&mut output, &mut buffer), Ok(Eof));
    assert_eq!(close(output), Ok(()));
    let created = file(b"new", options(WriteOnly, OpenOrCreate));
    assert_eq!(close(created), Ok(()));
}
