// The launcher supplies package I/O. Its regenerated Echo module admits
// the authority and projects the selected records and the program.

fn echo_read(path: &std::path::Path, size: usize) -> Option<Vec<u8>> {
    const O_NOFOLLOW: i32 = 0o400000;
    const O_NONBLOCK: i32 = 0o4000;
    let file = OpenOptions::new().read(true).custom_flags(O_NOFOLLOW | O_NONBLOCK).open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut data = Vec::with_capacity(size);
    file.take((size + 1) as u64).read_to_end(&mut data).ok()?;
    (data.len() == size).then_some(data)
}

fn echo_package(package: &Path) -> Option<Vec<u8>> {
    let dependencies = std::path::PathBuf::from(std::env::var_os("LLMLANG_ECHO_DEPENDENCIES")?);
    if !dependencies.is_absolute() || !std::fs::symlink_metadata(&dependencies).ok()?.is_dir() {
        return None;
    }
    let roots = [package.to_owned(), dependencies.join("builtin"),
        dependencies.join("stdlib"), dependencies.join("syscalls")];
    for (root, group) in roots.iter().zip(["root", "builtin", "stdlib", "syscalls"]) {
        if !std::fs::symlink_metadata(root).ok()?.is_dir() {
            return None;
        }
        for item in std::fs::read_dir(root).ok()? {
            let name = item.ok()?.file_name();
            let bytes = name.as_encoded_bytes();
            if (bytes.ends_with(b".dump") || bytes.ends_with(b".index.json")
                || bytes == b"manifest.json" || bytes == b"package.json")
                && !ECHO_FILES.iter().any(|(p, _, _)| p.split_once('/').is_some_and(|(g, n)|
                    g == group && name == n))
            {
                return None;
            }
        }
    }

    let mut hashes = Vec::with_capacity(ECHO_FILES.len() * 32);
    let mut selected = [Vec::new(), Vec::new()];
    for (relative, length, role) in ECHO_FILES {
        let path = if let Some(name) = relative.strip_prefix("root/") {
            package.join(name)
        } else {
            dependencies.join(relative)
        };
        let data = echo_read(&path, length)?;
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
        || echo_projector::lower_command_entry(&authority) != b"A"
    {
        return None;
    }
    let mut frame = vec![b'L'];
    for data in &selected {
        let fields = echo_projector::lower_command_entry(data);
        if fields.is_empty() {
            return None;
        }
        frame.extend_from_slice(&fields);
    }
    let mut digest = [0; 32];
    if !hello_sha::authenticated_sha256(&frame[1..], &mut digest) || digest != ECHO_FRAME_SHA {
        return None;
    }
    let rust = echo_projector::lower_command_entry(&frame);
    (!rust.is_empty()).then_some(rust)
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    if let Some(package) = args.next() {
        let package = Path::new(&package);
        if package.is_absolute() && args.next().is_none() {
            if let Some(rust) = echo_package(package) {
                if std::io::stdout().lock().write_all(&rust).is_err() {
                    std::process::exit(2);
                }
                return;
            }
        }
    }
    hello_or_original_main();
}
