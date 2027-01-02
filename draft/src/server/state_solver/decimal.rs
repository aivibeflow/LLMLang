//! Independent fixed-grammar checker for the U64 to twenty U8 digits
//! equation. No evaluation of the user's program, solver or imported AST.
use super::{json, Value};
use llmlang_spg::VerificationCertificate;

pub(crate) const FORMAT: &str = "llmlang-u64-decimal/v1";
const X: &str = "record_input_0";
const MAX: u64 = u64::MAX;
const N: usize = 20;

// A certificate supplies the positional divisors. Each next position
// must be exactly one decimal place down, ending at the units digit.
fn witness(key: &str) -> Vec<u8> {
    let mut bytes = key.as_bytes().to_vec();
    for i in (0..N).rev() {
        bytes.extend(10u64.pow(i as u32).to_le_bytes());
    }
    bytes
}

fn bounds(expr: &str, max: u64) -> String {
    format!("(and (<= 0 {expr}) (<= {expr} {max}))")
}

// Check the exact positive-divisor hypotheses and both range bounds of
// every emitted division. The contract's signed truncation reduces to div
// because x>=0, d>0. The units expression uses x without a division.
fn quotient(d: u64, claims: &mut Vec<String>) -> (String, String) {
    if d == 1 {
        return (X.into(), X.into());
    }
    let actual = format!("(div {X} {d})");
    claims.push(format!("(> {d} 0)"));
    claims.push(bounds(&actual, MAX));
    let q = format!("(div (abs {X}) (abs {d}))");
    (
        actual,
        format!("(ite (= {d} 0) 0 (ite (= (< {X} 0) (< {d} 0)) {q} (- {q})))"),
    )
}

// The parser consumes a bounded sequence of exact productions. Construct
// each production from checked divisors alone, never from generator output.
fn check(wire: &str, key: &str, payload: &[u8]) -> Option<()> {
    if key.len() != 64 || wire.len() > 32000 || payload.len() != 64 + 8 * N {
        return None;
    }
    let proof = payload.strip_prefix(key.as_bytes())?;
    let mut rest=wire.strip_prefix("(declare-const record_input_0 Int)\n(assert (and (<= 0 record_input_0) (<= record_input_0 18446744073709551615)))\n")?;
    let mut previous = None;
    let mut all = vec![];
    for (i, step) in proof.chunks_exact(8).enumerate() {
        let d = u64::from_le_bytes(step.try_into().ok()?);
        let upper = MAX.checked_div(d)?;
        let (mut a, mut b) = quotient(d, &mut all);
        let digit_max = if let Some(p) = previous {
            if d.checked_mul(10)? != p {
                return None;
            }
            // Write x = p*q + r, 0 <= r < p = 10*d. Thus
            // floor(x/d) = 10*q + floor(r/d), with last term in 0..9.
            // Both product and subtraction are safe for the full U64 range.
            let product = MAX.checked_div(p)?.checked_mul(10)?;
            if product > upper {
                return None;
            }
            let (hi, wanted) = quotient(p, &mut all);
            let mul = format!("(* {hi} 10)");
            all.push(bounds(&mul, MAX));
            a = format!("(- {a} {mul})");
            b = format!("(- {b} (* {wanted} 10))");
            all.push(bounds(&a, MAX));
            9
        } else {
            if upper > 9 {
                return None;
            }
            upper
        };
        if digit_max.checked_add(48)? > u8::MAX as u64 {
            return None;
        }
        let actual = format!("(+ {a} 48)");
        let expected = format!("(+ {b} 48)");
        rest=rest.strip_prefix(&format!("(define-fun record_actual_{i} () Int {actual})\n(define-fun record_expected_{i} () Int {expected})\n"))?;
        all.push(bounds(&actual, MAX));
        all.push(bounds(&actual, 255));
        all.push(format!("(= record_actual_{i} record_expected_{i})"));
        previous = Some(d);
    }
    (previous == Some(1) && rest == format!("(assert (not (and {})))\n", all.join(" ")))
        .then_some(())
}

