"""Project checked readers–writer guards and validate the complete four-client graph."""

import argparse
from collections import Counter, deque
from concurrent.futures import ThreadPoolExecutor
import ctypes
from hashlib import sha256
from itertools import permutations, product
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from threading import Barrier, Lock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T31 = HERE.parent / "T31-FIFO-MUTEX-01/run.py"
SUPPORT = runpy.run_path(str(T31))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "ReadersWriter.template.tla"
CLIENTS = (1, 2, 3, 4)
READERS = {1, 2}
WRITERS = {3, 4}
INIT = ((), frozenset(), (0, 0, 0, 0), ())
CONFIGS = {
    "safety": ("SafetySpec", False, False, True, None),
    "progress": ("ProgressSpec", False, False, True, None),
    "bypass": ("SafetySpec", True, False, True, "Invariant Safety is violated"),
    "collision": ("SafetySpec", False, True, True, "Invariant Safety is violated"),
    "missing_writer_fairness": ("ProgressSpec", False, False, False, "Temporal properties were violated"),
}
GUARDS = {
    "request": ("(state: I64) -> I64", "0 <= state <= 3", "state == 0", "state != 0",
                "{ if state == 0 { return 1; } return 0; }"),
    "reader": ("(state: I64, writer_holds: I64, writer_ahead: I64) -> I64",
               "0 <= state <= 3 and 0 <= writer_holds <= 1 and 0 <= writer_ahead <= 1",
               "state == 1 and writer_holds == 0 and writer_ahead == 0", "state != 1 or writer_holds != 0 or writer_ahead != 0",
               "{ if state != 1 { return 0; } if writer_holds != 0 { return 0; } if writer_ahead != 0 { return 0; } return 1; }"),
    "writer": ("(state: I64, front: I64, empty: I64) -> I64", "0 <= state <= 3 and 0 <= front <= 1 and 0 <= empty <= 1",
               "state == 1 and front == 1 and empty == 1", "state != 1 or front != 1 or empty != 1",
               "{ if state != 1 { return 0; } if front == 0 { return 0; } return empty; }"),
    "release": ("(state: I64) -> I64", "0 <= state <= 3", "state == 2", "state != 2",
                "{ if state == 2 { return 1; } return 0; }"),
}


def digest(raw):
    """Identify exact source, model and serialized observations."""
    return sha256(raw).hexdigest()


def author(client):
    """Verify exact typed scalar request, reader, writer and release eligibility predicates."""
    result = {}
    for name, (signature, pre, allow, reject, body) in GUARDS.items():
        package = f"t34_{name}"
        work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        rules = (f"({allow}) or result == 0", f"({reject}) or result == 1")
        staged = PRICE["change"](client, work, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, "guard", signature, body, pre, rules)])
        report = client.call("verify_workspace", PRICE["scope"](staged))["report"]["report"]
        assert report["status"] == "VERIFIED"
        ir, = (contract for contracts in report["contract_ir"].values() for contract in contracts.values())
        assert ir["returns"] == "I64" and all(param["type"] == "I64" for param in ir["parameters"])
        result[name] = (client.call("commit_workspace", PRICE["scope"](staged)),
                        {"package": package, "identities": staged["identities"], "contract_ir": ir, "status": report["status"]})
    return result


def source(packages):
    """Project the successful eligibility expression from each exact result-zero implication."""
    projected = []
    for name, (_, record) in packages.items():
        ir = record["contract_ir"]
        disabled, = [(group["args"], index) for group in ir["ensures"] if group["op"] == "or"
                     for index, clause in enumerate(group["args"]) if clause["op"] == "==" and
                     clause["args"][0].get("name") == "result" and clause["args"][1].get("value") == "0"]
        clauses, index = disabled
        args = ", ".join(param["name"] for param in ir["parameters"])
        allowed = r" \/ ".join(SUPPORT["translate"](clause) for i, clause in enumerate(clauses) if i != index)
        projected.append(f"{name.title()}Guard({args}) == {allowed}")
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(projected))


def reference(state, action, client):
    """Compute observable replies and successor views from queue order and role."""
    queue, held, phases, issued = state
    phase = phases[client - 1]
    if action == "Request":
        if phase != 0:
            return "Used", state
        queue, issued, advanced = (*queue, client), (*issued, client), 1
        reply = "Queued"
    elif action == "Release":
        if client not in held:
            return "Denied", state
        held, advanced, reply = held - {client}, 3, "Released"
    else:
        if phase != 1:
            return "Wait", state
        index = queue.index(client)
        if client in READERS:
            allowed = not (held & WRITERS or set(queue[:index]) & WRITERS)
        else:
            allowed = not held and index == 0
        if not allowed:
            return "Wait", state
        queue = (*queue[:index], *queue[index + 1:])
        held, advanced, reply = held | {client}, 2, "Granted"
    states = (*phases[:client - 1], advanced, *phases[client:])
    return reply, (queue, held, states, issued)


