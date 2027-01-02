"""Check joint-quorum agreement with exact guards and replay a persisted ballot history."""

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
TEMPLATE = HERE / "Joint.template.tla"
MEMBERS = (1, 2, 3, 4)
OLD, NEW = frozenset((1, 2, 3)), frozenset((2, 3, 4))
EMPTY = frozenset()
INIT = (False, EMPTY, EMPTY, EMPTY, EMPTY, 0, 0, EMPTY, EMPTY, 0, 0)
FIELDS = ("ready_d", "prepared_old", "prepared_new", "seen_old", "seen_new", "proposed_old", "proposed_new",
          "accepted_old", "accepted_new", "installed", "learned")
VARIANTS = {
    "safety": ("SafetySpec", True, True, False, True, None),
    "old_only": ("SafetySpec", True, False, False, True, None),
    "new_only": ("SafetySpec", False, True, False, True, None),
    "progress": ("ProgressSpec", False, True, False, True, None),
    "ignore_accepted": ("SafetySpec", True, True, True, True, "Invariant Safety is violated"),
    "no_promise_delivery": ("ProgressSpec", False, True, False, False, "Temporal properties were violated"),
}


def digest(data):
    """Identify exact source, snapshots and model portions."""
    return sha256(data).hexdigest()


def author(client):
    """Verify scalar joint quorum and persistence-gate contracts and retain exact production IR."""
    pair_old = "((a == 1 and b == 1) or (a == 1 and c == 1) or (b == 1 and c == 1))"
    pair_new = "((b == 1 and c == 1) or (b == 1 and d == 1) or (c == 1 and d == 1))"
    no_old = "((a == 0 or b == 0) and (a == 0 or c == 0) and (b == 0 or c == 0))"
    no_new = "((b == 0 or c == 0) and (b == 0 or d == 0) and (c == 0 or d == 0))"
    operations = {
        "joint": ("(a: I64, b: I64, c: I64, d: I64) -> I64",
                  "0 <= a <= 1 and 0 <= b <= 1 and 0 <= c <= 1 and 0 <= d <= 1",
                  f"{pair_old} and {pair_new}", f"{no_old} or {no_new}",
                  "{ if a + b + c < 2 { return 0; } if b + c + d < 2 { return 0; } return 1; }"),
        "vote": ("(ballot: I64, promise: I64, ready: I64) -> I64", "1 <= ballot <= 2 and 0 <= promise <= 2 and 0 <= ready <= 1",
                 "ballot >= promise and ready == 1", "ballot < promise or ready != 1",
                 "{ if ballot < promise { return 0; } return ready; }"),
    }
    result = {}
    for name, (signature, pre, yes, no, body) in operations.items():
        package = f"t39_{name}"
        work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        edited = PRICE["change"](client, work, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, "guard", signature, body, pre, (f"({yes}) or result == 0", f"({no}) or result == 1"))])
        report = client.call("verify_workspace", PRICE["scope"](edited))["report"]["report"]
        assert report["status"] == "VERIFIED", (name, report.get("diagnostic"))
        ir, = (record for subset in report["contract_ir"].values() for record in subset.values())
        published = client.call("commit_workspace", PRICE["scope"](edited))
        result[name] = published, {"ids": edited["identities"], "ir": ir, "verification": report["status"]}
    return result


def model(bindings):
    """Generate the two finite predicates from exact typed result-zero implications."""
    text = []
    for name, (_, result) in bindings.items():
        ir = result["ir"]
        args, index = next((group["args"], i) for group in ir["ensures"] if group["op"] == "or"
                           for i, item in enumerate(group["args"]) if item["op"] == "==" and
                           item["args"][0].get("name") == "result" and item["args"][1].get("value") == "0")
        guard = r" \/ ".join(SUPPORT["translate"](part) for j, part in enumerate(args) if j != index)
        params = ", ".join(param["name"] for param in ir["parameters"])
        text.append(f"{name.title()}Guard({params}) == {guard}")
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(text))


def quorum(votes):
    """Independently require both old and new majorities from distinct members."""
    return len(OLD & votes) >= 2 and len(NEW & votes) >= 2


