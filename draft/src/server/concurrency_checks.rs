//! Check contracts over bounded memory executions or hosted completion domains.

use super::{
    boogie_lower, concurrency_execution,
    concurrency_execution::{Execution, Witness, MODEL_PROFILE},
    contract_frontend,
    proof_receipts::{digest, ProofReceipts},
    run_timing, Result, ServerError,
};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

type Outcomes = std::result::Result<BTreeMap<i64, Option<Witness>>, String>;

fn proof_cache(request: &Value) -> Option<ProofReceipts> {
    let settings = &request["proof_cache"];
    let directory = PathBuf::from(settings["directory"].as_str()?);
    let scope = digest(json!([
        "llmlang-rust-concurrency-proof/v2",
        settings["server_digest"],
        std::env::consts::ARCH,
        std::env::consts::OS,
        MODEL_PROFILE,
    ]))?;
    Some(ProofReceipts::new(directory, scope))
}

fn outcomes(raw: &Value) -> Outcomes {
    let execution: Execution =
        serde_json::from_value(raw.clone()).map_err(|error| error.to_string())?;
    concurrency_execution::outcomes(&execution)
}

fn profile(job: &Value) -> &'static str {
    if job.get("completion").is_some() {
        super::completion::MODEL
    } else {
        MODEL_PROFILE
    }
}

fn check_completion(mut row: Value) -> Value {
    let mut evaluate = || -> std::result::Result<(), String> {
        let domain: BTreeMap<i64, Value> =
            serde_json::from_value(row["completion"]["domain"].clone())
                .map_err(|e| e.to_string())?;
        if domain.is_empty() {
            return Err("missing completion domain".into());
        }
        row["possible_results"] = json!(domain.keys().collect::<Vec<_>>());
        let mut inconclusive = false;
        let rules = row["rules"]
            .as_array()
            .ok_or("missing completion rules")?
            .clone();
        for rule in rules {
            let contract = contract_frontend::compile(&json!({
                "parameters":[], "returns":if row["completion"]["result_type"]=="ExitStatus" {"I32"} else {"I64"},
                "requires":[], "ensures":[rule["predicate"]], "errors":{},
            })).map_err(|e|e.message)?;
            for (&result, witness) in &domain {
                let inputs = Map::from_iter([("result".into(), json!(result))]);
                if boogie_lower::holds(&contract.ir["ensures"], &inputs).map_err(|e| e.message)? {
                    continue;
                }
                if witness["source_confirmed"] != true {
                    inconclusive = true;
                    continue;
                }
                row["status"] = json!("REJECTED");
                row["rule_hash"] = rule["rule_hash"].clone();
                row["result"] = json!(result);
                row["witness"] = witness.clone();
                return Ok(());
            }
        }
        if inconclusive {
            return Err(
                "postcondition excludes an abstract completion path without a confirmed schedule"
                    .into(),
            );
        }
        row["status"] = json!("VERIFIED");
        Ok(())
    };
    if let Err(message) = evaluate() {
        row["status"] = json!("UNSUPPORTED");
        row["reason"] = json!(message);
    }
    row
}

fn check(job: &Value, executions: &mut BTreeMap<String, Outcomes>) -> Value {
    let mut row = job.clone();
    row["model"] = json!(profile(job));
    if job.get("completion").is_some() {
        return check_completion(row);
    }
    let mut evaluate = || -> std::result::Result<(), String> {
        let execution = &job["execution"];
        let key = digest(execution.clone()).ok_or("cannot identify the extracted execution")?;
        let results = executions
            .entry(key)
            .or_insert_with(|| outcomes(execution))
            .as_ref()
            .map_err(Clone::clone)?;
        let allowed = results.keys().copied().collect::<Vec<_>>();
        let rules = job["rules"]
            .as_array()
            .ok_or("invalid concurrency contract rules")?;
        for rule in rules {
            let contract = contract_frontend::compile(&json!({
                "parameters":[], "returns":"I64", "requires":[], "ensures":[rule["predicate"]], "errors":{},
            })).map_err(|error| error.message)?;
            for (&result, witness) in results {
                let inputs = Map::from_iter([("result".into(), json!(result))]);
                if boogie_lower::holds(&contract.ir["ensures"], &inputs)
                    .map_err(|error| error.message)?
                {
                    continue;
                }
                row["status"] = json!("REJECTED");
                row["possible_results"] = json!(allowed);
                row["rule_hash"] = rule["rule_hash"].clone();
                row["result"] = json!(result);
                row["witness"] = match witness {
                    Some(witness) => json!(witness),
                    None => json!({"kind":"thread_start_failure"}),
                };
                return Ok(());
            }
        }
        row["status"] = json!("VERIFIED");
        row["possible_results"] = json!(allowed);
        Ok(())
    };
    if let Err(reason) = evaluate() {
        row["status"] = json!("UNSUPPORTED");
        row["reason"] = json!(reason);
    }
    row
}

