// Standalone proof adapter. The compiler may supply its own SHA-256 primitive.
use std::io::{Read, Write};
use std::process::ExitCode;

extern "C" {
    fn SHA256(data: *const u8, len: usize, output: *mut u8) -> *mut u8;
}

fn main() -> ExitCode {
    let mut row = Vec::new();
    if std::io::stdin().take(125_129).read_to_end(&mut row).is_err() {
        return 2.into();
    }
    let mut digest = [0; 32];
    if unsafe { SHA256(row.as_ptr(), row.len(), digest.as_mut_ptr()) }.is_null() {
        return 2.into();
    }
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let mut input = Vec::new();
    let Ok(count) = u32::try_from(arguments.len()) else { return 2.into() };
    input.extend_from_slice(&count.to_le_bytes());
    for argument in &arguments {
        let bytes = argument.as_encoded_bytes();
        let Ok(size) = u32::try_from(bytes.len()) else { return 2.into() };
        input.extend_from_slice(&size.to_le_bytes());
        input.extend_from_slice(bytes);
    }
    input.extend_from_slice(&digest);
    input.extend_from_slice(&row);
    let selected = v24_row_policy::admit(&input);
    if selected.is_empty() {
        return 1.into();
    }
    match std::io::stdout().write_all(&selected) {
        Ok(()) => 0.into(),
        Err(_) => 2.into(),
    }
}