pub(super) struct Candidate {
    wire: String,
    key: String,
    query: String,
}
impl Candidate {
    pub(super) fn new(job: &Value, manifest: &Value) -> Option<Self> {
        let input = &job["record_result"];
        let script = input["script"].as_str()?;
        let goal = input["guarantee"].as_str()?;
        let inputs = input["inputs"].as_object()?;
        if script.len().checked_add(goal.len())? > 32000
            || inputs.len() != 1 || inputs.values().next()?.as_str()? != X
        {
            return None;
        }
        // The owner checks declaration order. Independently require a
        // bijection from field names to corresponding wire terms.
        let result = input["result"].as_object()?;
        let expected = input["expected"].as_object()?;
        if result.len() != N || expected.len() != N { return None; }
        for i in 0..N {
            let actual = format!("record_actual_{i}");
            let (field, _) = result.iter().find(|(_, term)| term.as_str() == Some(actual.as_str()))?;
            if expected.get(field)?.as_str()? != format!("record_expected_{i}") { return None; }
        }
        let wire = format!("{script}(assert (not {goal}))\n");
        let query = crate::boolean_certificates::key(manifest, &wire)?;
        let key = crate::proof_receipts::digest(json!([FORMAT, query, job]))?;
        check(&wire, &key, &witness(&key))?;
        Some(Self { wire, key, query })
    }

    fn annotate(&self, certificate: &VerificationCertificate, result: &mut Value, source: &str) {
        crate::proof_metrics::certificate(result, certificate.payload().len(), None);
        result["checked_certificate"] = json!(certificate);
        result["certificate_evidence"] = json!({"query_digest":self.key,"wire_digest":self.query,"source":source,
            "tools":{"format":FORMAT,"checker":"native-u64-decimal/v1"}});
    }

    pub(super) fn replay(
        &self,
        result: &mut Value,
        history: &crate::verification_runs::History<'_>,
    ) -> bool {
        self.replay_inner(result, history, true)
    }

    fn replay_inner(
        &self,
        result: &mut Value,
        history: &crate::verification_runs::History<'_>,
        account: bool,
    ) -> bool {
        result["record_equation_key"] = json!(self.key);
        if let Some(run) = history.trusted_equation(result) {
            history.accept(result, run);
            return true;
        }
        result["solver_check"] = json!(true);
        let mut hit = None;
        let mut saw_candidate = false;
        for run in history.equation(result) {
            saw_candidate = true;
            let value = &run["certificate"];
            if value["format"] != FORMAT {
                continue;
            }
            let Ok(cert) = serde_json::from_value::<VerificationCertificate>(value.clone()) else {
                continue;
            };
            // Receipt validation rechecks the same witness. Measure its
            // cost separately without counting a second admission.
            let category = if account { "certificate" } else { "receipt-validation" };
            if crate::run_timing::measure(category, FORMAT, || {
                check(&self.wire, &self.key, cert.payload()).ok_or(())
            })
            .is_ok()
            {
                hit = Some((run, cert));
                break;
            }
        }
        // This checker has no secondary receipt. Only exact replay
        // discharges the equation, even when a candidate is present.
        if account {
            crate::cache_stats::history_lookup(hit.is_some(), saw_candidate, hit.is_some());
        }
        let verified = if let Some((run, cert)) = hit {
            self.annotate(&cert, result, "replayed");
            if account {
                history.certificate_hit(result, run);
            } else {
                history.describe_certificate(result, run);
            }
            result["status"] = json!("VERIFIED");
            result["solver_check"] = json!(false);
            true
        } else {
            false
        };
        if !account {
            return verified;
        }
        crate::ci_trace::record(|| {
            use crate::ci_trace::{digest, Event};
            let decision = if verified {
                if result["verification_run_reuse"]["source"] == "package" {
                    "package"
                } else {
                    "local"
                }
            } else if saw_candidate {
                "unadmitted"
            } else {
                "absent"
            };
            Some(Event::new(
                "decimal_certificate",
                history.decimal_trace_identity(result)?,
                digest(&(
                    crate::verification_runs::server_digest().ok()?,
                    FORMAT,
                    "native-u64-decimal/v1",
                ))?,
                decision,
                if verified { "verified" } else { "fallback" },
            ))
        });
        verified
    }

