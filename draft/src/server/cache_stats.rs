//! Diagnostics for one synchronous workspace verification, never package state.

use serde::Serialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::{cell::RefCell, fs::OpenOptions, io::Write};

#[derive(Clone, Copy, Default, Serialize)]
struct Lookups {
    hits: u64,
    misses: u64,
}

impl Lookups {
    fn record(&mut self, hit: bool) {
        if hit {
            self.hits += 1;
        } else {
            self.misses += 1;
        }
    }
}

// Diagnostic partition of misses only. A secondary replay can discharge
// a miss even if the current history contains no admissible evidence.
#[derive(Clone, Copy, Default, Serialize)]
struct HistoryMisses {
    no_candidate: u64,
    unadmitted_candidate: u64,
    secondary_hits: u64,
}

#[derive(Clone, Copy, Default)]
struct Counters {
    generation: Lookups,
    generation_disk: Lookups,
    boogie_batches_started: u64,
    verdicts: Lookups,
    native_cleanup_proofs: Lookups,
    direct_z3_checks_started: u64,
    history_lookups: Lookups,
    history_misses: HistoryMisses,
    projected_input_sat: Lookups,
}

type Shared = Option<Arc<Mutex<Counters>>>;

thread_local! {
    static CURRENT: RefCell<Shared> = const { RefCell::new(None) };
}

/// Capture on the request thread before spawning. Join all workers before
/// reporting so their solver starts and cache lookups are counted exactly once.
pub(super) fn worker<T>(operation: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let counts = CURRENT.with_borrow(Clone::clone);
    let operation = super::ci_trace::worker(operation);
    move || {
        let _scope = Scope(CURRENT.replace(counts));
        operation()
    }
}

pub(super) struct Scope(Shared);

impl Scope {
    pub fn start() -> Self {
        Self(CURRENT.replace(Some(Arc::default())))
    }

    pub fn report(&self, evidence: &Value) -> Value {
        let counts = snapshot().unwrap_or_default();
        let mut generated = 0u64;
        let mut replayed = 0u64;
        let (mut package, mut local, mut rechecked, mut avoided) = (0usize, 0usize, 0usize, 0usize);
        let mut package_checks_avoided = 0usize;
        // Count reported checked certificates, not untrusted package history.
        for check in evidence.as_object().into_iter().flat_map(|report| report.values())
            .filter_map(Value::as_array).flatten()
        {
            match check["certificate_evidence"]["source"].as_str() {
                Some("generated") => generated += 1,
                Some("replayed") => replayed += 1,
                _ => {}
            }
            if let Some(runs) = check["trusted_runs"].as_array() {
                package += runs.len();
                avoided += runs.len();
                package_checks_avoided += runs.len();
            }
            let run = &check["verification_run_reuse"];
            package += usize::from(run["source"] == "package");
            local += usize::from(run["source"] == "local");
            rechecked += usize::from(run["certificate_rechecked"] == true);
            avoided += usize::from(run["solver_check_avoided"] == true);
            package_checks_avoided += usize::from(
                run["solver_check_avoided"] == true && run["source"] == "package"
            );
        }
        let mut stats = json!({
            "generation": counts.generation,
            "generation_disk": counts.generation_disk,
            "boogie_batches_started": counts.boogie_batches_started,
            "verdicts": counts.verdicts,
            "certificates": {"generated": generated, "replayed": replayed},
            "verification_runs": {"package_rows": package, "local_rows": local,
                "certificates_rechecked": rechecked, "solver_checks_avoided": avoided,
                "package_solver_checks_avoided": package_checks_avoided,
                "lookups": counts.history_lookups},
            "direct_z3_checks_started": counts.direct_z3_checks_started,
        });
        if counts.projected_input_sat.hits + counts.projected_input_sat.misses != 0 {
            stats["projected_input_sat"] = json!(counts.projected_input_sat);
        }
        if counts.native_cleanup_proofs.hits != 0 || counts.native_cleanup_proofs.misses != 0 {
            stats["native_cleanup_proofs"] = json!(counts.native_cleanup_proofs);
        }
        stats
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.set(self.0.take());
    }
}

fn snapshot() -> Option<Counters> {
    CURRENT.with_borrow(|active| Some(*active.as_ref()?.lock().unwrap_or_else(|e| e.into_inner())))
}

fn update(f: impl FnOnce(&mut Counters)) {
    CURRENT.with_borrow(|active| {
        if let Some(stats) = active {
            f(&mut stats.lock().unwrap_or_else(|e| e.into_inner()));
        }
    });
}

pub(super) fn generation_disk(hit: bool) {
    update(|stats| stats.generation_disk.record(hit));
}

pub(super) fn boogie_batch() {
    update(|stats| stats.boogie_batches_started += 1);
}

pub(super) fn generation(hit: bool) {
    update(|stats| stats.generation.record(hit));
}

