"""Check exact prefix guards, finite quorum progress and separate SQLite replay."""

import argparse
from collections import Counter, deque
from contextlib import closing
from hashlib import sha256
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
TEMPLATE = HERE / "Log.template.tla"
ZERO = (0, 0)
EMPTY = (frozenset(), frozenset())
INIT = ((), ZERO, EMPTY, EMPTY, ZERO, 0, ())
CONFIGS = {"safety": ("SafetySpec", False, True, None),
           "progress": ("ProgressSpec", False, True, None),
           "early_apply": ("SafetySpec", True, True, "Invariant Safety is violated"),
           "no_ack_fairness": ("ProgressSpec", False, False, "Temporal properties were violated")}
GUARDS = {
    "append": ("(index: I64, length: I64) -> I64", "1 <= index <= 2 and 0 <= length <= 2",
               "(index == 1 and length == 0) or (index == 2 and length == 1)",
               "(index != 1 or length != 0) and (index != 2 or length != 1)",
               "{ if index == length + 1 { return 1; } return 0; }"),
    "ack": ("(incoming: I64, recorded: I64) -> I64", "1 <= incoming <= 2 and 0 <= recorded <= 2",
            "incoming > recorded", "incoming <= recorded",
            "{ if incoming > recorded { return 1; } return 0; }"),
    "apply": ("(bound: I64, count: I64) -> I64", "0 <= bound <= 2 and 0 <= count <= 2",
              "bound > count", "bound <= count",
              "{ if bound > count { return 1; } return 0; }"),
}


def digest(data):
    """Identify exact source, bindings and modeled inputs."""
    return sha256(data).hexdigest()


def project(client):
    """Verify exact scalar guards for append, monotone acknowledgement and apply."""
    irs = {}
    for name, (signature, pre, yes, no, body) in GUARDS.items():
        package = f"t38_{name}"
        workspace = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        change = PRICE["change"](client, workspace, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, "guard", signature, body, pre, (f"({yes}) or result == 0", f"({no}) or result == 1"))])
        preview = client.call("verify_workspace", PRICE["scope"](change))["report"]["report"]
        assert preview["status"] == "VERIFIED"
        ir, = (record for group in preview["contract_ir"].values() for record in group.values())
        client.call("commit_workspace", PRICE["scope"](change))
        irs[name] = {"contract_ir": ir, "identities": change["identities"]}
    return irs


def model(contracts):
    """Build the generated TLA guard section from exact typed result implications."""
    statements = []
    for name, record in contracts.items():
        ir = record["contract_ir"]
        operands, index = next((item["args"], i) for item in ir["ensures"] if item["op"] == "or"
                               for i, expr in enumerate(item["args"]) if expr["op"] == "==" and
                               expr["args"][0].get("name") == "result" and expr["args"][1].get("value") == "0")
        expression = r" \/ ".join(SUPPORT["translate"](operand) for i, operand in enumerate(operands) if i != index)
        params = ", ".join(arg["name"] for arg in ir["parameters"])
        statements.append(f"{name.title()}Guard({params}) == {expression}")
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(statements))


def updated(record, i, value):
    """Update exactly one follower's durable or transport field."""
    return (*record[:i], value, *record[i + 1:])


def reference(state):
    """Enumerate the exact state-changing prefix, transport and apply transitions."""
    leader, local, offered, emitted, counted, committed, applied = state
    for key in (1, 2):
        if key not in leader:
            yield "Append", ((*leader, key), *state[1:])
    for f in range(2):
        for index in range(1, len(leader) + 1):
            if index > counted[f] and index not in offered[f]:
                yield "Send", (*state[:2], updated(offered, f, offered[f] | {index}), *state[3:])
            if index in offered[f] and index == local[f] + 1:
                yield "Replicate", (leader, updated(local, f, index), *state[2:])
            if index in emitted[f] and index > counted[f]:
                changed = updated(counted, f, index)
                yield "Acknowledge", (*state[:4], changed, max(changed), applied)
        if local[f] and local[f] not in emitted[f]:
            yield "Emit", (*state[:3], updated(emitted, f, emitted[f] | {local[f]}), *state[4:])
    if len(applied) < committed:
        yield "Apply", (*state[:6], (*applied, leader[len(applied)]))


