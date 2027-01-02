"""Compare typed native transition functions with every independently enumerated T33 state."""

import argparse
from collections import Counter, deque
import ctypes
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import struct
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
REFERENCE = HERE.parent / "T33-SCHEDULER-QUALIFICATION-01"
sys.path[:0] = [str(REFERENCE), str(ROOT / "draft/build/server/tests")]

from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from oracle import Task, next_states, safety

OPS = ("admit", "dispatch", "cancel", "arm", "wake", "park", "body_exit", "cleanup", "poll")
PHASES = ("absent", "body", "cleanup", "done")
LOCATIONS = ("none", "ready", "run", "park")
OUTCOMES = ("undecided", "completed", "cancelled")
QUEUES = ((), (0,), (1,), (0, 1), (1, 0))
SIGNATURE = ("(state: I64, operation: I64, task: I64, worker: I64, right: I64, wait: I64, "
             "ready: I64, choice: I64) -> I64")


def digest(path):
    """Bind the archived bytes consumed by the comparison."""
    return sha256(path.read_bytes()).hexdigest()


def task_lane(task):
    """Encode one independent task observation into a fixed 17-bit lane."""
    values = (PHASES.index(task.phase), LOCATIONS.index(task.location), task.worker + 1, task.claims,
              task.cancelled, task.generation, task.signalled, task.armed_before, task.cleaned,
              OUTCOMES.index(task.outcome))
    return sum(item << shift for shift, item in zip((0, 2, 4, 6, 8, 9, 11, 12, 14, 15), values, strict=True))


def encode(state):
    """Join two task observations and the exact FIFO order."""
    tasks, queue = state
    return task_lane(tasks[0]) | task_lane(tasks[1]) << 17 | QUEUES.index(queue) << 34


def build(binary, state):
    """Submit three typed bodies through the ordinary Toolchain authoring and native build path."""
    body = json.loads((HERE / "step.body.json").read_bytes())["canonicalBody"].strip()
    change_wake = "pending = 1;\n        } else if location == 3"
    change_settle = "else if choice == 1 && cleaned == 1"
    assert body.count(change_wake) == body.count(change_settle) == 1
    programs = {
        "step": body,
        "lost_wake": body.replace(change_wake, "return state * 8 + 3;\n        } else if location == 3"),
        "early_publish": body.replace(change_settle, "else if choice == 1"),
    }
    with server(binary, state, state_store="sqlite") as client:
        workspace = client.call("create_package", {"name": "t33_steps", "language_version": "2.5.8.1.1"})
        operations = [{"op": "set_version", "version": "1", "expected_version": None},
                      {"op": "put_contract", "id": "scope", "rules": []}]
        for name, source in programs.items():
            operations.extend([
                {"op": "put_function", "id": name, "signature": SIGNATURE, "canonical_body": source,
                 "provided_contract": local("scope")},
                {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": local("scope")},
                {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
                 "expected_implementation": None},
                {"op": "put_export", "interface": local(f"{name}_api"),
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_t33_{name}"}},
            ])
        changed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "steps", operations))
        identities = changed["identities"]
        for name, source in programs.items():
            uri = f"llmlang://workspace/{changed['workspace_id']}/object/functions/{identities[name]}"
            assert read_object(client, uri)["row"]["canonical_body"] == source
        report = client.call("verify_workspace", scope(changed))["report"]
        assert report["ok"], report
        snapshot = client.call("commit_workspace", scope(changed))["snapshot_id"]
        artifacts = {}
        for level in (0, 3):
            native = client.call("build_package", {
                "snapshot_id": snapshot, "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": level != 0,
            })
            path = Path(native["artifact"])
            library = ctypes.CDLL(str(path))
            entries = {}
            for name in programs:
                function = getattr(library, f"llmlang_c_t33_{name}")
                function.argtypes = (ctypes.c_int64,) * 8
                function.restype = ctypes.c_int64
                entries[name] = function
            artifacts[level] = (entries, digest(path))
    return artifacts, {"impl_hashes": {name: identities[name] for name in programs},
                       "toolchain_verification": report["report"]["status"],
                       "source_sha256": {name: sha256(source.encode()).hexdigest() for name, source in programs.items()}}


def candidates():
    """Enumerate the meaningful finite API request domain including invalid rights."""
    args = []
    for op in OPS:
        group = []
        if op == "dispatch":
            group = [(0, worker, 0, 0, 0, 0) for worker in (1, 2)]
        elif op == "wake":
            group = [(t, 1, 0, wait, ready, 0) for t, wait, ready in product(range(2), range(4), range(2))]
        elif op in ("arm", "park", "body_exit", "cleanup"):
            options = (0,) if op in ("arm", "park") else (0, 1, 2)
            group = [(t, w, r, 0, 0, c) for t, w, r, c in product(range(2), (1, 2), range(4), options)]
        else:
            group = [(t, 1, 0, 0, 0, 0) for t in range(2)]
        args.extend((op, entry) for entry in group)
    return args


