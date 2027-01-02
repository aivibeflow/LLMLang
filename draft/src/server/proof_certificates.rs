//! Produce and replay a checked Alethe certificate for exact QF_LIA input.

use super::{boogie_process::run_bounded, proof_receipts::digest, z3_solver::tracked_file_digest as file_digest};
use crate::proof_metrics;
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
    producer_cpu_ns: Option<u64>,
}

impl Certificates {
    pub fn from_request(request: &Value) -> Option<Self> {
        let path = |name, default: &str| {
            let configured = std::env::var_os(name);
            super::z3_solver::configured_path(configured.as_deref().unwrap_or(OsStr::new(default))).ok()
        };
        let producer = path("LLMLANG_CERTIFICATE_CVC5", "cvc5");
        let checker = path("LLMLANG_CERTIFICATE_CARCARA", "carcara")?;
        let directory = PathBuf::from(request["certificate_directory"].as_str()
            .or_else(|| request["proof_cache"]["directory"].as_str())?);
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

// cvc5 can emit holes for rewriting negative integer constants. For a
// single closed component equality x=n and negated lower bound x<k,
// Alethe la_generic with unit coefficients cancels x. Carcara checks
// the clause and both resolutions against the complete original wire.
fn component_lower_bound(wire: &str) -> Option<Vec<u8>> {
    fn integer(s: &str) -> Option<i64> {
        if let Some(n) = s.strip_prefix("(- ") {
            let n = n.strip_suffix(')')?;
            let x = n.parse::<i128>().ok()?;
            return (x > 0 && x.to_string() == n).then(|| i64::try_from(-x).ok())?;
        }
        let n = s.parse::<i64>().ok()?;
        (n >= 0 && n.to_string() == s).then_some(n)
    }
    if wire.len() > 1024 {
        return None;
    }
    let rest = wire.strip_prefix("(set-logic QF_LIA)\n(declare-const ")?;
    let (x, rest) = rest.split_once(" Int)\n")?;
    let id = x.strip_prefix("slot_")?.strip_suffix("_0")?;
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let rest = rest.strip_prefix(&format!("(assert (= {x} "))?;
    let (value, rest) = rest.split_once("))\n")?;
    let bound = rest
        .strip_prefix(&format!("(assert (not (>= {x} "))?
        .strip_suffix(")))\n(check-sat)\n(exit)\n")?;
    if integer(value)? < integer(bound)? {
        return None;
    }
    let eq = format!("(= {x} {value})");
    let ge = format!("(>= {x} {bound})");
    Some(
        format!(
            "(assume a {eq})\n(assume b (not {ge}))\n\
        (step t (cl (not {eq}) {ge}) :rule la_generic :args (1 1))\n\
        (step end (cl) :rule resolution :premises (t a b))\n"
        )
        .into_bytes(),
    )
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
        // Preserve the exact already-published bytes for history lookup. Replay
        // has no new search or generation cost to justify the original size.
        report["checked_certificate"] = value.clone();
        true
    }

    pub fn replay(&self, report: &mut Value) -> bool {
        let Some(checked) = self.route.bounded(|deadline| self.try_replay(deadline)) else { return false };
        self.annotate(report, checked, "replayed");
        true
    }

    pub fn issue(&self, report: &mut Value) {
        let start = proof_metrics::thread_cpu_ns();
        let lower = report["component_path"]
            .as_array()
            .is_some_and(|p| !p.is_empty())
            .then(|| component_lower_bound(&self.wire))
            .flatten();
        let local_cpu = proof_metrics::elapsed(start);
        let Some(checked) = self.route.bounded(|deadline| match lower {
            Some(proof) => {
                let mut checked = self.check_wire(proof, deadline)?;
                checked.producer_cpu_ns = local_cpu;
                Some(checked)
            }
            None => self.try_issue(deadline),
        }) else {
            return;
        };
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
        // Size covers the full raw proof even when the package omits it.
        proof_metrics::certificate(report, checked.payload.len(), checked.producer_cpu_ns);
        if let Ok(Some(certificate)) = proof_metrics::Metrics::from_check(report).inline(FORMAT, &checked.payload) {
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
        let (stdout, producer_cpu_ns) = run(&mut command, deadline)?;
        let payload = payload(&stdout)?;
        let mut checked = self.check(payload.to_vec(), work.path(), deadline)?;
        checked.producer_cpu_ns = producer_cpu_ns;
        Some(checked)
    }

    fn check(&self, payload: Vec<u8>, work: &std::path::Path, deadline: Instant) -> Option<Checked> {
        if payload.is_empty() || u64::try_from(payload.len()).ok()? > MAX_OUTPUT {
            return None;
        }
        fs::write(work.join("proof.alethe"), &payload).ok()?;
        let mut command = Command::new(&self.route.checker);
        command.current_dir(work).args(["check", "proof.alethe", "query.smt2"]);
        // Do not request holes, skipped rules or an external arithmetic solver.
        let (verdict, _) = run(&mut command, deadline)?;
        (verdict.trim() == "valid").then_some(Checked { payload, producer_cpu_ns: None })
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

fn run(command: &mut Command, deadline: Instant) -> Option<(String, Option<u64>)> {
    let time = deadline.checked_duration_since(Instant::now())?.min(MAX_CHECK);
    let (response, cpu_ns) = run_bounded(command, time, MAX_OUTPUT).ok()?;
    if response["returncode"] != 0 || !response["stderr"].as_str()?.is_empty() {
        return None;
    }
    Some((response["stdout"].as_str()?.to_owned(), cpu_ns))
}

fn payload(stdout: &str) -> Option<&[u8]> {
    // Drop the solver verdict and its print wrapper, not bytes of the proof.
    Some(stdout.strip_prefix("unsat\n(\n")?.strip_suffix(")\n")?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_and_generation_cpu_are_independent_of_inline_storage() {
        let route = Certificates {
            producer: None, checker: PathBuf::new(), directory: PathBuf::new(),
            semantics: Value::Null, versions: Value::Null, spent: Cell::new(Duration::ZERO),
        };
        let candidate = route.candidate("(assert false)\n").unwrap();
        let mut generated = json!({});
        candidate.annotate(&mut generated, Checked {
            payload: vec![1; 10_000], producer_cpu_ns: Some(123_000),
        }, "generated");
        assert_eq!(generated["certificate_size_bytes"], "10000");
        assert_eq!(generated["certificate_cpu_ns"], "123000");
        assert!(generated.get("checked_certificate").is_none());
        let mut costly = json!({"solver_cpu_ns": "4000000000"});
        candidate.annotate(&mut costly, Checked {
            payload: vec![1; 10_001], producer_cpu_ns: Some(2_000_600_001),
        }, "generated");
        let cert: VerificationCertificate = serde_json::from_value(costly["checked_certificate"].clone()).unwrap();
        assert_eq!(cert.payload(), vec![1; 10_001]);
        let mut replayed = json!({});
        candidate.annotate(&mut replayed, Checked {
            payload: vec![1; 9_999], producer_cpu_ns: None,
        }, "replayed");
        assert_eq!(replayed["certificate_size_bytes"], "9999");
        assert!(replayed.get("certificate_cpu_ns").is_none());
        assert!(replayed.get("checked_certificate").is_some());
    }

    #[test]
    fn only_a_complete_unsat_proof_envelope_is_eligible() {
        assert_eq!(payload("unsat\n(\n(step x (cl) :rule resolution)\n)\n"),
                   Some(b"(step x (cl) :rule resolution)\n".as_slice()));
        for invalid in ["sat\n", "unsat\n", "unsat\n(\n", "unknown\n(\nx\n)\n"] {
            assert!(payload(invalid).is_none());
        }
    }
}

#[cfg(test)]
#[test]
fn closed_component_lower_bound_keeps_the_exact_premises() {
    let x = format!("slot_{}_0", "a".repeat(64));
    let wire=format!("(set-logic QF_LIA)\n(declare-const {x} Int)\n(assert (= {x} (- 2)))\n(assert (not (>= {x} (- 20))))\n(check-sat)\n(exit)\n");
    assert!(component_lower_bound(&wire).is_some());
    assert!(component_lower_bound(&wire.replace("(- 2)", "(- 20)")).is_some());
    for wrong in [
        wire.replace("(- 2)", "(- 21)"),
        wire.replace("(- 2)", "-2"),
        wire.replace(">=", ">"),
        wire.replace("(- 20)", "(- 020)"),
        format!("{wire}(exit)\n"),
    ] {
        assert!(component_lower_bound(&wrong).is_none());
    }
}
