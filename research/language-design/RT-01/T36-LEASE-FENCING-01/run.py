"""Generate and check bounded lease fencing and replay a durable authority."""

import argparse
from collections import Counter, deque
from contextlib import closing
import ctypes
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import runpy
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T31 = HERE.parent / "T31-FIFO-MUTEX-01/run.py"
SUPPORT = runpy.run_path(str(T31))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "Lease.template.tla"
ZERO = (0, 0, 0, 0)
START = (0, 0, 0, 0, (), (ZERO, ZERO), 0, ())
GUARDS = {
    "acquire": ("(now: I64, due: I64) -> I64", "0 <= now <= 5 and 0 <= due <= 7",
                "now >= due", "now < due", "{ if now < due { return 0; } return 1; }"),
    "live": ("(now: I64, due: I64, caller: I64, holder: I64, submitted: I64, latest: I64) -> I64",
             "0 <= now <= 5 and 0 <= due <= 7 and 1 <= caller <= 2 and 0 <= holder <= 2 "
             "and 0 <= submitted <= 3 and 0 <= latest <= 3",
             "now < due and caller == holder and submitted == latest and latest > 0",
             "now >= due or caller != holder or submitted != latest or latest <= 0",
             "{ if now >= due { return 0; } if caller != holder { return 0; } "
             "if submitted != latest { return 0; } if latest == 0 { return 0; } return 1; }"),
}
CONFIGS = {"safety": ("SafetySpec", False, True, None),
           "deadline": ("SafetySpec", True, True, "Invariant Safety is violated"),
           "delivery": ("DeliverySpec", False, True, None),
           "no_fairness": ("DeliverySpec", False, False, "Temporal properties were violated")}


def digest(raw):
    """Identify exact typed inputs, model and source bytes."""
    return sha256(raw).hexdigest()


def authorize(client):
    """Bind exact production scalar contracts to time and generation guard decisions."""
    result = {}
    for name, (signature, requirements, yes, no, body) in GUARDS.items():
        package = f"t36_{name}"
        workspace = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        report = PRICE["change"](client, workspace, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, "guard", signature, body, requirements,
            (f"({yes}) or result == 0", f"({no}) or result == 1"))])
        verification = client.call("verify_workspace", PRICE["scope"](report))["report"]["report"]
        assert verification["status"] == "VERIFIED"
        ir, = (source for procedures in verification["contract_ir"].values() for source in procedures.values())
        assert ir["returns"] == "I64" and all(param["type"] == "I64" for param in ir["parameters"])
        published = client.call("commit_workspace", PRICE["scope"](report))
        result[name] = published, {"identity": report["identities"], "contract_ir": ir, "verification": verification["status"]}
    return result


def source(bindings):
    """Project each generated Boolean eligibility predicate from the exact production SPG contract."""
    statements = []
    for name, (_, record) in bindings.items():
        ir = record["contract_ir"]
        clauses, index = next((group["args"], index) for group in ir["ensures"] if group["op"] == "or"
                              for index, clause in enumerate(group["args"]) if clause["op"] == "==" and
                              clause["args"][0].get("name") == "result" and clause["args"][1].get("value") == "0")
        props = r" \/ ".join(SUPPORT["translate"](clause) for i, clause in enumerate(clauses) if i != index)
        params = ", ".join(item["name"] for item in ir["parameters"])
        statements.append(f"{name.title()}Guard({params}) == {props}")
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(statements))


def reference(state, cmd):
    """Compute a complete authority step using the original grant history and immutable receipts."""
    tick, worker, epoch, due, grants, receipts, total, log = state
    op, *args = cmd
    if op == "Tick":
        if tick == 5:
            return "Horizon", state
        return "Tick", (tick + 1, *state[1:])
    if op == "Acquire":
        candidate, = args
        if epoch and tick < due:
            return ("Grant", epoch, due) if worker == candidate else "Busy", state
        if epoch == 3:
            return "Horizon", state
        return ("Grant", epoch + 1, tick + 2), (tick, candidate, epoch + 1, tick + 2,
                                                (*grants, 2 * tick + candidate), receipts, total, log)
    candidate, presented, key, units = args
    if not epoch or worker != candidate or presented != epoch or tick >= due:
        return "Fenced", state
    saved = receipts[key - 1]
    if saved[0]:
        return ("Applied", saved[1]) if units == saved[0] else "Conflict", state
    updated = list(receipts)
    updated[key - 1] = (units, total + units, tick, epoch)
    return ("Applied", total + units), (tick, worker, epoch, due, grants, tuple(updated), total + units, (*log, key))


