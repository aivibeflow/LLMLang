"""Replay exact shipped examples beside experimental LLVM arithmetic boundaries."""

import argparse
from hashlib import file_digest, sha1, sha256
import json
import os
from pathlib import Path
import platform
from random import Random
import re
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from types import SimpleNamespace
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PREVIOUS = HERE.parent / "SHARED-LLVM-MODES-01"
PREREG = json.loads((HERE / "criteria.json").read_text())
COHORT = PREREG["cohort"]
PACKAGES = COHORT["dependencies"] + COHORT["shipped"]
TASKS = [f"examples/{Path(path).name}.md" for path in COHORT["shipped"]]
TARGET = "linux-x86_64"
PIN = "392073a00dc38b816ed86e3ba59c2dc0d38447de"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_DIGEST = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
BOUNDS = -(2**63), 2**63 - 1


def command(args):
    """Read a small bounded command's output."""
    return subprocess.check_output(args, timeout=45)


def file_identity(path):
    """Preserve binary size and digest without loading large binaries."""
    with path.open("rb") as stream:
        return {"bytes": path.stat().st_size, "sha256": file_digest(stream, "sha256").hexdigest()}


def pinned_inputs(repo):
    """Check the exact tracked inventory and independently recompute Git blob IDs."""
    subjects = {}
    for name in PACKAGES + TASKS:
        path = repo / name
        files = command(["git", "-C", repo, "ls-tree", "-rz", PIN, "--", name]).split(b"\0")[:-1]
        assert files, name
        rows = []
        for entry in files:
            header, relative = entry.decode().split("\t")
            mode, kind, oid = header.split()
            assert mode == "100644" and kind == "blob", entry
            target = repo / relative
            assert target.is_file() and not target.is_symlink(), relative
            data = target.read_bytes()
            actual = sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
            assert actual == oid, (relative, actual, oid)
            rows.append([relative, oid, sha256(data).hexdigest(), len(data)])
        if path.is_dir():
            assert {str(file.relative_to(repo)) for file in path.rglob("*") if file.is_file()} == {
                row[0] for row in rows}, name
        subjects[name] = {"files": len(rows), "bytes": sum(row[3] for row in rows),
                          "roster_sha256": sha256(json.dumps(rows, separators=(",", ":")).encode()).hexdigest()}
        if name in PACKAGES:
            subjects[name]["snapshot_id"] = json.loads((path / "package.json").read_text())["snapshot_id"]
    return subjects


