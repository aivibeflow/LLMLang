use std::fs::OpenOptions;
use std::io::Write;

use rustix::time::{clock_gettime, ClockId};
use serde_json::json;

fn monotonic_ns() -> u64 {
    let time = clock_gettime(ClockId::Monotonic);
    (time.tv_sec as u64) * 1_000_000_000 + (time.tv_nsec as u64)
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
    let line = format!("{record}\n");
    if let Err(error) = OpenOptions::new()
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
    {
        eprintln!("Cannot save timing record: {error}");
    }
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
        if let Err(error) = OpenOptions::new().append(true).open(path)
            .and_then(|mut file| writeln!(file, "{record}"))
        {
            eprintln!("Cannot save timing record: {error}");
        }
    })
}
