use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Usage: llmlang-stage0 <package-or-bundle-directory>";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let path = args.next();
    match (path.as_deref(), args.next()) {
        (Some(flag), None) if flag == OsStr::new("--help") || flag == OsStr::new("-h") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        (Some(path), None) => {
            let result = llmlang_server::bootstrap::emit_rust(Path::new(path))
                .and_then(|source| Ok(io::stdout().lock().write_all(source.as_bytes())?));
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
