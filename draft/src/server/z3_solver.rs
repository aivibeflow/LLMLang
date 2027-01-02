//! Supervise one Z3 SMT-LIB session. The executable is the same trusted Z3 used by Boogie.

use super::{run_timing, Result, ServerError};
use sha2::{Digest, Sha256};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const RESPONSE_END: &str = "llmlang-response-end";
const MAX_RESPONSE: usize = 16 * 1024 * 1024;
const MAX_CHECK: Duration = Duration::from_secs(5);
pub(super) const FLOATING_CHECK: Duration = Duration::from_secs(60);

fn remaining_check_time(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now()).min(MAX_CHECK)
}

fn tool_error(message: impl Into<String>) -> ServerError {
    ServerError::new("ToolError", message)
}

// The server can have several solvers alive. Sample the one session that
// receives this query, never server CPU or cumulative usage of all children.
#[cfg(target_os = "linux")]
fn process_cpu_ns(pid: u32) -> Option<u64> {
    let pid = libc::pid_t::try_from(pid).ok()?;
    let mut clock = 0;
    let mut time = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: Both output pointers are writable and the kernel initializes
    // them on success. A disappearing child simply leaves the sample absent.
    let time = unsafe {
        if libc::clock_getcpuclockid(pid, &mut clock) != 0
            || libc::clock_gettime(clock, time.as_mut_ptr()) != 0
        {
            return None;
        }
        time.assume_init()
    };
    u64::try_from(time.tv_sec).ok()?.checked_mul(1_000_000_000)?
        .checked_add(u64::try_from(time.tv_nsec).ok()?)
}

#[cfg(target_os = "macos")]
fn process_cpu_ns(pid: u32) -> Option<u64> {
    let pid = libc::pid_t::try_from(pid).ok()?;
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v0>::uninit();
    let mut scale = std::mem::MaybeUninit::<libc::mach_timebase_info>::uninit();
    // SAFETY: RUSAGE_INFO_V0 selects exactly the provided output layout.
    // Read each buffer only after both system calls have succeeded.
    let (usage, scale) = unsafe {
        if libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V0, usage.as_mut_ptr().cast()) != 0
            || libc::mach_timebase_info(scale.as_mut_ptr()) != 0
        {
            return None;
        }
        (usage.assume_init(), scale.assume_init())
    };
    let ticks = usage.ri_user_time.checked_add(usage.ri_system_time)?;
    u64::try_from((u128::from(ticks) * u128::from(scale.numer)).checked_div(u128::from(scale.denom))?).ok()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn process_cpu_ns(_: u32) -> Option<u64> {
    None
}

pub(super) struct Solver {
    child: Child,
    last_cpu_ns: Option<u64>,
    commands: Sender<String>,
    output: Receiver<std::io::Result<String>>,
    stopped: bool,
    pub version: String,
    pub fingerprint: Option<Value>,
    files: BTreeMap<PathBuf, FileIdentity>,
}

pub(super) enum Outcome {
    Sat(Vec<Value>),
    Unsat(Vec<String>),
    Unknown(String),
}

impl Solver {
    pub fn spawn() -> Result<Self> {
        Self::spawn_before(Instant::now() + MAX_CHECK)
    }

