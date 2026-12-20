"""Run exact mandatory FFI scenarios with and without managed discovery."""

import argparse
import ast
from collections import Counter
from hashlib import sha256
import importlib
import json
import os
from pathlib import Path
import re
import resource
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory
import traceback
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
TESTS = "draft/build/server/tests"
ALLOW = ("sh", "bash", "git", "cc", "gcc", "as", "ld", "ar", "ranlib", "nm", "objcopy", "strip", "readelf", "tee")
EXCLUDE = ("dotnet", "boogie", "java", "why3")
MODULES = {"c_callbacks": "c_callback_target", "owned_c_string": "owned_c_string_target",
           "borrowed_c_str": "borrowed_c_str_target"}
GUARD_DIAGNOSTICS = {
    "bad-index": b"must identify the first NUL",
    "bad-terminator": b"must have exactly one final NUL",
    "package-oom": b"memory allocation of 17391 bytes failed",
    "legacy-oom": b"memory allocation of 17391 bytes failed",
}
PINS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
    "strace": "69f88291a4e47f258b8e32b089c919a247509f063ef3d6afe5389939051102b3",
    "boogie": "d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82",
    "dotnet": "d9f0b8455e9402bfbd91de629d561e3d249d747f623054df25e48a5f33bdd09f",
}


def digest(value):
    return sha256(value).hexdigest()


def selector(args):
    for name, checksum in PLAN["inputs"].items():
        exact = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{name}"], timeout=15)
        assert exact == (args.checkout / name).read_bytes() and digest(exact) == checksum, name
    for path, expected in PLAN["archives"].items():
        git = ["git", "-C", args.checkout]
        assert subprocess.check_output([*git, "rev-parse", f"{PLAN['baseline']}:{path}"], text=True).strip() == expected
        assert not subprocess.check_output([*git, "diff", PLAN["baseline"], "--", path])
    changes = subprocess.check_output(
        ["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"], PLAN["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], timeout=15
    )
    assert not changes
    workflow = (args.checkout / ".github/workflows/llmlang-server.yml").read_text()
    assert "group: [authoring, numeric, abi, io, scheduling]" in workflow
    assert 'mcp_e2e.py draft/build/server/target/debug/llmlang-server --suite "$MCP_SUITE"' in workflow
    source = ast.parse((args.checkout / TESTS / "mcp_e2e.py").read_text())
    selection, = [node for node in source.body if isinstance(node, ast.FunctionDef)
                  and node.name == "exercise_abi"]
    calls = {node.args[0].id: node.lineno for node in ast.walk(selection)
             if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute)
             and node.func.attr == "scenario" and isinstance(node.args[0], ast.Name)}
    assert len(calls) >= 20 and f"check_{args.case}" in calls
    return calls


def child(args):
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    if args.arm == "restricted":
        assert not any(which(name) for name in EXCLUDE)
        assert not any(key in os.environ for key in ("BOOGIE", "DOTNET_ROOT", "JAVA_HOME", "WHY3"))
    else:
        assert Path(os.environ["BOOGIE"]) == args.boogie
        assert Path(which("dotnet")).resolve() == args.dotnet
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import TestSession, shutdown_suite_daemons

    proof_calls, build_calls, authored, runtime_calls = [], [], [], []
    artifacts = {}
    real_call = TestSession.call
    real_run = subprocess.run

    def observe_call(client, name, params, **kwargs):
        reply = real_call(client, name, params, **kwargs)
        error = reply.get("code")
        if name == "apply_change_set":
            functions = [op for op in params.get("operations", []) if op.get("op") == "put_function"]
            if functions:
                pinned = [{key: operation[key] for key in ("id", "canonical_body", "signature") if key in operation}
                          for operation in functions]
                exact = json.dumps(pinned, sort_keys=True, separators=(",", ":")).encode()
                authored.append({"label": params["idempotency_key"], "functions": len(functions),
                                 "function_operations_sha256": digest(exact), "error": error})
        elif name in ("verify_workspace", "commit_workspace"):
            envelope = reply.get("verification", reply)
            report = envelope.get("report", {}).get("report", {})
            boundaries = report.get("primitive_boundaries", [])
            sequence = [{key: row[key] for key in ("kind", "predicate", "status", "reason",
                                                  "implementation_hash", "contract_hash", "c_string_providers")
                         if key in row} for row in report.get("sequence_checks", [])]
            proof_calls.append({
                "method": name, "error": error, "published": bool(reply.get("snapshot_id")),
                "status": report.get("status"),
                "direct_z3_checks": reply.get("cache_stats", {}).get("direct_z3_checks_started"),
                "primitive_boundaries": sorted((row["primitive"], row["status"], len(row["calls"]))
                                               for row in boundaries),
                "sequence_checks": sequence,
                "failure_kinds": sorted(row["kind"] for row in envelope.get("failures", [])),
            })
        elif name == "build_package":
            result = {"optimize": params.get("optimize", False), "error": error,
                      "artifact": bool(reply.get("artifact")), "verification_status": reply.get("verification_status")}
            if error:
                result["diagnostics"] = sorted(set(re.findall(r"\bE[0-9]{4}\b", reply.get("message", ""))))
            else:
                artifacts[reply["artifact"]] = len(build_calls)
            build_calls.append(result)
        return reply

    def observe_run(command, *options, **kwargs):
        executable = str(command[0])
        basename = Path(executable).name
        fixture = basename if basename.startswith(("callback_consumer_O", "callback_sysv_O",
                                                   "check_owned_c_string_")) else None
        artifact = artifacts.get(executable)
        result = real_run(command, *options, **kwargs)
        if artifact is not None or fixture is not None:
            mode = command[1] if fixture and len(command) > 1 else None
            matched = mode in GUARD_DIAGNOSTICS and GUARD_DIAGNOSTICS[mode] in result.stderr
            runtime_calls.append({"build_call": artifact, "fixture": fixture,
                                  "mode": mode, "expected_diagnostic": bool(matched), "exit": result.returncode})
        return result

    module = importlib.import_module(MODULES[args.case])
    exact_call = getattr(module, f"check_{args.case}")
    outcome = {"state": "passed"}
    try:
        with TemporaryDirectory(prefix=f"llmlang-ffi-{args.case}-") as temporary:
            with patch.object(TestSession, "call", observe_call), patch.object(subprocess, "run", observe_run):
                exact_call(args.server, Path(temporary))
            shutdown_suite_daemons()
    except (AssertionError, OSError, subprocess.SubprocessError) as error:
        frames = traceback.extract_tb(error.__traceback__)
        outcome = {"state": "failed", "error": type(error).__name__,
                   "terminal_frame": f"{Path(frames[-1].filename).name}:{frames[-1].lineno}"}
        if isinstance(error, subprocess.TimeoutExpired):
            outcome |= {"timed_out_tool": Path(str(error.cmd[0])).name, "timeout_s": error.timeout}
        shutdown_suite_daemons()
    return {"scenario": outcome, "authoring": authored, "proof_calls": proof_calls,
            "build_calls": build_calls, "native_runs": runtime_calls}


