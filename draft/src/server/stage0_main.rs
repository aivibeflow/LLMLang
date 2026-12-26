use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use llmlang_server::bootstrap;

const USAGE: &str =
    "Usage: llmlang-stage0 <package-or-bundle-directory> [--binding-selection <file> [--emit-bootstrap-seed]]";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let emitted = match args.as_slice() {
        [flag] if flag == OsStr::new("--help") || flag == OsStr::new("-h") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [path] => bootstrap::emit_rust(Path::new(path)),
        [path, flag, selection] if flag == OsStr::new("--binding-selection") => {
            bootstrap::emit_rust_with_binding_selection(Path::new(path), Path::new(selection))
        }
        [path, flag, selection, mode]
            if flag == OsStr::new("--binding-selection") && mode == OsStr::new("--emit-bootstrap-seed") =>
        {
            bootstrap::emit_bootstrap_seed(Path::new(path), Path::new(selection))
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match emitted.and_then(|source| Ok(io::stdout().lock().write_all(source.as_bytes())?)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
