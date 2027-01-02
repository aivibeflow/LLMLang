//! ADR-086. Concrete claims are separate goals. Caller summaries may use
//! them under tuple equality only if all provider proofs close in this batch.
mod providers;
mod terms;
mod vc;

use super::{
    boogie_lower, hash, validation,
    z3_solver::{Outcome, Solver},
    Result,
};
use llmlang_spg::VerificationCertificate;
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use terms::{Id, Terms};

type Certificates = BTreeMap<String, Vec<VerificationCertificate>>;

fn text(v: &Value) -> Result<&str> {
    v.as_str()
        .ok_or_else(|| validation("missing function_case identity"))
}
fn list(v: &Value) -> Result<&[Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| validation("expected function_case list"))
}
fn result_type(s: &str) -> Result<&'static str> {
    [
        "bool", "i8", "u8", "i16", "u16", "i32", "u32", "i64", "u64", "usize",
    ]
    .into_iter()
    .find(|ty| ty.eq_ignore_ascii_case(s))
    .ok_or_else(|| validation("unsupported function_case result type"))
}

fn solve(
    job: &Value,
    program: &Value,
    contracts: &Value,
    tags: &BTreeMap<String, usize>,
    solver: &mut Solver,
    deadline: Instant,
    certificates: &Certificates,
    dependencies: Vec<Value>,
    policy: Option<&crate::verification_runs::History<'_>>,
) -> Result<Value> {
    let alias = text(&job["alias"])?;
    let f = &program["functions"][alias];
    let pair = &contracts[alias];
    let ir = &pair["public"]["ir"];
    let record = f
        .get("record_case")
        .map(|schema| crate::record_case::expand(schema, &job["predicate"]))
        .transpose()?;
    let original = record.as_ref().unwrap_or(&job["predicate"]);
    let expanded = f
        .get("sum_signature")
        .map(|sig| super::changes::sum_case(sig, original))
        .transpose()?;
    let case = expanded.as_ref().map_or(original, |(input, _)| input);
    let expected = &case["expect"];
    let args = list(&case["args"])?;
    let mut vars = Map::new();
    for (param, v) in list(&f["params"])?.iter().zip(args) {
        vars.insert(text(&param[0])?.into(), v.clone());
    }
    // Evaluate only logical predicates. Never replay the subject even to
    // confirm a failure. Admission cannot become an implication antecedent.
    for role in ["provided", "public"] {
        if !boogie_lower::holds(&pair[role]["ir"]["requires"], &vars)? {
            return Ok(json!({"status":"REFUTED","reason":"excluded_input","precondition":role}));
        }
    }
    let allowed = if let Some(ok) = expected.get("ok") {
        vars.insert("result".into(), ok.clone());
        boogie_lower::holds(&ir["ensures"], &vars)?
    } else {
        boogie_lower::holds(&ir["errors"][text(&expected["error"])?], &vars)?
    };
    let mut vc = vc::Vc::new(contracts, tags, expected)?;
    vc.dependencies = dependencies;
    // Include both preconditions and the contract membership check in
    // the closed query as well as classifying them for diagnostics.
    let membership = vc.membership(pair, case)?;
    let (covered, outcome) = match expanded.as_ref() {
        Some((_, extra)) if !extra.is_empty() => {
            let comparison = f
                .get("sum_comparison")
                .ok_or_else(|| validation("missing typed sum comparison"))?;
            let mut values = args.to_vec();
            values.extend_from_slice(extra);
            vc.generate(comparison, &Value::Array(values))?
        }
        _ => vc.generate(f, &case["args"])?,
    };
    let goal = vc.terms.op("and", &[membership, outcome])?;
    let query = vc.terms.query(goal)?;
    let diagnostic = vc::uniqueness(ir, text(&f["result"])?, case)?;
    let query_hash = hash(&(
        "function-case/v1",
        &query,
        &diagnostic,
        f,
        pair,
        &vc.dependencies,
    ))?;
    if let Some(history) = policy {
        let mut case = job.clone();
        case["checker"] = json!("scalar-ground-dag/v1");
        case["solver"] = json!(solver.version);
        case["query_hash"] = json!(query_hash);
        if let Some(run) = history.trusted_case(&case) {
            history.accept(&mut case, run);
            case["reason"] = json!("trusted_verification_run");
            case["dependencies"] = json!(vc.dependencies);
            case["certificate_replayed"] = json!(false);
            case["specification"] = json!("UNKNOWN");
            return Ok(case);
        }
    }
    let allowed = allowed && vc.terms.check(membership)?;
    let checked = vc.terms.check(goal)?;
    let complete = vc.terms.check(covered)?;
    // Check the complete trace against the current typed formula.
    let start = crate::proof_metrics::thread_cpu_ns();
    let trace = vc.terms.trace(goal, &query_hash)?;
    let creation = crate::proof_metrics::elapsed(start);
    let replay = match (&trace, certificates.get(&query_hash)) {
        (Some(trace), Some(candidates)) if allowed && checked => trace.replay(candidates)?,
        _ => None,
    };
    let replayed = replay.is_some();
    let (status, reason) = if replayed {
        ("VERIFIED", "checked_ground_certificate")
    } else {
        match solver.check(&query, &[], false, deadline)? {
            Outcome::Unsat(_) if checked && allowed => ("VERIFIED", "checked_ground_theorem"),
            Outcome::Sat(_) if !allowed => ("REFUTED", "contract_conflict"),
            Outcome::Sat(_) if !complete => ("UNKNOWN", "insufficient_call_or_safety_proof"),
            Outcome::Sat(_) if !checked => ("REFUTED", "different_outcome"),
            Outcome::Unknown(_) => ("UNKNOWN", "solver_inconclusive"),
            _ => ("UNKNOWN", "independent_check_disagrees"),
        }
    };
    // The following uniqueness diagnostic is a separate query.
    let search = if replayed { None } else { solver.last_cpu_ns() };
    let specification = if record.is_some() {
        // The private result is a comparison, not a source-level value.
        "UNKNOWN"
    } else if !allowed {
        "CONFLICT"
    } else {
        match solver.check(&diagnostic, &[], false, deadline)? {
            Outcome::Unsat(_) => "UNIQUE",
            Outcome::Sat(_) => "AMBIGUOUS",
            Outcome::Unknown(_) => "UNKNOWN",
        }
    };
    let mut result = json!({"status":status,"reason":reason,"specification":specification,
        "checker":"scalar-ground-dag/v1","solver":solver.version,"dependencies":vc.dependencies,
        "query_hash":query_hash,"certificate_replayed":replayed});
    crate::proof_metrics::solver(&mut result, search);
    if let (Some(trace), "VERIFIED") = (trace, status) {
        let creation = if replayed { None } else { creation };
        crate::proof_metrics::certificate(&mut result, trace.size, creation);
        let certificate = match replay {
            Some(proof) => Some(proof),
            None => trace.measured_certificate(search, creation)?,
        };
        if let Some(proof) = certificate {
            result["checked_certificate"] = proof;
        }
    }
    Ok(result)
}