    pub(super) fn issue(&self, result: &mut Value) {
        let start = crate::proof_metrics::thread_cpu_ns();
        let payload = witness(&self.key);
        let cpu = crate::proof_metrics::elapsed(start);
        if result["status"] == "VERIFIED" && check(&self.wire, &self.key, &payload).is_some() {
            if let Ok(Some(cert)) = VerificationCertificate::for_local_run(FORMAT, &payload) {
                self.annotate(&cert, result, "generated");
                crate::proof_metrics::certificate(result, payload.len(), cpu);
            }
        }
    }
}

// Rebuild all annotations from the exact request and selected history.
// A backend response cannot introduce arbitrary fields or turn a stale
// certificate into a hit. The cache still admits only bare exact rows.
pub(crate) fn verified(
    job: &Value,
    row: &Value,
    manifest: &Value,
    history: Option<&crate::verification_runs::History<'_>>,
) -> bool {
    if let Some(owner) = history.filter(|h| h.decimal_owner(job)) {
        if let Some(candidate) = Candidate::new(job, manifest) {
            let mut expected = job.clone();
            expected.as_object_mut().unwrap().remove("record_result");
            if !candidate.replay_inner(&mut expected, owner, false) {
                expected["status"] = json!("VERIFIED");
                candidate.issue(&mut expected);
            }
            return crate::proof_metrics::matches(expected, row);
        }
    }
    crate::record_result::verified(job, row)
}