def expected(name, text):
    """Derive the process outcome with Python integers and an independent parser."""
    if name == "0001-hello-world":
        return 0, b"Hello, world!\n", b""
    tokens = re.findall(r"[^ \t\r]+", text.partition("\n")[0])
    invalid = 1, b"", b"invalid input\n"
    if len(tokens) != 3:
        return invalid
    left, operator, right = tokens
    if operator not in ("+", "-", "*", "/") or any(
            re.fullmatch(r"[+-]?[0-9]+", word) is None for word in (left, right)):
        return invalid
    a, b = int(left), int(right)
    if not all(BOUNDS[0] <= value <= BOUNDS[1] for value in (a, b)):
        return invalid
    if operator == "+":
        result = a + b
    elif operator == "-":
        result = a - b
    elif operator == "*":
        result = a * b
    else:
        if b == 0:
            return 1, b"", b"division by zero\n"
        sign = -1 if (a < 0) != (b < 0) else 1
        result = (abs(a) // abs(b)) * sign
    if not BOUNDS[0] <= result <= BOUNDS[1]:
        return 1, b"", b"arithmetic overflow\n"
    return 0, f"{result}\n".encode(), b""


def process_cases(artifact, name, cases):
    """Compare exact process ABI observations and retain each wall duration."""
    observations = []
    for case in cases:
        start = perf_counter_ns()
        process = subprocess.run([artifact, *case["args"]], input=case["stdin"].encode(),
                                 capture_output=True, timeout=30)
        duration = perf_counter_ns() - start
        observation = process.returncode, process.stdout, process.stderr
        assert observation == expected(name, case["stdin"]), (name, case["id"], observation)
        observations.append({"id": case["id"], "exit": observation[0],
                             "stdout": process.stdout.decode(), "stderr": process.stderr.decode(),
                             "wall_ns": duration})
    return observations


def native_trials(args, work, subjects, schedule):
    """Import shipped SPG, probe selection and build exact snapshots in one daemon."""
    sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
    from mcp_e2e import server, shutdown_suite_daemons

    cases = json.loads((HERE / "process-cases.json").read_text())
    state, trace, wrapper = work / "state", work / "trace.jsonl", work / "rustc"
    wrapper.write_text(f"#!{sys.executable}\n" + (HERE / "rustc_trace.py").read_text())
    wrapper.chmod(0o700)
    scratch = work / "compiler"
    scratch.mkdir()
    changes = {"RUSTC": str(wrapper), "LLMLANG_RT13_RUSTC": str(args.rustc),
               "LLMLANG_RT13_TRACE": str(trace), "TMPDIR": str(scratch)}
    rows, refusals = [], []
    with patch.dict(os.environ, changes):
        try:
            with server(args.server, state) as session:
                for relative in PACKAGES:
                    imported = session.call("import_package", {"path": str(args.repo_sources / relative)})
                    assert imported["snapshot_id"] == subjects[relative]["snapshot_id"], relative
                    assert imported["verification_status"] == "unchecked", relative
                tools = session.client.request("tools/list")["tools"]
                schema, = [item["inputSchema"] for item in tools if item["name"] == "build_package"]
                assert not schema["additionalProperties"]
                assert {"backend", "mode"}.isdisjoint(schema["properties"])
                for relative in COHORT["shipped"]:
                    common = {"snapshot_id": subjects[relative]["snapshot_id"], "target": TARGET}
                    for requested in ({"backend": "llvm"}, {"mode": "jit"}):
                        refusal = session.call("build_package", common | requested, succeeds=False)
                        assert refusal["code"] == "InvalidArguments", refusal
                        refusals.append({"request": common | requested, "response": refusal})
                assert not trace.exists() and not list((state / "artifacts").iterdir())
                for trial, relative, level in schedule:
                    name = Path(relative).name
                    request = {"snapshot_id": subjects[relative]["snapshot_id"], "target": TARGET,
                               "artifact_kind": "native", "runtime_profile": "auto", "optimize": bool(level)}
                    assert shutil.disk_usage(work).free > 8 * 2**20, "insufficient serial build scratch"
                    trace.write_text("")
                    start = perf_counter_ns()
                    built = session.call("build_package", request)
                    duration = perf_counter_ns() - start
                    assert built["snapshot_id"] == request["snapshot_id"] and built["target"] == TARGET
                    assert built["verification_status"] == "unchecked"
                    compiler = [json.loads(line) for line in trace.read_text().splitlines()]
                    package, = [entry for entry in compiler if "$SOURCE/package.rs" in entry["args"]]
                    assert ("opt-level=3" in package["args"]) == bool(level), package
                    assert package["freestanding"] == (name == "0001-hello-world"), package
                    artifacts = {key: Path(built[key]) for key in ("artifact", "debug_artifact")}
                    if "runtime_provider" in built:
                        artifacts["runtime_provider"] = Path(built["runtime_provider"]["artifact"])
                    for artifact in artifacts.values():
                        assert artifact.is_file() and artifact.is_relative_to(state / "artifacts"), artifact
                        with artifact.open("rb") as stream:
                            header = stream.read(20)
                        assert header[:5] == b"\x7fELF\x02" and header[18:20] == b"\x3e\x00", artifact
                    observations = process_cases(artifacts["artifact"], name, cases[name])
                    rows.append({"trial": trial, "workload": name, "level": level, "build_ns": duration,
                                 "request": request, "process_ns": sum(row["wall_ns"] for row in observations),
                                 "observations": observations, "compiler": compiler,
                                 "artifacts": {key: file_identity(path) for key, path in artifacts.items()}})
                    for artifact in artifacts.values():
                        artifact.unlink()
                    assert not list(scratch.iterdir())
        finally:
            shutdown_suite_daemons()
    return rows, refusals, schema


def direct_trials(args, work, schedule, archive):
    """Rebuild previous independent value/slot/trace checks with direct LLVM AOT."""
    prior = runpy.run_path(str(PREVIOUS / "run.py"))
    driver = work / "driver.o"
    command([args.cc, "-O2", "-std=c17", "-c", PREVIOUS / "check.c", "-o", driver])
    sources, vectors, inputs = {}, {}, {}
    for name in COHORT["generated_boundary_families"]:
        program = prior["compile_source"](prior["SOURCE"].replace("operation", name))
        sources[name] = prior["lower"]((program,))
        vectors[name] = work / f"{name}.txt"
        count = prior["vectors"](vectors[name], program)
        inputs[name] = {"vectors": count, "ir_sha256": sha256(sources[name].encode()).hexdigest(),
                        "oracle_sha256": file_identity(vectors[name])["sha256"]}
        assert inputs[name] == archive["workloads"][name], inputs[name]
    config = SimpleNamespace(opt=args.opt, llc=args.llc, clang=args.cc)
    rows = []
    for trial, name, level in schedule:
        with TemporaryDirectory(dir=work) as scratch:
            artifact, execute, duration = prior["build"](
                config, Path(scratch), "aot", level, sources[name], {"obj": driver})
            start = perf_counter_ns()
            process = prior["execute"]([*execute, vectors[name]])
            wall = perf_counter_ns() - start
            observed = json.loads(process.stdout)
            assert not process.stderr and observed["checked"] == 8 * inputs[name]["vectors"], process
            rows.append({"trial": trial, "workload": name, "level": level, "build_ns": duration,
                         "process_ns": wall, **observed, "artifacts": {"artifact": file_identity(artifact)}})
    return rows, inputs, file_identity(driver)


def schedule(workloads, random):
    """Shuffle both optimization intents inside each paired repetition."""
    result = []
    for trial in range(1, COHORT["trials_per_cell"] + 1):
        batch = [(trial, name, level) for name in workloads for level in COHORT["comparison_levels"]]
        random.shuffle(batch)
        result.extend(batch)
    return result


def main():
    """Check identity before execution and emit the complete raw ledger."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("repo-sources", "server", "rustc", "cc", "opt", "llc"):
        parser.add_argument(f"--{name}", required=True, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    assert file_identity(args.server)["sha256"] == SERVER_DIGEST
    prior_path = (PREVIOUS / "evidence.json").relative_to(ROOT)
    archive = json.loads(command(["git", "-C", ROOT, "show", f"{PIN}:{prior_path}"]))
    for path, digest in archive["inputs"].items():
        assert file_identity(ROOT / path)["sha256"] == digest, path
    original = pinned_inputs(args.repo_sources)
    random = Random(COHORT["schedule_seed"])
    with TemporaryDirectory(prefix="llmlang-rt13-workloads-") as temp:
        work = Path(temp)
        native, refusals, schema = native_trials(args, work, original, schedule(COHORT["shipped"], random))
        direct, input_ids, driver = direct_trials(
            args, work, schedule(COHORT["generated_boundary_families"], random), archive)
    assert pinned_inputs(args.repo_sources) == original
    tools = {"server": file_identity(args.server) | {"source": SERVER_SOURCE}}
    for name, flags in {"rustc": ["-vV"], "cc": ["--version"], "opt": ["--version"],
                        "llc": ["--version"]}.items():
        path = getattr(args, name)
        tools[name] = file_identity(path) | {"version": command([path, *flags]).decode().strip()}
    print(json.dumps({
        "study": PREREG["study_id"], "source_revision": PIN, "target": TARGET,
        "schedule_seed": COHORT["schedule_seed"], "boundary_vector_seed": archive["seed"],
        "environment": {"python": platform.python_version(), "host": platform.machine(),
                        "kernel": platform.release(), "cpu_affinity": sorted(os.sched_getaffinity(0)),
                        "libc": list(platform.libc_ver())},
        "tools": tools, "inputs": original, "boundary_inputs": input_ids, "c_driver": driver,
        "api_schema": schema, "refusals": refusals, "toolchain_builds": native, "direct_aot_builds": direct,
    }, indent=2))


if __name__ == "__main__":
    main()