// The report is also persisted on rejection. Until the ordinary scalar
// obligations close, neither a positive nor a negative conclusion based
// on an assumed call summary is evidence about the caller.
pub(super) fn withhold_conditional(rows: &mut [Value]) {
    for row in rows {
        if row["dependencies"]
            .as_array()
            .is_some_and(|deps| !deps.is_empty())
        {
            row["status"] = json!("UNKNOWN");
            row["reason"] = json!("unproved_dependency");
            row.as_object_mut().unwrap().remove("checked_certificate");
            row.as_object_mut().unwrap().remove("certificate_evidence");
        }
    }
}

// Changing a pin retires the revision's obligations. A candidate proof
// can outlive those rows: use its payload only after reconstructing the
// whole ground theorem against the retained public declaration. No old
// run, status or provider identity is copied to the new revision.
#[derive(Clone, Copy)]
pub(super) struct History<'a> {
    current: &'a llmlang_spg::Rows,
    base: Option<&'a llmlang_spg::Rows>,
    previous: Option<&'a Value>,
}

impl<'a> History<'a> {
    pub fn new(
        server: &'a crate::Server,
        package: &'a crate::Package,
        workspace: Option<&'a crate::Workspace>,
    ) -> Self {
        let base = workspace
            .filter(|w| w.revision != 0)
            .and_then(|w| server.state.snapshots.get(&w.base_snapshot))
            .map(|p| &p.tables["verification_runs"]);
        let previous = workspace
            .and_then(|w| w.reports.range(..w.revision).next_back())
            .map(|(_, report)| &report["report"])
            .filter(|report| report["ok"] == true);
        Self {
            current: &package.tables["verification_runs"],
            base,
            previous,
        }
    }

