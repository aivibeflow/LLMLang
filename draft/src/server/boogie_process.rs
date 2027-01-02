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

// wait4 returns resource usage for exactly the requested child. Accumulated
// RUSAGE_CHILDREN would include other solver and checker completions.
fn poll_cpu(child: &mut std::process::Child) -> io::Result<Option<(std::process::ExitStatus, Option<u64>)>> {
    use std::os::unix::process::ExitStatusExt;
    let pid = libc::pid_t::try_from(child.id()).map_err(|_| invalid("invalid child PID"))?;
    let mut status = 0;
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    // SAFETY: The child is exclusively borrowed, with no other waiter.
    // wait4 initializes both outputs only when it returns this child's PID.
    let result = unsafe { libc::wait4(pid, &mut status, libc::WNOHANG, usage.as_mut_ptr()) };
    if result < 0 {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            return Ok(None);
        }
        return Err(error);
    }
    if result == 0 {
        return Ok(None);
    }
    // SAFETY: Positive return for a specific PID means rusage was filled.
    let usage = unsafe { usage.assume_init() };
    let ns = |time: libc::timeval| {
        u64::try_from(time.tv_sec).ok()?.checked_mul(1_000_000_000)?
            .checked_add(u64::try_from(time.tv_usec).ok()?.checked_mul(1000)?)
    };
    let cpu = ns(usage.ru_utime).and_then(|user| user.checked_add(ns(usage.ru_stime)?));
    Ok(Some((std::process::ExitStatus::from_raw(status), cpu)))
}

pub(super) fn run_bounded(
    command: &mut Command,
    limit: Duration,
    max_output: u64,
) -> io::Result<(Value, Option<u64>)> {
    run_supervised(command, limit, max_output, || {}, poll_cpu)
}

fn run_counted(
    command: &mut Command,
    limit: Duration,
    max_output: u64,
    started: impl FnOnce(),
) -> io::Result<Value> {
    run_supervised(command, limit, max_output, started, |child| {
        Ok(child.try_wait()?.map(|status| (status, None)))
    }).map(|(output, _)| output)
}

fn run_supervised(
    command: &mut Command,
    limit: Duration,
    max_output: u64,
    started: impl FnOnce(),
    poll: impl Fn(&mut std::process::Child) -> io::Result<Option<(std::process::ExitStatus, Option<u64>)>>,
) -> io::Result<(Value, Option<u64>)> {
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
        match poll(&mut child) {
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
    let (status, cpu_ns) = status?;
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
    Ok((json!({
        "status": "complete",
        "stdout": read(&mut stdout, max_output)?,
        "stderr": read(&mut stderr, max_output)?,
        "returncode": status.code().unwrap_or(-1),
    }), cpu_ns))
}

#[test]
fn bounded_process_accounts_for_only_its_own_child() {
    let mut sibling = Command::new("true").spawn().unwrap();
    let (output, cpu) = run_bounded(Command::new("printf").arg("sample"), DEADLINE, 64).unwrap();
    assert_eq!(output["stdout"], "sample");
    assert_eq!(output["returncode"], 0);
    assert!(cpu.is_some());
    assert!(sibling.wait().unwrap().success());
}
