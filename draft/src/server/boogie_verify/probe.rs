//! A single synchronous verify_revision can check many independently
//! selected roots. Share only the successful managed /version observation.
//! Never carry the observation into the next verify or commit.
use super::{run_timing, toolchain_files, tracked_file_digests};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::marker::PhantomData;
use crate::z3_solver::FileIdentity;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Eq, PartialEq)]
struct Inputs {
    boogie: PathBuf,
    z3: PathBuf,
    directory: PathBuf,
    environment: BTreeMap<OsString, OsString>,
    files: Vec<(PathBuf, String, FileIdentity)>,
}

// Recognize only the Linux x64 Boogie 3.5.5 .NET tool apphost and its
// embedded driver path. This restricts optimization eligibility, never
// admission. Arbitrary wrappers can consult untracked files or clocks.
const HOST: &str = "f12bb65978acce5285020d3bfa1d187a3818a84cdfc76b104d658cbb866ceea9";
const DRIVER: &str = "ebae9bfbac9628329d4a17bb361232b8f12d7da509795fdbec8afcfa0066ab9e";
const RELATIVE: &str = ".store/boogie/3.5.5/boogie/3.5.5/tools/net8.0/any/BoogieDriver.dll";

fn inputs(boogie: &Path, z3: &Path) -> Option<Inputs> {
    let environment: BTreeMap<_, _> = std::env::vars_os().collect();
    if !cfg!(all(target_os = "linux", target_arch = "x86_64"))
        || !std::env::var_os("DOTNET_ROOT").is_some_and(|p| Path::new(&p).is_absolute())
        || environment.keys().any(|name| {
            let key = name.to_string_lossy();
            ["LD_", "CORECLR_", "COMPlus_", "DOTNET_"].iter().any(|p| key.starts_with(p))
                && !matches!(&*key, "DOTNET_ROOT" | "DOTNET_CLI_HOME" | "DOTNET_CLI_TELEMETRY_OPTOUT")
        })
    {
        return None;
    }
    let driver = boogie.parent()?.join(RELATIVE);
    let paths = toolchain_files(boogie, z3).ok()?;
    // Compare both content and object identity. A replacement, chmod,
    // or same-byte rewrite must not inherit an earlier successful probe.
    // Keep the identities checked before and after the batch alongside
    // their digests. A later stat could pair a new inode with old bytes.
    let files = tracked_file_digests(paths).ok()?;
    let matches = |file: &Path, expected: &str| {
        files.iter().any(|(path, digest, ..)| path == file && digest == expected)
    };
    if !matches(boogie, HOST) || !matches(&driver, DRIVER) {
        return None;
    }
    Some(Inputs {
        boogie: boogie.into(), z3: z3.into(), directory: std::env::current_dir().ok()?,
        environment, files,
    })
}

#[derive(Default)]
struct Request {
    observation: Option<(Inputs, Value)>,
    scope: Option<(ProofInputs, String)>,
}

thread_local! {
    static CURRENT: RefCell<Option<Request>> = const { RefCell::new(None) };
}

pub(crate) struct Scope(Option<Request>, PhantomData<Rc<()>>);

impl Scope {
    pub(crate) fn start() -> Self {
        Self(CURRENT.replace(Some(Request::default())), PhantomData)
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.replace(self.0.take());
    }
}

// A fresh provider still resolves and probes its current tools and
// environment. Compare native bytes without expanding each byte into
// a JSON number. The tuple preserves the original v2 array preimage.
#[derive(PartialEq)]
pub(super) struct ProofInputs {
    pub server: Value,
    pub tools: Value,
    pub environment: Vec<(Vec<u8>, Vec<u8>)>,
}

pub(super) fn proof_scope(inputs: ProofInputs) -> Option<String> {
    CURRENT.with_borrow_mut(|request| {
        if let Some((previous, digest)) = request.as_ref().and_then(|r| r.scope.as_ref()) {
            if previous == &inputs {
                crate::ci_trace::backend(|b| b.fingerprint_reused += 1);
                return Some(digest.clone());
            }
        }
        crate::ci_trace::backend(|b| b.fingerprint_derived += 1);
        let digest = crate::hash(&(
            "llmlang-rust-boogie-proof/v2", &inputs.server,
            std::env::consts::ARCH, std::env::consts::OS, &inputs.tools,
            super::TIMEOUT_SECONDS, &inputs.environment,
        )).ok()?;
        if let Some(request) = request {
            request.scope = Some((inputs, digest.clone()));
        }
        Some(digest)
    })
}

pub(super) fn version(boogie: &Path, z3: &Path, run: impl FnOnce() -> Value) -> Value {
    if !CURRENT.with_borrow(|scope| scope.is_some()) {
        return run();
    }
    let snapshot = || run_timing::measure("backend-detail", "validate Boogie probe inputs", || {
        inputs(boogie, z3).ok_or(())
    }).ok();
    let prior = CURRENT.with_borrow_mut(|scope| scope.as_mut()?.observation.take());
    let Some(before) = snapshot() else { return run() };
    if let Some((old, result)) = prior {
        if old == before {
            CURRENT.with_borrow_mut(|scope| {
                scope.as_mut().unwrap().observation = Some((old, result.clone()));
            });
            crate::ci_trace::backend(|b| b.version_reused += 1);
            return result;
        }
    }
    let result = run();
    if result["status"] == "complete" && result["returncode"] == 0
        && result["stdout"].as_str().is_some_and(|v| v.starts_with("Boogie program verifier version 3.5.5.0,"))
        && snapshot().as_ref() == Some(&before)
    {
        CURRENT.with_borrow_mut(|scope| {
            scope.as_mut().unwrap().observation = Some((before, result.clone()));
        });
    }
    result
}