    fn payloads(self) -> Certificates {
        let runs = std::iter::once(self.current)
            .chain(self.base)
            .flat_map(|table| table.values())
            .filter(|r| r["status"] == "VERIFIED")
            .map(|r| &r["certificate"]);
        let prior = self
            .previous
            .into_iter()
            .flat_map(|r| {
                r["report"]["function_cases"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .filter(|r| r["status"] == "VERIFIED")
            .map(|r| &r["checked_certificate"]);
        let mut result = Certificates::new();
        let mut seen = std::collections::BTreeSet::new();
        for cert in runs.chain(prior).filter(|cert| cert["format"] == terms::FORMAT) {
            let Some(encoded) = cert["payload"].as_str() else { continue };
            // Avoid decoding candidates larger than the SPG record budget.
            if encoded.len() > terms::MAX_PAYLOAD.div_ceil(3) * 4 || !seen.insert(encoded) {
                continue;
            }
            let Ok(proof) = serde_json::from_value::<VerificationCertificate>(cert.clone()) else {
                continue;
            };
            let Some(header) = proof.payload().get(..64) else { continue };
            let Ok(hash) = std::str::from_utf8(header) else { continue };
            result.entry(hash.to_owned()).or_default().push(proof);
        }
        result
    }
}

pub(super) fn verify(
    jobs: &[Value],
    program: &Value,
    contracts: &Value,
    solver: &mut Solver,
    history: Option<History<'_>>,
    policy: Option<&crate::verification_runs::History<'_>>,
) -> Result<Vec<Value>> {
    let certificates = history.map(History::payloads).unwrap_or_default();
    let functions = program["functions"]
        .as_object()
        .ok_or_else(|| validation("missing scalar program"))?;
    let tags = boogie_lower::error_tags(functions, contracts)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    // Same proof for multiple uses of the exact same rule and provider.
    // An explicitly trusted verdict belongs only to its exact use.
    let mut proofs = BTreeMap::new();
    let mut results = vec![Value::Null; jobs.len()];
    let plan = providers::plan(jobs, functions)?;
    for &index in &plan.order {
        let job = &jobs[index];
        let key = (text(&job["alias"])?, text(&job["rule_hash"])?,
            policy.filter(|h| h.policy == Some(crate::verification_policy::Policy::Trust)).map(|_| index));
        let mut row = job.clone();
        let reused = proofs.contains_key(&key);
        if !reused {
            let evidence = if Instant::now() >= deadline {
                json!({"status":"UNKNOWN","reason":"case_budget_exhausted"})
            } else if let Some(dependencies) = providers::checked(&plan.inputs[index], &results)? {
                solve(
                    job,
                    program,
                    contracts,
                    &tags,
                    solver,
                    deadline,
                    &certificates,
                    dependencies,
                    policy,
                )?
            } else {
                json!({"status":"UNKNOWN","reason":"unproved_dependency","certificate_replayed":false})
            };
            proofs.insert(key, evidence);
        }
        row.as_object_mut()
            .unwrap()
            .extend(proofs[&key].as_object().unwrap().clone());
        row["reused"] = json!(reused);
        if reused {
            crate::proof_metrics::discard_cpu(row.as_object_mut().unwrap());
        }
        // Count one checked certificate per proof, even when multiple
        // contract uses share it in this invocation.
        if !reused && row["checked_certificate"].is_object() {
            let source = if row["certificate_replayed"] == true {
                "replayed"
            } else {
                "generated"
            };
            row["certificate_evidence"] = json!({"source":source});
        }
        results[index] = row;
    }
    if results.iter().any(|row| row["status"] != "VERIFIED") {
        // If the batch stops before ordinary verification, remove any
        // conclusions resting on scalar summaries, transitively. Concrete
        // providers with closed proofs can still establish a wrong result.
        for index in plan.order {
            // Imported mixed cases already passed the dependency gate.
            let imported =
                functions[text(&jobs[index]["alias"])?]["record_case"]["interfaces"].is_array();
            if (plan.inputs[index].is_empty() && !imported)
                || plan.inputs[index]
                    .iter()
                    .any(|&i| results[i]["status"] != "VERIFIED")
            {
                withhold_conditional(std::slice::from_mut(&mut results[index]));
            }
        }
    }
    Ok(results)
}
#[test]
fn historical_expensive_case_requires_a_matching_trace() -> Result<()> {
    let mut terms = Terms::default();
    let hash = "ab".repeat(32);
    let goal = terms.literal(&json!(true))?;
    for _ in 0..9_898 {
        terms.literal(&json!(true))?;
    }
    let trace = terms.trace(goal, &hash)?.unwrap();
    let proof = trace.measured_certificate(Some(6_000_000_001), None)?.unwrap();
    let mut runs = llmlang_spg::Rows::new();
    runs.insert("prior".into(), json!({"status":"VERIFIED","certificate":proof}));
    let history = History { current: &runs, base: None, previous: None }.payloads();
    assert_eq!(trace.replay(&history[&hash])?, Some(proof));
    // Keep the header hash and byte count. The internal goal changed.
    let other = terms.trace(goal + 1, &hash)?.unwrap();
    assert!(other.replay(&history[&hash])?.is_none());
    Ok(())
}

#[cfg(test)]
mod tests;