def independent():
    """Enumerate every request token from zero through the current epoch in every reachable state."""
    seen, edges, pending = {START}, set(), deque((START,))
    replies = Counter()
    while pending:
        state = pending.popleft()
        actions = [("Tick",), ("Acquire", 1), ("Acquire", 2)]
        actions.extend(("Add", *params) for params in product((1, 2), range(state[2] + 1), (1, 2), (1, 2)))
        for action in actions:
            answer, after = reference(state, action)
            replies[answer if isinstance(answer, str) else answer[0]] += 1
            if state == after:
                continue
            edges.add((state, action[0], after))
            if after not in seen:
                seen.add(after)
                pending.append(after)
    return seen, edges, replies


def decode(text):
    """Decode the TLC state including the two four-field frozen receipt vectors."""
    portions = dict(re.findall(r"\b(clock|owner|epoch|deadline|grants|receipts|total|log) = "
                               r"(<<<<.*?>>>>|<<[^>]*>>|\d+)", text))
    values = lambda name: tuple(map(int, re.findall(r"\d+", portions[name])))
    receipts = values("receipts")
    return (*(int(portions[name]) for name in ("clock", "owner", "epoch", "deadline")), values("grants"),
            (receipts[:4], receipts[4:]), int(portions["total"]), values("log"))


def compare(path, independent_graph):
    """Match every complete state and state-changing edge in the TLC dump."""
    nodes, arrows = {}, []
    for line in path.read_text().splitlines():
        arrow = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        vertex = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if arrow:
            arrows.append(arrow.groups())
        elif vertex:
            nodes[vertex[1]] = decode(json.loads(vertex[2]))
    labels = {"Tick": "Tick", "Acquire": "Acquire", "GrantDelivery": "Acquire", "Add": "Add", "WriteDelivery": "Add"}
    edges = {(nodes[src], labels[name], nodes[dst]) for src, dst, name in arrows}
    assert set(nodes.values()) == independent_graph[0] and edges == independent_graph[1], (
        len(nodes), len(independent_graph[0]), len(edges), len(independent_graph[1]), list(edges - independent_graph[1])[:2])
    return {"states": len(nodes), "edges": len(edges), "edge_rows": len(arrows), "by_action": Counter(edge[1] for edge in edges),
            "request_replies": independent_graph[2]}


