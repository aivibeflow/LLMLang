//! Exact Echo admission envelope around the existing authored SPG helpers.

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use echo_reader_helpers::{export_fields, frame_lengths, lz4_decode, sha256, typed_fields};

include!("echo_authority.rs");

// Linux x86-64. Refuse symlinks and avoid blocking on substituted FIFOs.
const O_NOFOLLOW: i32 = 0o400000;
const O_NONBLOCK: i32 = 0o4000;

fn authenticated_file(root: &Path, name: &str, size: usize, expected: &[u8; 32]) -> Option<Vec<u8>> {
    let file = OpenOptions::new().read(true).custom_flags(O_NOFOLLOW | O_NONBLOCK)
        .open(root.join(name)).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::with_capacity(size);
    file.take(size as u64 + 1).read_to_end(&mut bytes).ok()?;
    let mut actual = [0; 32];
    (bytes.len() == size && sha256(&bytes, &mut actual) && &actual == expected).then_some(bytes)
}

fn authoritative_name(name: &OsStr) -> bool {
    name.as_encoded_bytes().ends_with(b".dump")
        || name.as_encoded_bytes().ends_with(b".index.json")
        || name == "manifest.json" || name == "package.json"
}

fn project(bytes: &[u8], mode: u8, count: u8) -> Option<Vec<u8>> {
    let lengths = frame_lengths(bytes.get(8..48)?);
    let compressed = (lengths & 0xffff_ffff) as usize;
    let length = (lengths >> 32) as usize;
    if compressed != bytes.len().checked_sub(48)? || length == 0 || length > 16_384 {
        return None;
    }
    let mut raw = vec![0; length];
    let mut fields = [0; 64];
    if !lz4_decode(&bytes[48..], &mut raw) || !typed_fields(&raw, mode, &mut fields) {
        return None;
    }
    let output = export_fields(&raw, &fields, count);
    (!output.is_empty()).then_some(output)
}

fn admit(package: &Path, dependencies: &Path) -> Option<Vec<u8>> {
    if !package.is_absolute() || !dependencies.is_absolute()
        || !fs::symlink_metadata(dependencies).ok()?.is_dir()
    {
        return None;
    }
    let roots = [package.to_owned(), dependencies.join("builtin"),
        dependencies.join("stdlib"), dependencies.join("syscalls")];
    let mut function = None;
    let mut signature = None;
    for (root, files) in roots.iter().zip(AUTHORITY) {
        if !fs::symlink_metadata(root).ok()?.is_dir() {
            return None;
        }
        for entry in fs::read_dir(root).ok()? {
            let name = entry.ok()?.file_name();
            if authoritative_name(&name) && !files.iter().any(|(p, _, _)| name == *p) {
                return None;
            }
        }
        for (name, size, expected) in files {
            let bytes = authenticated_file(root, name, *size, expected)?;
            if root == package {
                match *name {
                    "functions.dump" => function = Some(bytes),
                    "function_signatures.dump" => signature = Some(bytes),
                    _ => (),
                }
            }
        }
    }
    let mut fields = project(&function?, 1, 6)?;
    fields.extend(project(&signature?, 2, 2)?);
    let mut digest = [0; 32];
    (sha256(&fields, &mut digest) && digest == FIELD_SHA).then_some(fields)
}

fn main() -> std::process::ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let [mode, package, interface, snapshot, implementation, contract, signature, deps] = args.as_slice() else {
        return 1.into();
    };
    if [mode, interface, snapshot, implementation, contract, signature]
        .into_iter().zip(PINS).any(|(actual, expected)| actual != expected)
    {
        return 1.into();
    }
    let Some(fields) = admit(Path::new(package), Path::new(deps)) else {
        return 1.into();
    };
    if std::io::stdout().lock().write_all(&fields).is_err() {
        return 2.into();
    }
    0.into()
}
