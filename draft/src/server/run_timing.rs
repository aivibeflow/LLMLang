use std::fs::OpenOptions;
use std::io::Write;

use rustix::time::{clock_gettime, ClockId};
use serde_json::{json, Value};

fn monotonic_ns() -> u64 {
    let time = clock_gettime(ClockId::Monotonic);
    (time.tv_sec as u64) * 1_000_000_000 + (time.tv_nsec as u64)
}

fn append(path: &std::ffi::OsStr, record: &Value) {
    // Format before appending. Streaming a Value through writeln! allows other
    // threads and processes to insert records between JSON tokens.
    let line = format!("{record}\n");
    if let Err(error) = OpenOptions::new()
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
    {
        eprintln!("Cannot save timing record: {error}");
    }
}

pub(super) fn measure<T, E>(
    category: &str,
    name: &str,
    operation: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    measure_to(
        std::env::var_os("LLMLANG_TIMING_JOURNAL").as_deref(),
        category,
        name,
        operation,
        |_, _| {},
    )
}

// Keep the existing operation status separate from the verification result.
// Only inspect the boolean explicitly returned by this phase. In particular,
// an error's diagnostic payload is not a successful response.
pub(super) fn verification<T>(
    name: &'static str,
    operation: impl FnOnce() -> super::Result<T>,
    response: fn(&T) -> &Value,
) -> super::Result<T> {
    verification_to(
        std::env::var_os("LLMLANG_TIMING_JOURNAL").as_deref(),
        name,
        operation,
        response,
    )
}

fn verification_to<T>(
    path: Option<&std::ffi::OsStr>,
    name: &'static str,
    operation: impl FnOnce() -> super::Result<T>,
    response: fn(&T) -> &Value,
) -> super::Result<T> {
    measure_to(path, "mcp-stage", name, operation, |record, result| {
        let ok = result
            .as_ref()
            .ok()
            .and_then(|value| response(value)["report"]["ok"].as_bool());
        record["verification_ok"] = json!(ok);
        if let Some(digest) = super::ci_trace::workspace_digest() {
            record["workspace_digest"] = Value::String(digest);
        }
    })
}

fn measure_to<T, E>(
    path: Option<&std::ffi::OsStr>,
    category: &str,
    name: &str,
    operation: impl FnOnce() -> Result<T, E>,
    annotate: impl FnOnce(&mut Value, &Result<T, E>),
) -> Result<T, E> {
    let Some(path) = path else {
        return operation();
    };
    let start = monotonic_ns();
    let result = operation();
    let mut record = json!({
        "category": category,
        "step": name,
        "start_ns": start,
        "elapsed_ns": monotonic_ns() - start,
        "status": if result.is_ok() { "passed" } else { "failed" },
    });
    annotate(&mut record, &result);
    append(path, &record);
    result
}

/// One aggregate event per library metric keeps per-row I/O out of the
/// measured path. Individual stage timings may include nested operations.
pub(super) fn record_checks<T>(operation: impl FnOnce() -> T) -> T {
    let path = std::env::var_os("LLMLANG_TIMING_JOURNAL");
    let start = path.as_ref().map(|_| monotonic_ns());
    llmlang_spg::with_record_checks(path.is_some(), operation, |step, count, elapsed_ns| {
        let Some(path) = &path else { return };
        let record = json!({
            "category": "storage", "step": step, "count": count,
            "start_ns": start, "elapsed_ns": elapsed_ns, "status": "aggregate",
        });
        append(path, &record);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verification_reports_request_and_verdict_independently() {
        let journal = tempfile::NamedTempFile::new().unwrap();
        let path = Some(journal.path().as_os_str());
        let step = "verify_workspace/request";
        for value in [json!(true), json!(false), Value::Null, json!("true")] {
            let reply = json!({"report":{"ok":value},"workspace_id":"private","message":"private"});
            let returned = verification_to(path, step, || Ok(reply.clone()), |v| v).unwrap();
            assert_eq!(returned, reply);
        }
        assert_eq!(verification_to(path, step, || Ok(json!({})), |v| v).unwrap(), json!({}));
        let error = crate::ServerError::new("VerificationFailed", "private")
            .with_verification(json!({"report":{"ok":false}}));
        let returned = verification_to(path, step, || Err(error), |v: &Value| v).unwrap_err();
        assert_eq!(returned.message, "private");
        assert_eq!(returned.verification.unwrap()["report"]["ok"], false);
        let log = std::fs::read_to_string(journal.path()).unwrap();
        assert!(!log.contains("private"));
        let rows: Vec<Value> = log
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 6);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row["category"], "mcp-stage");
            assert_eq!(row["step"], step);
            assert!(row["start_ns"].is_u64() && row["elapsed_ns"].is_u64());
            assert_eq!(row["status"], if i == 5 { "failed" } else { "passed" });
            assert_eq!(
                row.get("verification_ok"),
                Some(&json!([true, false, null, null, null, null])[i])
            );
            assert!(row.get("workspace_digest").is_none());
        }
    }

    #[test]
    fn disabled_journal_does_not_inspect_the_response() {
        let result = verification_to(None, "verify_workspace/request", || Ok(7), |_| panic!());
        assert_eq!(result.unwrap(), 7);
    }

    #[test]
    fn concurrent_appends_preserve_every_record() {
        let journal = tempfile::NamedTempFile::new().unwrap();
        let path = journal.path().as_os_str();
        std::thread::scope(|scope| {
            for worker in 0..4 {
                scope.spawn(move || {
                    for sequence in 0..64 {
                        append(path, &json!([worker, sequence, "escaped\nstep"]));
                    }
                });
            }
        });

        let data = std::fs::read_to_string(journal.path()).unwrap();
        assert!(data.ends_with('\n'));
        let mut rows: Vec<(usize, usize, String)> = data.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        rows.sort();
        let expected: Vec<_> = (0..4)
            .flat_map(|worker| (0..64).map(move |sequence| (worker, sequence, "escaped\nstep".to_owned())))
            .collect();
        assert_eq!(rows, expected);
    }
}
