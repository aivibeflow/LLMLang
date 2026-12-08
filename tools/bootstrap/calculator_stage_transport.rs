// Filesystem and SHA-256 transport for the Calculator package route.
// The regenerated module checks authority, decodes frames, and lowers source.
mod calculator_package {
    use std::fs::OpenOptions;
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;

    fn same_size_file(path: &Path, size: usize) -> Option<Vec<u8>> {
        const O_NONBLOCK: i32 = 0o4000;
        let file = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::with_capacity(size + 1);
        file.take((size + 1) as u64).read_to_end(&mut bytes).ok()?;
        (bytes.len() == size).then_some(bytes)
    }

    pub(super) fn project(package: &Path, dependencies: &Path) -> Option<Vec<u8>> {
        use super::{calculator_projector::lower_command_entry, CALCULATOR_FILES, CALCULATOR_FRAME};
        if !package.is_absolute() || !dependencies.is_absolute() {
            return None;
        }
        let mut hashes = Vec::with_capacity(CALCULATOR_FILES.len() * 32);
        let mut functions = vec![b'F', 0];
        let mut signatures = vec![b'S', 0];
        for (relative, size) in CALCULATOR_FILES {
            let path = if let Some(name) = relative.strip_prefix("root/") {
                package.join(name)
            } else {
                dependencies.join(relative)
            };
            let bytes = same_size_file(&path, size)?;
            let mut hash = [0; 32];
            if !calculator_sha::authenticated_sha256(&bytes, &mut hash) {
                return None;
            }
            hashes.extend_from_slice(&hash);
            match relative {
                "root/functions.dump" => functions.extend_from_slice(&bytes),
                "root/function_signatures.dump" => signatures.extend_from_slice(&bytes),
                _ => {}
            }
        }
        let mut authority = [0; 33];
        authority[0] = b'A';
        if !calculator_sha::authenticated_sha256(&hashes, &mut authority[1..])
            || lower_command_entry(&authority) != b"A"
        {
            return None;
        }
        let mut closure = vec![b'L'];
        for slot in 0..5 {
            functions[1] = slot;
            signatures[1] = slot;
            let function = lower_command_entry(&functions);
            let signature = lower_command_entry(&signatures);
            if function.is_empty() || signature.is_empty() {
                return None;
            }
            closure.extend_from_slice(&function);
            closure.extend_from_slice(&signature);
        }
        let mut hash = [0; 32];
        if !calculator_sha::authenticated_sha256(&closure[1..], &mut hash) || hash != CALCULATOR_FRAME {
            return None;
        }
        let rust = lower_command_entry(&closure);
        (!rust.is_empty()).then_some(rust)
    }
}
