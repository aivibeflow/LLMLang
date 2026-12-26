"""Drive and aggregate the large-SPG scale measurements (plan item 135).

The scale fixtures live in the Rust integration suites:

- `draft/build/library/tests/large_spg_scale.rs` — the library surfaces
  (BodyIndex build and rebuild, VersionHash, dependency closure, package
  snapshot save/load and identity resolution) over one deterministic
  unified-profile fixture generator;
- `draft/build/server/tests/large_spg_migration.rs` — the migration surface
  (author a legacy package with N functions, publish it, migrate it through
  the production `Server::migrate_unified_copy`).

This harness runs each suite at the requested scale points (default
100/1000/5000 for the library suite, 100/2000/5000 for the migration suite),
collects the JSON Lines records the suites append to
`LLMLANG_LARGE_SPG_RESULTS`, and aggregates them with the machine
description, the source revision, the tool versions and the exact commands
into the machine-readable data file the research report references.

Every measurement value is a single-run wall-clock observation on one
machine, recorded as a diagnostic; the suites assert correctness only, never
time. Verification stages run the real Boogie/Z3 toolchain, so the harness
sets `DOTNET_ROOT` and `BOOGIE` (overridable through the same environment
variables) before the migration runs.

Usage:

    python3 draft/build/server/tests/large_spg_scale.py [--out PATH]

The default output path is the research data directory
`research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/samples.json`.
"""

import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

SERVER = Path(__file__).resolve().parents[1]
DRAFT = SERVER.parents[1]
REPO = DRAFT.parents[0]
sys.path.insert(0, str(SERVER))

from run_timing import run as timing_run

LIBRARY_SUITE = DRAFT / "build/library/tests/large_spg_scale.rs"
MIGRATION_SUITE = DRAFT / "build/server/tests/large_spg_migration.rs"
DATA_DIRECTORY = REPO / "research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01"
DEFAULT_LIBRARY_POINTS = (100, 1000, 5000)
DEFAULT_MIGRATION_POINTS = (100, 2000, 5000)


def machine_description() -> dict:
    cpu_model = ""
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        if line.startswith("model name"):
            cpu_model = line.split(":", 1)[1].strip()
            break
    memory_kib = 0
    for line in Path("/proc/meminfo").read_text().splitlines():
        if line.startswith("MemTotal"):
            memory_kib = int(line.split()[1])
            break
    def version(command):
        result = subprocess.run(command, capture_output=True, text=True)
        return (result.stdout + result.stderr).strip().splitlines()[0]
    return {
        "host": platform.node(),
        "kernel": platform.release(),
        "cpu_model": cpu_model,
        "cpu_count": os.cpu_count(),
        "memory_kib": memory_kib,
        "rustc": version(["rustc", "--version"]),
        "cargo": version(["cargo", "--version"]),
        "python": sys.version.split()[0],
    }


def source_revision() -> str:
    result = subprocess.run(
        ["git", "-C", str(REPO), "rev-parse", "HEAD"], capture_output=True, text=True,
    )
    return result.stdout.strip()


def cargo_environment() -> dict:
    environment = dict(os.environ)
    # The scale runs build with cargo; make sure cargo is reachable even when
    # the caller's PATH misses the rustup tool directory.
    cargo_home = Path.home() / ".cargo/bin"
    if cargo_home.is_dir():
        environment["PATH"] = f"{cargo_home}:{environment.get('PATH', '')}"
    # The verification stage of the migration run needs the pinned Boogie
    # toolchain; keep caller-provided values if they are already set.
    environment.setdefault("DOTNET_ROOT", str(Path.home() / ".dotnet"))
    environment.setdefault("BOOGIE", str(Path.home() / ".dotnet/tools/boogie"))
    return environment


def run_suite(manifest: Path, test: str, scale_point: int, seed: int, revision: str) -> dict:
    descriptor, results_name = tempfile.mkstemp(prefix=f"large-spg-scale-{test}-{scale_point}-", suffix=".jsonl")
    os.close(descriptor)
    results = Path(results_name)
    environment = cargo_environment() | {
        "LLMLANG_LARGE_SPG_N": str(scale_point),
        "LLMLANG_LARGE_SPG_SEED": str(seed),
        "LLMLANG_LARGE_SPG_REVISION": revision,
        "LLMLANG_LARGE_SPG_RESULTS": str(results),
    }
    command = [
        "cargo", "test", "--locked", "--release",
        "--manifest-path", str(manifest.relative_to(REPO)),
        "--test", test, "--", "--ignored",
    ]
    if test == "large_spg_scale":
        # The independent storage boundary check has no timing journal.
        command.extend(["--exact", "large_spg_scale_surfaces"])
    completed = subprocess.run(command, env=environment, capture_output=True, text=True)
    output = completed.stdout + completed.stderr
    if completed.returncode != 0 or "test result: ok" not in output:
        raise SystemExit(
            f"the {test} scale run at N={scale_point} failed "
            f"(exit {completed.returncode}):\n{output[-4000:]}"
        )
    records = [json.loads(line) for line in results.read_text().splitlines() if line.strip()]
    if len(records) != 1:
        raise SystemExit(f"the {test} scale run at N={scale_point} journaled {len(records)} records")
    record = records[0]
    record["command"] = " ".join(command)
    results.unlink(missing_ok=True)
    return record


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=int, nargs="+", default=list(DEFAULT_LIBRARY_POINTS),
                        help="the scale points of the library suite")
    parser.add_argument("--migration", type=int, nargs="+", default=list(DEFAULT_MIGRATION_POINTS),
                        help="the scale points of the migration suite")
    parser.add_argument("--seed", type=int, default=0, help="the deterministic fixture seed")
    parser.add_argument("--out", type=Path, default=DATA_DIRECTORY / "samples.json",
                        help="the aggregated machine-readable data file")
    parser.add_argument("--skip-library", action="store_true", help="run only the migration suite")
    parser.add_argument("--skip-migration", action="store_true", help="run only the library suite")
    arguments = parser.parse_args()

    revision = source_revision()
    samples = []
    if not arguments.skip_library:
        for point in arguments.library:
            # The library suite needs no verifier; the timing journal wrapper
            # keeps the run visible in the LLMLANG_TIMING_JOURNAL diagnostics.
            with timing_run("large-spg-library"):
                samples.append(run_suite(
                    DRAFT / "build/library/Cargo.toml", "large_spg_scale", point, arguments.seed, revision,
                ))
            print(f"library N={point}: journaled", flush=True)
    if not arguments.skip_migration:
        for point in arguments.migration:
            with timing_run("large-spg-migration"):
                samples.append(run_suite(
                    DRAFT / "build/server/Cargo.toml", "large_spg_migration", point, arguments.seed, revision,
                ))
            print(f"migration N={point}: journaled", flush=True)

    document = {
        "schema": 1,
        "study": "ADR-073-075-LARGE-SPG-SCALE-01",
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "revision": revision,
        "parameters": {
            "library_points": arguments.library,
            "migration_points": arguments.migration,
            "seed": arguments.seed,
            "run_profile": "cargo test --locked --release",
            "measurement": "single-run wall-clock stage timings and process peak RSS, "
                           "journaled by the suites as diagnostics; correctness-only asserts",
        },
        "machine": machine_description(),
        "samples": samples,
    }
    arguments.out.parent.mkdir(parents=True, exist_ok=True)
    arguments.out.write_text(json.dumps(document, indent=2) + "\n")
    print(f"aggregated {len(samples)} samples into {arguments.out}")


if __name__ == "__main__":
    main()