def reference_graph():
    """Explore both append orders while preserving the exact follower and receipt stages."""
    seen, pending, edges = {INIT}, deque((INIT,)), set()
    while pending:
        state = pending.popleft()
        for operation, later in reference(state):
            edges.add((state, operation, later))
            if later not in seen:
                pending.append(later)
                seen.add(later)
    return seen, edges


def decode(text):
    """Parse exact follower bit sets and numeric prefixes from TLC state text."""
    parts = dict(re.findall(r"\b(leader|replica|sent|ack_sent|acknowledged|committed|applied) = "
                            r"(<<\{.*?\}>>|<<[^>]*>>|\d+)", text))
    numbers = lambda label: tuple(map(int, re.findall(r"\d+", parts[label])))
    bits = lambda label: tuple(frozenset(map(int, re.findall(r"\d+", group))) for group in re.findall(r"\{(.*?)\}", parts[label]))
    return (numbers("leader"), numbers("replica"), bits("sent"), bits("ack_sent"),
            numbers("acknowledged"), int(parts["committed"]), numbers("applied"))


def compare(path, independent):
    """Check concrete TLC labels and projected state changes without relying on counts alone."""
    nodes, arrows = {}, []
    for line in path.read_text().splitlines():
        edge = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if edge:
            arrows.append(edge.groups())
        elif node:
            nodes[node[1]] = decode(json.loads(node[2]))
    labels = {label: label for label in ("Append", "Send", "Replicate", "Emit", "Acknowledge", "Apply")} | {
        "Offer": "Send", "LeaderAppend": "Append", "AppendAny": "Append", "ReplicateAny": "Replicate",
        "EmitAny": "Emit", "AcknowledgeAny": "Acknowledge"}
    concrete = {(nodes[left], labels[label], nodes[right]) for left, right, label in arrows}
    assert set(nodes.values()) == independent[0] and concrete == independent[1]
    return {"states": len(nodes), "edges": len(concrete), "edge_rows": len(arrows),
            "by_operation": Counter(op for _, op, _ in concrete)}


