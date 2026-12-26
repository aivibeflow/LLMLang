"""Run exact maintained cases under restricted discovery and retain ordinary proof observations."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
import importlib
import json
import os
from pathlib import Path
import re
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASE = "c884fbbabf09a6c7c5369a1b102600d2fe0a5e13"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TEST = Path("draft/build/server/tests")
RT33 = Path("research/formal-verification/RT-33")
CASES = {
    "check_stdlib_read_prefix": ("authoring", "mcp_e2e", "client"),
    "check_state_composition": ("numeric", "state_composition_target", "client"),
    "check_native_records": ("numeric", "mcp_e2e", "client-native"),
    "check_region_static_proof": ("abi", "region_static_proof_target", "standalone"),
    "check_region_symbolic_proof": ("abi", "region_static_proof_target", "standalone"),
    "check_region_checked_transfer": ("abi", "region_static_proof_target", "standalone"),
}
TOOLS = ("sh", "bash", "git", "cc", "gcc", "as", "ld", "ar", "ranlib", "nm", "objcopy", "strip", "readelf")
EXCLUDED = ("dotnet", "boogie", "java", "why3")
CHECKS = (
    "checks", "managed_region_checks", "primitive_boundaries", "state_compatibility_checks",
    "state_composition_checks", "state_construction_checks", "state_mutation_checks", "syscall_boundaries",
    "syscall_checks", "sequence_checks",
)


def digest(path):
    """Identify a binary or repository fixture without loading an entire server image."""
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def pin(args):
    """Bind the prepared server and all executed maintained files to exact source."""
    def git(*arguments):
        return subprocess.check_output(["git", "-C", args.checkout, *arguments])
    assert not git("diff", "--name-only", BUILD, BASE, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    paths = [TEST / (module + ".py") for _, module, _ in CASES.values()]
    paths.extend(TEST / file for file in ("mcp_test_daemon.py", "libc_fixtures.py"))
    paths.extend(Path("draft/build/server") / file for file in ("mcp_client.py", "run_timing.py"))
    wanted = {}
    for path in sorted(set(paths)):
        source = git("show", f"{BASE}:{path}")
        assert (args.checkout / path).read_bytes() == source, path
        wanted[str(path)] = sha256(source).hexdigest()
    pinned_local = json.loads(git("show", f"{BASE}:{RT33}/VCG-CLEAN-CI-ACCEPTANCE-01/local.json"))
    pinned_tools = json.loads(git("show", f"{BASE}:research/formal-verification/RT-36/TOOLCHAIN-VERDICTS-01/evidence.json"))
    tools = {name: digest(getattr(args, name)) for name in ("server", "z3", "rustc", "strace")}
    assert tools["server"] == pinned_local["server_sha256"]
    assert tools["z3"] == pinned_tools["binary_sha256"]["z3"]
    if args.managed_boogie:
        tools["boogie"] = digest(args.managed_boogie)
        assert tools["boogie"] == pinned_tools["binary_sha256"]["boogie"]
    return wanted, tools


def report_scope(payload):
    """Unwrap the ordinary verification report and retain source-attributable evidence."""
    candidate = payload.get("verification", payload)
    report_envelope = candidate.get("report", {})
    report = report_envelope.get("report", {})
    selected = {key: report[key] for key in CHECKS if report.get(key)}
    for key in ("status", "reused_state_checks", "boogie_source_sha256", "diagnostic"):
        if key in report:
            selected[key] = report[key]
    failures = [row for row in candidate.get("failures", [])]
    if failures:
        selected["failures"] = failures
    return selected


def observe(args, root):
    """Record unmodified maintained return codes and exact structured observations."""
    from mcp_e2e import server, shutdown_suite_daemons, TestSession
    import run_timing
    group, module, kind = CASES[args.case]
    fixture = getattr(importlib.import_module(module), args.case)
    initial = TestSession.call
    rpc = []

    def receive(session, method, params, **options):
        reply = initial(session, method, params, **options)
        if method in ("verify_workspace", "commit_workspace", "import_package", "build_package"):
            row = {"method": method, "error": reply.get("code"), "evidence": report_scope(reply)}
            if reply.get("package_path"):
                row["publication"] = Path(reply["package_path"]).parent.name
            for key in ("optimize", "target"):
                if key in params:
                    row[key] = params[key]
            if method == "import_package" and reply.get("snapshot_id"):
                row["imported_package"] = Path(params["path"]).name
                row["imported_snapshot"] = reply["snapshot_id"]
                row["import_verification_status"] = reply.get("verification_status")
            if reply.get("artifact"):
                row["build_verification_status"] = reply.get("verification_status")
                row["exports"] = sorted(reply.get("exports", {}))
            if reply.get("code") == "BuildFailed":
                row["build_diagnostic"] = reply.get("message", "")
            rpc.append(row)
        return reply

    timing = root / "timing.jsonl"
    cache = root / "cache.jsonl"
    specific = {run_timing.JOURNAL: str(timing), "LLMLANG_CI_CACHE_JOURNAL": str(cache)}
    existing = [name for name in EXCLUDED if which(name)]
    assert not existing and not os.environ.get("JAVA_HOME")
    managed = bool(args.managed_boogie)
    assert bool(os.environ.get("BOOGIE")) == managed == bool(os.environ.get("DOTNET_ROOT"))
    status, detail = "passed", None
    try:
        with patch.dict(os.environ, specific), patch.object(TestSession, "call", receive):
            state = root / "suite"
            if kind == "standalone":
                fixture(args.server, state)
            else:
                with server(args.server, state) as client:
                    if kind == "client":
                        if args.case == "check_stdlib_read_prefix":
                            # Reproduce the imports preceding this call in exercise_authoring.
                            for name in ("builtin", "syscalls", "darwin_io", "stdlib"):
                                package = args.checkout / "draft/packages" / name
                                imported = client.call("import_package", {"path": str(package)})
                                expected = json.loads((package / "package.json").read_bytes())
                                assert imported["snapshot_id"] == expected["snapshot_id"], imported
                        fixture(client)
                    else:
                        fixture(client, args.server, state)
    except AssertionError as error:
        status = "fixture assertion"
        # Raw structured RPC evidence above carries the assertion's source identity.
        detail = str(error).replace(str(root), "$SCRATCH")[:600]
    finally:
        shutdown_suite_daemons()
    cache_rows = [json.loads(line) for line in cache.read_text().splitlines()] if cache.exists() else []
    phases = Counter()
    if timing.exists():
        for line in timing.read_text().splitlines():
            row = json.loads(line)
            if row.get("category") == "solver":
                phases[row.get("step")] += 1
    return {"group": group, "disposition": status, "detail": detail, "rpc": rpc,
            "solver_executions_journal": phases,
            "actual_direct_z3_checks_by_operation": {key: sum(item["cache_stats"]["direct_z3_checks_started"]
                for item in cache_rows if item["operation"] == key) for key in sorted({row["operation"] for row in cache_rows})}}


def sanitized_trace(path, managed):
    """Keep successful executable roles and exclude dynamic identifiers and scratch names."""
    names = Counter()
    libraries = set()
    for line in path.read_text().splitlines():
        opened = re.search(r'openat\([^,]+, "([^"]+/(libhostfxr.so|libhostpolicy.so|libcoreclr.so))".*?\)\s+=\s+([0-9]+)', line)
        if opened:
            libraries.add(opened[2])
        match = re.search(r'execve\("([^"]+)".*?\)\s+=\s+0$', line)
        if match:
            image = Path(match[1])
            name = "$GENERATED_NATIVE" if any(part.startswith("migration-case-") for part in image.parts) else image.name
            names[name] += 1
    if managed:
        assert "boogie" in names and "libhostfxr.so" in libraries, (sorted(names), sorted(libraries))
    else:
        assert not (set(names) & set(EXCLUDED))
    return names, sorted(libraries)


def run(args, root):
    """Run each maintained case in a fresh process with actual exec observation."""
    allow = root / "path"
    allow.mkdir()
    for name in TOOLS:
        target = which(name)
        assert target, name
        (allow / name).symlink_to(target)
    rows = {}
    for case in ((args.only,) if args.only else CASES):
        with TemporaryDirectory(prefix="migration-case-", dir=root) as scratch:
            scratch = Path(scratch)
            output, trace = scratch / "result.json", scratch / "exec.trace"
            env = {"PATH": str(allow), "LC_ALL": "C", "Z3": str(args.z3), "RUSTC": str(args.rustc),
                   "LD_LIBRARY_PATH": os.environ.get("LD_LIBRARY_PATH", ""),
                   "PYTHONHASHSEED": os.environ.get("PYTHONHASHSEED", "37")}
            events = "trace=execve,openat" if args.managed_boogie else "trace=execve"
            command = [args.strace, "-f", "-qq", "-s", "160", "-e", events, "-o", trace,
                       sys.executable, "-B", Path(__file__).resolve(), "--case", case, "--out", output,
                       "--checkout", args.checkout, "--server", args.server, "--z3", args.z3,
                       "--rustc", args.rustc, "--strace", args.strace]
            if args.managed_boogie:
                env.update({"BOOGIE": str(args.managed_boogie), "DOTNET_ROOT": str(args.dotnet_root),
                            "DOTNET_CLI_TELEMETRY_OPTOUT": "1"})
                command.extend(("--managed-boogie", args.managed_boogie, "--dotnet-root", args.dotnet_root))
            process = subprocess.run(command, env=env, cwd=args.checkout, capture_output=True, text=True, timeout=180)
            assert process.returncode == 0, (case, process.stderr)
            data = json.loads(output.read_bytes())
            names, libraries = sanitized_trace(trace, bool(args.managed_boogie))
            data["successful_exec_roles"] = names
            if libraries:
                data["observed_managed_libraries"] = libraries
            rows[case] = data
    return rows


def main():
    """Validate provenance in the parent and execute exact unmodified case functions in children."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    for name in ("server", "z3", "rustc"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--strace", type=Path, default=Path("/usr/bin/strace"))
    parser.add_argument("--case", choices=CASES)
    parser.add_argument("--only", choices=CASES)
    parser.add_argument("--managed-boogie", type=Path)
    parser.add_argument("--dotnet-root", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    for name, value in vars(args).items():
        if isinstance(value, Path):
            setattr(args, name, value.resolve())
    assert bool(args.managed_boogie) == bool(args.dotnet_root)
    sys.path.insert(0, str(args.checkout / TEST))
    if args.case:
        args.out.write_text(json.dumps(observe(args, args.out.parent), sort_keys=True) + "\n")
        return
    sources, tools = pin(args)
    with TemporaryDirectory(prefix="vcg-migration-review-") as root:
        cases = run(args, Path(root))
    print(json.dumps({"baseline": BASE, "server_source": BUILD, "fixture_sources": sources, "tools_sha256": tools,
                      "python_hash_seed": os.environ.get("PYTHONHASHSEED", "37"), "discovery_allowlist": TOOLS,
                      "excluded": EXCLUDED, "cases": cases,
                      **({"managed_explicit_control": True} if args.managed_boogie else {})}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
