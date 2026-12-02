//! Finite executable observations attached to an ordinary entry point.

use super::{native, run_timing, validation, Backend, Package, Program, Result, Server, Value};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::os::unix::{
    ffi::OsStringExt,
    process::{CommandExt, ExitStatusExt},
};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(super) const KIND: &str = "process_case";

#[derive(Deserialize)]
#[serde(untagged)]
enum Exit {
    Code(u8),
    Nonzero(Nonzero),
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Nonzero {
    Nonzero,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Sink {
    Capture,
    Full,
    BrokenPipe,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    requirements: Vec<String>,
    args: Vec<String>,
    stdin: String,
    stdout_sink: Sink,
    stdout: Option<String>,
    stderr: Option<String>,
    exit: Exit,
}

pub(super) fn validate_case(value: &Value) -> Result<()> {
    let case: Case = serde_json::from_value(value.clone()).map_err(validation)?;
    if case.id.is_empty()
        || case.requirements.is_empty()
        || case.requirements.iter().any(String::is_empty)
        || case.requirements.iter().collect::<BTreeSet<_>>().len() != case.requirements.len()
    {
        return Err(validation(
            "a process case needs an ID and distinct requirement IDs",
        ));
    }
    if matches!(case.stdout_sink, Sink::Capture) != case.stdout.is_some() {
        return Err(validation(
            "a process case specifies stdout exactly when capturing it",
        ));
    }
    for hex in case
        .args
        .iter()
        .chain([&case.stdin])
        .chain(&case.stdout)
        .chain(&case.stderr)
    {
        if hex.len() % 2 != 0
            || !hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(validation(
                "process case streams and arguments must be lowercase hexadecimal bytes",
            ));
        }
    }
    if case
        .args
        .iter()
        .any(|arg| arg.as_bytes().chunks_exact(2).any(|pair| pair == b"00"))
    {
        return Err(validation("a process case argument cannot contain NUL"));
    }
    if !matches!(case.stdout_sink, Sink::Capture) && matches!(case.exit, Exit::Code(0)) {
        return Err(validation(
            "a process case with a failing stdout sink cannot expect success",
        ));
    }
    if let Exit::Code(code) = case.exit {
        if code == 0 && case.stderr.is_none() {
            return Err(validation("a successful process case must specify stderr"));
        }
    }
    Ok(())
}

pub(super) fn cases(program: &Program, package: &Package) -> Result<Vec<Value>> {
    let catalog = Server::native_catalog(program)?;
    let main = catalog.get(&format!("{}.main", program.name));
    let mut by_contract = BTreeMap::<&str, Vec<_>>::new();
    for row in package.tables["contract_rules"]
        .values()
        .filter(|row| row["kind"] == KIND)
    {
        by_contract
            .entry(row["contract_hash"].as_str().unwrap())
            .or_default()
            .push(row);
    }
    if by_contract.is_empty() {
        return Ok(Vec::new());
    }

    let selected = main.and_then(|main| {
        main.select(native::LINUX_X86_64, &package.tables["functions"])
            .ok()
            .map(|(_, id)| id)
    });
    let mut selected_contracts = BTreeSet::new();
    // A process observation can only be checked at the selected entry point.
    for binding in program.tables["bindings"].values() {
        let function = binding["impl_hash"].as_str().unwrap();
        let interface = &program.tables["interfaces"][binding["interface_hash"].as_str().unwrap()];
        let provided = &package.tables["functions"][function]["provided_contract_hash"];
        for value in [provided, &interface["public_contract_hash"]] {
            let hash = value.as_str().unwrap();
            if by_contract.contains_key(hash) {
                if Some(function) != selected
                    || main
                        .is_none_or(|entry| interface["interface_hash"] != entry.pin.interface_hash)
                {
                    return Err(validation(
                        "process cases require the selected Linux x86-64 main binding",
                    ));
                }
                selected_contracts.insert(hash);
            }
        }
    }
    for (hash, function) in &program.tables["functions"] {
        if by_contract.contains_key(function["provided_contract_hash"].as_str().unwrap())
            && Some(hash.as_str()) != selected
        {
            return Err(validation(
                "a process case cannot be used as a callable function contract",
            ));
        }
    }
    for row in package.tables["verification_obligations"].values() {
        if row["kind"] != "call_compatibility" {
            continue;
        }
        let callee = &package.tables["functions"][row["callee_impl_hash"].as_str().unwrap()];
        if [
            row["caller_required_contract_hash"].as_str(),
            callee["provided_contract_hash"].as_str(),
        ]
        .into_iter()
        .flatten()
        .any(|hash| by_contract.contains_key(hash))
        {
            return Err(validation(
                "a callable function cannot provide or require a process case",
            ));
        }
    }

    if selected_contracts.is_empty() {
        return Ok(Vec::new());
    }
    let implementation = selected.expect("contract belongs to selected entry point");
    let entry = &package.tables["functions"][implementation];
    let signature = package.function_signature(entry).map_err(validation)?.typed;
    let parameters = signature["parameters"]
        .as_array()
        .expect("typed signature parameters");
    if signature["result"] != "ExitStatus"
        || !matches!(parameters.as_slice(), [] | [_])
        || parameters
            .first()
            .is_some_and(|parameter| parameter["type"] != "LaunchArgs")
    {
        return Err(validation(
            "process cases require an ordinary ExitStatus entry signature",
        ));
    }

    let mut output = Vec::new();
    let mut ids = BTreeSet::new();
    for hash in selected_contracts {
        let owner = &entry["provided_contract_hash"];
        let role = if owner == hash {
            "provided"
        } else {
            "public_or_required"
        };
        for row in &by_contract[hash] {
            let case = &row["predicate"];
            let id = case["id"].as_str().unwrap();
            if !ids.insert(id) {
                return Err(validation(format!(
                    "duplicate process case ID {id} on main"
                )));
            }
            output.push(json!({
                "implementation_hash": implementation, "contract_hash": hash, "contract_role": role,
                "rule_hash": row["rule_hash"], "case": case,
            }));
        }
    }
    Ok(output)
}

pub(super) fn execute(
    server: &Server,
    program: &Program,
    package: &Package,
    cases: &[Value],
) -> Result<Value> {
    let area = tempfile::tempdir()?;
    let artifact = area.path().join("program");
    let output = server.native_output(program, &mut package.clone(), native::LINUX_X86_64)?;
    if !output.executable {
        return Err(validation("process cases require an executable"));
    }
    native::compile(&output, &artifact, false, false, &BTreeMap::new())?;
    let external = match &server.backend {
        Backend::Native { worker: None } => {
            return Ok(Value::Array(
                cases
                    .iter()
                    .map(|case| {
                        run_timing::measure("process", "observe executable outcome", || {
                            check(&artifact, case)
                        })
                    })
                    .collect::<Result<Vec<_>>>()?,
            ));
        }
        Backend::Native { worker: Some(path) } | Backend::External(path) => path,
    };
    let mut child = Command::new(&server.python)
        .arg(external.with_file_name("process_contract.py"))
        .arg(artifact)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let write = child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(cases)?);
    let result = child.wait_with_output()?;
    write?;
    if !result.status.success() {
        return Err(super::ServerError::new(
            "ToolError",
            String::from_utf8_lossy(&result.stderr).trim(),
        ));
    }
    Ok(serde_json::from_slice(&result.stdout)?)
}

