"""Check a composed finite checkout and replay selected durable adapter boundaries."""

import argparse
from collections import Counter, deque
from contextlib import closing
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
T37 = HERE.parent / "T37-TWO-PHASE-COMMIT-01/run.py"
T39 = HERE.parent / "T39-CONSENSUS-RECONFIGURATION-01/evidence.json"
SUPPORT = runpy.run_path(str(T31))
SETTLEMENT = runpy.run_path(str(T37))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "Order.template.tla"
SITES = (1, 2)
EMPTY = frozenset()
FIELDS = ("supply", "accepted", "prepared", "votes", "decision", "settled", "acks", "membership", "worker",
          "requests", "dispatches", "reply_ready", "terminal")
CONFIGS = {"safety": ("SafetySpec", False, True, None),
           "progress": ("ProgressSpec", False, True, None),
           "worker_key": ("SafetySpec", True, True, "Invariant Safety is violated"),
           "no_receipt": ("ProgressSpec", False, False, "Temporal properties were violated")}


def digest(raw):
    """Identify exact sources, generated evidence and borrowed receipts."""
    return sha256(raw).hexdigest()


def projected(client):
    """Verify and project the two-settlement acknowledgment guard."""
    package = "t40_ship"
    workspace = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    edited = PRICE["change"](client, workspace, "ship-guard", [PRICE["edition"]("1"), *PRICE["declaration"](
        package, "allowed", "(verdict: I64, count: I64) -> I64",
        "{ if verdict != 1 { return 0; } if count != 2 { return 0; } return 1; }",
        "0 <= verdict <= 2 and 0 <= count <= 2",
        ("(verdict == 1 and count == 2) or result == 0", "verdict != 1 or count != 2 or result == 1"))])
    report = client.call("verify_workspace", PRICE["scope"](edited))["report"]["report"]
    assert report["status"] == "VERIFIED"
    ir, = (item for contracts in report["contract_ir"].values() for item in contracts.values())
    clauses, index = next((group["args"], index) for group in ir["ensures"] if group["op"] == "or"
                          for index, item in enumerate(group["args"]) if item["op"] == "==" and
                          item["args"][0].get("name") == "result" and item["args"][1].get("value") == "0")
    expression = r" \/ ".join(SUPPORT["translate"](part) for i, part in enumerate(clauses) if i != index)
    args = ", ".join(row["name"] for row in ir["parameters"])
    client.call("commit_workspace", PRICE["scope"](edited))
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", f"ShipGuard({args}) == {expression}"), {
        "ids": edited["identities"], "contract_ir": ir, "status": report["status"]}


def update(state, **fields):
    """Derive a new reference state without mutating an earlier observation."""
    return tuple(fields.get(name, saved) for name, saved in zip(FIELDS, state, strict=True))


def change(row, index, value):
    """Update exactly one site or receipt field in the finite oracle."""
    return (*row[:index], value, *row[index + 1:])


def reference(state):
    """Independently derive eligibility from applied milestones and durable adapter states."""
    supply, accepted, prepared, votes, decision, settled, acks, membership, worker, sent, shipped, receipt, terminal = state
    active = membership != 1
    if not accepted and active:
        yield "Submit", update(state, accepted=True)
    if not membership:
        yield "Freeze", update(state, membership=1)
    if membership == 1:
        yield "Resume", update(state, membership=2)
    if worker == 1:
        yield "Takeover", update(state, worker=2)
    if accepted and active and not decision:
        yield "Cancel", update(state, decision=2)
    for i in range(2):
        site = i + 1
        if accepted and not prepared[i] and site not in settled:
            yield "Prepare", update(state, prepared=change(prepared, i, 1 if supply[i] else 2))
        if active and not decision and prepared[i] and not votes[i]:
            seen = change(votes, i, prepared[i])
            new_decision = 0 if not all(seen) else 1 if seen == (1, 1) else 2
            yield "Vote", update(state, votes=seen, decision=new_decision)
        if decision and site not in settled:
            yield "Settle", update(state, settled=settled | {site})
        if active and site in settled - acks:
            yield "Ack", update(state, acks=acks | {site})
    if not terminal and decision == 1 and len(acks) == 2 and worker not in sent:
        yield "RequestShip", update(state, requests=sent | {worker})
    if not terminal and worker in sent and not shipped:
        yield "Dispatch", update(state, dispatches=frozenset((worker,)))
    if shipped and not receipt:
        yield "EmitReceipt", update(state, reply_ready=True)
    if active and receipt and not terminal:
        yield "Fulfill", update(state, terminal=1)
    if active and not terminal and decision == 2 and len(acks) == 2:
        yield "Cancelled", update(state, terminal=2)


def enumerate_states():
    """Explore the fixed-input graph while retaining all distinct action labels."""
    zero = (0, 0)
    known = {(supply, False, zero, zero, 0, EMPTY, EMPTY, 0, 1, EMPTY, EMPTY, False, 0)
             for supply in product((0, 1), repeat=2)}
    work, edges = deque(sorted(known)), set()
    while work:
        before = work.popleft()
        for name, after in reference(before):
            edges.add((before, name, after))
            if after not in known:
                known.add(after)
                work.append(after)
    return known, edges


