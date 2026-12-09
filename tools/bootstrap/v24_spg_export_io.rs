// Standalone host I/O for the authored v24 SPG exporter.
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::ExitCode;

extern "C" {
    fn SHA256(data: *const u8, len: usize, output: *mut u8) -> *mut u8;
}

fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }

fn projector_append(output: &mut Vec<u8>, bytes: &[u8]) { output.extend_from_slice(bytes); }

fn push_bytes(output: &mut Vec<u8>, input: &[u8]) -> Option<()> {
    let len = u32::try_from(input.len()).ok()?;
    output.extend_from_slice(&len.to_le_bytes());
    output.extend_from_slice(input);
    Some(())
}

fn raw_input(root: &Path, argv: &[std::ffi::OsString]) -> Option<Vec<u8>> {
    let mut payload = Vec::new();
    for relative in FILES {
        // Open the exact requested paths with a bounded regular-file read.
        let file = OpenOptions::new().read(true).custom_flags(0o4000).open(root.join(relative)).ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(FILE_BOUND + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > FILE_BOUND {
            return None;
        }
        push_bytes(&mut payload, &bytes)?;
    }
    let mut digest = [0; 32];
    if unsafe { SHA256(payload.as_ptr(), payload.len(), digest.as_mut_ptr()) }.is_null() {
        return None;
    }
    let mut input = Vec::new();
    input.extend_from_slice(&u32::try_from(argv.len()).ok()?.to_le_bytes());
    for argument in argv {
        push_bytes(&mut input, argument.as_encoded_bytes())?;
    }
    input.extend_from_slice(&digest);
    input.extend_from_slice(&payload);
    Some(input)
}

fn main() -> ExitCode {
    let mut argv: Vec<_> = std::env::args_os().skip(1).collect();
    if argv.len() < 2 { return 1.into(); }
    let root = argv.remove(1);
    let Some(input) = raw_input(Path::new(&root), &argv) else { return 1.into() };
    let row = lower_command_entry(&input);
    if row.is_empty() { return 1.into(); }
    match std::io::stdout().write_all(&row) {
        Ok(()) => 0.into(),
        Err(_) => 2.into(),
    }
}
