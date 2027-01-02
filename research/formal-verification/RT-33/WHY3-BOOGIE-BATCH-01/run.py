"""Measure fresh-process batches of matched scalar verification conditions."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
import statistics
import subprocess
import tempfile
import time

MIN_I64 = "-9223372036854775808"
MAX_I64 = "9223372036854775807"


def fixture(size, invalid=False):
    boogie = []
    why3 = ["module Checks", "  use int.Int", "  use int.ComputerDivision"]
    for i in range(size):
        k = i + 1
        bounds = f"{MIN_I64} <= r && r <= {MAX_I64}"
        match i % 4:
            case 0:
                pre = f"0 <= x && x <= {MAX_I64} - {k}"
                post = f"{bounds} && r > x" if not invalid else "r == x"
                bpl, ml = f"r := x + {k};", f"x + {k}"
            case 1:
                pre = f"-{k} <= x && x <= {k}"
                post = f"0 <= r && r <= {k}"
                bpl, ml = "if (x < 0) { r := -x; } else { r := x; }", "if x < 0 then -x else x"
            case 2:
                pre = f"-128 - {k} <= x && x <= 127 + {k}"
                post = "-128 <= r && r <= 127"
                bpl = "if (x < -128 || x > 127) { r := 0; } else { r := x; }"
                ml = "if x < -128 || x > 127 then 0 else x"
            case 3:
                pre = f"0 <= x && x <= {k}"
                post = f"0 <= r && r <= {k}"
                bpl, ml = "r := x div 2;", "div x 2"
        boogie.append(f"""procedure g{i}(x:int) returns (r:int)
  requires {pre};
  ensures {post};
{{ {bpl} }}""")
        why_pre = pre.replace("&&", "/\\")
        why_post = re.sub(r"\br\b", "result", post).replace("&&", "/\\").replace("==", "=")
        why3.append(f"""  let g{i} (x:int) : int
    requires {{ {why_pre} }}
    ensures {{ {why_post} }}
  = {ml}""")
    return "\n\n".join(boogie) + "\n", "\n".join(why3 + ["end", ""])


def invoke(command, cwd, env):
    start = time.perf_counter_ns()
    run = subprocess.run(command, cwd=cwd, env=env, text=True, capture_output=True, timeout=180)
    return (time.perf_counter_ns() - start) / 1e6, run


def check(backend, run, goals, invalid):
    if backend == "boogie":
        summary = re.search(r"finished with (\d+) verified, (\d+) error", run.stdout)
        counts = tuple(map(int, summary.groups())) if summary else ()
        expected = (0, 1) if invalid else (goals, 0)
        if counts != expected or run.returncode != 0:
            raise RuntimeError(run.stdout + run.stderr)
        return {"verified": counts[0], "rejected": counts[1], "unknown": 0}
    statuses = re.findall(r"^Prover result is: (\w+)", run.stdout, re.M)
    expected = ["Unknown"] if invalid else ["Valid"] * goals
    if statuses != expected or run.returncode != (2 if invalid else 0):
        raise RuntimeError(run.stdout + run.stderr)
    return {"verified": statuses.count("Valid"), "rejected": 0, "unknown": statuses.count("Unknown")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("why3", "dotnet", "boogie-dll", "z3", "out"):
        parser.add_argument("--" + key, required=True, type=lambda s: Path(s).resolve())
    parser.add_argument("--runs", type=int, default=7)
    args = parser.parse_args()
    env = dict(os.environ, PATH=f"{args.z3.parent}{os.pathsep}{os.environ['PATH']}")
    why = [args.why3]
    bpl = [args.dotnet, args.boogie_dll]
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp)
        config = path / "why3.conf"
        _, detected = invoke([*why, "config", "-C", config, "detect"], path, env)
        if detected.returncode or f'path = "{args.z3}"' not in config.read_text():
            raise RuntimeError(detected.stdout + detected.stderr)
        versions = {}
        for backend, command in (("why3", [*why, "--version"]), ("boogie", [*bpl, "/version"]),
                                 ("dotnet", [args.dotnet, "--list-runtimes"]), ("z3", [args.z3, "--version"])):
            _, run = invoke(command, path, env)
            run.check_returncode()
            versions[backend] = re.sub(r" \[[^\n\]]+\]$", "", run.stdout.strip())
        commands = {
            "why3": [*why, "prove", "-C", config, "-P", "Z3,4.13.3,", "-t", "5", "checks.mlw"],
            "boogie": [*bpl, "/vcsCores:1", "/timeLimit:5",
                       f"/proverOpt:PROVER_PATH={args.z3}", "checks.bpl"],
        }
        result = {"versions": versions, "platform": platform.platform(),
                  "cpu": next(line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                              if line.startswith("model name")),
                  "repeat_count": args.runs, "timeout_seconds": 5, "batches": []}
        for size in (1, 16, 64):
            bsource, wsource = fixture(size)
            (path / "checks.bpl").write_text(bsource)
            (path / "checks.mlw").write_text(wsource)
            samples = {backend: [] for backend in commands}
            counts = {}
            for repeat in range(args.runs + 1):
                order = tuple(commands)
                for backend in order if repeat % 2 == 0 else reversed(order):
                    elapsed, run = invoke(commands[backend], path, env)
                    counts[backend] = check(backend, run, size, False)
                    if repeat:
                        samples[backend].append(round(elapsed, 3))
            result["batches"].append({"goals": size, "counts_per_run": counts, "wall_ms": samples,
                                      "median_ms": {k: statistics.median(v) for k, v in samples.items()},
                                      "source_sha256": {k: hashlib.sha256(s.encode()).hexdigest()
                                                        for k, s in (("boogie", bsource), ("why3", wsource))}})
        bsource, wsource = fixture(1, invalid=True)
        (path / "checks.bpl").write_text(bsource)
        (path / "checks.mlw").write_text(wsource)
        result["false_postcondition"] = {}
        for backend, command in commands.items():
            _, run = invoke(command, path, env)
            result["false_postcondition"][backend] = check(backend, run, 1, True)
        bsource, wsource = fixture(64)
        (path / "checks.bpl").write_text(bsource)
        (path / "checks.mlw").write_text(wsource)
        wrapper = path / "z3-count"
        wrapper.write_text(
            '#!/bin/sh\nprintf "%s\\n" "$1 $2" >> "$SOLVER_START_LOG"\nexec '
            + shlex.quote(str(args.z3)) + ' "$@"\n'
        )
        wrapper.chmod(0o700)
        config.write_text(config.read_text().replace(str(args.z3), str(wrapper)))
        commands["boogie"] = [arg if arg != f"/proverOpt:PROVER_PATH={args.z3}"
                              else f"/proverOpt:PROVER_PATH={wrapper}" for arg in commands["boogie"]]
        result["solver_processes_at_64_goals"] = {}
        for backend, command in commands.items():
            log = path / f"{backend}.log"
            _, run = invoke(command, path, dict(env, SOLVER_START_LOG=str(log)))
            check(backend, run, 64, False)
            invocations = log.read_text().splitlines()
            result["solver_processes_at_64_goals"][backend] = {
                "count": len(invocations), "distinct_first_two_arguments": sorted(set(invocations)),
            }
    args.out.write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
