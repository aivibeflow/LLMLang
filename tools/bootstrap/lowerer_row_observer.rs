// This fixture transports a single authenticated field row.
use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::process::ExitCode;

include!("observer-pins.rs");
const ROW: &[u8; ROW_BYTES] = include_bytes!("lowerer.fields");

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    for pin in PINS {
        if args.next().as_deref() != Some(OsStr::new(pin)) {
            return ExitCode::from(1);
        }
    }
    if args.next().is_some() {
        return ExitCode::from(1);
    }

    let sentinel = ROW.len() + 1;
    let mut input = Vec::with_capacity(sentinel);
    if io::stdin()
        .lock()
        .take(sentinel as u64)
        .read_to_end(&mut input)
        .is_err()
    {
        return ExitCode::from(2);
    }
    if input.as_slice() != ROW {
        return ExitCode::from(1);
    }
    if io::stdout().lock().write_all(&input).is_err() {
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}
