//! Forward the Z3 protocol and stall the first satisfiability query.

use std::env;
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

fn map_unlinked_dependency(root: &Path) -> io::Result<()> {
    const SIZE: usize = 4096;
    const PROT_READ: i32 = 1;
    const MAP_PRIVATE: i32 = 2;
    unsafe extern "C" {
        fn mmap(
            address: *mut c_void,
            length: usize,
            protection: i32,
            flags: i32,
            fd: i32,
            offset: std::ffi::c_long,
        ) -> *mut c_void;
    }

    let path = root.join(format!("solver-mapped-dependency-{}", std::process::id()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.set_len(SIZE as u64)?;
    // Keep a read-only mapping alive until the mock process exits.
    let address = unsafe {
        mmap(
            std::ptr::null_mut(),
            SIZE,
            PROT_READ,
            MAP_PRIVATE,
            file.as_raw_fd(),
            0,
        )
    };
    if address as isize == -1 {
        return Err(io::Error::last_os_error());
    }
    fs::remove_file(&path)?;
    let deleted = format!("{} (deleted)", path.display());
    let maps = fs::read_to_string("/proc/self/maps")?;
    let mapping = maps
        .lines()
        .find(|line| line.ends_with(&deleted))
        .expect("the mapped dependency must appear unlinked");
    let mut observations = OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("unlinked-maps"))?;
    writeln!(observations, "{mapping}")
}

fn main() -> io::Result<()> {
    if let Some(root) =
        env::var_os("LLMLANG_TEST_UNFINGERPRINTABLE").filter(|path| !path.is_empty())
    {
        map_unlinked_dependency(Path::new(&root))?;
    }
    let executable = env::var_os("LLMLANG_TEST_REAL_Z3").expect("real Z3 executable");
    let marker = env::var_os("LLMLANG_TEST_STALLED").expect("first-query marker path");
    let mut solver = Command::new(executable)
        .args(env::args_os().skip(1))
        .stdin(Stdio::piped())
        .spawn()?;
    let mut input = solver.stdin.take().expect("piped solver input");
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line == "(check-sat)" {
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&marker)
            {
                Ok(_) => {
                    let replacement = env::var_os("LLMLANG_TEST_Z3_REPLACEMENT");
                    if let Some(replacement) = replacement.filter(|path| !path.is_empty()) {
                        fs::rename(replacement, env::current_exe()?)?;
                    }
                    std::thread::sleep(Duration::from_secs(30));
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        writeln!(input, "{line}")?;
    }
    drop(input);
    let status = solver.wait()?;
    std::process::exit(status.code().unwrap_or(1));
}
