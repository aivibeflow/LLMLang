//! Diagnostic observations only. No reader on any proof or publication path.
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::sync::{Arc, Mutex, OnceLock};

const LIMIT: usize = 32;

#[derive(Serialize)]
pub(super) struct Event {
    route: &'static str,
    obligation: String,
    context: String,
    toolchain: String,
    decision: &'static str,
    outcome: &'static str,
}

impl Event {
    pub fn new(
        route: &'static str,
        identity: (String, String),
        toolchain: String,
        decision: &'static str,
        outcome: &'static str,
    ) -> Self {
        Self {
            route,
            obligation: identity.0,
            context: identity.1,
            toolchain,
            decision,
            outcome,
        }
    }
}

// Serialize into the digest directly. Never retain a second copy of a solver input.
pub(super) fn digest(value: &impl Serialize) -> Option<String> {
    let mut hash = Sha256::new();
    serde_json::to_writer(&mut hash, value).ok()?;
    Some(format!("{:x}", hash.finalize()))
}

pub(super) fn status(row: &Value) -> &'static str {
    match row["status"].as_str() {
        Some("VERIFIED") => "verified",
        Some("REJECTED") => "rejected",
        Some("UNKNOWN") => "unknown",
        _ => "other",
    }
}

#[derive(Serialize)]
struct Trace {
    intent: &'static str,
    workspace: Option<String>,
    events: Vec<Event>,
    dropped: u64,
    unavailable: u64,
}

// Independent of the optional bounded identity trace. Allocated only for
// journalled operations, with no event strings or solver input retained.
#[derive(Default, Serialize)]
pub(super) struct Backend {
    pub prepared_hits: u64,
    pub prepared_misses: u64,
    pub missing_backend: u64,
    pub boogie_version_started: u64,
    pub z3_version_started: u64,
    pub version_reused: u64,
    pub fingerprint_reused: u64,
    pub fingerprint_derived: u64,
    pub receipt_full: u64,
    pub receipt_partial: u64,
    pub receipt_miss: u64,
    pub receipt_unavailable: u64,
    pub procedures_restored: u64,
    pub procedures_fresh: u64,
    pub scalar_batches_requested: u64,
    pub refinement_batches_requested: u64,
    pub batch_process_complete: u64,
    pub z3_sat: u64,
    pub z3_unsat: u64,
    pub z3_unknown: u64,
    pub z3_error: u64,
    pub package_certificates: u64,
    pub local_certificates: u64,
    pub local_verdicts: u64,
}

#[derive(Default)]
struct Journal {
    backend: Backend,
    trace: Option<Trace>,
}

type Shared = Option<Arc<Mutex<Journal>>>;

thread_local! {
    static ACTIVE: RefCell<Shared> = const { RefCell::new(None) };
}

fn with_journal<T>(f: impl FnOnce(&mut Journal) -> T) -> Option<T> {
    ACTIVE.with_borrow(|active| {
        let mut journal = active.as_ref()?.lock().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut journal))
    })
}

pub(super) fn backend(count: impl FnOnce(&mut Backend)) {
    with_journal(|journal| count(&mut journal.backend));
}

/// Share one event limit and one backend summary across the entire request.
pub(super) fn worker<T>(operation: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let journal = ACTIVE.with_borrow(Clone::clone);
    move || {
        let _scope = Scope(ACTIVE.replace(journal));
        operation()
    }
}

pub(super) struct Scope(Shared);

impl Scope {
    pub fn start(workspace: Option<&str>) -> Self {
        let enabled = super::cache_stats::journal_enabled();
        let trace = enabled
            .then(|| {
                let intent = match std::env::var("LLMLANG_CI_CACHE_TRACE").as_deref() {
                    Ok("0") => return None,
                    Ok("cold") => "cold",
                    Ok("negative") => "negative",
                    _ => "unspecified",
                };
                // IDs are local to the daemon and can repeat in fresh processes.
                static INSTANCE: OnceLock<(u32, std::time::SystemTime)> = OnceLock::new();
                let instance =
                    INSTANCE.get_or_init(|| (std::process::id(), std::time::SystemTime::now()));
                Some(Trace {
                    intent,
                    workspace: workspace.and_then(|id| digest(&(instance, id))),
                    events: Vec::new(),
                    dropped: 0,
                    unavailable: 0,
                })
            })
            .flatten();
        Self::install(enabled.then(|| Journal { trace, ..Journal::default() }))
    }