    pub fn spawn_before(deadline: Instant) -> Result<Self> {
        let deadline = deadline.min(Instant::now() + MAX_CHECK);
        if deadline <= Instant::now() {
            return Err(tool_error("Z3 startup deadline exceeded"));
        }
        let program = env::var_os("Z3").unwrap_or_else(|| "z3".into());
        let mut child = Command::new(&program)
            .args(["-in", "-smt2"])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| tool_error(format!("Z3 is required: {error}")))?;
        let mut input = child.stdin.take().expect("piped solver input");
        let output = child.stdout.take().expect("piped solver output");
        let (commands, queue) = mpsc::channel::<String>();
        let (responses, output_lines) = mpsc::channel();
        std::thread::spawn(move || {
            for command in queue {
                if input.write_all(command.as_bytes()).is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let failed = line.is_err();
                if responses.send(line).is_err() || failed {
                    break;
                }
            }
        });
        let mut solver = Self {
            child,
            last_cpu_ns: None,
            commands,
            output: output_lines,
            stopped: false,
            version: String::new(),
            fingerprint: None,
            files: BTreeMap::new(),
        };
        let version = solver
            .command("(get-info :version)", deadline)?
            .ok_or_else(|| tool_error("Z3 did not report its version"))?;
        let root = sexp(&version)?;
        let parts = root.list()?;
        if parts.len() != 2 || parts[0].atom()? != ":version" {
            return Err(tool_error("Z3 returned an invalid version response"));
        }
        solver.version = parts[1].atom()?.to_owned();
        if let Ok((fingerprint, files)) = fingerprint(&program, solver.child.id(), &solver.version) {
            solver.fingerprint = Some(fingerprint);
            solver.files = files;
        }
        Ok(solver)
    }

    /// CPU used by this session's last query, including any model or core.
    /// No sample is available if the child was reaped before the reply.
    pub fn last_cpu_ns(&self) -> Option<u64> {
        self.last_cpu_ns
    }

    pub fn stopped(&self) -> bool {
        self.stopped
    }

    pub fn toolchain_changed(&self) -> bool {
        if self.fingerprint.is_none() {
            return false;
        }
        let program = env::var_os("Z3").unwrap_or_else(|| "z3".into());
        let expected = self.fingerprint.as_ref().and_then(|value| value["executable"].as_str());
        configured_path(&program).ok().as_deref().and_then(Path::to_str) != expected
            || self.files.iter().any(|(path, identity)| {
                FileIdentity::read(path).ok().as_ref() != Some(identity)
            })
    }

    fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        if let Some(pid) = i32::try_from(self.child.id())
            .ok()
            .and_then(rustix::process::Pid::from_raw)
        {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::Kill);
        }
        let _ = self.child.wait();
    }

    fn command(&mut self, command: &str, deadline: Instant) -> Result<Option<String>> {
        if self.stopped || Instant::now() >= deadline {
            return Ok(None);
        }
        self.commands
            .send(format!("{command}\n(echo \"{RESPONSE_END}\")\n"))
            .map_err(|_| tool_error("Z3 stopped reading commands"))?;
        let mut response = String::new();
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.output.recv_timeout(remaining) {
                Ok(Ok(line)) => {
                    let line = line.trim();
                    if line == RESPONSE_END {
                        return Ok(Some(response));
                    }
                    if line.starts_with("(error") || line == "unsupported" {
                        return Err(tool_error(format!(
                            "Z3 rejected the SMT-LIB request: {line}"
                        )));
                    }
                    if response.len().saturating_add(line.len()) >= MAX_RESPONSE {
                        return Err(tool_error("Z3 response exceeded the size limit"));
                    }
                    response.push_str(line);
                    response.push('\n');
                }
                Ok(Err(error)) => return Err(tool_error(format!("Z3 output: {error}"))),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(tool_error("Z3 exited before completing its response"))
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.stop();
                    return Ok(None);
                }
            }
        }
    }

    pub fn check(
        &mut self,
        assertions: &str,
        values: &[&str],
        core: bool,
        deadline: Instant,
    ) -> Result<Outcome> {
        self.check_using(assertions, values, core, remaining_check_time(deadline), "(check-sat)", false)
    }

    /// For sequence writes with conditional indices, simplify arithmetic
    /// over branches before the array solver sees the stores. The assertions,
    /// proof keys and deadline are unchanged. Tactics are local to this check.
    pub(super) fn check_sequence(&mut self, assertions: &str, deadline: Instant) -> Result<Outcome> {
        let check = if assertions.contains("(Array Int Int)")
            && assertions.contains("(store ") && assertions.contains("(ite ")
        {
            "(check-sat-using (then (using-params simplify :push_ite_arith true) smt))"
        } else {
            "(check-sat)"
        };
        self.check_using(assertions, &[], false, remaining_check_time(deadline), check, false)
    }

    /// Record specifications evaluate over mathematical integers. An
    /// out-of-range counterexample is still a valid diagnostic.
    pub(super) fn check_record_result(
        &mut self, assertions: &str, values: &[&str], deadline: Instant,
    ) -> Result<Outcome> {
        self.check_using(assertions, values, false, remaining_check_time(deadline), "(check-sat)", true)
    }

    /// Every floating query, including each partition of a rule, gets a fresh
    /// budget. Model retrieval stays within the same query's deadline.
    pub fn check_floating(&mut self, assertions: &str, values: &[&str]) -> Result<Outcome> {
        self.check_using(assertions, values, false, FLOATING_CHECK, "(check-sat)", false)
    }

    pub fn check_bitvectors(
        &mut self,
        assertions: &str,
        values: &[&str],
        uses_summary: bool,
    ) -> Result<Outcome> {
        let check = if uses_summary {
            // Eliminate equalities for fresh summary outputs before lowering
            // floating operations, while they are still in their source roles.
            concat!(
                "(check-sat-using (or-else ",
                " (try-for (then simplify propagate-values solve-eqs",
                " (using-params simplify :bv_extract_prop true) fpa2bv",
                " (using-params simplify :bv_extract_prop true) bit-blast aig sat) 3500)",
                " smt))",
            )
        } else {
            concat!(
                "(check-sat-using (or-else ",
                " (try-for (then (using-params simplify :bv_extract_prop true) fpa2bv",
                " (using-params simplify :bv_extract_prop true) bit-blast aig sat) 5000)",
                " (then simplify fpa2bv simplify bit-blast aig sat)))",
            )
        };
        self.check_using(assertions, values, false, FLOATING_CHECK, check, false)
    }

    fn check_using(
        &mut self,
        assertions: &str,
        values: &[&str],
        core: bool,
        remaining: Duration,
        check: &str,
        mathematical: bool,
    ) -> Result<Outcome> {
        self.last_cpu_ns = None;
        if remaining.as_millis() == 0 || self.stopped {
            return Ok(Outcome::Unknown("verification time limit".into()));
        }
        let check_deadline = Instant::now() + remaining;
        let script = format!(
            "(reset)\n(set-option :produce-models true)\n(set-option :produce-unsat-cores {core})\n(set-option :timeout {})\n{assertions}\n{check}",
            remaining.as_millis()
        );
        super::cache_stats::direct_z3_check();
        let start = process_cpu_ns(self.child.id());
        let result = self.solve_wire(&script, check_deadline, values, core, mathematical);
        // stop() reaps the process, so its PID may already be reused.
        if !self.stopped {
            self.last_cpu_ns = start.and_then(|before| process_cpu_ns(self.child.id())?.checked_sub(before));
        }
        super::ci_trace::backend(|b| match &result {
            Ok(Outcome::Sat(_)) => b.z3_sat += 1,
            Ok(Outcome::Unsat(_)) => b.z3_unsat += 1,
            Ok(Outcome::Unknown(_)) => b.z3_unknown += 1,
            Err(_) => b.z3_error += 1,
        });
        // Wait for any requested model or core before measuring. Include
        // the actual timeout and follow-up request in the backend identity.
        super::ci_trace::record(|| {
            use super::ci_trace::{digest, Event};
            let outcome = match &result {
                Ok(Outcome::Sat(_)) => "sat",
                Ok(Outcome::Unsat(_)) => "unsat",
                Ok(Outcome::Unknown(_)) => "unknown",
                Err(_) => "error",
            };
            Some(Event::new("z3", (digest(&assertions)?, digest(&(&script, values))?),
                digest(self.fingerprint.as_ref()?)?, "started", outcome))
        });
        result
    }

    fn solve_wire(&mut self, script: &str, check_deadline: Instant, values: &[&str], core: bool, mathematical: bool) -> Result<Outcome> {
        let response =
            run_timing::measure("solver", "Z3", || self.command(script, check_deadline))?;
        let Some(response) = response else {
            return Ok(Outcome::Unknown("verification time limit".into()));
        };
        match response.trim() {
            "sat" if values.is_empty() => Ok(Outcome::Sat(Vec::new())),
            "sat" => {
                let expression = format!("(get-value ({}))", values.join(" "));
                let Some(model) = self.command(&expression, check_deadline)? else {
                    return Ok(Outcome::Unknown("verification time limit".into()));
                };
                let parsed = sexp(&model)?;
                let pairs = parsed.list()?;
                if pairs.len() != values.len() {
                    return Err(tool_error("Z3 model lacked requested values"));
                }
                let values = pairs
                    .iter()
                    .map(|pair| {
                        let pair = pair.list()?;
                        if pair.len() != 2 {
                            return Err(tool_error("Z3 model returned an invalid pair"));
                        }
                        pair[1].scalar(mathematical)
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(Outcome::Sat(values))
            }
            "unsat" if !core => Ok(Outcome::Unsat(Vec::new())),
            "unsat" => {
                let Some(core) = self.command("(get-unsat-core)", check_deadline)? else {
                    return Ok(Outcome::Unknown("verification time limit".into()));
                };
                Ok(Outcome::Unsat(
                    sexp(&core)?
                        .list()?
                        .iter()
                        .map(|value| Ok(value.atom()?.to_owned()))
                        .collect::<Result<Vec<_>>>()?,
                ))
            }
            "unknown" => {
                let reason = self.command("(get-info :reason-unknown)", check_deadline)?;
                let reason = match reason {
                    Some(response) => {
                        let node = sexp(&response)?;
                        let info = node.list()?;
                        if info.len() != 2 || info[0].atom()? != ":reason-unknown" {
                            return Err(tool_error("Z3 returned an invalid unknown reason"));
                        }
                        info[1].atom()?.to_owned()
                    }
                    None => "verification time limit".into(),
                };
                Ok(Outcome::Unknown(reason))
            }
            _ => Err(tool_error(format!(
                "unexpected Z3 verdict: {}",
                response.trim()
            ))),
        }
    }
}

impl Drop for Solver {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) fn configured_path(program: &OsStr) -> std::io::Result<PathBuf> {
    let path = Path::new(program);
    if path.components().count() > 1 {
        return fs::canonicalize(path);
    }
    for directory in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let candidate = directory.join(path);
        if candidate
            .metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.mode() & 0o111 != 0)
        {
            return fs::canonicalize(candidate);
        }
    }
    Err(std::io::ErrorKind::NotFound.into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FileIdentity {
    device: u64,
    inode: u64,
    length: u64,
    modified: std::time::SystemTime,
    changed: (i64, i64),
}

impl FileIdentity {
    fn read(path: &Path) -> std::io::Result<Self> {
        Self::from_metadata(&path.metadata()?)
    }

    fn from_metadata(metadata: &fs::Metadata) -> std::io::Result<Self> {
        if !metadata.is_file() {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            device: metadata.dev(), inode: metadata.ino(), length: metadata.len(),
            modified: metadata.modified()?, changed: (metadata.ctime(), metadata.ctime_nsec()),
        })
    }
}

