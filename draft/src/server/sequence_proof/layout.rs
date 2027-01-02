//! Complete integer induction check for the existing checked_frame_layout job.
//! A proof enumerates the *end offsets*, never possible input lengths.
use super::{digest, json, Duration, Instant, Outcome, ProofReceipts, Result, Solver, Value};
use crate::{
    boolean_certificates, cache_stats, frame_layout, run_timing, verification_runs::History,
};
use llmlang_spg::{
    canonical_ast::{portable_frame_signed_read, portable_frame_stride},
    VerificationCertificate,
};

const FORMAT: &str = "llmlang-frame-offsets/v1";
// Exact closed schema, independent of the generator. Integer length has
// no upper bound. The caller must supply both current checked providers.
const WIRE: &str = concat!(
    r#"
        (declare-const count Int)
        (declare-const length Int)
        (declare-const index Int)
        (declare-const end Int)
        (define-fun valid-count () Bool (and (<= 1 count) (<= count 256)))
        (define-fun offset () Int (+ 4 (* index 5)))
        (define-fun last () Int (+ offset 4))
        (define-fun in-range ((at Int)) Bool (and (<= 0 at) (< at length)))
        (define-fun invariant ((i Int) (e Int)) Bool
          (and (<= 0 i count) (= e (+ 4 (* i 5))) (=> (> i 0) (<= e length))))
        (define-fun accepts () Bool (and valid-count (= length (+ 4 (* count 5)))))
        (assert (<= 0 length))
        (assert (not (and
          (=> (or (< count 1) (> count 256)) (not accepts))
          (=> valid-count (invariant 0 4))
          (=> (and valid-count (invariant index end) (< index count))
            (and (<= 0 index 255)
                 (<= 4 offset 1279)
                 (<= 8 last 1283)
                 (<= 9 (+ last 1) 1284)
                 (< index (+ index 1))
                 (=> (not (in-range last)) (not accepts))
                 (=> (in-range last) (invariant (+ index 1) (+ last 1)))))
          (=> (and valid-count (invariant index end) (= index count))
            (= (not (in-range end)) accepts)))))
"#,
    "    "
);

fn witness(key: &str) -> Vec<u8> {
    let mut payload = key.as_bytes().to_vec();
    for i in 0..=256u16 {
        payload.extend((4 + 5 * i).to_le_bytes());
    }
    payload
}

fn check(wire: &str, key: &str, payload: &[u8]) -> Option<()> {
    if wire != WIRE || key.len() != 64 || payload.len() != 64 + 2 * 257 {
        return None;
    }
    let trace = payload.strip_prefix(key.as_bytes())?;
    let end = |i: usize| i32::from(u16::from_le_bytes([trace[2 * i], trace[2 * i + 1]]));
    // The exact schema defines accepts as a conjunction with valid-count.
    // Outside 1..=256 it is false for every length and all three guarded
    // induction clauses are vacuous. Within that range the trace must
    // cover every possible terminal index, not just the maximum.
    // Initialization is unconditional for count >= 1. No initial read
    // or constraint 4 <= length is required by this invariant at i=0.
    if end(0) != 4 {
        return None;
    }
    for i in 0..=256 {
        let index = i as i32;
        let offset = end(i);
        if offset != 4 + 5 * index {
            return None;
        }
        // Exit: for i=count >= 1 the invariant gives length >= end.
        // In this half line, end is out of range exactly at equality.
        // Test its two exhaustive order cells: equality and strictly above.
        if i > 0 {
            for length in [offset, offset + 1] {
                let accepts = (1..=256).contains(&index) && length == 4 + index * 5;
                if (!(0 <= offset && offset < length)) != accepts {
                    return None;
                }
            }
        }
        if i == 256 {
            break;
        }
        // The step guard gives 0<=i<count<=256, hence i+1<=count.
        // Integer last<length gives last+1<=length for every length.
        let last = offset.checked_add(4)?;
        let next = last.checked_add(1)?;
        // For a short read, length <= last (last is nonnegative).
        // A valid terminal count lies in i+1..=256. Even its smallest
        // accepted length is strictly larger than this failed index.
        let min_accepted = 4 + (index + 1) * 5;
        if !(0..=255).contains(&index)
            || last >= min_accepted
            || !(4..=1279).contains(&offset)
            || !(8..=1283).contains(&last)
            || !(9..=1284).contains(&next)
            || index >= index.checked_add(1)?
            || next != end(i + 1)
        {
            return None;
        }
    }
    Some(())
}

