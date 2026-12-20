#![allow(dead_code)]

use serde_json::{json, Value};
use std::io::{self, Read};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct ServerError {
    code: &'static str,
    message: String,
}

impl ServerError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl From<io::Error> for ServerError {
    fn from(error: io::Error) -> Self {
        Self::new("ToolError", error.to_string())
    }
}

type Result<T> = std::result::Result<T, ServerError>;

mod run_timing {
    pub fn measure<T>(_kind: &str, _name: &str, run: impl FnOnce() -> T) -> T {
        run()
    }
}

mod cache_stats {
    pub fn direct_z3_check() {}
}

#[path = "ordinary_z3.rs"]
mod z3_solver;

#[path = "query_digest.rs"]
mod proof_receipts;

mod native_certificate {
    use crate::proof_receipts::digest;
    use serde_json::{json, Value};
    use std::collections::BTreeMap;

    const FORMAT: &str = "llmlang-bool-enumeration/v1";
    const MAX_VARIABLES: usize = 8;
    const MAX_INPUT: usize = 8192;
    include!("ordinary_kernel.rs");

    pub(super) fn observe(wire: &str, wrong: &Value) -> Value {
        let manifest = json!({
            "language_version": "2.5.8.1.1",
            "language_component_registry_digest": "synthetic-boolean-review",
        });
        let exact_key = key(&manifest, wire).unwrap();
        let Some(query) = Query::parse(wire) else {
            return json!({"parse": "unsupported"});
        };
        let Some(payload) = query.issue(&exact_key) else {
            return json!({"parse": "accepted", "key": exact_key, "certificate": null});
        };
        let neighbor_wire = format!("{wire}\n(assert true)");
        let neighbor_key = key(&manifest, &neighbor_wire).unwrap();
        let neighbor = Query::parse(&neighbor_wire).unwrap();
        let mut invalid = payload.clone();
        invalid[exact_key.len()] = 255;
        let false_claim = wrong.as_array().map(|coordinates| {
            let valuation = coordinates[0].as_u64().unwrap() as usize;
            let witness = coordinates[1].as_u64().unwrap() as u8;
            let mut candidate = payload.clone();
            candidate[exact_key.len() + valuation] = witness;
            query.check(&exact_key, &candidate)
        });
        json!({
            "parse": "accepted",
            "key": exact_key,
            "certificate": &payload[exact_key.len()..],
            "verified": query.check(&exact_key, &payload),
            "bad_index": query.check(&exact_key, &invalid),
            "true_assertion_in_range": false_claim,
            "truncated": query.check(&exact_key, &payload[..payload.len() - 1]),
            "old_key_on_same_semantics_new_wire": neighbor.check(&neighbor_key, &payload),
        })
    }
}

fn result(solver: &mut z3_solver::Solver, wire: &str, variables: &[&str], wait: Duration) -> Value {
    match solver.check(wire, variables, false, Instant::now() + wait) {
        Ok(z3_solver::Outcome::Sat(values)) => json!({"status": "SAT", "model": values}),
        Ok(z3_solver::Outcome::Unsat(_)) => json!({"status": "UNSAT"}),
        Ok(z3_solver::Outcome::Unknown(reason)) => json!({"status": "UNKNOWN", "reason": reason}),
        Err(error) => json!({"status": "error", "code": error.code, "reason": error.message}),
    }
}

fn main() {
    let options: Vec<_> = std::env::args().collect();
    let real_solver = &options[1];
    let delayed_solver = &options[2];
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let queries: Value = serde_json::from_str(&input).unwrap();
    std::env::set_var("Z3", real_solver);
    let mut solver = z3_solver::Solver::spawn().unwrap();
    let mut observations = Vec::new();
    for row in queries.as_array().unwrap() {
        let variables: Vec<_> = row["variables"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        let wire = row["wire"].as_str().unwrap();
        observations.push(json!({
            "id": row["id"],
            "ordinary_external": result(&mut solver, wire, &variables, Duration::from_secs(5)),
            "native_certificate": native_certificate::observe(wire, &row["in_range_control"]),
        }));
    }
    let sat = "(declare-const v0 Bool)\n(assert v0)";
    let unsat = "(declare-const v0 Bool)\n(assert v0)\n(assert (not v0))";
    let expired = result(&mut solver, sat, &["v0"], Duration::ZERO);
    let expired_stopped = solver.stopped();
    let recovered_same_process = result(&mut solver, sat, &["v0"], Duration::from_secs(5));
    drop(solver);

    std::env::set_var("Z3", delayed_solver);
    let mut solver = z3_solver::Solver::spawn().unwrap();
    let timed_out = result(&mut solver, unsat, &["v0"], Duration::from_millis(300));
    let timed_out_stopped = solver.stopped();
    let stopped_subsequent = result(&mut solver, sat, &["v0"], Duration::from_secs(5));
    drop(solver);

    std::env::set_var("Z3", real_solver);
    let mut solver = z3_solver::Solver::spawn().unwrap();
    let version = solver.version.clone();
    let fresh_sat = result(&mut solver, sat, &["v0"], Duration::from_secs(5));
    let fresh_unsat = result(&mut solver, unsat, &["v0"], Duration::from_secs(5));
    println!("{}", json!({
        "solver_version": version,
        "observations": observations,
        "unsupported_nine_variables": native_certificate::observe(
            "(declare-const a Bool)(declare-const b Bool)(declare-const c Bool)(declare-const d Bool)\
             (declare-const e Bool)(declare-const f Bool)(declare-const g Bool)(declare-const h Bool)\
             (declare-const i Bool)(assert false)", &Value::Null
        ),
        "interruption": {
            "expired": expired, "expired_stopped": expired_stopped,
            "recovered_same_process": recovered_same_process, "timed_out": timed_out,
            "timed_out_stopped": timed_out_stopped, "stopped_subsequent": stopped_subsequent,
            "fresh_sat": fresh_sat, "fresh_unsat": fresh_unsat,
        }
    }));
}
