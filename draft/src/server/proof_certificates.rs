//! Produce and replay a checked Alethe certificate for exact QF_LIA input.

use super::{boogie_process::run_bounded, proof_receipts::digest, z3_solver::tracked_file_digest as file_digest};
use llmlang_spg::VerificationCertificate;
use serde_json::{json, Value};
use std::cell::Cell;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

const FORMAT: &str = "alethe/carcara-qf-lia-v1";
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
const MAX_CHECK: Duration = Duration::from_secs(2);
const EXTRA_BUDGET: Duration = Duration::from_secs(8);

pub(super) struct Certificates {
    producer: Option<PathBuf>,
    checker: PathBuf,
    directory: PathBuf,
    semantics: Value,
    versions: Value,
    spent: Cell<Duration>,
}

pub(super) struct Candidate<'a> {
    route: &'a Certificates,
    wire: String,
    key: String,
}

struct Checked {
    payload: Vec<u8>,
}

impl Certificates {
    pub fn from_request(request: &Value) -> Option<Self> {
        let path = |name, default: &str| {
            let configured = std::env::var_os(name);
            super::z3_solver::configured_path(configured.as_deref().unwrap_or(OsStr::new(default))).ok()
        };
        let producer = path("LLMLANG_CERTIFICATE_CVC5", "cvc5");
        let checker = path("LLMLANG_CERTIFICATE_CARCARA", "carcara")?;
        let directory = PathBuf::from(request["proof_cache"]["directory"].as_str()?);
        let manifest = &request["package"]["manifest"];
        let versions = json!({
            "format": FORMAT,
            "configured_producer_executable": producer.as_deref().and_then(|path| file_digest(path).ok()),
            "checker_executable": file_digest(&checker).ok()?,
        });
        Some(Self {
            producer,
            checker,
            directory: directory.join("certificates"),
            semantics: json!([
                manifest["language_version"],
                manifest["language_component_registry_digest"],
            ]),
            versions,
            spent: Cell::new(Duration::ZERO),
        })
    }

    pub fn elapsed(&self) -> Duration {
        self.spent.get()
    }

    fn bounded<T>(&self, action: impl FnOnce(Instant) -> Option<T>) -> Option<T> {
        let remaining = EXTRA_BUDGET.checked_sub(self.elapsed())?.min(MAX_CHECK);
        if remaining.is_zero() {
            return None;
        }
        let started = Instant::now();
        let outcome = action(started + remaining);
        self.spent.set(self.elapsed().saturating_add(started.elapsed()));
        outcome
    }

    pub fn candidate(&self, assertions: &str) -> Option<Candidate<'_>> {
        // This call site uses a fresh, typed integer/Boolean state query. Preserve
        // every assertion, including the negated conclusion, for both tools.
        let wire = format!("(set-logic QF_LIA)\n{assertions}(check-sat)\n(exit)\n");
        let key = digest(json!(["llmlang-certificate-query/v1", FORMAT, self.semantics, wire]))?;
        Some(Candidate { route: self, wire, key })
    }
}