// Memoize bytes only while the same regular Unix file identity is current.
// Executable resolution, runtime/dependency discovery and version probes still run.
const MAX_FILE_DIGESTS: usize = 4096;

#[derive(Default)]
struct FileDigestCache(Mutex<BTreeMap<PathBuf, (FileIdentity, String)>>);

impl FileDigestCache {
    fn digest(&self, path: &Path, expected: &FileIdentity) -> Result<String> {
        self.digest_with(path, expected, sha256_file)
    }

    fn digest_with(
        &self, path: &Path, expected: &FileIdentity,
        hash: impl FnOnce(&mut fs::File) -> Result<String>,
    ) -> Result<String> {
        let changed = || tool_error("solver input changed during fingerprinting");
        let mut entries = self.0.lock().map_err(|_| tool_error("solver digest cache unavailable"))?;
        if &FileIdentity::read(path)? != expected {
            return Err(changed());
        }
        if let Some((_, digest)) = entries.get(path).filter(|(identity, _)| identity == expected) {
            return Ok(digest.clone());
        }
        let digest = hash_tracked_file(path, expected, hash)?;
        remember_digest(&mut entries, path.to_owned(), expected.clone(), digest.clone());
        Ok(digest)
    }

    fn digest_batch(
        &self, paths: BTreeSet<PathBuf>,
        hash: impl Fn(&mut fs::File) -> Result<String> + Sync,
    ) -> Result<Vec<(PathBuf, String, FileIdentity)>> {
        // Keep the shared lock for the batch so concurrent callers cannot
        // start additional hash workers or fill the same cache misses.
        let mut entries = self.0.lock().map_err(|_| tool_error("solver digest cache unavailable"))?;
        let mut inputs = paths.into_iter().map(|path| {
            let identity = FileIdentity::read(&path)?;
            let hit = entries.get(&path)
                .filter(|(cached, _)| cached == &identity)
                .map(|(_, digest)| digest.clone());
            Ok((path, identity, hit))
        }).collect::<Result<Vec<_>>>()?;
        let mut missing: Vec<_> = inputs.iter().enumerate()
            .filter_map(|(index, (_, _, hit))| hit.is_none().then_some(index))
            .collect();
        let read = |files: &[usize]| {
            files.iter().map(|&index| {
                let (path, identity, _) = &inputs[index];
                Ok((index, hash_tracked_file(path, identity, &hash)?))
            }).collect::<Result<Vec<_>>>()
        };
        let size = |index: usize| inputs[index].1.length;
        let bytes = missing.iter().fold(0u64, |sum, &index| sum.saturating_add(size(index)));
        // Small and warm batches stay on the calling thread. A cold
        // toolchain can use one helper, with streaming reads on both threads.
        let fresh = if bytes >= 16 * 1024 * 1024 && missing.len() > 1
            && std::thread::available_parallelism().is_ok_and(|cores| cores.get() > 1)
        {
            missing.sort_unstable_by_key(|&index| std::cmp::Reverse(size(index)));
            let mut parts = [Vec::new(), Vec::new()];
            let mut loads = [0u64, 0u64];
            for index in missing {
                let lane = usize::from(loads[0] > loads[1]);
                loads[lane] = loads[lane].saturating_add(size(index));
                parts[lane].push(index);
            }
            std::thread::scope(|scope| {
                let worker = std::thread::Builder::new().spawn_scoped(scope, || read(&parts[1]))?;
                let primary = read(&parts[0]);
                let secondary = worker.join().map_err(|_| tool_error("solver digest worker failed"))?;
                let mut fresh = primary?;
                fresh.extend(secondary?);
                Ok::<_, ServerError>(fresh)
            })?
        } else {
            read(&missing)?
        };
        // Validate even cache hits again once the other inputs have been read.
        // Publish the batch's new digests only after that check succeeds.
        for (path, identity, _) in &inputs {
            if &FileIdentity::read(path)? != identity {
                return Err(tool_error("solver input changed during fingerprinting"));
            }
        }
        for (index, digest) in fresh {
            let (path, identity, result) = &mut inputs[index];
            remember_digest(&mut entries, path.clone(), identity.clone(), digest.clone());
            *result = Some(digest);
        }
        Ok(inputs.into_iter()
            .map(|(path, identity, digest)| (path, digest.expect("all inputs have a digest"), identity))
            .collect())
    }
}