pub(super) fn native_cleanup_proof_lookup(hit: bool) {
    update(|stats| stats.native_cleanup_proofs.record(hit));
}

pub(super) fn verdict<T>(admitted: Option<T>) -> Option<T> {
    update(|stats| stats.verdicts.record(admitted.is_some()));
    admitted
}

pub(super) fn history_lookup(hit: bool, saw_candidate: bool, discharged: bool) {
    update(|stats| {
        stats.history_lookups.record(hit);
        if !hit {
            let misses = &mut stats.history_misses;
            if saw_candidate {
                misses.unadmitted_candidate += 1;
            } else {
                misses.no_candidate += 1;
            }
            misses.secondary_hits += u64::from(discharged);
        }
    });
}

pub(super) fn projected_input_sat(hit: bool) {
    update(|stats| stats.projected_input_sat.record(hit));
}

pub(super) fn direct_z3_check() {
    update(|stats| stats.direct_z3_checks_started += 1);
}

pub(super) fn journal_enabled() -> bool {
    std::env::var_os("LLMLANG_CI_CACHE_JOURNAL").is_some()
}

pub(super) fn active() -> bool {
    CURRENT.with_borrow(Option::is_some)
}

pub(super) fn journal(operation: &str, stats: &Value) {
    let Some(path) = std::env::var_os("LLMLANG_CI_CACHE_JOURNAL") else { return };
    let Some(counts) = snapshot() else { return };
    let mut entry = json!({
        "schema": "llmlang-ci-cache-stats/v1", "operation": operation, "cache_stats": stats,
        "history_misses": counts.history_misses,
    });
    super::ci_trace::attach(&mut entry);
    let line = format!("{entry}\n");
    if let Err(error) = OpenOptions::new().create(true).append(true).open(path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
    {
        eprintln!("Cannot record verification cache statistics: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statistics_are_request_scoped_and_certificate_sources_are_separate() {
        const NONE: Option<()> = None;
        generation(true); // outside an operation
        let outer = Scope::start();
        generation(false);
        verdict(Some(()));
        {
            let inner = Scope::start();
            verdict(NONE);
            assert_eq!(inner.report(&Value::Null)["verdicts"],
                       json!({"hits": 0, "misses": 1}));
        }
        generation(true);
        assert_eq!(outer.report(&json!({"state_construction_checks": [
            {"certificate_evidence": {"source": "generated"}},
            {"certificate_evidence": {"source": "replayed"}},
            {"certificate_evidence": {"source": "unchecked"}},
        ]})), json!({
            "generation": {"hits": 1, "misses": 1},
            "verdicts": {"hits": 1, "misses": 0},
            "certificates": {"generated": 1, "replayed": 1},
            "verification_runs": {"package_rows": 0, "local_rows": 0,
                "certificates_rechecked": 0, "solver_checks_avoided": 0,
                "package_solver_checks_avoided": 0, "lookups": {"hits": 0, "misses": 0}},
            "direct_z3_checks_started": 0,
            "generation_disk": {"hits": 0, "misses": 0},
            "boogie_batches_started": 0,
        }));
        drop(outer);
        let next = Scope::start();
        assert_eq!(next.report(&Value::Null)["generation"], json!({"hits": 0, "misses": 0}));
    }

    #[test]
    fn worker_restores_previous_scope_after_failure() {
        let request = Scope::start();
        let task = worker(|| {
            direct_z3_check();
            Err::<(), _>("solver failed")
        });
        std::thread::spawn(move || {
            let previous = Scope::start();
            verdict(Some(()));
            assert_eq!(task(), Err("solver failed"));
            assert_eq!(previous.report(&Value::Null)["direct_z3_checks_started"], 0);
            assert_eq!(previous.report(&Value::Null)["verdicts"]["hits"], 1);
        }).join().unwrap();
        let report = request.report(&Value::Null);
        assert_eq!(report["direct_z3_checks_started"], 1);
        assert_eq!(report["verdicts"]["hits"], 0);
    }

    #[test]
    fn native_cleanup_lookups_are_separate_and_optional() {
        let evidence = json!({"native_cleanup_checks": [
            {"provider_cleanup_proof_hash": "reported-evidence"},
        ]});
        native_cleanup_proof_lookup(true); // outside an operation
        let scope = Scope::start();
        let before = scope.report(&evidence);
        assert!(before.get("native_cleanup_proofs").is_none());

        native_cleanup_proof_lookup(false);
        native_cleanup_proof_lookup(true);
        let mut after = scope.report(&evidence);
        assert_eq!(
            after.as_object_mut().unwrap().remove("native_cleanup_proofs"),
            Some(json!({"hits": 1, "misses": 1})),
        );
        assert_eq!(before, after);
        drop(scope);
        let next = Scope::start();
        assert!(next.report(&evidence).get("native_cleanup_proofs").is_none());
    }

}
