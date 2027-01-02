//! Apply the existing valuation proof to a freshly lowered closed record
//! equation. No program, AST or substitution comes from the certificate.
use super::{annotate, json, Terms, Value, VerificationCertificate, FORMAT};
use crate::{proof_receipts::digest, verification_runs::History};
use std::{io::Read, path::PathBuf};

pub(crate) struct Candidate {
    key: String,
    wire: String,
    path: PathBuf,
}

impl Candidate {
    pub(crate) fn new(job: &Value, request: &Value) -> Option<Self> {
        let typed = &job["typed_paths"];
        let input = &job["record_result"];
        if job["kind"] != "body_conformance"
            || typed["schema"] != "llmlang-record-result-paths/v1"
            || typed["inputs"] != json!({})
            || typed["premises"]["input"] != json!([])
            || input["inputs"] != json!({})
            || typed.get("selected_call").is_some()
            || job.get("public_result_call").is_some()
            || !job["context_hash"].is_string()
        {
            return None;
        }
        let script = input["script"].as_str()?;
        let goal = input["guarantee"].as_str()?;
        if script.len().checked_add(goal.len())? > 16384 {
            return None;
        }
        let wire = format!("{script}(assert (not {goal}))\n");
        let manifest = &request["package"]["manifest"];
        let key = digest(json!([
            "closed-record-valuation/v1",
            FORMAT,
            manifest["language_version"],
            manifest["language_component_registry_digest"],
            job,
            wire
        ]))?;
        let path = PathBuf::from(request["certificate_directory"].as_str()
            .or_else(|| request["proof_cache"]["directory"].as_str())?)
            .join("certificates")
            .join(&key);
        let candidate = Self { key, wire, path };
        // Leave unsupported or satisfiable queries on the ordinary solver path.
        candidate.witness()?;
        Some(candidate)
    }

    fn witness(&self) -> Option<Vec<u8>> {
        let (pool, claims) = Terms::parse_scoped(&self.wire, true, true)?;
        let mut bytes = self.key.as_bytes().to_vec();
        bytes.extend(pool.issue(&claims)?);
        Some(bytes)
    }

    fn check(&self, payload: &[u8]) -> Option<()> {
        let proof = payload.strip_prefix(self.key.as_bytes())?;
        let (pool, claims) = Terms::parse_scoped(&self.wire, true, true)?;
        pool.check(&claims, proof)
    }

    pub(crate) fn replay(&self, result: &mut Value, history: &History<'_>) -> bool {
        result["record_equation_key"] = json!(self.key);
        if let Some(run) = history.trusted_equation(result) {
            history.accept(result, run);
            return true;
        }
        result["solver_check"] = json!(true);
        let mut saw_candidate = false;
        let hit = history.equation(result).find_map(|run| {
            saw_candidate = true;
            let value = &run["certificate"];
            if value["format"] != FORMAT {
                return None;
            }
            let cert = serde_json::from_value::<VerificationCertificate>(value.clone()).ok()?;
            self.check(cert.payload())?;
            Some((run, cert))
        });
        let cert = if let Some((run, cert)) = hit {
            crate::cache_stats::history_lookup(true, saw_candidate, true);
            history.certificate_hit(result, run);
            cert
        } else {
            if history.policy.is_some() { return false; }
            let mut bytes = Vec::new();
            // One claim index and one u16 false conjunct for the sole
            // valuation. One excess byte detects trailing corruption.
            let local = std::fs::File::open(&self.path).ok().and_then(|file| {
                file.take(68).read_to_end(&mut bytes).ok()?;
                self.check(&bytes)?;
                VerificationCertificate::for_local_run(FORMAT, &bytes).ok()?
            });
            crate::cache_stats::history_lookup(false, saw_candidate, local.is_some());
            let Some(cert) = local else { return false };
            cert
        };
        annotate(&self.key, &cert, "replayed", false, result);
        result["status"] = json!("VERIFIED");
        result["solver_check"] = json!(false);
        true
    }