def change(state, **updates):
    """Project only the actual changed state fields in the independent model."""
    return tuple(updates.get(label, value) for label, value in zip(FIELDS, state, strict=True))


def reference(state, old_ballot, new_ballot):
    """Reconstruct each prepare, frozen proposal, acceptance and possible exact learner certificate."""
    ready, pre_old, pre_new, replies_old, replies_new, old, new, votes_old, votes_new, installed, _ = state
    if not ready:
        yield "Transfer", change(state, ready_d=True)
    for member in MEMBERS:
        admitted = member != 4 or ready
        prior_high = member in pre_new or member in votes_new
        if old_ballot and admitted and not prior_high and member not in pre_old:
            yield "PrepareOld", change(state, prepared_old=pre_old | {member})
        if new_ballot and admitted and member not in pre_new:
            yield "PrepareNew", change(state, prepared_new=pre_new | {member})
        if not installed and not old and member in pre_old - replies_old:
            found = replies_old | {member}
            yield "ReceiveOld", change(state, seen_old=found, proposed_old=int(quorum(found)))
        if not installed and not new and member in pre_new - replies_new:
            found = replies_new | {member}
            selected = (1 if found & votes_old else 2) if quorum(found) else 0
            yield "ReceiveNew", change(state, seen_new=found, proposed_new=selected)
        if old and admitted and not prior_high and member not in votes_old:
            yield "AcceptOld", change(state, accepted_old=votes_old | {member})
        if new and admitted and member not in votes_new:
            yield "AcceptNew", change(state, accepted_new=votes_new | {member})
    if not installed and quorum(votes_old):
        yield "LearnOld", change(state, installed=old, learned=1)
    if not installed and quorum(votes_new):
        yield "LearnNew", change(state, installed=new, learned=2)


def independent(old, new):
    """Enumerate deterministic finite interleavings with late responses and durable vote history."""
    states, edges, queue = {INIT}, set(), deque((INIT,))
    while queue:
        state = queue.popleft()
        for label, after in reference(state, old, new):
            edges.add((state, label, after))
            if after not in states:
                queue.append(after)
                states.add(after)
    return states, edges


def decode(text):
    """Decode the projected DOT state without evaluating generated transitions."""
    data = dict(re.findall(r"\b(\w+) = (\{[^}]*\}|TRUE|FALSE|\d+)", text))
    return tuple((data[label] == "TRUE") if label == "ready_d" else
                 frozenset(map(int, re.findall(r"\d+", data[label]))) if data[label].startswith("{") else int(data[label])
                 for label in FIELDS)


def compare(path, expected):
    """Compare every concrete TLC safety state and labeled successor."""
    nodes, rows = {}, []
    for line in path.read_text().splitlines():
        arrow = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if arrow:
            rows.append(arrow.groups())
        elif node:
            nodes[node[1]] = decode(json.loads(node[2]))
    names = {"OldPrepareAny": "PrepareOld", "NewPrepareAny": "PrepareNew", "OldReplyAny": "ReceiveOld",
             "NewReplyAny": "ReceiveNew", "OldAcceptAny": "AcceptOld", "NewAcceptAny": "AcceptNew"}
    actual = {(nodes[src], names.get(name, name), nodes[dst]) for src, dst, name in rows}
    assert set(nodes.values()) == expected[0] and actual == expected[1], (
        len(nodes), len(expected[0]), len(actual), len(expected[1]), list(actual - expected[1])[:2])
    return {"states": len(nodes), "edges": len(actual), "edge_rows": len(rows),
            "by_operation": Counter(name for _, name, _ in actual)}