def tlc(jar, work, generated, case):
    """Check the declared exact finite safety and fairness input and preserve its actual witness."""
    work.mkdir()
    spec, premature, fair, expected = CONFIGS[case]
    config = (f"SPECIFICATION {spec}\nCONSTANTS UseLogLength = {str(premature).upper()} "
              f"FairAcknowledgment = {str(fair).upper()}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n")
    if spec == "ProgressSpec":
        config += "PROPERTY EventuallyApplied\n"
    (work / "Log.tla").write_text(generated)
    (work / f"{case}.cfg").write_text(config)
    cmd = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
           "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        cmd.extend(("-dump", "dot,actionlabels", "graph.dot"))
    cmd.append("Log")
    run = subprocess.run(cmd, cwd=work, capture_output=True, text=True, timeout=100)
    lines = run.stdout.splitlines()
    matches = [match for line in lines if (match := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert run.returncode != 0 and expected in run.stdout, run.stdout + run.stderr
        first = next(i for i, line in enumerate(lines) if expected in line)
        last = next(i for i in range(first, len(lines)) if SUPPORT["COUNTS"].search(lines[i]))
        witness = [line for line in lines[first:last] if not line.startswith("Finished checking temporal")]
    else:
        assert run.returncode == 0 and "No error has been found" in run.stdout, run.stdout + run.stderr
    assert matches
    return {"version": lines[0], "exit": run.returncode, "distinct": int(matches[-1][2]), "witness": witness}


def durable(path):
    """Replay the non-unit example and malformed-prefix controls in separate SQLite stores."""
    files = {site: path / f"{site}.sqlite" for site in ("A", "B", "C")}

    def connection(site):
        """Open the actual site store afresh for an independent local operation."""
        return sqlite3.connect(files[site], isolation_level=None)

    def history(db, length=2):
        """Construct an exact prefix identity as ordered key and amount pairs."""
        return tuple(db.execute("SELECT key,amount FROM entries WHERE idx<=? ORDER BY idx", (length,)))

    def observe(label, response):
        """Read leader commitment and publication without a privilege on follower durability."""
        with closing(connection("A")) as db:
            commit, applied, total = db.execute("SELECT committed,applied,total FROM leader").fetchone()
            local = history(db)
            journal = tuple(db.execute("SELECT idx,key,balance FROM applied ORDER BY idx"))
            recorded = tuple(db.execute("SELECT site,idx FROM acknowledgements ORDER BY site"))
        leader_status = tuple(("Credited", row[0], row[2]) if index <= applied else ("Pending", index)
                              for index, row in ((i, journal[i - 1] if i <= applied else None) for i in range(1, len(local) + 1)))
        assert applied <= commit <= len(local)
        assert commit == max((index for _, index in recorded), default=0)
        assert total == sum(amount for _, amount in local[:applied])
        snapshots.append({"operation": label, "reply": response, "commit": commit, "applied": applied, "balance": total,
                          "journal": journal, "acknowledgements": recorded, "status": leader_status})

    def replicate(site, index, prefix, entry):
        """Append only an exact successor or repeat the current durable prefix."""
        with closing(connection(site)) as db:
            db.execute("BEGIN IMMEDIATE")
            existing = history(db)
            if len(existing) + 1 < index:
                reply = ("Gap", len(existing) + 1)
            elif existing[:index - 1] != prefix or (index <= len(existing) and existing[index - 1] != entry):
                reply = ("Conflict",)
            else:
                if index > len(existing):
                    db.execute("INSERT INTO entries VALUES(?,?,?)", (index, *entry))
                reply = ("Durable", len(history(db)))
            db.commit()
        return reply

    def acknowledge(site, index, prefix):
        """Count only a matching persisted remote prefix and keep a monotone site maximum."""
        with closing(connection("A")) as db:
            db.execute("BEGIN IMMEDIATE")
            if site not in ("B", "C") or index <= 0 or len(prefix) != index or prefix != history(db, index):
                db.rollback()
                return "Ignored"
            db.execute("INSERT INTO acknowledgements VALUES(?,?) ON CONFLICT(site) DO UPDATE SET idx=max(idx,excluded.idx)",
                       (site, index))
            db.execute("UPDATE leader SET committed=(SELECT max(idx) FROM acknowledgements)")
            db.commit()
        return "Recorded"

    def apply():
        """Publish only the next committed entry and preserve its exact result."""
        with closing(connection("A")) as db:
            db.execute("BEGIN IMMEDIATE")
            commit, applied, total = db.execute("SELECT committed,applied,total FROM leader").fetchone()
            if applied >= commit:
                db.rollback()
                return "Pending"
            index = applied + 1
            key, amount = db.execute("SELECT key,amount FROM entries WHERE idx=?", (index,)).fetchone()
            total += amount
            db.execute("INSERT INTO applied VALUES(?,?,?)", (index, key, total))
            db.execute("UPDATE leader SET applied=?,total=?", (index, total))
            db.commit()
        return ("Credited", index, total)

    def submit(key, amount):
        """Bind a new key once and read its immutable application result on later retries."""
        with closing(connection("A")) as db:
            db.execute("BEGIN IMMEDIATE")
            existing = db.execute("SELECT idx,amount FROM entries WHERE key=?", (key,)).fetchone()
            if existing is None:
                index, = db.execute("SELECT coalesce(max(idx),0)+1 FROM entries").fetchone()
                assert index <= 2
                db.execute("INSERT INTO entries VALUES(?,?,?)", (index, key, amount))
            else:
                index, stored = existing
                if amount != stored:
                    db.rollback()
                    return "Conflict"
            applied = db.execute("SELECT balance FROM applied WHERE idx=?", (index,)).fetchone()
            db.commit()
        return ("Credited", index, applied[0]) if applied else ("Pending", index)

    snapshots = []
    for site in files:
        with closing(connection(site)) as db:
            db.executescript("CREATE TABLE entries(idx INTEGER PRIMARY KEY,key TEXT UNIQUE NOT NULL,amount INTEGER NOT NULL);")
    with closing(connection("A")) as leader:
        leader.executescript("""CREATE TABLE leader(committed INTEGER NOT NULL,applied INTEGER NOT NULL,total INTEGER NOT NULL);
          INSERT INTO leader VALUES(0,0,0);
          CREATE TABLE acknowledgements(site TEXT PRIMARY KEY,idx INTEGER NOT NULL);
          CREATE TABLE applied(idx INTEGER PRIMARY KEY,key TEXT NOT NULL,balance INTEGER NOT NULL);""")
    x, y = ("X", 2), ("Y", 1)
    script = (("leader records X", lambda: submit(*x), ("Pending", 1)),
              ("leader records Y", lambda: submit(*y), ("Pending", 2)),
              ("B sees 2 first", lambda: replicate("B", 2, (x,), y), ("Gap", 1)),
              ("B persists 1", lambda: replicate("B", 1, (), x), ("Durable", 1)),
              ("B persists 2", lambda: replicate("B", 2, (x,), y), ("Durable", 2)),
              ("application before ack", apply, "Pending"),
              ("B repeats old entry and acknowledges through 2", lambda: replicate("B", 1, (), x), ("Durable", 2)),
              ("malformed prefix", lambda: acknowledge("B", 2, (x, ("Y", 2))), "Ignored"),
              ("unknown sender", lambda: acknowledge("A", 2, (x, y)), "Ignored"),
              ("mismatched follower entry", lambda: replicate("B", 2, (x,), ("Y", 2)), ("Conflict",)),
              ("B acknowledgement through 2", lambda: acknowledge("B", 2, (x, y)), "Recorded"),
              ("delayed B acknowledgement through 1", lambda: acknowledge("B", 1, (x,)), "Recorded"),
              ("C persists 1", lambda: replicate("C", 1, (), x), ("Durable", 1)),
              ("C delayed shorter acknowledgement", lambda: acknowledge("C", 1, (x,)), "Recorded"),
              ("apply 1", apply, ("Credited", 1, 2)), ("apply 2", apply, ("Credited", 2, 3)),
              ("retry X after applying Y", lambda: submit(*x), ("Credited", 1, 2)),
              ("conflicting X amount", lambda: submit("X", 1), "Conflict"),
              ("repeat application", apply, "Pending"))
    for label, operation, expected in script:
        result = operation()
        assert result == expected
        observe(label, result)
    observations = {row["operation"]: row for row in snapshots}
    assert observations["B persists 2"]["commit"] == 0
    assert observations["B acknowledgement through 2"]["status"] == (("Pending", 1), ("Pending", 2))
    assert snapshots[-1]["status"] == (("Credited", 1, 2), ("Credited", 2, 3))
    return snapshots


def main():
    """Run the projected graph, faulty assumptions and cold durable replication paths."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t38-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                guards = project(client)
        finally:
            PRICE["shutdown_suite_daemons"]()
        generated = model(guards)
        results = {case: tlc(args.tlc, work / case, generated, case) for case in CONFIGS}
        graph = compare(work / "safety" / "graph.dot", reference_graph())
        early = decode("\n".join(results["early_apply"]["witness"]))
        assert len(early[-1]) > early[-2]
        stalled = decode("\n".join(results["no_ack_fairness"]["witness"]))
        assert len(stalled[0]) == 2 and len(stalled[-1]) < 2 and stalled[1][0] == 2
        assert stalled[5] == len(stalled[-1]) and stalled[2][0] == {1, 2} and 2 in stalled[3][0]
        assert any("Stuttering" in line for line in results["no_ack_fairness"]["witness"])
        runtime = durable(work)
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Log.tla").write_text(generated)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"server_sha256": digest(args.server.read_bytes()), "tlc_sha256": digest(args.tlc.read_bytes()),
                      "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "java": subprocess.check_output(["java", "-version"], stderr=subprocess.STDOUT, text=True).splitlines()[0],
                      "graph": graph, "guards": guards, "model_sha256": digest(generated.encode()), "tlc": results,
                      "runtime": runtime, "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, ROOT / "agent-test-tasks/examples/T38-replicated-log.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