fn keys(job: &Value, wire: &str, manifest: &Value) -> Option<(String, String)> {
    let providers = job["providers"].as_array()?;
    let contract = job["contract_hash"].as_str()?;
    let pins = match &job["source_member"] {
        Value::Null => [portable_frame_stride(), portable_frame_signed_read()],
        Value::String(os) => llmlang_spg::canonical_ast::source_layout_pins(os).ok()?,
        _ => return None,
    };
    if job["kind"] != frame_layout::PROOF_KIND
        || wire != WIRE
        || providers.len() != 2
        || !providers
            .iter()
            .zip(pins)
            .all(|(p, id)| {
                p == &json!({
                    "callee_impl_hash": id, "required_contract_hash": contract, "binding": null
                })
            })
    {
        return None;
    }
    let query = boolean_certificates::key(manifest, wire)?;
    Some((digest(json!([FORMAT, query, job]))?, query))
}

// Scope preflight sees a generated job before the solver takes its wire.
// Derive exactly the key used by the dedicated checker, excluding only
// that wire field from the job and checking its full text separately.
pub(super) fn selection_key(job: &Value, manifest: &Value) -> Option<String> {
    let mut body = job.clone();
    let wire = body.as_object_mut()?.remove("conditions")?;
    keys(&body, wire.as_str()?, manifest).map(|(key, _)| key)
}

