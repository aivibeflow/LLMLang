//! Optional stage boundaries and saved packages for the U135 observer.

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Serialize)]
struct StageMarker {
    stage: &'static str,
    start_ns: u64,
    end_ns: u64,
}

struct MarkerJournal {
    path: PathBuf,
    entries: Vec<StageMarker>,
    boundary_overhead_ns: u128,
}

#[derive(Default)]
pub struct StageMeasurements {
    timings: BTreeMap<String, u128>,
    markers: Option<MarkerJournal>,
    audit_package: Option<PathBuf>,
}

impl StageMeasurements {
    /// Configure the optional observation outputs before the first stage.
    pub fn from_env(stage_count: usize) -> Self {
        let markers = std::env::var_os("LLMLANG_LARGE_SPG_MARKERS").map(|path| {
            assert!(
                cfg!(all(
                    target_os = "linux",
                    target_arch = "x86_64",
                    target_pointer_width = "64"
                )),
                "U135 stage markers require Linux x86-64 LP64"
            );
            MarkerJournal {
                path: path.into(),
                entries: Vec::with_capacity(stage_count),
                boundary_overhead_ns: 0,
            }
        });
        Self {
            markers,
            audit_package: std::env::var_os("LLMLANG_LARGE_SPG_AUDIT_PACKAGE").map(PathBuf::from),
            ..Self::default()
        }
    }

    /// Measure an existing stage in both arms.
    pub fn timed<T>(&mut self, stage: &'static str, run: impl FnOnce() -> T) -> T {
        let marker_start = self.markers.as_mut().map(MarkerJournal::start);
        let start = Instant::now();
        let result = run();
        let elapsed_ns = start.elapsed().as_nanos();
        if let (Some(markers), Some(start_ns)) = (&mut self.markers, marker_start) {
            markers.end(stage, start_ns);
        }
        self.timings.insert(stage.into(), elapsed_ns);
        result
    }

    /// Add a boundary without adding a timing key to the historical control.
    #[allow(dead_code)] // Only the migration integration test uses the added boundary.
    pub fn observed<T>(&mut self, stage: &'static str, run: impl FnOnce() -> T) -> T {
        if self.markers.is_some() {
            self.timed(stage, run)
        } else {
            run()
        }
    }

    /// Flush observations and retain the exact saved package after measurement.
    pub fn finish(self, mut record: Value, source_package: &Path) -> Value {
        record["stages_ns"] = json!(self.timings);
        if let Some(markers) = self.markers {
            markers.write().expect("write stage marker journal");
            record["marker_overhead_ns"] = json!(markers.boundary_overhead_ns);
        }
        if let Some(destination) = self.audit_package {
            copy_package(source_package, &destination)
                .expect("retain saved package for U135 audit");
        }
        record
    }
}

impl MarkerJournal {
    fn start(&mut self) -> u64 {
        let overhead = Instant::now();
        let start_ns = monotonic_ns();
        self.boundary_overhead_ns += overhead.elapsed().as_nanos();
        start_ns
    }

    fn end(&mut self, stage: &'static str, start_ns: u64) {
        let overhead = Instant::now();
        let end_ns = monotonic_ns();
        assert!(
            self.entries.len() < self.entries.capacity(),
            "preallocated stage marker capacity"
        );
        self.entries.push(StageMarker {
            stage,
            start_ns,
            end_ns,
        });
        self.boundary_overhead_ns += overhead.elapsed().as_nanos();
    }

    /// Write one complete, ordered journal to a fresh output file.
    fn write(&self) -> io::Result<()> {
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&self.path)?;
        let mut output = BufWriter::new(file);
        for marker in &self.entries {
            serde_json::to_writer(&mut output, marker)?;
            output.write_all(b"\n")?;
        }
        output.flush()
    }
}

/// Copy the actual persisted bytes, without regenerating a text projection.
fn copy_package(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_package(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), target)?;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unexpected package file type",
            ));
        }
    }
    Ok(())
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_pointer_width = "64"
))]
fn monotonic_ns() -> u64 {
    use std::ffi::c_int;

    #[repr(C)]
    struct Timespec {
        seconds: i64,
        nanoseconds: i64,
    }

    extern "C" {
        fn clock_gettime(clock_id: c_int, time: *mut Timespec) -> c_int;
    }

    const CLOCK_MONOTONIC: c_int = 1;
    let mut time = Timespec {
        seconds: 0,
        nanoseconds: 0,
    };
    // Linux LP64 uses two signed 64-bit fields and writes through this pointer on success.
    let result = unsafe { clock_gettime(CLOCK_MONOTONIC, &mut time) };
    assert_eq!(result, 0, "clock_gettime(CLOCK_MONOTONIC) failed");
    assert!((0..1_000_000_000).contains(&time.nanoseconds));
    u64::try_from(time.seconds)
        .ok()
        .and_then(|seconds| seconds.checked_mul(1_000_000_000))
        .and_then(|seconds_ns| seconds_ns.checked_add(time.nanoseconds as u64))
        .expect("monotonic timestamp fits unsigned 64-bit nanoseconds")
}

#[cfg(not(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_pointer_width = "64"
)))]
fn monotonic_ns() -> u64 {
    unreachable!("U135 stage markers require Linux x86-64 LP64")
}