fn decode_bytes(hex: &str) -> Result<Vec<u8>> {
    if !hex.is_ascii() || hex.len() % 2 != 0 {
        return Err(validation("invalid process case bytes"));
    }
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).map_err(validation))
        .collect()
}

fn encode_file(mut file: File) -> Result<String> {
    file.rewind()?;
    let mut raw = Vec::new();
    file.take(1024 * 1024).read_to_end(&mut raw)?;
    let mut encoded = String::with_capacity(raw.len() * 2);
    for byte in raw {
        write!(encoded, "{byte:02x}").expect("string write");
    }
    Ok(encoded)
}

fn observe(artifact: &Path, case: &Case) -> Result<Value> {
    use rustix::process::{kill_process_group, setrlimit, setsid, Pid, Resource, Rlimit, Signal};
    const OUTPUT_LIMIT: u64 = 1024 * 1024;
    let directory = tempfile::Builder::new()
        .prefix("llmlang-process-case-")
        .tempdir()?;
    let capture = tempfile::tempfile()?;
    let errors = tempfile::tempfile()?;
    let mut stdin = tempfile::tempfile()?;
    stdin.write_all(&decode_bytes(&case.stdin)?)?;
    stdin.rewind()?;
    let stdout = match case.stdout_sink {
        Sink::Capture => capture.try_clone()?,
        Sink::Full => File::options().write(true).open("/dev/full")?,
        Sink::BrokenPipe => {
            let (read, write) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC)
                .map_err(std::io::Error::from)?;
            drop(read);
            File::from(write)
        }
    };
    let arguments = case
        .args
        .iter()
        .map(|argument| Ok(OsString::from_vec(decode_bytes(argument)?)))
        .collect::<Result<Vec<_>>>()?;
    let mut command = Command::new(artifact);
    command
        .args(arguments)
        .env_clear()
        .current_dir(directory.path())
        .stdin(stdin)
        .stdout(stdout)
        .stderr(errors.try_clone()?);
    // The pre-exec closure only makes async-signal-safe system calls.
    unsafe {
        command.pre_exec(|| {
            setsid()?;
            setrlimit(
                Resource::Fsize,
                Rlimit {
                    current: Some(OUTPUT_LIMIT),
                    maximum: Some(OUTPUT_LIMIT),
                },
            )?;
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(Some(status)),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => break Ok(None),
            Err(error) => break Err(error),
        }
    };
    if let Some(pid) = i32::try_from(child.id()).ok().and_then(Pid::from_raw) {
        let _ = kill_process_group(pid, Signal::Kill);
    }
    let _ = child.wait();
    let Some(status) = status? else {
        return Ok(json!({"status":"TIMEOUT"}));
    };
    let code = status
        .code()
        .or_else(|| status.signal().map(|signal| -signal))
        .ok_or_else(|| validation("process case returned no exit code"))?;
    let output = if matches!(case.stdout_sink, Sink::Capture) {
        Some(encode_file(capture)?)
    } else {
        None
    };
    Ok(json!({"exit":code, "stdout":output, "stderr":encode_file(errors)?}))
}

fn check(artifact: &Path, obligation: &Value) -> Result<Value> {
    let case: Case = serde_json::from_value(obligation["case"].clone()).map_err(validation)?;
    let observation = observe(artifact, &case)?;
    let status = if observation["status"] == "TIMEOUT" {
        "TIMEOUT"
    } else {
        let code = observation["exit"].as_i64().expect("observed process exit");
        let exit_ok = match case.exit {
            Exit::Code(expected) => code == i64::from(expected),
            Exit::Nonzero(_) => {
                code > 0
                    || (matches!(case.stdout_sink, Sink::BrokenPipe)
                        && code == -(rustix::process::Signal::Pipe as i64))
            }
        };
        let streams_ok = [("stdout", case.stdout), ("stderr", case.stderr)]
            .into_iter()
            .all(|(stream, expected)| {
                expected
                    .as_ref()
                    .is_none_or(|expected| observation[stream] == *expected)
            });
        if exit_ok && streams_ok {
            "PASSED"
        } else {
            "FAILED"
        }
    };
    let mut result = obligation.clone();
    result["status"] = json!(status);
    result["observed"] = observation;
    Ok(result)
}