pub(super) fn solve(
    job: &mut Value,
    wire: &str,
    manifest: &Value,
    history: &History<'_>,
    receipts: Option<&ProofReceipts>,
    solver: &mut Solver,
    fresh: Option<&crate::verification_runs::Fresh>,
) -> Result<bool> {
    let Some((key, query)) = keys(job, wire, manifest) else {
        return Ok(false);
    };
    let forced = fresh.and_then(|request| history.forced_sequence(job, &key, request));
    if forced.is_none() {
        if let Some(run) = history.trusted_sequence(job, Some(&key), true) {
            history.accept(job, run);
            job["solver"] = json!({"version":solver.version,"fingerprint":solver.fingerprint});
            job["history_query_digest"] = json!(key);
            return Ok(true);
        }
    }
    let verify = |value: &Value| -> Option<VerificationCertificate> {
        if value["format"] != FORMAT {
            return None;
        }
        let cert: VerificationCertificate = serde_json::from_value(value.clone()).ok()?;
        run_timing::measure("certificate", FORMAT, || {
            check(wire, &key, cert.payload()).ok_or(())
        })
        .ok()?;
        Some(cert)
    };
    let mut saw_candidate = false;
    let hit = if forced.is_none() {
        history
            .sequence(job, &key)
            .inspect(|_| saw_candidate = true)
            .find_map(|run| Some((run, verify(&run["certificate"])?)))
    } else {
        None
    };
    // A build on import can precede workspace verification. Cache the
    // checked witness itself, never a verdict, for that second check.
    let local = receipts.filter(|_| forced.is_none()).and_then(|c| Some((c, c.key(&json!([FORMAT, key]))?)));
    let mut checked = false;
    let (cert, source, cpu_ns) = if let Some((run, cert)) = hit {
        cache_stats::history_lookup(true, saw_candidate, true);
        history.certificate_hit(job, run);
        (cert, "replayed", None)
    } else if let Some(cert) = local.as_ref().and_then(|(c, k)| verify(&c.read(k)?)) {
        cache_stats::history_lookup(false, saw_candidate, true);
        (cert, "replayed", None)
    } else {
        if forced.is_none() {
            cache_stats::history_lookup(false, saw_candidate, false);
        }
        checked = true;
        let result = solver.check(wire, &[], false, Instant::now() + Duration::from_secs(5))?;
        crate::proof_metrics::solver(job, solver.last_cpu_ns());
        let reason = match result {
            Outcome::Unsat(_) => None,
            Outcome::Sat(_) => Some("a verification condition has a countermodel".to_string()),
            Outcome::Unknown(reason) => Some(reason),
        };
        if let Some(reason) = reason {
            job["status"] = json!("UNKNOWN");
            job["reason"] = json!(reason);
            job["solver_check"] = json!(true);
            job["solver"] = json!({"version":solver.version,"fingerprint":solver.fingerprint});
            return Ok(true);
        }
        let generated = run_timing::measure("certificate", "generate and check frame offsets", || {
            let start = crate::proof_metrics::thread_cpu_ns();
            let proof = witness(&key);
            let cpu_ns = crate::proof_metrics::elapsed(start);
            VerificationCertificate::for_local_run(FORMAT, &proof)
                .ok()
                .flatten()
                .filter(|cert| check(wire, &key, cert.payload()).is_some())
                .map(|cert| (cert, cpu_ns))
                .ok_or(())
        });
        let Ok((cert, cpu_ns)) = generated else {
            if forced.is_some() {
                return Err(crate::ServerError::new(
                    "VerificationFailed",
                    "fresh frame offset certificate unavailable or invalid",
                ));
            }
            return Ok(false);
        };
        if let Some((c, k)) = local {
            c.save(&k, &json!(cert));
        }
        (cert, "generated", cpu_ns)
    };
    crate::proof_metrics::certificate(job, cert.payload().len(), cpu_ns);
    job["status"] = json!("VERIFIED");
    job["solver_check"] = json!(checked);
    if let Some(id) = forced {
        job["fresh_obligation_hash"] = json!(id);
    }
    job["solver"] = json!({"version":solver.version,"fingerprint":solver.fingerprint});
    job["history_query_digest"] = json!(key);
    job["checked_certificate"] = json!(cert);
    job["certificate_evidence"] = json!({"query_digest":key,"wire_digest":query,"source":source,"tools":{"format":FORMAT,"checker":"native-frame-offsets/v1"}});
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Server;
    use std::path::Path;

    const QUERY: &str = "f09036c3f46a280bbf317dca948e2f8f7bb5092946c100a02709d515fa9a6e31";
    #[test]
    fn complete_payload_and_schema() {
        let proof = witness(QUERY);
        assert_eq!(proof.len(), 578);
        assert!(check(WIRE, QUERY, &proof).is_some());
        for i in 0..proof.len() {
            let mut mutant = proof.clone();
            mutant[i] ^= 1;
            assert!(check(WIRE, QUERY, &mutant).is_none());
            assert!(check(WIRE, QUERY, &proof[..i]).is_none());
        }
        assert!(check(WIRE, QUERY, &[&proof[..], &[0]].concat()).is_none());
        for wire in [
            WIRE.replace("Int", "Real"),
            WIRE.replace("invariant", "inv"),
            WIRE[..WIRE.len() - 1].to_owned(),
            format!("{WIRE}(assert true)"),
            " ".repeat(1 << 16),
        ] {
            assert!(check(&wire, QUERY, &proof).is_none());
        }
    }

    #[test]
    fn independent_induction_counterexamples() {
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |q: &str| {
            solver
                .check(q, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        assert!(matches!(solve(WIRE), Outcome::Unsat(_)));
        for (a, b) in [
            ("(<= 1 count)", "(<= 0 count)"),
            ("(<= count 256)", "(<= count 257)"),
            ("(invariant 0 4)", "(invariant 0 5)"),
            ("(< index count)", "(<= index count)"),
            ("(* index 5)", "(* index 6)"),
            ("(+ offset 4)", "(+ offset 5)"),
            ("(<= 0 index 255)", "(<= 0 index 254)"),
            ("1279", "1278"),
            ("1283", "1282"),
            ("1284", "1283"),
            ("(< index (+ index 1))", "(< index index)"),
            ("(not (in-range last))", "(not (in-range (+ last 1)))"),
            ("(=> (in-range last)", "(=> (in-range offset)"),
            ("(and valid-count (= length", "(and true (= length"),
            ("(not accepts))\n                 (=>", "accepts)\n                 (=>"),
            (
                "(invariant (+ index 1) (+ last 1))",
                "(invariant (+ index 1) last)",
            ),
            ("(<= e length)", "true"),
            ("(< at length)", "(<= at length)"),
            ("(= length (+ 4 (* count 5)))", "(>= length (+ 4 (* count 5)))"),
        ] {
            let wire = WIRE.replacen(a, b, 1);
            assert_ne!(wire, WIRE);
            assert!(check(&wire, QUERY, &witness(QUERY)).is_none());
            assert!(matches!(solve(&wire), Outcome::Sat(_)), "{a}");
        }
    }

    #[test]
    fn exact_named_providers_and_live_history() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path())?;
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        for name in ["builtin", "syscalls", "stdlib"] {
            server.call(
                "import_package",
                json!({"path":packages.join(name)}),
            )?;
        }
        let (program, _) = Server::load_snapshot(&packages.join("bootstrap_rust_compiller"))?;
        let deps = server.dependency_packages(&program)?;
        let package = server.combine_selected(&program, &deps)?;
        let plan =
            server.prepare_selected_backend("verify", &program, &package, None, &deps, false)?;
        let mut job = plan
            .sequence_checks
            .iter()
            .find(|c| c["kind"] == frame_layout::PROOF_KIND)
            .unwrap()
            .clone();
        let wire = job.as_object_mut().unwrap().remove("conditions").unwrap();
        assert_eq!(wire, WIRE);
        let manifest = &plan.request["package"]["manifest"];
        let (key, query) = keys(&job, WIRE, manifest).unwrap();
        assert_eq!(query, QUERY);
        let history = History::selected_certificates(&server, &program, &deps)?;
        let run = history
            .sequence(&job, &key)
            .next()
            .expect("current compiler certificate");
        let cert: VerificationCertificate =
            serde_json::from_value(run["certificate"].clone()).unwrap();
        assert_eq!(run["certificate"]["format"], FORMAT);
        assert!(check(WIRE, &key, cert.payload()).is_some());
        let missing = History::selected_certificates(&server, &program, &Default::default())?;
        assert!(missing.sequence(&job, &key).next().is_none());
        let mut changed = manifest.clone();
        changed["language_component_registry_digest"] = json!("changed");
        assert_ne!(keys(&job, WIRE, &changed).unwrap().0, key);
        for field in ["body_hash", "implementation_hash", "contract_hash", "kind"] {
            let mut wrong = job.clone();
            wrong[field] = json!("different");
            assert!(keys(&wrong, WIRE, manifest).is_none_or(|(k, _)| check(
                WIRE,
                &k,
                cert.payload()
            )
            .is_none()));
        }
        for i in 0..2 {
            let mut wrong = job.clone();
            wrong["providers"][i]["required_contract_hash"] = json!("changed");
            assert!(keys(&wrong, WIRE, manifest).is_none());
            assert!(history.sequence(&wrong, &key).next().is_none());
        }
        job["providers"].as_array_mut().unwrap().reverse();
        assert!(keys(&job, WIRE, manifest).is_none());
        assert!(history.sequence(&job, &key).next().is_none());
        Ok(())
    }
}
