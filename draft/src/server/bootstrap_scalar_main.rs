use llmlang_server::{emit_bootstrap_scalar, ServerError};
use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Usage: llmlang-bootstrap-scalar KERNEL SPG_PACKAGE PACKAGE.INTERFACE";

fn run() -> Result<(), ServerError> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if arguments.len() == 1 && arguments[0] == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let [kernel, package, interface] = arguments.as_slice() else {
        return Err(ServerError::new("InvalidArguments", USAGE));
    };
    let interface = interface.to_str()
        .ok_or_else(|| ServerError::new("InvalidArguments", "interface must be valid UTF-8"))?;
    let rust = emit_bootstrap_scalar(Path::new(package), interface, Path::new(kernel))?;
    io::stdout().lock().write_all(&rust)?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {}", error.code, error.message);
            ExitCode::FAILURE
        }
    }
}
