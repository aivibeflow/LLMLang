// Hosted Linux x86-64 implementation of the ADR-060 primitive operations.
mod llmlang_io {
    use std::ffi::{c_char, c_int, c_uint, c_void, CString, OsStr};
    use std::fs;
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd};
    use std::os::unix::ffi::OsStrExt;

    const O_CREAT: c_int = 0o100;
    const O_EXCL: c_int = 0o200;
    const O_NOCTTY: c_int = 0o400;
    const O_TRUNC: c_int = 0o1000;
    const O_APPEND: c_int = 0o2000;
    const O_NONBLOCK: c_int = 0o4000;
    const O_CLOEXEC: c_int = 0o2000000;

    mod host {
        use super::{c_char, c_int, c_void};

        extern "C" {
            pub(super) fn open(path: *const c_char, flags: c_int, ...) -> c_int;
            pub(super) fn read(fd: c_int, buffer: *mut c_void, count: usize) -> isize;
            pub(super) fn write(fd: c_int, buffer: *const c_void, count: usize) -> isize;
            pub(super) fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64;
            pub(super) fn close(fd: c_int) -> c_int;
        }
    }

    pub type Path = [u8];

    // Replace this representation with a LLMLang class when the language
    // can express a private, noncopyable owner with consuming cleanup.
    pub struct File {
        handle: fs::File,
        access: FileAccess,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum FileAccess {
        ReadOnly,
        WriteOnly,
        ReadWrite,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum FileCreation {
        OpenExisting,
        OpenOrCreate,
        CreateNew,
    }

    pub struct OpenOptions {
        pub access: FileAccess,
        pub creation: FileCreation,
        pub truncate: bool,
        pub append: bool,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum ReadOutcome {
        Bytes(u64),
        Eof,
        EmptyRequest,
    }

    pub enum SeekFrom {
        Start(u64),
        Current(i64),
        End(i64),
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum IoError {
        InvalidInput,
        InvalidAccess,
        NotFound,
        AlreadyExists,
        PermissionDenied,
        NotRegularFile,
        Interrupted,
        UnexpectedEof,
        WriteZero,
        StorageFull,
        Unsupported,
        Other,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub struct TransferError {
        pub cause: IoError,
        pub transferred: u64,
    }

    fn classify(error: io::Error) -> IoError {
        match error.raw_os_error() {
            Some(1 | 13 | 30) => IoError::PermissionDenied, // EPERM, EACCES, EROFS
            Some(4) => IoError::Interrupted,                // EINTR
            Some(28 | 122) => IoError::StorageFull,         // ENOSPC, EDQUOT
            Some(38 | 95) => IoError::Unsupported,          // ENOSYS, EOPNOTSUPP
            _ => IoError::Other,
        }
    }

    fn classify_open(error: io::Error, path: &Path, creation: FileCreation) -> IoError {
        match error.raw_os_error() {
            Some(2) => IoError::NotFound, // ENOENT
            Some(17) if creation == FileCreation::CreateNew => IoError::AlreadyExists, // EEXIST
            Some(21) => IoError::NotRegularFile, // EISDIR
            Some(36) => IoError::InvalidInput,   // ENAMETOOLONG
            // A FIFO without readers or a Unix socket can fail before
            // open returns a descriptor for the metadata check.
            Some(6) if fs::metadata(OsStr::from_bytes(path)).is_ok_and(|entry| !entry.is_file()) => {
                IoError::NotRegularFile
            }
            _ => classify(error),
        }
    }

    pub(super) fn open(path: &Path, options: OpenOptions) -> Result<File, IoError> {
        if options.access == FileAccess::ReadOnly
            && (options.creation != FileCreation::OpenExisting || options.truncate || options.append)
        {
            return Err(IoError::InvalidInput);
        }
        let native_path = CString::new(path).map_err(|_| IoError::InvalidInput)?;
        // A FIFO cannot wait for a peer while its type is being checked.
        // Linux ignores O_NONBLOCK for regular-file I/O.
        let mut flags = O_CLOEXEC | O_NONBLOCK | O_NOCTTY;
        flags |= match options.access {
            FileAccess::ReadOnly => 0,
            FileAccess::WriteOnly => 1,
            FileAccess::ReadWrite => 2,
        };
        flags |= match options.creation {
            FileCreation::OpenExisting => 0,
            FileCreation::OpenOrCreate => O_CREAT,
            FileCreation::CreateNew => O_CREAT | O_EXCL,
        };
        if options.truncate {
            flags |= O_TRUNC;
        }
        if options.append {
            flags |= O_APPEND;
        }
        // The CString is live and terminated. Supply the mode for O_CREAT.
        let fd = unsafe { host::open(native_path.as_ptr(), flags, 0o666 as c_uint) };
        if fd < 0 {
            return Err(classify_open(io::Error::last_os_error(), path, options.creation));
        }
        // The successful call returned a new, exclusively owned descriptor.
        let handle = unsafe { fs::File::from_raw_fd(fd) };
        if !handle.metadata().map_err(classify)?.is_file() {
            return Err(IoError::NotRegularFile);
        }
        Ok(File {
            handle,
            access: options.access,
        })
    }

    pub(super) fn read(file: &mut File, dst: &mut [u8]) -> Result<ReadOutcome, IoError> {
        if dst.is_empty() {
            return Ok(ReadOutcome::EmptyRequest);
        }
        if file.access == FileAccess::WriteOnly {
            return Err(IoError::InvalidAccess);
        }
        // The exclusive slice is writable for the requested native count.
        let count =
            unsafe { host::read(file.handle.as_raw_fd(), dst.as_mut_ptr().cast(), dst.len()) };
        match count {
            -1 => Err(classify(io::Error::last_os_error())),
            0 => Ok(ReadOutcome::Eof),
            _ => Ok(ReadOutcome::Bytes(count as u64)),
        }
    }

    pub(super) fn write(file: &mut File, src: &[u8]) -> Result<u64, IoError> {
        if src.is_empty() {
            return Ok(0);
        }
        if file.access == FileAccess::ReadOnly {
            return Err(IoError::InvalidAccess);
        }
        // The shared slice is readable for the requested native count.
        let count =
            unsafe { host::write(file.handle.as_raw_fd(), src.as_ptr().cast(), src.len()) };
        match count {
            -1 => Err(classify(io::Error::last_os_error())),
            0 => Err(IoError::WriteZero),
            _ => Ok(count as u64),
        }
    }

    pub(super) fn seek(file: &mut File, from: SeekFrom) -> Result<u64, IoError> {
        let (offset, origin) = match from {
            SeekFrom::Start(offset) => (i64::try_from(offset).map_err(|_| IoError::InvalidInput)?, 0),
            SeekFrom::Current(offset) => (offset, 1),
            SeekFrom::End(offset) => (offset, 2),
        };
        let position = unsafe { host::lseek(file.handle.as_raw_fd(), offset, origin) };
        if position < 0 {
            let error = io::Error::last_os_error();
            return Err(match error.raw_os_error() {
                Some(22 | 75) => IoError::InvalidInput, // EINVAL, EOVERFLOW
                Some(29) => IoError::Unsupported,       // ESPIPE
                _ => classify(error),
            });
        }
        Ok(position as u64)
    }

    pub(super) fn close(file: File) -> Result<(), IoError> {
        // Linux can release the descriptor even when close fails.
        let fd = file.handle.into_raw_fd();
        if unsafe { host::close(fd) } < 0 {
            return Err(classify(io::Error::last_os_error()));
        }
        Ok(())
    }
}

pub use llmlang_io::{
    File, FileAccess, FileCreation, IoError, OpenOptions, Path, ReadOutcome, SeekFrom, TransferError,
};