def tlc(jar, folder, source, case):
    """Use the exact TLC input and retain actual invariant or fairness witnesses."""
    folder.mkdir()
    spec, old, new, ignored, fair, diagnostic = VARIANTS[case]
    flags = " ".join(f"{name} = {str(value).upper()}" for name, value in
                     zip(("OldBallot", "NewBallot", "IgnoreAccepted", "FairPromises"), (old, new, ignored, fair), strict=True))
    config = f"SPECIFICATION {spec}\nCONSTANTS {flags}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n"
    if spec == "ProgressSpec":
        config += "PROPERTY EventuallyInstall\n"
    (folder / "Joint.tla").write_text(source)
    (folder / f"{case}.cfg").write_text(config)
    cmd = ["java", "-Xmx1024m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
           "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case in ("safety", "old_only", "new_only"):
        cmd.extend(("-dump", "dot,actionlabels", "graph.dot"))
    cmd.append("Joint")
    run = subprocess.run(cmd, cwd=folder, capture_output=True, text=True, timeout=230)
    lines = run.stdout.splitlines()
    counts = [m for row in lines if (m := SUPPORT["COUNTS"].search(row))]
    witness = []
    if diagnostic:
        assert run.returncode != 0 and diagnostic in run.stdout, run.stdout + run.stderr
        first = next(i for i, row in enumerate(lines) if diagnostic in row)
        last = next(i for i, row in enumerate(lines[first:], first) if SUPPORT["COUNTS"].search(row))
        witness = [row for row in lines[first:last] if not row.startswith("Finished checking temporal")]
    else:
        assert run.returncode == 0 and "No error has been found" in run.stdout, run.stdout + run.stderr
    assert counts
    return {"version": lines[0], "exit": run.returncode, "distinct": int(counts[-1][2]), "witness": witness}


def native(client, packages, optimize):
    """Load exact guarded quorum and promise checks for the separate host replay."""
    functions = {}
    for name, (package, _) in packages.items():
        built = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": optimize})
        runtime = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_t39_{name}_guard")
        runtime.argtypes = (ctypes.c_int64,) * (4 if name == "joint" else 3)
        runtime.restype = ctypes.c_int64
        functions[name] = runtime
    quorums = {}
    for flags in product((0, 1), repeat=4):
        participants = frozenset(i for i, present in enumerate(flags, 1) if present)
        actual = bool(functions["joint"](*flags))
        assert actual == quorum(participants)
        quorums["".join(map(str, flags))] = actual
    return functions, quorums


def durable(folder, guards):
    """Replay both persistent ballots and separately deliver joint learner certificates."""
    folder.mkdir()
    initial_prefix = "slot1:posted"
    stores = {member: folder / f"member-{member}.sqlite" for member in MEMBERS}
    for member, path in stores.items():
        with closing(sqlite3.connect(path, isolation_level=None)) as db:
            db.executescript("""CREATE TABLE metadata(prefix TEXT,promise INTEGER NOT NULL,ballot INTEGER NOT NULL,value TEXT);
                CREATE TABLE accepted(ballot INTEGER PRIMARY KEY,value TEXT NOT NULL);""")
            db.execute("INSERT INTO metadata VALUES(?,0,0,NULL)", (None if member == 4 else initial_prefix,))
    observations = []

    def act(member, ballot, operation, value=None, expected_prefix=initial_prefix):
        """Read persisted metadata afresh and either commit one local step or reject unchanged."""
        with closing(sqlite3.connect(stores[member], isolation_level=None)) as db:
            db.execute("BEGIN IMMEDIATE")
            prefix, promise, accepted, old_value = db.execute("SELECT * FROM metadata").fetchone()
            allowed = guards["vote"](ballot, promise, prefix == expected_prefix)
            if not allowed:
                result = ("Refused", promise)
            elif operation == "prepare":
                db.execute("UPDATE metadata SET promise=?", (ballot,))
                result = ("Promise", member, accepted, old_value)
            else:
                previous = db.execute("SELECT value FROM accepted WHERE ballot=?", (ballot,)).fetchone()
                if previous is not None and previous != (value,):
                    result = ("Refused", promise)
                else:
                    db.execute("INSERT OR IGNORE INTO accepted VALUES(?,?)", (ballot, value))
                    db.execute("UPDATE metadata SET promise=?,ballot=?,value=?", (ballot, ballot, value))
                    result = ("Accepted", member, ballot, value)
            db.commit()
        observations.append({"member": member, "ballot": ballot, "operation": operation, "reply": result})
        return result

    assert act(4, 2, "prepare") == ("Refused", 0)
    assert act(4, 2, "accept", "Y") == ("Refused", 0)
    with closing(sqlite3.connect(stores[4], isolation_level=None)) as db:
        assert db.execute("SELECT prefix,promise FROM metadata").fetchone() == (None, 0)
        db.execute("UPDATE metadata SET prefix=?", (initial_prefix,))
    assert act(4, 2, "prepare", expected_prefix="slot1:wrong") == ("Refused", 0)
    old = (2, 3)
    for site in old:
        assert act(site, 1, "prepare") == ("Promise", site, 0, None)
    assert quorum(set(old)) and not quorum({1, 2})
    first_certificate = [act(site, 1, "accept", "X") for site in old]
    promises = [act(site, 2, "prepare") for site in (1, 3, 4)]
    assert quorum({row[1] for row in promises})
    _, _, highest, selection = max(promises, key=lambda row: row[2])
    assert highest == 1 and selection == "X"
    assert act(3, 1, "accept", "X") == ("Refused", 2)
    second_certificate = [act(site, 2, "accept", selection) for site in old]
    assert act(2, 2, "accept", "Y") == ("Refused", 2)
    assert act(3, 2, "accept", "X") == second_certificate[-1]
    learner = folder / "learner.sqlite"
    with closing(sqlite3.connect(learner, isolation_level=None)) as db:
        db.executescript("""CREATE TABLE slot(id INTEGER PRIMARY KEY CHECK(id=2),prefix TEXT NOT NULL,
             value TEXT NOT NULL, configuration TEXT NOT NULL);""")

    def learn(responses):
        """Install a single value only after a distinct joint certificate is present."""
        votes = {row[1] for row in responses}
        ballot_values = {(row[2], row[3]) for row in responses}
        if len(ballot_values) != 1 or not guards["joint"](*(member in votes for member in MEMBERS)):
            return "Pending"
        _, value = ballot_values.pop()
        with closing(sqlite3.connect(learner, isolation_level=None)) as db:
            row = db.execute("SELECT value FROM slot WHERE id=2").fetchone()
            assert row is None or row == (value,)
            db.execute("INSERT OR IGNORE INTO slot VALUES(2,?,?,'BCD')", (initial_prefix, value))
        return value

    assert learn(first_certificate[:1] * 2) == "Pending"
    assert learn(second_certificate) == learn(first_certificate) == "X"
    with closing(sqlite3.connect(learner)) as db:
        learned, = db.execute("SELECT * FROM slot")
    return {"observations": observations, "first": first_certificate, "second": second_certificate,
            "learner_after_reordered_certificates": learned}


def main():
    """Check both ballot scopes and their race, then replay a separate durable certificate path."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t39-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                bindings = author(client)
                debug, masks = native(client, bindings, False)
                optimized, repeated = native(client, bindings, True)
                assert masks == repeated
                runtime = durable(work / "debug", debug)
                assert runtime == durable(work / "optimized", optimized)
        finally:
            PRICE["shutdown_suite_daemons"]()
        generated = model(bindings)
        results, graphs = {}, {}
        for case in VARIANTS:
            results[case] = tlc(args.tlc, work / case, generated, case)
            if case in ("safety", "old_only", "new_only"):
                old, new = VARIANTS[case][1:3]
                dot = work / case / "graph.dot"
                graphs[case] = compare(dot, independent(old, new))
                dot.unlink()
        wrong = decode("\n".join(results["ignore_accepted"]["witness"]))
        assert quorum(wrong[7]) and quorum(wrong[8]) and wrong[5] != wrong[6]
        deprived = decode("\n".join(results["no_promise_delivery"]["witness"]))
        assert not deprived[9] and {2, 3} <= deprived[2] and deprived[6] == 0
        assert any("Stuttering" in line for line in results["no_promise_delivery"]["witness"])
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Joint.tla").write_text(generated)
            for case in VARIANTS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "server_sha256": digest(args.server.read_bytes()), "tlc_sha256": digest(args.tlc.read_bytes()),
                      "bindings": {name: details for name, (_, details) in bindings.items()},
                      "model_sha256": digest(generated.encode()), "graphs": graphs, "tlc": results,
                      "native_quorum_masks": masks, "durable": runtime,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, ROOT / "agent-test-tasks/examples/T39-consensus-reconfiguration.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
