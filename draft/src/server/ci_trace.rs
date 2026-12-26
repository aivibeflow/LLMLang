//! Diagnostic observations only. No reader on any proof or publication path.
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::sync::OnceLock;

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

#[inline]
pub(super) fn backend(count: impl FnOnce(&mut Backend)) {
    BACKEND.with_borrow_mut(|active| {
        if let Some(detail) = active {
            count(detail);
        }
    });
}

thread_local! {
    static BACKEND: RefCell<Option<Box<Backend>>> = const { RefCell::new(None) };
    static ACTIVE: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

pub(super) struct Scope(Option<Trace>, Option<Box<Backend>>);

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
        Self(ACTIVE.replace(trace), BACKEND.replace(enabled.then(Box::default)))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.set(self.0.take());
        BACKEND.set(self.1.take());
    }
}

pub(super) fn record(make: impl FnOnce() -> Option<Event>) {
    ACTIVE.with_borrow_mut(|active| {
        let Some(trace) = active else { return };
        if trace.events.len() >= LIMIT {
            trace.dropped += 1;
        } else if let Some(event) = make() {
            trace.events.push(event);
        } else {
            trace.unavailable += 1;
        }
    });
}

pub(super) fn attach(entry: &mut Value) {
    BACKEND.with_borrow(|active| {
        if let Some(detail) = active {
            if let Ok(value) = serde_json::to_value(detail) {
                entry["backend"] = value;
            }
        }
    });
    ACTIVE.with_borrow(|active| {
        if let Some(trace) = active {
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
    fn backend_is_lazy_scoped_and_independent_of_identity_events() {
        backend(|_| panic!("disabled instrumentation ran"));
        let mut entry = serde_json::json!({});
        attach(&mut entry);
        assert!(entry.get("backend").is_none());
        let _outer = Scope(ACTIVE.replace(None), BACKEND.replace(Some(Box::default())));
        backend(|b| b.receipt_full += 1);
        {
            let _disabled = Scope(ACTIVE.replace(None), BACKEND.replace(None));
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
