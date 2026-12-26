//! Run trusted CLI solver tools under the server's deadline.

use super::{run_timing, z3_solver::configured_path};
use serde_json::{json, Value};
use std::env;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(30);
const MAX_OUTPUT: u64 = 128 * 1024 * 1024;

pub(super) fn run(frame: &Value) -> Value {
    match run_tool(frame) {
        Ok(value) => value,
        Err(error) if error.kind() == io::ErrorKind::TimedOut => json!({"status": "timeout"}),
        Err(error) => json!({"status": "error", "message": error.to_string()}),
    }
}

fn executable(name: &str) -> io::Result<PathBuf> {
    let (key, fallback) = match name {
        "Boogie" => ("BOOGIE", "boogie"),
        "Z3" => ("Z3", "z3"),
        _ => return Err(invalid("unexpected solver tool")),
    };
    configured_path(&env::var_os(key).unwrap_or_else(|| fallback.into()))
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn run_tool(frame: &Value) -> io::Result<Value> {
    match frame["action"].as_str() {
        Some("version") => {
            let tool = frame["tool"]
                .as_str()
                .ok_or_else(|| invalid("missing solver tool"))?;
            let flag = if tool == "Boogie" {
                "/version"
            } else {
                "--version"
            };
            let mut command = Command::new(executable(tool)?);
            command.arg(flag);
            run_timing::measure("backend-detail", &format!("{tool} version"), || {
                run_counted(&mut command, DEADLINE, MAX_OUTPUT, || {
                    super::ci_trace::backend(|b| {
                        if tool == "Boogie" {
                            b.boogie_version_started += 1;
                        } else {
                            b.z3_version_started += 1;
                        }
                    });
                })
            })
        }
        Some("prove") => {
            let source = frame["source"]
                .as_str()
                .ok_or_else(|| invalid("missing Boogie source"))?;
            let procedures = frame["procedures"]
                .as_array()
                .ok_or_else(|| invalid("missing procedure list"))?;
            let directory = tempfile::Builder::new()
                .prefix("llmlang-proof-")
                .tempdir()?;
            std::fs::write(directory.path().join("obligations.bpl"), source)?;
            let mut command = Command::new(executable("Boogie")?);
            command
                .current_dir(directory.path())
                .arg("/proverOpt:SOLVER=z3")
                .arg(format!(
                    "/proverOpt:PROVER_PATH={}",
                    executable("Z3")?.display()
                ))
                .args(["/proverWarnings:1", "/trace", "/printModel:1"]);
            for flag in procedures {
                let flag = flag
                    .as_str()
                    .ok_or_else(|| invalid("invalid Boogie procedure flag"))?;
                let name = flag
                    .strip_prefix("/proc:")
                    .or_else(|| flag.strip_prefix("/noProc:"))
                    .ok_or_else(|| invalid("invalid Boogie procedure flag"))?;
                if name.is_empty()
                    || !name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                {
                    return Err(invalid("invalid Boogie procedure name"));
                }
                command.arg(flag);
            }
            command.arg("obligations.bpl");
            run_timing::measure("solver", "Boogie and Z3", || {
                run_counted(
                    &mut command,
                    DEADLINE,
                    MAX_OUTPUT,
                    super::cache_stats::boogie_batch,
                ).inspect(|result| {
                    super::ci_trace::backend(|b| {
                        b.batch_process_complete += u64::from(result["status"] == "complete");
                    });
                })
            })
        }
        _ => Err(invalid("unexpected solver request")),
    }
}

pub(super) fn run_bounded(
    command: &mut Command,
    limit: Duration,
    max_output: u64,
) -> io::Result<Value> {
    run_counted(command, limit, max_output, || {})
}

fn run_counted(
    command: &mut Command,
    limit: Duration,
    max_output: u64,
    started: impl FnOnce(),
) -> io::Result<Value> {
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .spawn()?;
    started();
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                break Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "solver deadline exceeded",
                ))
            }
            Err(error) => break Err(error),
        }
    };
    if status.is_err() {
        if let Some(pid) = i32::try_from(child.id())
            .ok()
            .and_then(rustix::process::Pid::from_raw)
        {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::Kill);
        }
        let _ = child.wait();
    }
    let status = status?;
    fn read(file: &mut std::fs::File, max_output: u64) -> io::Result<String> {
        if file.metadata()?.len() > max_output {
            return Err(invalid("solver output exceeded the size limit"));
        }
        file.seek(SeekFrom::Start(0))?;
        let mut output = String::new();
        file.take(max_output + 1).read_to_string(&mut output)?;
        if output.len() as u64 > max_output {
            return Err(invalid("solver output exceeded the size limit"));
        }
        Ok(output)
    }
    Ok(json!({
        "status": "complete",
        "stdout": read(&mut stdout, max_output)?,
        "stderr": read(&mut stderr, max_output)?,
        "returncode": status.code().unwrap_or(-1),
    }))
}