#[cfg(test)]
mod tests {
    use super::*;
    const WIRE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/decimal_record.smt2"
    ));
    const KEY: &str = "ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11";

    fn job() -> Value {
        let (script, tail) = WIRE.split_once("(assert (not ").unwrap();
        let mut input = json!({"inputs":{"value":X},"script":script,"guarantee":tail.strip_suffix("))\n").unwrap(),"result":{},"expected":{}});
        for i in 0..20 {
            let name = format!("digit_{:02}", 19 - i);
            input["result"][&name] = json!(format!("record_actual_{i}"));
            input["expected"][&name] = json!(format!("record_expected_{i}"));
        }
        json!({"record_result":input,"kind":"body_conformance"})
    }

    #[test]
    fn complete_wire_and_scoped_witness() {
        let fixture: Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ground_cases.json"
        )))
        .unwrap();
        let manifest = &fixture["manifest"];
        let original = job();
        let c = Candidate::new(&original, manifest).unwrap();
        assert_eq!(c.query, KEY);
        assert_eq!(c.wire, WIRE);
        let mut renamed = original.clone();
        renamed["record_result"]["inputs"] = json!({"number":X});
        for side in ["result", "expected"] {
            let fields = renamed["record_result"][side].as_object_mut().unwrap();
            let term = fields.remove("digit_09").unwrap();
            fields.insert("another_field".into(), term);
        }
        let alternative = Candidate::new(&renamed, manifest).unwrap();
        assert_eq!(alternative.wire, c.wire);
        assert_ne!(alternative.key, c.key);
        let payload = witness(&c.key);
        assert_eq!(payload.len(), 224);
        for i in 0..payload.len() {
            let mut bad = payload.clone();
            bad[i] ^= 1;
            assert!(check(WIRE, &c.key, &bad).is_none());
            assert!(check(WIRE, &c.key, &payload[..i]).is_none());
        }
        assert!(check(WIRE, &c.key, &[&payload[..], &[0]].concat()).is_none());
        for field in [
            "kind",
            "contract_hash",
            "caller_impl_hash",
            "rule_hash",
            "struct_impl_hash",
            "interface_hash",
            "signature",
            "implementation_hash",
        ] {
            let mut altered = original.clone();
            altered[field] = json!("other");
            let other = Candidate::new(&altered, manifest).unwrap();
            assert!(check(WIRE, &other.key, &payload).is_none());
        }
        let mut changed = manifest.clone();
        changed["language_component_registry_digest"] = json!("other");
        assert_ne!(Candidate::new(&original, &changed).unwrap().key, c.key);
        let mut absent = original.clone();
        let map = absent["record_result"]["result"].as_object_mut().unwrap();
        let val = map.remove("digit_09").unwrap();
        assert!(Candidate::new(&absent, manifest).is_none());
        absent["record_result"]["result"]["digit_9"] = val;
        assert!(Candidate::new(&absent, manifest).is_none());
        for side in ["result", "expected"] {
            let mut j = original.clone();
            j["record_result"][side]["digit_00"] = j["record_result"][side]["digit_01"].clone();
            assert!(Candidate::new(&j, manifest).is_none());
        }
    }

    #[test]
    fn every_clause_and_type_is_required() {
        let proof = witness(KEY);
        for i in 0..20 {
            let eq = format!("(= record_actual_{i} record_expected_{i})");
            let name = format!("record_expected_{i} () Int");
            for mutant in [WIRE.replace(&eq, ""), WIRE.replace(&name, "wrong () Bool")] {
                assert_ne!(mutant, WIRE);
                assert!(check(&mutant, KEY, &proof).is_none())
            }
        }
        for q in [
            WIRE.replace("18446744073709551615", "9223372036854775807"),
            WIRE.replace("(abs record_input_0)", "record_input_0"),
            WIRE.replace("(div ", "(mod "),
            WIRE.replace(" 255)", " 256)"),
            WIRE.replace("record_input_0 Int", "record_input_0 Real"),
            format!("{WIRE}(assert true)"),
            WIRE[..WIRE.len() - 2].to_owned(),
            format!("{WIRE}{}", " ".repeat(32000)),
        ] {
            assert_ne!(q, WIRE);
            assert!(check(&q, KEY, &proof).is_none())
        }
    }

    #[test]
    #[ignore = "requires independent Z3"]
    fn decimal_counterexamples() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |q: &str| {
            solver
                .check(q, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        assert!(matches!(solve(WIRE), Outcome::Unsat(_)));
        for (from, to, x) in [
            (
                "(div record_input_0 10000000000000000000)",
                "(div record_input_0 1000000000000000000)",
                MAX,
            ),
            (" 48))", " 47))", 0),
            (
                "(abs 10000000000000000000)",
                "(abs 1000000000000000000)",
                MAX,
            ),
            (
                "(div record_input_0 10000000000000000000) 10)",
                "(div record_input_0 10000000000000000000) 11)",
                MAX,
            ),
            (
                "(= record_actual_18 record_expected_18)",
                "(= record_actual_18 record_expected_19)",
                10,
            ),
            ("(> 10000000000000000000 0)", "(> 0 0)", 1),
            ("(<= 0 (div record_input_0", "(<= 1 (div record_input_0", 0),
            (" 255)", " 48)", MAX),
            ("(<= 0 record_input_0)", "(<= (- 1) record_input_0)", 0),
            (
                "(<= record_input_0 18446744073709551615)",
                "(<= record_input_0 18446744073709551620)",
                0,
            ),
        ] {
            let q = WIRE.replacen(from, to, 1);
            assert_ne!(q, WIRE);
            assert!(check(&q, KEY, &witness(KEY)).is_none());
            let q =
                if from.starts_with("(<= 0 record_input") || from.starts_with("(<= record_input") {
                    q
                } else {
                    format!("{q}(assert (= record_input_0 {x}))")
                };
            assert!(matches!(solve(&q), Outcome::Sat(_)), "{from}");
        }
    }
}