def enumerate_graph():
    """Explore all successful labeled transitions without consulting the TLA guard template."""
    seen, edges = {INIT}, set()
    pending = deque((INIT,))
    while pending:
        state = pending.popleft()
        for action, client in product(("Request", "Grant", "Release"), CLIENTS):
            _, after = reference(state, action, client)
            if after == state:
                continue
            edges.add((state, action, after))
            if after not in seen:
                seen.add(after)
                pending.append(after)
    assert any(held == READERS for _, held, _, _ in seen)
    return seen, edges


def decode(text):
    """Read the concrete TLC queue, holders, phases and issued sequence."""
    parts = dict(re.findall(r"\b(queue|holders|phases|issued) = (<<[^>]*>>|\{[^}]*\})", text))
    read = lambda key: tuple(map(int, re.findall(r"\d+", parts[key])))
    return read("queue"), frozenset(read("holders")), read("phases"), read("issued")


def compare(path, expected):
    """Compare all concrete projectable TLC states and labeled edges."""
    states, edges = {}, []
    for line in path.read_text().splitlines():
        arrow = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if arrow:
            edges.append(arrow.groups())
        elif node:
            states[node[1]] = decode(json.loads(node[2]))
    actual = {(states[src], name, states[dst]) for src, dst, name in edges}
    assert set(states.values()) == expected[0] and actual == expected[1]
    return {"states": len(states), "edges": len(actual), "edge_rows": len(edges),
            "by_action": Counter(name for _, name, _ in actual),
            "shared_reader_states": sum(held == READERS for _, held, _, _ in expected[0])}


def tlc(jar, folder, exact, case):
    """Check safety, progress or a deliberately weakened finite configuration."""
    folder.mkdir()
    spec, bypass, collision, fair, expected = CONFIGS[case]
    names = ("AllowBypass", "CollideWriter", "FairX")
    values = " ".join(f"{name} = {str(value).upper()}" for name, value in zip(names, (bypass, collision, fair), strict=True))
    config = f"SPECIFICATION {spec}\nCONSTANTS {values}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n"
    if spec == "ProgressSpec":
        config += "PROPERTY EventuallyFinished\n"
    (folder / "ReadersWriter.tla").write_text(exact)
    (folder / f"{case}.cfg").write_text(config)
    cmd = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
           "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        cmd.extend(("-dump", "dot,actionlabels", "graph.dot"))
    cmd.append("ReadersWriter")
    run = subprocess.run(cmd, cwd=folder, capture_output=True, text=True, timeout=70)
    lines = run.stdout.splitlines()
    counts = [match for line in lines if (match := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert run.returncode != 0 and expected in run.stdout, run.stdout + run.stderr
        first = next(i for i, line in enumerate(lines) if expected in line)
        last = next(i for i in range(first, len(lines)) if SUPPORT["COUNTS"].search(lines[i]))
        witness = [line for line in lines[first:last] if not line.startswith("Finished checking temporal")]
    else:
        assert run.returncode == 0 and "No error has been found" in run.stdout, run.stdout + run.stderr
    assert counts
    return {"version": lines[0], "exit": run.returncode, "distinct": int(counts[-1][2]), "witness": witness}


def native_step(state, entries, action, client):
    """Apply an exact native eligibility guard and update only the accepted host state."""
    queue, held, phases, issued = state
    phase = phases[client - 1]
    if action == "Request":
        if not entries["request"](phase):
            return "Used", state
        queue, issued, new_phase, status = (*queue, client), (*issued, client), 1, "Queued"
    elif action == "Release":
        if not entries["release"](phase):
            return "Denied", state
        held, new_phase, status = held - {client}, 3, "Released"
    else:
        if client in READERS:
            before = queue[:queue.index(client)] if client in queue else ()
            allowed = entries["reader"](phase, bool(held & WRITERS), bool(set(before) & WRITERS))
        else:
            allowed = entries["writer"](phase, bool(queue and queue[0] == client), not held)
        if not allowed:
            return "Wait", state
        queue, held, new_phase, status = tuple(item for item in queue if item != client), held | {client}, 2, "Granted"
    return status, (queue, held, (*phases[:client - 1], new_phase, *phases[client:]), issued)


def host_overlap(initial, entries, commands):
    """Race actual host calls and retain an independent atomic serial witness."""
    state = initial
    gate = Barrier(2)
    lock = Lock()

    def attempt(action, client):
        """Synchronize invocation overlap and serialize the exact host state update."""
        nonlocal state
        gate.wait(timeout=3)
        with lock:
            answer, state = native_step(state, entries, action, client)
            return answer

    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(attempt, *cmd) for cmd in commands]
        replies = tuple(job.result(timeout=5) for job in jobs)
    witnesses = []
    for order in permutations((0, 1)):
        possible = initial
        expected = {}
        for index in order:
            expected[index], possible = reference(possible, *commands[index])
        if possible == state and replies == (expected[0], expected[1]):
            witnesses.append(order)
    assert witnesses
    return {"commands": commands, "replies": replies, "witnesses": witnesses, "queue": state[0],
            "holders": sorted(state[1]), "phases": state[2]}


def sequential(entries):
    """Check both public queue shapes and repeated reader release against the independent reference."""
    traces = (
        (("Request", 1), ("Request", 3), ("Request", 2), ("Request", 4), ("Grant", 1), ("Grant", 2),
         ("Release", 1), ("Grant", 3), ("Grant", 4), ("Release", 3), ("Grant", 2)),
        (("Request", 1), ("Request", 2), ("Request", 3), ("Grant", 2), ("Grant", 1), ("Release", 1),
         ("Release", 1), ("Grant", 3), ("Release", 2), ("Grant", 3)),
    )
    observations = []
    for trace in traces:
        state = INIT
        for command in trace:
            actual, after = native_step(state, entries, *command)
            assert (actual, after) == reference(state, *command)
            queue, held, phases, issued = state = after
            observations.append({"cmd": command, "reply": actual, "queue": queue, "holders": sorted(held),
                                 "phases": phases, "issued": issued})
    return observations


def native(client, packages):
    """Check all native guard inputs and selected races at each optimization."""
    grids = {"request": (list(product(range(4))), lambda s: s == 0),
             "reader": (list(product(range(4), range(2), range(2))), lambda s, h, b: s == 1 and not h and not b),
             "writer": (list(product(range(4), range(2), range(2))), lambda s, h, e: s == 1 and h and e),
             "release": (list(product(range(4))), lambda s: s == 2)}
    responses, races, serial = {}, [], []
    for optimize in (False, True):
        entries = {}
        for name, (published, record) in packages.items():
            payload = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                     "artifact_kind": "c_shared", "optimize": optimize})
            fn = getattr(ctypes.CDLL(payload["artifact"]), f'llmlang_c_{record["package"]}_guard')
            grid, oracle = grids[name]
            fn.argtypes = (ctypes.c_int64,) * len(grid[0])
            fn.restype = ctypes.c_int64
            entries[name] = fn
            values = [fn(*args) for args in grid]
            assert values == [int(oracle(*args)) for args in grid]
            responses[name] = {"inputs": grid, "outcomes": values}
        a = reference(INIT, "Request", 1)[1]
        readers = reference(a, "Request", 2)[1]
        x = reference(INIT, "Request", 3)[1]
        writers = reference(x, "Request", 4)[1]
        joined = [host_overlap(a, entries, (("Grant", 1), ("Request", 3))),
                  host_overlap(readers, entries, (("Grant", 1), ("Grant", 2))),
                  host_overlap(writers, entries, (("Grant", 3), ("Grant", 4)))]
        assert [row["replies"] for row in joined] == [("Granted", "Queued"), ("Granted", "Granted"), ("Granted", "Wait")]
        assert [row["holders"] for row in joined] == [[1], [1, 2], [3]]
        races.append(joined)
        serial.append(sequential(entries))
    assert races[0] == races[1]
    assert serial[0] == serial[1]
    return responses, races[0], serial[0]