def parent(args):
    selected = selector(args)
    assert {key: digest(getattr(args, key).read_bytes()) for key in PINS} == PINS
    with TemporaryDirectory(prefix="llmlang-ffi-allow-") as temporary:
        root = Path(temporary)
        allowed = root / "bin"
        allowed.mkdir()
        for name in ALLOW:
            path = which(name)
            assert path, name
            (allowed / name).symlink_to(path)
        env = {"PATH": str(allowed), "LC_ALL": "C", "Z3": str(args.z3), "RUSTC": str(args.rustc),
               "LD_LIBRARY_PATH": str(args.z3.parents[2] / "usr/lib/x86_64-linux-gnu"),
               "PYTHONHASHSEED": os.environ.get("PYTHONHASHSEED", "37")}
        assert Path(env["LD_LIBRARY_PATH"]).is_dir()
        if args.arm == "managed":
            (allowed / "dotnet").symlink_to(args.dotnet)
            env |= {"BOOGIE": str(args.boogie), "DOTNET_ROOT": str(args.dotnet.parent)}
        trace = root / "exec.txt"
        raw = root / "observed.json"
        cmd = [args.strace, "-f", "--seccomp-bpf", "-qq", "-s", "160", "-e", "trace=execve", "-o", trace,
               sys.executable, "-B", Path(__file__).resolve(), "--child", "--case", args.case,
               "--arm", args.arm, "--raw", raw]
        cmd.extend(getattr(args, field) for field in ("checkout", *PINS))
        run = subprocess.run(cmd, cwd=args.checkout, env=env, capture_output=True, text=True, timeout=240)
        assert run.returncode == 0, run.stderr[-3000:]
        observed = json.loads(raw.read_bytes())
        paths = re.findall(r'execve\("([^"]+)"', trace.read_text())
        programs = Counter(Path(path).name for path in paths)
        managed_count = {name: programs[name] for name in EXCLUDE}
        if args.arm == "restricted":
            assert not any(managed_count.values()), managed_count
        assert args.server.name in programs
        result = {"baseline": PLAN["baseline"], "case": args.case, "arm": args.arm,
                  "pins": PINS, "required_selector": selected, "observed": observed,
                  "managed_exec_attempts": managed_count,
                  "seen_native_tools": sorted(set(programs) & (set(ALLOW) | {args.rustc.name, args.z3.name, args.server.name}))}
        print(json.dumps(result, indent=2, sort_keys=True))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--child", action="store_true")
    parser.add_argument("--case", choices=PLAN["cases"], required=True)
    parser.add_argument("--arm", choices=("restricted", "managed"), required=True)
    parser.add_argument("--raw", type=Path)
    for name in ("checkout", *PINS):
        parser.add_argument(name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    if args.child:
        args.raw.write_text(json.dumps(child(args), indent=2, sort_keys=True) + "\n")
    else:
        parent(args)


if __name__ == "__main__":
    main()