fn sha256_file(file: &mut fs::File) -> Result<String> {
    let mut sha = Sha256::new();
    std::io::copy(file, &mut sha)?;
    Ok(format!("{:x}", sha.finalize()))
}

fn hash_tracked_file(
    path: &Path, expected: &FileIdentity,
    hash: impl FnOnce(&mut fs::File) -> Result<String>,
) -> Result<String> {
    let changed = || tool_error("solver input changed during fingerprinting");
    let mut file = fs::File::open(path)?;
    if &FileIdentity::from_metadata(&file.metadata()?)? != expected {
        return Err(changed());
    }
    let digest = hash(&mut file)?;
    if &FileIdentity::from_metadata(&file.metadata()?)? != expected
        || &FileIdentity::read(path)? != expected
    {
        return Err(changed());
    }
    Ok(digest)
}

fn remember_digest(
    entries: &mut BTreeMap<PathBuf, (FileIdentity, String)>,
    path: PathBuf, identity: FileIdentity, digest: String,
) {
    if entries.len() >= MAX_FILE_DIGESTS {
        entries.clear();
    }
    entries.insert(path, (identity, digest));
}

static TOOL_FILE_DIGESTS: LazyLock<FileDigestCache> = LazyLock::new(FileDigestCache::default);

pub(super) fn tracked_file_digest(path: &Path) -> Result<String> {
    TOOL_FILE_DIGESTS.digest(path, &FileIdentity::read(path)?)
}

