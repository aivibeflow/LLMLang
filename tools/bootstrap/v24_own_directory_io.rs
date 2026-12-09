// Host I/O and data assembly for the frozen v24 package-directory route.
// SPG selection, admission and lowering run in the linked authored modules.
mod v24_directory {
    use super::{lower_authenticated_source, v24_digest};
    use std::io::{Read, Write};
    use std::os::unix::{ffi::OsStrExt, fs::OpenOptionsExt};
    use std::path::Path;

    fn read(path: &Path, len: usize) -> Option<Vec<u8>> {
        const O_NONBLOCK: i32 = 0o4000;
        const O_NOFOLLOW: i32 = 0o400000;
        let file = std::fs::OpenOptions::new().read(true)
            .custom_flags(O_NONBLOCK | O_NOFOLLOW).open(path).ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut data = Vec::with_capacity(len);
        file.take((len + 1) as u64).read_to_end(&mut data).ok()?;
        (data.len() == len).then_some(data)
    }

    fn push_frame(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
    }

    fn bundle(package: &Path, deps: &Path) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        push_frame(&mut bytes, super::V24_BUNDLE_DECLARATION);
        for &(name, len) in super::V24_FILES {
            let file = if let Some(relative) = name.strip_prefix("bootstrap_scalar/") {
                package.join(relative)
            } else {
                deps.join(name)
            };
            let raw = read(&file, len)?;
            push_frame(&mut bytes, &raw);
        }
        Some(bytes)
    }

    fn project(compiler_args: &[&[u8]], row: &[u8]) -> Vec<u8> {
        let argv = compiler_args.iter().map(|arg| arg.to_vec()).collect();
        super::llmlang_package_entry(argv, row)
    }

    fn append_escaped(out: &mut Vec<u8>, bytes: &[u8]) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        out.extend_from_slice(b"b\"");
        for &byte in bytes {
            match byte {
                b'\n' => out.extend_from_slice(b"\\n"),
                b'\r' => out.extend_from_slice(b"\\r"),
                b'\t' => out.extend_from_slice(b"\\t"),
                b'\\' | b'"' => { out.push(b'\\'); out.push(byte); }
                b' '..=b'~' => out.push(byte),
                _ => out.extend_from_slice(&[b'\\', b'x', HEX[(byte >> 4) as usize], HEX[(byte & 15) as usize]]),
            }
        }
        out.push(b'"');
    }

    fn prefix() -> Vec<u8> {
        let mut raw = super::V24_REBUILD_PREFIX.to_vec();
        raw.extend_from_slice(b"\nconst V24_REBUILD_PREFIX: &[u8] = ");
        append_escaped(&mut raw, super::V24_REBUILD_PREFIX);
        raw.extend_from_slice(b";\n");
        raw
    }

    fn render(package: &Path, deps: &Path) -> Option<Vec<u8>> {
        let bytes = bundle(package, deps)?;
        let digest = v24_digest(&bytes);
        if digest.len() != 32 {
            return None;
        }
        let mut rust = prefix();
        for &(export, project_args) in super::V24_SELECTORS {
            let mut request = Vec::new();
            request.extend_from_slice(&(export.len() as u32).to_le_bytes());
            for item in export {
                push_frame(&mut request, item);
            }
            request.extend_from_slice(&digest);
            request.extend_from_slice(&bytes);
            let row = super::v24_package_exporter::lower_command_entry(&request);
            if row.is_empty() {
                return None;
            }
            let definition = project(project_args, &row);
            if definition.is_empty() {
                return None;
            }
            rust.push(b'\n');
            rust.extend_from_slice(&definition);
            rust.push(b'\n');
        }
        for &(args, body) in super::V24_REBUILD_SUPPORT {
            let module = project(args, body);
            if module.is_empty() {
                return None;
            }
            rust.push(b'\n');
            rust.extend_from_slice(&module);
        }
        rust.extend_from_slice(super::V24_EXAMPLE_HEAD);
        for &(head, body, tail) in super::V24_REBUILD_EXAMPLES {
            let module = lower_authenticated_source(body, b"(input: ByteSlice) -> ByteVec");
            if module.is_empty() {
                return None;
            }
            rust.extend_from_slice(head);
            rust.extend_from_slice(&module);
            rust.extend_from_slice(tail);
        }
        rust.extend_from_slice(super::V24_EXAMPLE_TAIL);
        for &(head, body, tail) in super::V24_REBUILD_POLICIES {
            let module = lower_authenticated_source(body, b"(input: ByteSlice) -> ByteVec");
            if module.is_empty() {
                return None;
            }
            rust.extend_from_slice(head);
            rust.extend_from_slice(&module);
            rust.extend_from_slice(tail);
        }
        Some(rust)
    }

    pub(super) fn run(args: &[Vec<u8>]) -> Option<i32> {
        let [package] = args else { return None };
        let package = Path::new(std::ffi::OsStr::from_bytes(package));
        if !package.is_absolute() || read(&package.join("package.json"), super::V24_PACKAGE_DECLARATION.len())
            .as_deref() != Some(super::V24_PACKAGE_DECLARATION)
        {
            return None;
        }
        let deps = std::env::var_os("LLMLANG_BOOTSTRAP_DEPENDENCIES");
        let deps = deps.as_deref().map(Path::new).or_else(|| package.parent());
        let Some(deps) = deps.filter(|root| root.is_absolute()) else { return Some(1) };
        let Some(rust) = render(package, deps) else { return Some(1) };
        Some(match std::io::stdout().lock().write_all(&rust) {
            Ok(()) => 0,
            Err(_) => 2,
        })
    }

    pub(super) fn frame_cli(args: Vec<Vec<u8>>) -> i32 {
        let mut bytes = Vec::new();
        if std::io::stdin().lock().take(125129).read_to_end(&mut bytes).is_err() {
            return 2;
        }
        let output = super::llmlang_package_entry(args, &bytes);
        if output.is_empty() {
            return 1;
        }
        match std::io::stdout().lock().write_all(&output) {
            Ok(()) => 0,
            Err(_) => 2,
        }
    }
}