    fn install(journal: Option<Journal>) -> Self {
        Self(ACTIVE.replace(journal.map(|state| Arc::new(Mutex::new(state)))))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.set(self.0.take());
    }
}

pub(super) fn record(make: impl FnOnce() -> Option<Event>) {
    with_journal(|journal| {
        let Some(trace) = &mut journal.trace else { return };
        if trace.events.len() >= LIMIT {
            trace.dropped += 1;
        } else if let Some(event) = make() {
            trace.events.push(event);
        } else {
            trace.unavailable += 1;
        }
    });
}

/// Reuse only the already pseudonymized cache-trace workspace, when present.
/// This groups repeat calls within one daemon, not individual requests.
pub(super) fn workspace_digest() -> Option<String> {
    with_journal(|journal| journal.trace.as_ref()?.workspace.clone()).flatten()
}

pub(super) fn attach(entry: &mut Value) {
    with_journal(|journal| {
        if let Ok(value) = serde_json::to_value(&journal.backend) {
            entry["backend"] = value;
        }
        if let Some(trace) = &journal.trace {
            if let Ok(value) = serde_json::to_value(trace) {
                entry["trace"] = value;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_reads_only_the_active_workspace_digest() {
        assert!(workspace_digest().is_none());
        let hash = digest(&"local-test-workspace").unwrap();
        let trace = Trace {
            intent: "cold", workspace: Some(hash.clone()), events: vec![], dropped: 0, unavailable: 0,
        };
        let scope = Scope::install(Some(Journal { trace: Some(trace), ..Journal::default() }));
        assert_eq!(workspace_digest(), Some(hash));
        drop(scope);
        assert!(workspace_digest().is_none());
    }

    #[test]
    fn solver_workers_share_request_counters_and_one_bounded_trace() {
        use crate::cache_stats;

        let stats = cache_stats::Scope::start();
        let trace = Trace {
            intent: "cold", workspace: Some("digest".into()), events: vec![], dropped: 0, unavailable: 0,
        };
        let _scope = Scope::install(Some(Journal { trace: Some(trace), ..Journal::default() }));
        std::thread::scope(|threads| {
            for _ in 0..4 {
                threads.spawn(cache_stats::worker(|| {
                    assert_eq!(workspace_digest().as_deref(), Some("digest"));
                    for _ in 0..LIMIT {
                        cache_stats::direct_z3_check();
                        cache_stats::verdict(Some(()));
                        backend(|b| b.z3_unsat += 1);
                        record(|| Some(Event::new("z3", ("job".into(), "ctx".into()),
                                                  "solver".into(), "started", "unsat")));
                    }
                }));
            }
        });
        let stats = stats.report(&Value::Null);
        let mut entry = serde_json::json!({});
        attach(&mut entry);
        assert_eq!(stats["direct_z3_checks_started"], 4 * LIMIT);
        assert_eq!(stats["verdicts"]["hits"], 4 * LIMIT);
        assert_eq!(entry["backend"]["z3_unsat"], 4 * LIMIT);
        assert_eq!(entry["trace"]["events"].as_array().unwrap().len(), LIMIT);
        assert_eq!(entry["trace"]["dropped"], 3 * LIMIT);
    }

    #[test]
    fn backend_is_lazy_scoped_and_independent_of_identity_events() {
        backend(|_| panic!("disabled instrumentation ran"));
        let mut entry = serde_json::json!({});
        attach(&mut entry);
        assert!(entry.get("backend").is_none());
        let _outer = Scope::install(Some(Journal::default()));
        backend(|b| b.receipt_full += 1);
        {
            let _disabled = Scope::install(None);
            backend(|_| panic!("nested disabled instrumentation ran"));
        }
        backend(|b| b.receipt_full += 1);
        attach(&mut entry);
        assert_eq!(entry["backend"]["receipt_full"], 2);
        assert!(entry.get("trace").is_none());
        drop(_outer);
        backend(|_| panic!("stale journal scope"));
    }
}