pub(super) fn tracked_file_digests(paths: BTreeSet<PathBuf>) -> Result<Vec<(PathBuf, String, FileIdentity)>> {
    TOOL_FILE_DIGESTS.digest_batch(paths, sha256_file)
}

fn fingerprint(
    program: &OsStr, pid: u32, version: &str,
) -> Result<(Value, BTreeMap<PathBuf, FileIdentity>)> {
    let proc = PathBuf::from(format!("/proc/{pid}"));
    let image = fs::read_link(proc.join("exe"))?;
    let executable = configured_path(program)?;
    let maps = fs::read_to_string(proc.join("maps"))?;
    let mut files = BTreeMap::<String, String>::new();
    let mut identities = BTreeMap::new();
    for row in maps.lines() {
        let mut parts = row.split_ascii_whitespace();
        let _ = parts.nth(3);
        let inode = parts
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| tool_error("cannot identify mapped Z3 dependencies"))?;
        if inode == 0 {
            continue;
        }
        let path = parts.collect::<Vec<_>>().join(" ");
        if path.is_empty() || path.ends_with(" (deleted)") {
            return Err(tool_error("a Z3 dependency was replaced while loading"));
        }
        if files.contains_key(&path) {
            continue;
        }
        let file = PathBuf::from(&path);
        let initial = FileIdentity::read(&file)?;
        if initial.inode != inode {
            return Err(tool_error("a Z3 dependency changed identity"));
        }
        let digest = TOOL_FILE_DIGESTS.digest(&file, &initial)?;
        files.insert(path, digest);
        identities.insert(file, initial);
    }
    if !files.contains_key(&image.to_string_lossy().to_string()) {
        return Err(tool_error("could not fingerprint the running Z3 image"));
    }
    let executable_digest = match files.get(executable.to_string_lossy().as_ref()) {
        Some(digest) => digest.clone(),
        None => {
            let initial = FileIdentity::read(&executable)?;
            let digest = TOOL_FILE_DIGESTS.digest(&executable, &initial)?;
            identities.insert(executable.clone(), initial);
            digest
        }
    };
    Ok((json!({
        "version": version,
        "executable": executable,
        "executable_digest": executable_digest,
        "mapped_files": files,
    }), identities))
}

