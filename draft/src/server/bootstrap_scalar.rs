//! Project one admitted checked-scalar interface to the LLMLang LS1 emitter.

use super::{native, scalar_backend, scalar_source, Result, Server, ServerError};
use serde_json::Value;
use std::fs::Permissions;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

const HEADER_BYTES: usize = 4;
const RECORD_BYTES: usize = 5;

fn unsupported(message: &str) -> ServerError {
    ServerError::new("UnsupportedProfile", message)
}

/// Emit a standalone Rust module for a committed package interface through
/// the caller-supplied native artifact of the LLMLang bootstrap_rust_compiller kernel.
pub fn emit_bootstrap_scalar(package: &Path, interface: &str, kernel: &Path) -> Result<Vec<u8>> {
    // Use exactly the server's package identity and semantic admission checks.
    let state = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let mut server = Server::open(state.path())?;
    let imported = server.import(package)?;
    let snapshot = imported["snapshot_id"].as_str().expect("imported snapshot ID");
    let program = &server.state.snapshots[snapshot];
    let catalog = Server::native_catalog(program)?;
    let binding = catalog.get(interface)
        .ok_or_else(|| ServerError::new("MissingInterface", format!("no selected interface {interface:?}")))?;
    let (_, implementation) = binding.select(native::LINUX_X86_64, &program.tables["functions"])?;
    if program.native_export(&binding.pin.interface_hash).is_some() {
        return Err(unsupported("LS1 does not preserve an explicit C export"));
    }

    let row = &program.tables["functions"][implementation];
    let package = program.package();
    if !scalar_source::supported_signature(&package, row)
        || !scalar_source::is_overflow_option(&package, row)
    {
        return Err(unsupported("LS1 requires a checked try_arithmetic function returning Option<I32>"));
    }
    let signature = scalar_source::proof_signature(&package, row).map_err(super::validation)?;
    let (parameters, result) = scalar_backend::signature(&signature.typed)?;
    if result != "i32" || parameters.len() > 2 || parameters.iter().any(|(_, kind)| *kind != "i32") {
        return Err(unsupported("LS1 requires zero to two I32 parameters and an Option<I32> result"));
    }

    let body = scalar_source::body(&package, row)?;
    let Some([statement]) = body.as_array().map(Vec::as_slice) else {
        return Err(unsupported("LS1 requires a single checked return"));
    };
    let Some([tag, expression]) = statement.as_array().map(Vec::as_slice) else {
        return Err(unsupported("LS1 requires a single checked return"));
    };
    if tag != "return" {
        return Err(unsupported("LS1 requires a single checked return"));
    }
    let names: Vec<_> = parameters.iter().map(|(name, _)| *name).collect();
    let mut input = vec![b'L', b'S', b'1', names.len() as u8];
    project(expression, &names, &mut input)?;
    run_kernel(kernel, &input)
}

fn project(expression: &Value, parameters: &[&str], input: &mut Vec<u8>) -> Result<u8> {
    let record = match expression.as_array().map(Vec::as_slice) {
        Some([tag, name]) if tag == "var" => {
            let position = parameters.iter().position(|parameter| name == *parameter)
                .ok_or_else(|| unsupported("LS1 variable must name an I32 parameter"))?;
            [b'p', position as u8, 0, 0, 0]
        }
        Some([tag, value]) if tag == "i32" => {
            let value = value.as_i64().and_then(|value| i32::try_from(value).ok())
                .ok_or_else(|| unsupported("LS1 literal must fit in I32"))?;
            let [a, b, c, d] = value.to_be_bytes();
            [b'c', a, b, c, d]
        }
        Some([tag, operator, left, right]) if tag == "bin" => {
            let opcode = match operator.as_str() {
                Some("+") => b'+',
                Some("-") => b'-',
                Some("*") => b'*',
                _ => return Err(unsupported("LS1 only supports checked add, subtract, and multiply")),
            };
            // Postorder preserves left-to-right subexpression evaluation.
            let left = project(left, parameters, input)?;
            let right = project(right, parameters, input)?;
            [opcode, left, right, 0, 0]
        }
        _ => return Err(unsupported("LS1 only supports I32 parameters, literals, and binary arithmetic")),
    };
    let index = u8::try_from((input.len() - HEADER_BYTES) / RECORD_BYTES)
        .map_err(|_| unsupported("LS1 permits at most 256 instructions"))?;
    input.extend_from_slice(&record);
    Ok(index)
}

fn run_kernel(kernel: &Path, input: &[u8]) -> Result<Vec<u8>> {
    let mut child = Command::new(kernel)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let written = child.stdin.take().expect("piped kernel stdin").write_all(input);
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        return Err(ServerError::new(
            "KernelFailed",
            format!("LS1 kernel exited with {} {}", output.status, diagnostic.trim_end())
                .trim_end(),
        ));
    }
    if !output.stderr.is_empty() {
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        return Err(ServerError::new(
            "KernelFailed",
            format!("LS1 kernel wrote to stderr on success: {diagnostic}").trim_end(),
        ));
    }
    if output.stdout.iter().all(|&byte| matches!(byte, b' ' | b'\t'..=b'\r')) {
        return Err(ServerError::new("KernelFailed", "LS1 kernel did not emit Rust on stdout"));
    }
    written?;
    Ok(output.stdout)
}