    pub(crate) fn issue(&self, result: &mut Value) {
        use std::{fs, io::Write, os::unix::fs::DirBuilderExt};
        if result["status"] != "VERIFIED" {
            return;
        }
        let start = crate::proof_metrics::thread_cpu_ns();
        let Some(bytes) = self.witness() else { return };
        let cpu = crate::proof_metrics::elapsed(start);
        if self.check(&bytes).is_none() {
            return;
        }
        let Ok(Some(cert)) = VerificationCertificate::for_local_run(FORMAT, &bytes) else {
            return;
        };
        annotate(&self.key, &cert, "generated", false, result);
        crate::proof_metrics::certificate(result, bytes.len(), cpu);
        let save = || -> std::io::Result<()> {
            let dir = self.path.parent().unwrap();
            fs::DirBuilder::new()
                .mode(0o700)
                .recursive(true)
                .create(dir)?;
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            file.write_all(&bytes)?;
            file.persist(&self.path)?;
            Ok(())
        };
        let _ = save();
    }
}

// The backend reply is checked against the regenerated job. Accept additional
// evidence only by reproducing the complete annotated row, including the
// selected obligation and run for a history hit.
pub(crate) fn verified(job: &Value, row: &Value, request: &Value, history: &History<'_>) -> bool {
    if !history.closed_result_owner(job) {
        return false;
    }
    let Some(candidate) = Candidate::new(job, request) else {
        return false;
    };
    if row["verification_run_reuse"]["trusted"] == true {
        let mut expected = job.clone();
        expected.as_object_mut().unwrap().remove("record_result");
        expected["record_equation_key"] = json!(candidate.key);
        let Some(run) = history.trusted_equation(&expected) else { return false };
        history.accept(&mut expected, run);
        return expected == *row;
    }
    let Ok(cert) =
        serde_json::from_value::<VerificationCertificate>(row["checked_certificate"].clone())
    else {
        return false;
    };
    if row["checked_certificate"]["format"] != FORMAT || candidate.check(cert.payload()).is_none() {
        return false;
    }
    let mut expected = job.clone();
    expected.as_object_mut().unwrap().remove("record_result");
    expected["status"] = json!("VERIFIED");
    expected["record_equation_key"] = json!(candidate.key);
    let generated = row["solver_check"] == true;
    expected["solver_check"] = json!(generated);
    annotate(
        &candidate.key,
        &cert,
        if generated { "generated" } else { "replayed" },
        false,
        &mut expected,
    );
    if !generated && row.get("verification_run_reuse").is_some() {
        let selected = history.equation(&expected).find(|run| {
            run["run_id"] == row["verification_run_reuse"]["run_id"]
                && run["certificate"] == row["checked_certificate"]
        });
        let Some(run) = selected else { return false };
        history.certificate_hit(&mut expected, run);
    }
    if generated {
        crate::proof_metrics::certificate(&mut expected, cert.payload().len(), None);
    }
    crate::proof_metrics::matches(expected, row)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIRE: &str = "(define-fun result_0 () Int (- 2))\n(define-fun result_1 () Int 7)\n(assert (not (and (<= (- 128) result_0 127) (= result_0 (- 2)) (= result_1 7))))\n";

    fn fixture(wire: &str) -> Candidate {
        Candidate {
            wire: wire.into(),
            key: "a".repeat(64),
            path: PathBuf::new(),
        }
    }

    #[test]
    fn closed_result_rechecks_all_terms_and_exact_length() {
        let candidate = fixture(WIRE);
        let mut proof = candidate.witness().unwrap();
        assert_eq!(proof.len(), 67);
        candidate.check(&proof).unwrap();
        assert!(candidate.check(&proof[..66]).is_none());
        for i in [0, 64, 65, 66] {
            proof[i] ^= 1;
            assert!(candidate.check(&proof).is_none());
            proof[i] ^= 1;
        }
        for wrong in [
            WIRE.replace("() Int 7", "() Int 6"),
            WIRE.replace("(- 128)", "(- 1)"),
            WIRE.replace("(- 2)", "(- 129)"),
            WIRE.replace("(- 2)", "-2"),
            WIRE.replace("result_1 7", "unknown 7"),
            WIRE.replace("result_1 7", "result_0 7"),
            WIRE.replace("result_1 7", "result_1 (div 7 1)"),
            WIRE.replace("result_1 7", "result_1 (let ((next 7)) next)"),
            WIRE.replace("define-fun", "declare-fun"),
            WIRE.replace("(assert", "(assert false) (assert"),
            format!("{WIRE})"),
            format!("{WIRE}{}", " ".repeat(16384)),
        ] {
            let bad = fixture(&wrong);
            assert!(
                bad.witness().is_none() && bad.check(&proof).is_none(),
                "{wrong}"
            );
        }
        proof.push(0);
        assert!(candidate.check(&proof).is_none());
    }
}