enum Sexp {
    Atom(String),
    List(Vec<Sexp>),
}

impl Sexp {
    fn list(&self) -> Result<&[Self]> {
        match self {
            Self::List(values) => Ok(values),
            _ => Err(tool_error("expected a list in the Z3 output")),
        }
    }

    fn atom(&self) -> Result<&str> {
        match self {
            Self::Atom(value) => Ok(value),
            _ => Err(tool_error("expected an atom in the Z3 output")),
        }
    }

    fn scalar(&self, mathematical: bool) -> Result<Value> {
        if mathematical {
            let (digits, negative) = match self {
                Self::Atom(digits) => (digits.as_str(), false),
                Self::List(parts) if parts.len() == 2 && parts[0].atom()? == "-" =>
                    (parts[1].atom()?, true),
                _ => return Err(tool_error("expected integer record model value")),
            };
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(tool_error("non-integer record model value"));
            }
            // Keep the existing JSON number for machine integers. Preserve
            // larger mathematical values as decimal strings without rounding.
            if negative {
                let signed = format!("-{digits}");
                return Ok(signed.parse::<i64>().map(Value::from).unwrap_or(Value::String(signed)));
            }
            return Ok(digits.parse::<u64>().map(Value::from).unwrap_or_else(|_| json!(digits)));
        }
        match self {
            Self::Atom(value) if value == "true" || value == "false" => Ok(json!(value == "true")),
            Self::Atom(value)
                if value.strip_prefix("#x").is_some_and(|bits| {
                    !bits.is_empty() && bits.bytes().all(|bit| bit.is_ascii_hexdigit())
                }) || value.strip_prefix("#b").is_some_and(|bits| {
                    !bits.is_empty() && bits.bytes().all(|bit| matches!(bit, b'0' | b'1'))
                }) =>
            {
                Ok(json!(value))
            }
            Self::Atom(value) => {
                let number = value
                    .parse::<u64>()
                    .map_err(|_| tool_error("non-integer Z3 model value"))?;
                Ok(json!(number))
            }
            Self::List(parts) if parts.len() == 2 && parts[0].atom()? == "-" => {
                let value = parts[1]
                    .atom()?
                    .parse::<i128>()
                    .map_err(|_| tool_error("non-integer Z3 model value"))?;
                let signed = i64::try_from(-value)
                    .map_err(|_| tool_error("Z3 model value outside the integer range"))?;
                Ok(json!(signed))
            }
            _ => Err(tool_error("expected a scalar Z3 model value")),
        }
    }
}