def decode(text):
    """Read all concrete TLC fields, preserving the membership and dispatch boundaries."""
    parts = dict(re.findall(r"\b(\w+) = (<<[^>]*>>|\{[^}]*\}|TRUE|FALSE|\d+)", text))
    values = []
    for name in FIELDS:
        field = parts[name]
        if field.startswith("<<"):
            value = tuple(map(int, re.findall(r"\d+", field)))
        elif field.startswith("{"):
            value = frozenset(map(int, re.findall(r"\d+", field)))
        elif field in ("TRUE", "FALSE"):
            value = field == "TRUE"
        else:
            value = int(field)
        values.append(value)
    return tuple(values)


def compare(path, independent):
    """Check label, state, and successor equality instead of comparing sizes only."""
    states, edges = {}, []
    for row in path.read_text().splitlines():
        edge = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', row)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', row)
        if edge:
            edges.append(edge.groups())
        elif node:
            states[node[1]] = decode(json.loads(node[2]))
    actual = {(states[left], op.removesuffix("Any"), states[right]) for left, right, op in edges}
    assert set(states.values()) == independent[0] and actual == independent[1], (len(states), len(actual))
    return {"states": len(states), "edges": len(actual), "edge_rows": len(edges),
            "by_operation": Counter(name for _, name, _ in actual)}


