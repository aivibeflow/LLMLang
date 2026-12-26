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
    let Some(path) = std::env::var_os("LLMLANG_TIMING_JOURNAL") else {
        return operation();
    };
    let start = monotonic_ns();
    let result = operation();
    let record = json!({
        "category": category,
        "step": name,
        "start_ns": start,
        "elapsed_ns": monotonic_ns() - start,
        "status": if result.is_ok() { "passed" } else { "failed" },
    });
    append(&path, &record);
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
