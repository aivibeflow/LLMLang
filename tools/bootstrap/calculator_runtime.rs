// Linux x86-64 byte-stream primitives for the projected Calculator entry.
mod calc_io {
    use std::fs::File;
    use std::io::{self, Read, Write};
    use std::os::fd::FromRawFd;

    extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }

    const F_DUPFD_CLOEXEC: i32 = 1030;
    const F_GETFL: i32 = 3;
    const O_PATH: i32 = 0x200000;

    fn stream(fd: i32, write: bool) -> io::Result<File> {
        // The fcntl result is a new descriptor owned by this routine.
        let owned = unsafe { fcntl(fd, F_DUPFD_CLOEXEC, 3i32) };
        if owned < 0 {
            return Err(io::Error::last_os_error());
        }
        let file = unsafe { File::from_raw_fd(owned) };
        let flags = unsafe { fcntl(owned, F_GETFL) };
        if flags < 0 {
            return Err(io::Error::last_os_error());
        }
        let access = flags & 3;
        if flags & O_PATH != 0 || (write && !matches!(access, 1 | 2))
            || (!write && !matches!(access, 0 | 2))
        {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        Ok(file)
    }

    pub fn stdin() -> io::Result<File> {
        stream(0, false)
    }

    pub fn stdout() -> io::Result<File> {
        stream(1, true)
    }

    pub fn stderr() -> io::Result<File> {
        stream(2, true)
    }

    pub enum ReadOutcome {
        Bytes(usize),
        Eof,
    }

    pub fn read(file: &mut File, data: &mut [u8]) -> io::Result<ReadOutcome> {
        match file.read(data)? {
            0 => Ok(ReadOutcome::Eof),
            count => Ok(ReadOutcome::Bytes(count)),
        }
    }

    pub fn write_all(file: &mut File, data: &[u8]) -> io::Result<()> {
        file.write_all(data)
    }
}

fn main() {
    std::process::exit(calculator_entry());
}