def tlc(jar, work, model, case):
    """Check one model configuration and preserve the actual TLC failure witness."""
    work.mkdir()
    spec, scoped, receipt, expected = CONFIGS[case]
    config = (f"SPECIFICATION {spec}\nCONSTANTS WorkerScoped = {str(scoped).upper()} "
              f"FairReceipt = {str(receipt).upper()}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n")
    if spec == "ProgressSpec":
        config += "PROPERTY EventuallyTerminal\n"
    (work / "Order.tla").write_text(model)
    (work / f"{case}.cfg").write_text(config)
    command = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        command.extend(("-dump", "dot,actionlabels", "graph.dot"))
    command.append("Order")
    proc = subprocess.run(command, cwd=work, capture_output=True, text=True, timeout=115)
    rows = proc.stdout.splitlines()
    sizes = [found for line in rows if (found := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert proc.returncode != 0 and expected in proc.stdout, proc.stdout + proc.stderr
        first = next(i for i, line in enumerate(rows) if expected in line)
        last = next(i for i, line in enumerate(rows[first:], first) if SUPPORT["COUNTS"].search(line))
        witness = [line for line in rows[first:last] if not line.startswith("Finished checking temporal")]
    else:
        assert proc.returncode == 0 and "No error has been found" in proc.stdout, proc.stdout + proc.stderr
    assert sizes
    return {"version": rows[0], "exit": proc.returncode, "distinct": int(sizes[-1][2]), "witness": witness}


def checkout(path, funds):
    """Replay actual T37 participant stores with a separate fenced shipment and applied journal."""
    path.mkdir()
    transaction = SETTLEMENT["Cancellation"](path, (2, funds), (2, 6), "reference")
    dedicated = path / "shipping.sqlite"
    journal = path / "applied.sqlite"
    with closing(sqlite3.connect(dedicated, isolation_level=None)) as db:
        db.executescript("""CREATE TABLE authority(active INTEGER NOT NULL);
          INSERT INTO authority VALUES(1);
          CREATE TABLE dispatch(id TEXT PRIMARY KEY, quantity INTEGER NOT NULL, receipt TEXT NOT NULL);""")
    with closing(sqlite3.connect(journal, isolation_level=None)) as db:
        db.executescript("""CREATE TABLE log(ordinal INTEGER PRIMARY KEY, kind TEXT NOT NULL, payload TEXT NOT NULL);
          CREATE TABLE membership(active INTEGER NOT NULL);
          INSERT INTO membership VALUES(1);""")
        db.execute("INSERT INTO log(kind,payload) VALUES('Submit','[2,6]')")
    trace = []
    shipment = []

    def write(kind, value):
        """Append a committed public record only on an active journal generation."""
        with closing(sqlite3.connect(journal, isolation_level=None)) as db:
            assert db.execute("SELECT active FROM membership").fetchone()[0] == 1
            db.execute("INSERT INTO log(kind,payload) VALUES(?,?)", (kind, json.dumps(value)))
            return tuple(db.execute("SELECT kind,payload FROM log ORDER BY ordinal"))

    def ship(token):
        """Atomically fence stale owners and retain one exact cross-generation dispatch receipt."""
        with closing(sqlite3.connect(dedicated, isolation_level=None)) as db:
            db.execute("BEGIN IMMEDIATE")
            active, = db.execute("SELECT active FROM authority").fetchone()
            if token != active:
                db.rollback()
                return ("Fenced",)
            db.execute("INSERT OR IGNORE INTO dispatch VALUES('K',2,'sent:K:2')")
            saved, = db.execute("SELECT receipt FROM dispatch WHERE id='K'").fetchone()
            db.commit()
            return ("Receipt", saved)

    def resume(rows):
        """Require one ballot and a majority of each configuration before unfreezing."""
        signers = {row[1] for row in rows}
        if (len(signers & {1, 2, 3}) < 2 or len(signers & {2, 3, 4}) < 2
                or len({(row[2], row[3]) for row in rows}) != 1):
            return False
        with closing(sqlite3.connect(journal, isolation_level=None)) as db:
            db.execute("UPDATE membership SET active=1")
        return True

    try:
        transaction.resend()
        # Deliver fresh prepares and votes in queue order, and record each distinct accepted vote as an applied entry.
        for _ in range(4):
            kind, site, vote = transaction.pending[0]
            transaction.act("deliver", 0)
            if kind == "vote":
                write("Vote", (site, vote))
        decision = transaction.observe()["decision"]
        assert decision == ("Commit" if funds == 6 else "Abort")
        write("Decision", decision)
        with closing(sqlite3.connect(journal, isolation_level=None)) as db:
            frozen = tuple(db.execute("SELECT * FROM log ORDER BY ordinal"))
            db.execute("UPDATE membership SET active=0")
        while transaction.pending and transaction.pending[0][0] == "decision":
            transaction.act("cut", 0)
        certificate = json.loads(T39.read_bytes())["durable"]["second"]
        duplicate_only = [certificate[0]] * len(certificate)
        rejected, resumed = resume(duplicate_only), None
        assert rejected is False
        with closing(sqlite3.connect(journal, isolation_level=None)) as db:
            assert db.execute("SELECT active FROM membership").fetchone()[0] == 0
            assert tuple(db.execute("SELECT * FROM log ORDER BY ordinal")) == frozen
        resumed = resume(certificate)
        assert resumed is True
        journaled_acks = set()
        for _ in range(12):
            transaction.resend()
            if not transaction.pending:
                break
            kind, site, result = transaction.pending[0]
            transaction.act("deliver", 0)
            if kind == "ack" and site not in journaled_acks:
                write("Ack", (site, result))
                journaled_acks.add(site)
            trace.append((kind, site, transaction.observe()["result"]))
        complete = transaction.observe()
        assert journaled_acks == {site for site, result in complete["acks"] if result == decision} == {1, 2}
        assert not complete["pending"] and complete["result"] == decision
        if decision == "Abort":
            records = write("Cancelled", ())
            assert [row[0] for row in complete["local"]] == [2, 5]
        else:
            assert [row[0] for row in complete["local"]] == [0, 0]
            response = ship(1)
            assert response == ("Receipt", "sent:K:2")
            with closing(sqlite3.connect(journal)) as db:
                assert db.execute("SELECT COUNT(*) FROM log WHERE kind='Fulfilled'").fetchone()[0] == 0
            shipment.append(("returned_before_journal", 1, response))
            with closing(sqlite3.connect(dedicated, isolation_level=None)) as db:
                db.execute("UPDATE authority SET active=2")
            stale, retry = ship(1), ship(2)
            assert stale == ("Fenced",) and retry == response
            shipment.extend((("stale_after_takeover", 1, stale), ("replacement_retry", 2, retry)))
            records = write("Fulfilled", (2, 6, response[1]))
        with closing(sqlite3.connect(dedicated)) as db:
            dispatches = tuple(db.execute("SELECT * FROM dispatch"))
        assert len(dispatches) == (decision == "Commit")
        return {"decision": decision, "durable_settlement": complete, "applied_log": records, "dispatches": dispatches,
                "membership": {"duplicate_only": rejected, "joint": resumed},
                "after_resume": trace, "shipment": shipment}
    finally:
        transaction.close()


def main():
    """Check finite integration safety and progress and replay concrete durable adapter boundaries."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t40-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                generated, guard = projected(client)
        finally:
            PRICE["shutdown_suite_daemons"]()
        proofs = {case: tlc(args.tlc, work / case, generated, case) for case in CONFIGS}
        graph = compare(work / "safety" / "graph.dot", enumerate_states())
        doubled = decode("\n".join(proofs["worker_key"]["witness"]))
        assert doubled[10] == {1, 2}
        stalled = decode("\n".join(proofs["no_receipt"]["witness"]))
        assert stalled[11] and not stalled[12]
        assert any("Stuttering" in line for line in proofs["no_receipt"]["witness"])
        runtime = {str(funds): checkout(work / f"funds-{funds}", funds) for funds in (5, 6)}
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Order.tla").write_text(generated)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "server_sha256": digest(args.server.read_bytes()), "tlc_sha256": digest(args.tlc.read_bytes()),
                      "bindings": guard, "model_sha256": digest(generated.encode()), "graph": graph, "tlc": proofs,
                      "runtime": runtime, "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, T37, T39,
                          ROOT / "agent-test-tasks/examples/T40-distributed-order-service.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