impl Candidate<'_> {
    pub fn checker_identity(&self) -> &Value { &self.route.versions }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn replay_run(&self, row: &Value, report: &mut Value) -> bool {
        let value = &row["certificate"];
        if value["format"] != FORMAT {
            return false;
        }
        let Some(checked) = self.route.bounded(|deadline| {
            let certificate = serde_json::from_value::<VerificationCertificate>(value.clone()).ok()?;
            self.check_wire(certificate.payload().to_vec(), deadline)
        }) else { return false };
        self.annotate(report, checked, "replayed");
        true
    }

    pub fn replay(&self, report: &mut Value) -> bool {
        let Some(checked) = self.route.bounded(|deadline| self.try_replay(deadline)) else { return false };
        self.annotate(report, checked, "replayed");
        true
    }

    pub fn issue(&self, report: &mut Value) {
        let Some(checked) = self.route.bounded(|deadline| self.try_issue(deadline)) else { return };
        // Keep the entire checked artifact locally, even above the package cutoff.
        let _ = self.save(&checked);
        self.annotate(report, checked, "generated");
    }

    fn annotate(&self, report: &mut Value, checked: Checked, source: &str) {
        report["certificate_evidence"] = json!({
            "query_digest": self.key,
            "source": source,
            "tools": self.route.versions,
        });
        if let Ok(Some(certificate)) = VerificationCertificate::for_local_run(FORMAT, &checked.payload) {
            report["checked_certificate"] = json!(certificate);
        }
    }

    fn try_replay(&self, deadline: Instant) -> Option<Checked> {
        let file = File::open(self.route.directory.join(&self.key)).ok()?;
        let mut payload = Vec::new();
        file.take(MAX_OUTPUT + 1).read_to_end(&mut payload).ok()?;
        self.check_wire(payload, deadline)
    }

    fn check_wire(&self, payload: Vec<u8>, deadline: Instant) -> Option<Checked> {
        let work = tempfile::tempdir().ok()?;
        fs::write(work.path().join("query.smt2"), &self.wire).ok()?;
        self.check(payload, work.path(), deadline)
    }

    fn try_issue(&self, deadline: Instant) -> Option<Checked> {
        let work = tempfile::tempdir().ok()?;
        fs::write(work.path().join("query.smt2"), &self.wire).ok()?;
        let mut command = Command::new(self.route.producer.as_ref()?);
        command.current_dir(work.path()).args([
            "--produce-proofs", "--proof-format-mode=alethe", "--proof-alethe-res-pivots",
            "--dump-proofs", "query.smt2",
        ]);
        let stdout = run(&mut command, deadline)?;
        let payload = payload(&stdout)?;
        self.check(payload.to_vec(), work.path(), deadline)
    }

    fn check(&self, payload: Vec<u8>, work: &std::path::Path, deadline: Instant) -> Option<Checked> {
        if payload.is_empty() || u64::try_from(payload.len()).ok()? > MAX_OUTPUT {
            return None;
        }
        fs::write(work.join("proof.alethe"), &payload).ok()?;
        let mut command = Command::new(&self.route.checker);
        command.current_dir(work).args(["check", "proof.alethe", "query.smt2"]);
        // Do not request holes, skipped rules or an external arithmetic solver.
        (run(&mut command, deadline)?.trim() == "valid").then_some(Checked { payload })
    }

    fn save(&self, checked: &Checked) -> std::io::Result<()> {
        fs::DirBuilder::new().mode(0o700).recursive(true).create(&self.route.directory)?;
        let mut file = tempfile::NamedTempFile::new_in(&self.route.directory)?;
        file.write_all(&checked.payload)?;
        file.flush()?;
        file.persist(self.route.directory.join(&self.key))?;
        Ok(())
    }
}

fn run(command: &mut Command, deadline: Instant) -> Option<String> {
    let time = deadline.checked_duration_since(Instant::now())?.min(MAX_CHECK);
    let response = run_bounded(command, time, MAX_OUTPUT).ok()?;
    if response["returncode"] != 0 || !response["stderr"].as_str()?.is_empty() {
        return None;
    }
    Some(response["stdout"].as_str()?.to_owned())
}

fn payload(stdout: &str) -> Option<&[u8]> {
    // Drop the solver verdict and its print wrapper, not bytes of the proof.
    Some(stdout.strip_prefix("unsat\n(\n")?.strip_suffix(")\n")?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_unsat_proof_envelope_is_eligible() {
        assert_eq!(payload("unsat\n(\n(step x (cl) :rule resolution)\n)\n"),
                   Some(b"(step x (cl) :rule resolution)\n".as_slice()));
        for invalid in ["sat\n", "unsat\n", "unsat\n(\n", "unknown\n(\nx\n)\n"] {
            assert!(payload(invalid).is_none());
        }
    }
}