pub(super) fn run(
    request: &Value, history: Option<&crate::verification_runs::History<'_>>,
) -> Result<(Vec<Value>, usize)> {
    let jobs = request["concurrency_jobs"]
        .as_array()
        .ok_or_else(|| ServerError::new("ValidationFailed", "invalid concurrency proof jobs"))?;
    let cache = proof_cache(request);
    let mut executions = BTreeMap::new();
    let mut checks = Vec::with_capacity(jobs.len());
    let mut reused = 0;
    let stage = if jobs.iter().any(|job| job.get("completion").is_some()) {
        "concurrency contracts"
    } else {
        "bounded memory model"
    };
    run_timing::measure("solver", stage, || {
        for job in jobs {
            let manifest = &request["package"]["manifest"];
            let query = json!([
                "llmlang-concurrency-query/v1",
                profile(job),
                manifest["language_version"],
                manifest["language_component_registry_digest"],
                job,
            ]);
            if let Some(owner) = history {
                let mut row = job.clone();
                row["model"] = json!(profile(job));
                if let Some(run) = owner.ordinary(&row) {
                    owner.accept(&mut row, run);
                    checks.push(row);
                    reused += 1;
                    continue;
                }
            }
            let key = cache.as_ref().and_then(|cache| cache.key(&query));
            if let (Some(cache), Some(key)) = (&cache, &key) {
                if let Some(proof) = cache.reuse(key, |proof| {
                    (proof["status"] == "VERIFIED"
                        && proof["model"] == profile(job)
                        && (job.get("completion").is_none()
                            || check(job, &mut executions) == proof))
                        .then_some(proof)
                }) {
                    checks.push(proof);
                    reused += 1;
                    continue;
                }
            }
            let checked = check(job, &mut executions);
            if checked["status"] == "VERIFIED" {
                if let (Some(cache), Some(key)) = (&cache, &key) {
                    cache.save(key, &checked);
                }
            }
            checks.push(checked);
        }
        Ok((checks, reused))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_receipt_requires_current_worker_and_replayed_domain() {
        let directory = tempfile::tempdir().unwrap();
        let mut request = json!({
            "proof_cache":{"directory":directory.path(),"server_digest":"current"},
            "concurrency_jobs":[{
                "completion":{"result_type":"I64","domain":{"19":{"source_confirmed":true}},
                              "workers":{"tasks.producer":{"implementation_hash":"first"}}},
                "rules":[{"predicate":"result == 19"}]
            }]
        });
        let (rows, reused) = run(&request, None).unwrap();
        assert_eq!(reused, 0);
        assert_eq!(rows[0]["status"], "VERIFIED");
        assert_eq!(run(&request, None).unwrap().1, 1);
        let key = std::fs::read_dir(directory.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .file_name();
        // Even a well-encoded receipt with internally consistent integrity
        // metadata must agree with this request's regenerated proof.
        let mut stale = rows[0].clone();
        stale["possible_results"] = json!([18]);
        proof_cache(&request)
            .unwrap()
            .save(key.to_str().unwrap(), &stale);
        assert_eq!(run(&request, None).unwrap(), (rows, 0));
        request["concurrency_jobs"][0]["completion"]["workers"]["tasks.producer"]
            ["implementation_hash"] = json!("second");
        assert_eq!(run(&request, None).unwrap().1, 0);
        request["proof_cache"]["server_digest"] = json!("different");
        assert_eq!(run(&request, None).unwrap().1, 0);
    }
}
