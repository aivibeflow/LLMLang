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

thread_local! {
    static ACTIVE: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

pub(super) struct Scope(Option<Trace>);

impl Scope {
    pub fn start(workspace: Option<&str>) -> Self {
        let trace = super::cache_stats::journal_enabled()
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
        Self(ACTIVE.replace(trace))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.set(self.0.take());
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
    ACTIVE.with_borrow(|active| {
        if let Some(trace) = active {
            if let Ok(value) = serde_json::to_value(trace) {
                entry["trace"] = value;
            }
        }
    });
}
