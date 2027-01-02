"""Build and check the same bounded quote workload through four native toolchains."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
QUALIFICATION = HERE.parent / "T04-NATIVE-QUALIFICATION-01"
ROOT = HERE.parents[3]
sys.path.insert(0, str(QUALIFICATION))
from run import EXACT, apply_request, helper_body, local, public_function, scope, server, shutdown_suite_daemons

BASELINE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TARGET = "linux-x86_64"
PROFILES = ("llmlang", "c++", "rust", "go")
RATES = (100, 105)
PER_RUN = 3 * (40001 * 2 + 2001 * 20 * 2)


def digest(path):
    """Hash an exact source, executable or built library."""
    return sha256(path.read_bytes()).hexdigest()


def command(argv, cwd, env=None):
    """Capture tool diagnostics while bounding any individual native operation."""
    return subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True,
                          timeout=150, check=True).stdout


def measured(function, *args):
    """Measure the wall time of one well-defined stage."""
    start = perf_counter_ns()
    result = function(*args)
    return result, perf_counter_ns() - start


def llmlang_build(client, run_id, ordinary):
    """Author, verify and lower the exact authored T04-compatible C ABI."""
    package = client.call("create_package", {"name": run_id, "language_version": "2.5.8.1.1"})
    contract = tuple(re.sub(r"\b100\b", str(ordinary), clause).replace("1212", str(ordinary * 12 + 12))
                     for clause in EXACT)
    body = re.sub(r"\b100\b", str(ordinary), helper_body("reference"))
    helper_change = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": [
            {"kind": "requires", "predicate": "0 <= gross <= 40000"},
            *({"kind": "ensures", "predicate": clause} for clause in contract),
        ]},
        *public_function("rebate", "(gross: I64, member: Bool) -> I64", body, local("goal")),
    ]

    def author():
        helper = client.call("apply_change_set", apply_request(
            package["workspace_id"], package["revision"], "helper", helper_change
        ))
        hashes = helper["identities"]
        quote = f'{{ let gross = unit * quantity; return gross - call("{hashes["rebate"]}", "{hashes["goal"]}", gross, member); }}'
        caller_change = [
            {"op": "put_contract", "id": "quote_domain", "rules": [
                {"kind": "requires", "predicate": "0 <= unit <= 2000 and 1 <= quantity <= 20"},
            ]},
            *public_function("quote", "(unit: I64, quantity: I64, member: Bool) -> I64",
                             quote, local("quote_domain")),
        ]
        return client.call("apply_change_set", apply_request(
            helper["workspace_id"], helper["revision"], "caller", caller_change
        ))

    work, author_ns = measured(author)
    commit, commit_ns = measured(client.call, "commit_workspace", scope(work))
    built, build_ns = measured(client.call, "build_package", {
        "snapshot_id": commit["snapshot_id"], "target": TARGET, "artifact_kind": "c_shared", "optimize": True,
    })
    return Path(built["artifact"]), {
        "author_ns": author_ns, "verify_and_commit_ns": commit_ns, "build_ns": build_ns,
        "snapshot": commit["snapshot_id"],
    }


def source_template(scratch, extension, ordinary):
    """Instantiate only the predeclared ordinary-rebate constant."""
    template = (HERE / f"quote.{extension}.in").read_text()
    source = scratch / f"quote.{extension}"
    assert template.count("@STANDARD_REBATE@") == 1
    source.write_text(template.replace("@STANDARD_REBATE@", str(ordinary)))
    return source


def external_build(profile, tools, scratch, ordinary, env):
    """Build comparable shared objects through the normal native drivers."""
    artifact = scratch / "quote.so"
    if profile == "c++":
        args = [tools["c++"], "-std=c++17", "-O2", "-shared", "-fPIC",
                f"-DSTANDARD_REBATE={ordinary}", HERE / "quote.cc", "-o", artifact]
    elif profile == "rust":
        args = [tools["rust"], "--crate-type", "cdylib", "--edition", "2021", "-C", "opt-level=2",
                source_template(scratch, "rs", ordinary), "-o", artifact]
    else:
        args = [tools["go"], "build", "-trimpath", "-buildmode=c-shared",
                "-o", artifact, source_template(scratch, "go", ordinary)]
    _, build_ns = measured(command, args, scratch, env)
    return artifact, {"build_ns": build_ns}


def checksums(ordinary):
    """Derive the benchmark's two sums independently from admitted input tuples."""
    def wanted(gross, member):
        standard = ordinary if gross >= 1000 else 0
        return max(standard, min(gross // 12, 250)) if member else standard
    helper = sum(wanted(gross, member) for gross in range(40001) for member in (False, True))
    quotes = sum((gross := unit * quantity) - wanted(gross, member)
                 for unit in range(2001) for quantity in range(1, 21) for member in (False, True))
    return 3 * (helper + quotes)


def run(client, options, scratch):
    """Check behavior in fresh C processes and interleave native build profiles."""
    env = {**os.environ, "CGO_ENABLED": "1", "GOENV": "off", "GOFLAGS": "", "GOWORK": "off",
           "GOTOOLCHAIN": "local", "GOMAXPROCS": "1", "CC": str(options.cc),
           "GOCACHE": str(scratch / "go-cache"), "GOPATH": str(scratch / "go-path"), "GOPROXY": "off"}
    tools = {"c++": options.cxx, "rust": options.rustc, "go": options.go}
    harness = scratch / "verify"
    command([options.cc, "-std=c17", "-O2", HERE / "audit.c", "-o", harness, "-ldl"], scratch)
    initial = scratch / "warmup"
    initial.mkdir()
    first, cold = external_build("go", tools, initial, RATES[0], env)
    expected = {ordinary: checksums(ordinary) for ordinary in RATES}
    assert json.loads(command([harness, first, str(RATES[0])], initial))["checksum"] == expected[RATES[0]]

    rows = []
    for trial in range(options.repetitions):
        for offset, ordinary in enumerate(RATES[::1 if trial % 2 == 0 else -1]):
            start = (trial + offset) % len(PROFILES)
            for profile in PROFILES[start:] + PROFILES[:start]:
                name = f"quote_{trial}_{ordinary}_{profile.replace('+', 'p')}"
                directory = scratch / name
                directory.mkdir()
                if profile == "llmlang":
                    artifact, stages = llmlang_build(client, name, ordinary)
                else:
                    artifact, stages = external_build(profile, tools, directory, ordinary, env)
                observed = json.loads(command([harness, artifact, str(ordinary)], directory))
                assert observed["checked"] == PER_RUN and observed["checksum"] == expected[ordinary]
                rows.append({"trial": trial, "ordinary_rebate": ordinary, "profile": profile, **stages,
                             "artifact_sha256": digest(artifact), "artifact_bytes": artifact.stat().st_size,
                             "native": observed})
    summaries = {profile: {
        "median_build_ms": median(row["build_ns"] for row in rows if row["profile"] == profile) / 1_000_000,
        "median_ns_per_checked_call": median(row["native"]["elapsed_ns"] for row in rows
                                             if row["profile"] == profile) / PER_RUN,
        "median_shared_object_bytes": median(row["artifact_bytes"] for row in rows if row["profile"] == profile),
    } for profile in PROFILES}
    return {"go_first_build_ns": cold["build_ns"], "checksums": expected, "calls_per_sample": PER_RUN,
            "samples": rows, "summary": summaries}


def main():
    """Record all stages, tool versions, artifact sizes and timing durations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "cc", "cxx", "rustc", "go"):
        parser.add_argument(f"--{name}", required=True, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--repetitions", type=int, default=7)
    options = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-matched-abi-") as location:
        scratch = Path(location)
        try:
            with server(options.server, scratch / "server") as client:
                outcome = run(client, options, scratch)
        finally:
            shutdown_suite_daemons()
    versions = {name: command([getattr(options, name), "version" if name == "go" else "--version"], HERE).splitlines()[0]
                for name in ("go", "rustc", "cc", "cxx")}
    sources = (Path(__file__), HERE / "audit.c", HERE / "quote.cc", HERE / "quote.rs.in", HERE / "quote.go.in",
               QUALIFICATION / "run.py")
    print(json.dumps({
        "baseline": BASELINE, "target": TARGET, "server_sha256": digest(options.server),
        "versions": versions, "python": platform.python_version(),
        "kernel": platform.release(), "cpus": sorted(os.sched_getaffinity(0)),
        "repetitions_per_rate_and_profile": options.repetitions,
        "source_sha256": {str(path.relative_to(ROOT)): digest(path) for path in sources},
        **outcome,
    }, indent=2))


if __name__ == "__main__":
    main()
