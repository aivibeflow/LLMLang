//! Per-attempt measurements. No timing is part of a query or a proof identity.
use llmlang_spg::VerificationCertificate;
use rustix::time::{clock_gettime_dynamic, ClockId, DynamicClockId};
use serde_json::{json, Value};

pub(crate) const FIELDS: [&str; 3] = ["certificate_size_bytes", "solver_cpu_ns", "certificate_cpu_ns"];

const CPU_FIELDS: [&str; 2] = ["solver_cpu_ns", "certificate_cpu_ns"];

/// A reused proof or a deterministic artifact did not perform the measured work.
pub(crate) fn discard_cpu(fields: &mut serde_json::Map<String, Value>) {
    for field in CPU_FIELDS {
        fields.remove(field);
    }
}

pub(crate) fn thread_cpu_ns() -> Option<u64> {
    let time = clock_gettime_dynamic(DynamicClockId::Known(ClockId::ThreadCPUTime)).ok()?;
    u64::try_from(time.tv_sec).ok()?.checked_mul(1_000_000_000)?
        .checked_add(u64::try_from(time.tv_nsec).ok()?)
}

pub(crate) fn elapsed(start: Option<u64>) -> Option<u64> {
    thread_cpu_ns()?.checked_sub(start?)
}

pub(crate) fn solver(report: &mut Value, cpu_ns: Option<u64>) {
    if let Some(ns) = cpu_ns {
        report["solver_cpu_ns"] = json!(ns.to_string());
    }
}

pub(crate) fn certificate(report: &mut Value, size: usize, cpu_ns: Option<u64>) {
    report["certificate_size_bytes"] = json!(size.to_string());
    if let Some(ns) = cpu_ns {
        report["certificate_cpu_ns"] = json!(ns.to_string());
    }
}

fn decimal(value: &Value) -> Option<u64> {
    let s = value.as_str()?;
    s.parse::<u64>().ok().filter(|n| n.to_string() == s)
}

pub(crate) fn valid(row: &Value) -> bool {
    FIELDS.iter().all(|key| row.get(key).is_none_or(|value| decimal(value).is_some()))
}

/// A direct job can only measure work performed by this invocation.
/// Stored run rows use `valid` because they retain the original measurements.
pub(crate) fn valid_job(job: &Value) -> bool {
    valid(job)
        && (job["solver_check"] == true || CPU_FIELDS.iter().all(|key| job.get(key).is_none()))
        && (job.get("certificate_cpu_ns").is_none()
            || job["certificate_evidence"]["source"] == "generated")
}

// Reconstruct the entire deterministic receipt, including payload length.
// Only the CPU readings of an actual solver/issuance attempt can vary.
pub(crate) fn matches(mut expected: Value, actual: &Value) -> bool {
    if !valid_job(actual) {
        return false;
    }
    for field in CPU_FIELDS {
        expected.as_object_mut().unwrap().remove(field);
        if let Some(value) = actual.get(field) {
            expected[field] = value.clone();
        }
    }
    expected == *actual
}

#[derive(Default, Copy, Clone)]
pub(super) struct Metrics {
    size: Option<u64>,
    solver: Option<u64>,
    generation: Option<u64>,
}

impl Metrics {
    pub fn from_check(check: &Value) -> Self {
        Self {
            size: decimal(&check["certificate_size_bytes"]),
            solver: decimal(&check["solver_cpu_ns"]),
            generation: decimal(&check["certificate_cpu_ns"]),
        }
    }

    pub fn inline(self, format: &str, payload: &[u8]) -> llmlang_spg::Result<Option<VerificationCertificate>> {
        VerificationCertificate::for_measured_run(format, payload, self.solver, self.generation)
    }

    pub fn retains(self, proof: &VerificationCertificate) -> bool {
        VerificationCertificate::fits_measured_size(proof.payload().len(), self.solver, self.generation)
    }

    pub fn write(self, row: &mut Value) {
        solver(row, self.solver);
        if let Some(size) = self.size {
            row["certificate_size_bytes"] = json!(size.to_string());
        }
        if let Some(ns) = self.generation {
            row["certificate_cpu_ns"] = json!(ns.to_string());
        }
    }
}
