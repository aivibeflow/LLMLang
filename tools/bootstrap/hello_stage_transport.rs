// Host package I/O for the exact Hello profile. The generated module owns
// the admission decision, field projection, and lowering.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

fn read_exact_file(path: &Path, size: usize) -> Option<Vec<u8>> {
    const O_NONBLOCK: i32 = 0o4000;
    let file = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut data = Vec::with_capacity(size + 1);
    file.take((size + 1) as u64).read_to_end(&mut data).ok()?;
    (data.len() == size).then_some(data)
}

fn hello_package(package: &Path) -> Option<Vec<u8>> {
    let dependencies = std::path::PathBuf::from(std::env::var_os("LLMLANG_HELLO_DEPENDENCIES")?);
    if !dependencies.is_absolute() {
        return None;
    }
    let mut hashes = Vec::with_capacity(HELLO_FILES.len() * 32);
    let mut selected = [Vec::new(), Vec::new()];
    for (relative, length, role) in HELLO_FILES {
        let path = if let Some(name) = relative.strip_prefix("root/") {
            package.join(name)
        } else {
            dependencies.join(relative)
        };
        let data = read_exact_file(&path, length)?;
        let mut digest = [0; 32];
        if !hello_sha::authenticated_sha256(&data, &mut digest) {
            return None;
        }
        hashes.extend_from_slice(&digest);
        if role == b'F' || role == b'S' {
            let slot = usize::from(role == b'S');
            selected[slot].push(role);
            selected[slot].extend_from_slice(&data);
        }
    }
    let mut authority = [0; 33];
    authority[0] = b'A';
    if !hello_sha::authenticated_sha256(&hashes, &mut authority[1..])
        || hello_projector::lower_command_entry(&authority) != b"A"
    {
        return None;
    }
    let mut frame = vec![b'L'];
    for data in &selected {
        let fields = hello_projector::lower_command_entry(data);
        if fields.is_empty() {
            return None;
        }
        frame.extend_from_slice(&fields);
    }
    let mut digest = [0; 32];
    if !hello_sha::authenticated_sha256(&frame[1..], &mut digest) || digest != HELLO_FRAME_SHA {
        return None;
    }
    let rust = hello_projector::lower_command_entry(&frame);
    (!rust.is_empty()).then_some(rust)
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    if let Some(package) = args.next() {
        let package = Path::new(&package);
        if package.is_absolute() && args.next().is_none() {
            let Some(rust) = hello_package(package) else { std::process::exit(1) };
            if std::io::stdout().lock().write_all(&rust).is_err() {
                std::process::exit(2);
            }
            return;
        }
    }
    original_main();
}
