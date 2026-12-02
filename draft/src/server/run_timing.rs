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