fn sexp(input: &str) -> Result<Sexp> {
    let mut stack = vec![Vec::new()];
    let mut chars = input.chars().peekable();
    while let Some(character) = chars.next() {
        let token = match character {
            '(' => {
                stack.push(Vec::new());
                continue;
            }
            ')' if stack.len() > 1 => Sexp::List(stack.pop().unwrap()),
            ')' => return Err(tool_error("unexpected delimiter in Z3 response")),
            character if character.is_whitespace() => continue,
            '"' => {
                let mut value = String::new();
                loop {
                    match chars.next() {
                        Some('"') if chars.peek() == Some(&'"') => {
                            chars.next();
                            value.push('"');
                        }
                        Some('"') => break,
                        Some(character) => value.push(character),
                        None => return Err(tool_error("unterminated string in Z3 response")),
                    }
                }
                Sexp::Atom(value)
            }
            first => {
                let mut value = String::from(first);
                while let Some(character) =
                    chars.next_if(|item| !item.is_whitespace() && *item != '(' && *item != ')')
                {
                    value.push(character);
                }
                Sexp::Atom(value)
            }
        };
        stack.last_mut().unwrap().push(token);
    }
    let mut root = stack.pop().unwrap();
    if !stack.is_empty() || root.len() != 1 {
        return Err(tool_error("malformed Z3 response"));
    }
    Ok(root.pop().unwrap())
}

#[cfg(test)]
mod fingerprint_tests {
    use super::*;