def main():
    """Compare projected TLA state changes, real counterexamples and separate native guard traces."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t34-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                packages = author(client)
                native_guards, overlap, serial = native(client, packages)
        finally:
            PRICE["shutdown_suite_daemons"]()
        model = source(packages)
        results = {case: tlc(args.tlc, work / case, model, case) for case in CONFIGS}
        observed = compare(work / "safety" / "graph.dot", enumerate_graph())
        bypass = decode("\n".join(results["bypass"]["witness"]))
        assert any(bypass[3].index(writer) < bypass[3].index(reader) for reader in bypass[1] & READERS for writer in WRITERS
                   if writer in bypass[0])
        collision = decode("\n".join(results["collision"]["witness"]))
        assert collision[1] & READERS and collision[1] & WRITERS
        stalled = decode("\n".join(results["missing_writer_fairness"]["witness"]))
        assert not stalled[1] and stalled[0][0] == 3
        assert all(reference(stalled, "Grant", client)[0] == "Wait" for client in CLIENTS if client != 3)
        assert all(reference(stalled, "Release", client)[0] == "Denied" for client in CLIENTS)
        assert any("Stuttering" in line for line in results["missing_writer_fairness"]["witness"])
        if args.generated:
            args.generated.mkdir()
            (args.generated / "ReadersWriter.tla").write_text(model)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "server_sha256": digest(args.server.read_bytes()),
                      "tlc_sha256": digest(args.tlc.read_bytes()), "java": subprocess.check_output(
                          ["java", "-version"], stderr=subprocess.STDOUT, text=True).splitlines()[0],
                      "bindings": {name: row for name, (_, row) in packages.items()}, "native_guards": native_guards,
                      "native_overlap": overlap, "native_sequential": serial, "graph": observed,
                      "model_sha256": digest(model.encode()), "tlc": results,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, ROOT / "agent-test-tasks/examples/T34-readers-writer-lock.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