def expected(state, edges, op, request):
    """Resolve one API response with the independent transition relation and status guards."""
    index, worker, right, wait, ready, choice = request
    tasks, queue = state
    task = tasks[index]
    if op == "poll":
        status = 4 + OUTCOMES.index(task.outcome) if task.phase == "done" else 4 if task.phase != "absent" else 0
        return status, state
    if op == "dispatch":
        if any(row.worker + 1 == worker for row in tasks):
            return 0, state
        if not queue:
            return 2, state
        index = queue[0]
        after, = [nxt for nxt in edges[op, index] if nxt[0][index].worker + 1 == worker]
        return 1, after
    if op == "cancel":
        if task.phase == "absent":
            return 0, state
        if not edges.get((op, index)):
            return 3, state
    if op == "wake":
        if task.phase == "absent":
            return 0, state
        if not ready or wait != task.generation:
            return 3, state
        transitions = edges.get(("wake", index), ()) or edges.get(("wake_early", index), ())
        return (1, transitions[0]) if transitions else (3, state)
    if op in ("arm", "park", "body_exit", "cleanup") and (task.worker + 1 != worker or right != task.claims):
        return 0, state
    if op == "cleanup":
        if choice not in (0, 1):
            return 0, state
        op = ("finish", "settle")[choice]
    options = edges.get((op, index), ())
    if op == "body_exit":
        options = [after for after in options if OUTCOMES.index(after[0][index].outcome) == choice]
    if not options:
        return 0, state
    after, = options
    return 1, after


def compare(artifacts):
    """Cover the entire reachable graph and retain counts and reproducible negative witnesses."""
    initial = ((Task(), Task()), ())
    seen = {initial}
    todo = deque([initial])
    requests = candidates()
    rows = Counter()
    affected = Counter()
    first_failure = {}
    trace_digest = sha256()
    while todo:
        state = todo.popleft()
        assert safety(state)
        packed = encode(state)
        edges = {}
        for op, index, after in next_states(state):
            edges.setdefault((op, index), []).append(after)
            if after not in seen:
                seen.add(after)
                todo.append(after)
        for op, request in requests:
            status, after = expected(state, edges, op, request)
            target = encode(after) * 8 + status
            args = (packed, OPS.index(op), *request)
            rows[op, status] += 1
            for level, (entries, _) in artifacts.items():
                actual = entries["step"](*args)
                assert actual == target, (level, op, args, actual, target)
            controls = {
                "lost_wake": op == "wake" and status == 1 and after[0][request[0]].signalled,
                "early_publish": op == "cleanup" and status == 0 and request[-1] == 1,
            }
            for name, eligible in controls.items():
                if not eligible:
                    continue
                matches = [entry[name](*args) for entry, _ in artifacts.values()]
                assert len(set(matches)) == 1
                if matches[0] != target:
                    affected[name] += 1
                    first_failure.setdefault(name, {"args": args, "expected": target, "actual": matches[0]})
            trace_digest.update(struct.pack(">9q", *args, target))
    assert len({encode(state) for state in seen}) == len(seen) == 10152
    assert sum(count for (_, status), count in rows.items() if status == 1) == 24836
    assert set(first_failure) == {"lost_wake", "early_publish"}
    return {"states": len(seen), "requests_per_state": len(requests), "checks_per_optimization": sum(rows.values()),
            "response_counts": {f"{op}/{status}": count for (op, status), count in sorted(rows.items())},
            "trace_sha256": trace_digest.hexdigest(), "mutant_differing_cases": dict(affected),
            "first_mutant_differences": first_failure}


def main():
    """Compare both concrete optimizations with the independent archived model."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t33-source-") as scratch:
        try:
            builds, subject = build(args.server, Path(scratch) / "server")
            check = compare(builds)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "python": platform.python_version(), "kernel": platform.release(), "server_sha256": digest(args.server),
        "sources": {path.relative_to(ROOT).as_posix(): digest(path) for path in (
            Path(__file__), HERE / "step.body.json", REFERENCE / "oracle.py", REFERENCE / "evidence.json",
        )},
        "native": subject, "artifacts": {level: elf for level, (_, elf) in builds.items()}, "check": check,
    }, indent=2))


if __name__ == "__main__":
    main()