def check_tlc(jar, work, generated, case):
    """Check a finite safety or one-action delivery configuration and retain the exact witness."""
    spec, deadline, fair, expected = CONFIGS[case]
    work.mkdir()
    config = f"SPECIFICATION {spec}\nCONSTANTS IgnoreDeadline = {str(deadline).upper()} FairDelivery = {str(fair).upper()}\n"
    config += "INVARIANT Safety\nCHECK_DEADLOCK FALSE\n"
    if spec == "DeliverySpec":
        config += "PROPERTY EventuallyApplied\n"
    (work / "Lease.tla").write_text(generated)
    (work / f"{case}.cfg").write_text(config)
    command = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        command.extend(("-dump", "dot,actionlabels", "graph.dot"))
    command.append("Lease")
    result = subprocess.run(command, cwd=work, capture_output=True, text=True, timeout=100)
    lines = result.stdout.splitlines()
    counts = [match for line in lines if (match := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert result.returncode != 0 and expected in result.stdout, result.stdout + result.stderr
        first = next(i for i, line in enumerate(lines) if expected in line)
        last = next(i for i in range(first, len(lines)) if SUPPORT["COUNTS"].search(lines[i]))
        witness = [line for line in lines[first:last] if not line.startswith("Finished checking temporal")]
    else:
        assert result.returncode == 0 and "No error has been found" in result.stdout, result.stdout + result.stderr
    assert counts
    return {"version": lines[0], "exit": result.returncode, "distinct": int(counts[-1][2]), "witness": witness}


def native(client, packages, optimize):
    """Load both compiled scalar guards that control the real storage authority fixture."""
    result = {}
    for name, (published, _) in packages.items():
        artifact = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
        guard = getattr(ctypes.CDLL(artifact["artifact"]), f"llmlang_c_t36_{name}_guard")
        guard.restype = ctypes.c_int64
        guard.argtypes = (ctypes.c_int64,) * (2 if name == "acquire" else 6)
        result[name] = guard
    return result


def runtime(path, guards):
    """Replay a real SQLite storage authority with cold connections and delayed requests."""
    connect = lambda: sqlite3.connect(path, isolation_level=None)
    with closing(connect()) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.executescript("""CREATE TABLE authority(clock INTEGER NOT NULL, owner INTEGER NOT NULL,
             epoch INTEGER NOT NULL, deadline INTEGER NOT NULL, total INTEGER NOT NULL);
             INSERT INTO authority VALUES(0,0,0,0,0);
             CREATE TABLE receipts(key INTEGER PRIMARY KEY, units INTEGER NOT NULL, total INTEGER NOT NULL);""")
    expected = START
    evidence = []
    actions = (("Acquire", 1), ("Add", 1, 1, 1, 2), ("Tick",), ("Acquire", 1), ("Tick",),
               ("Add", 1, 1, 1, 1), ("Add", 1, 1, 2, 1), ("Acquire", 2), ("Add", 2, 2, 1, 2),
               ("Add", 2, 2, 1, 1), ("Add", 1, 2, 2, 1), ("Add", 2, 2, 2, 1), ("Tick",),
               ("Acquire", 1), ("Tick",), ("Add", 2, 2, 2, 1), ("Acquire", 1), ("Add", 1, 1, 1, 2),
               ("Add", 1, 3, 2, 1), ("Tick",), ("Acquire", 1))
    for action in actions:
        # Each delivered action uses a fresh handle and trusts only the authority's persisted clock.
        with closing(connect()) as db:
            db.execute("BEGIN IMMEDIATE")
            now, owner, epoch, due, total = db.execute("SELECT * FROM authority").fetchone()
            kind, *args = action
            if kind == "Tick":
                db.execute("UPDATE authority SET clock=clock+1")
                reply = "Tick"
            elif kind == "Acquire":
                who, = args
                if not guards["acquire"](now, due):
                    reply = ("Grant", epoch, due) if owner == who else "Busy"
                else:
                    reply = ("Grant", epoch + 1, now + 2)
                    db.execute("UPDATE authority SET owner=?,epoch=?,deadline=?", (who, epoch + 1, now + 2))
            else:
                who, token, key, units = args
                if not guards["live"](now, due, who, owner, token, epoch):
                    reply = "Fenced"
                else:
                    prior = db.execute("SELECT units,total FROM receipts WHERE key=?", (key,)).fetchone()
                    if prior is None:
                        total += units
                        db.execute("INSERT INTO receipts VALUES(?,?,?)", (key, units, total))
                        db.execute("UPDATE authority SET total=?", (total,))
                        reply = ("Applied", total)
                    else:
                        reply = ("Applied", prior[1]) if prior[0] == units else "Conflict"
            db.commit()
        wanted, expected = reference(expected, action)
        assert wanted == reply, (action, wanted, reply)
        with closing(connect()) as reader:
            authority = reader.execute("SELECT * FROM authority").fetchone()
            receipts = tuple(reader.execute("SELECT * FROM receipts ORDER BY key"))
        assert authority == (*expected[:4], expected[6])
        assert receipts == tuple((idx + 1, row[0], row[1]) for idx, row in enumerate(expected[5]) if row[0])
        evidence.append({"action": action, "reply": reply, "authority": authority, "receipts": receipts})
    return evidence


def main():
    """Replay typed guard generation, TLC models, and durable controlled authority actions."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t36-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                bindings = authorize(client)
                durable = runtime(work / "authority-debug.sqlite", native(client, bindings, False))
                assert durable == runtime(work / "authority-optimized.sqlite", native(client, bindings, True))
        finally:
            PRICE["shutdown_suite_daemons"]()
        generated = source(bindings)
        outcomes = {case: check_tlc(args.tlc, work / case, generated, case) for case in CONFIGS}
        reference_graph = compare(work / "safety" / "graph.dot", independent())
        stale = decode("\n".join(outcomes["deadline"]["witness"]))
        assert any(row[0] > 0 and row[2] >= stale[3] for row in stale[5])
        loop = decode("\n".join(outcomes["no_fairness"]["witness"]))
        assert loop[0] < loop[3] and not loop[5][0][0] and reference(loop, ("Add", 1, 1, 1, 2))[0] == ("Applied", 2)
        assert any("Stuttering" in row for row in outcomes["no_fairness"]["witness"])
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Lease.tla").write_text(generated)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "server_sha256": digest(args.server.read_bytes()), "tlc_sha256": digest(args.tlc.read_bytes()),
                      "java": subprocess.check_output(["java", "-version"], stderr=subprocess.STDOUT, text=True).splitlines()[0],
                      "graph": reference_graph, "model_sha256": digest(generated.encode()),
                      "bindings": {tag: record for tag, (_, record) in bindings.items()},
                      "tlc": outcomes, "runtime": durable,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, ROOT / "agent-test-tasks/examples/T36-lease-fencing.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