    #[test]
    fn record_model_keeps_unbounded_counterexamples_exact() {
        for (source, expected) in [
            ("18446744073709551616", json!("18446744073709551616")),
            ("(- 9223372036854775809)", json!("-9223372036854775809")),
            ("(- 9223372036854775808)", json!(i64::MIN)),
            ("18446744073709551615", json!(u64::MAX)),
        ] {
            let value = sexp(source).unwrap();
            assert_eq!(value.scalar(true).unwrap(), expected);
            assert_eq!(value.scalar(false).is_err(), expected.is_string());
        }
        for source in ["NaN","(- -1)","1.2","(+ 3 4)"] {
            assert!(sexp(source).unwrap().scalar(true).is_err());
        }
    }

    #[test]
    fn solver_file_digest_reuses_unchanged_files_and_rehashes_replacements() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("solver.dll");
        let replacement = temp.path().join("replacement");
        fs::write(&path, b"old").unwrap();
        let cache = FileDigestCache::default();
        let old = FileIdentity::read(&path).unwrap();
        let digest = cache.digest(&path, &old).unwrap();
        assert_eq!(digest, super::super::verification_runs::file_digest(&path).unwrap());
        assert_eq!(cache.digest_with(&path, &old, |_| panic!("hashed again")).unwrap(), digest);
        fs::write(&replacement, b"new").unwrap();
        fs::rename(&replacement, &path).unwrap();
        assert!(cache.digest(&path, &old).is_err());
        let new = FileIdentity::read(&path).unwrap();
        assert_ne!(cache.digest(&path, &new).unwrap(), digest);
        fs::remove_file(&path).unwrap();
        assert!(cache.digest(&path, &new).is_err());
    }

    #[test]
    fn solver_digest_batch_reuses_files_and_rejects_a_replaced_cache_hit() {
        let temp = tempfile::tempdir().unwrap();
        let warm = temp.path().join("warm.dll");
        let cold = temp.path().join("cold.dll");
        let replacement = temp.path().join("replacement");
        fs::write(&warm, b"old").unwrap();
        fs::write(&cold, b"cold").unwrap();
        fs::write(&replacement, b"new").unwrap();

        let cache = FileDigestCache::default();
        let old = cache.digest(&warm, &FileIdentity::read(&warm).unwrap()).unwrap();
        let paths = BTreeSet::from([cold.clone(), warm.clone()]);
        assert!(cache.digest_batch(paths.clone(), |file| {
            fs::rename(&replacement, &warm)?;
            sha256_file(file)
        }).is_err());
        assert!(!cache.0.lock().unwrap().contains_key(&cold));

        let current = cache.digest_batch(paths.clone(), sha256_file).unwrap();
        assert!(current.iter().any(|(path, digest, _)| path == &warm && digest != &old));
        assert_eq!(cache.digest_batch(paths, |_| panic!("hashed an unchanged file")).unwrap(), current);
    }

    #[test]
    fn solver_file_digest_rejects_changes_during_hashing() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("solver.dll");
        fs::write(&path, b"old").unwrap();
        let cache = FileDigestCache::default();
        let old = FileIdentity::read(&path).unwrap();
        assert!(cache.digest_with(&path, &old, |_| {
            fs::write(&path, b"changed length")?;
            Ok("not a trusted digest".into())
        }).is_err());
        assert!(cache.0.lock().unwrap().is_empty());
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
#[test]
fn cpu_sample_belongs_only_to_the_last_dispatched_query() -> Result<()> {
    let mut solver = Solver::spawn()?;
    assert_eq!(solver.last_cpu_ns(), None);
    let deadline = Instant::now() + MAX_CHECK;
    assert!(matches!(solver.check_sequence("(assert false)", deadline)?, Outcome::Unsat(_)));
    assert!(solver.last_cpu_ns().is_some());
    assert!(matches!(solver.check("", &[], false, Instant::now())?, Outcome::Unknown(_)));
    assert_eq!(solver.last_cpu_ns(), None);
    Ok(())
}
