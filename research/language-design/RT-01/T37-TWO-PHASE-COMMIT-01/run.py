"""Check cancellation and untouched-site aborts with finite projections and durable stores."""

import argparse
from collections import Counter, deque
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
T24 = HERE.parent / "T24-DISTRIBUTED-RESERVATIONS-01/run.py"
SUPPORT = runpy.run_path(str(T31))
RUNTIME = runpy.run_path(str(T24))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "TwoPhase.template.tla"
SITES = (1, 2)
MESSAGES = range(1, 9)
CONFIGS = {"safety": ("SafetySpec", False, True, None),
           "progress": ("ProgressSpec", False, True, None),
           "omit_abort": ("SafetySpec", True, True, "Invariant Safety is violated"),
           "no_delivery": ("ProgressSpec", False, False, "Temporal properties were violated")}
GUARDS = {
    "prepare": ("(vote: I64, terminal: I64) -> I64", "0 <= vote <= 2 and 0 <= terminal <= 2",
                "vote == 0 and terminal == 0", "vote != 0 or terminal != 0",
                "{ if vote != 0 { return 0; } if terminal != 0 { return 0; } return 1; }"),
    "commit": ("(first: I64, second: I64) -> I64", "0 <= first <= 2 and 0 <= second <= 2",
               "first == 1 and second == 1", "first != 1 or second != 1",
               "{ if first != 1 { return 0; } if second != 1 { return 0; } return 1; }"),
}


def digest(raw):
    """Identify exact source and projected finite evidence."""
    return sha256(raw).hexdigest()


def guards(client):
    """Extract production Contract IR for exact prepare and commit guards."""
    result = {}
    for name, (signature, pre, yes, no, body) in GUARDS.items():
        tag = f"t37_{name}"
        work = client.call("create_package", {"name": tag, "language_version": PRICE["VERSION"]})
        edited = PRICE["change"](client, work, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            tag, "guard", signature, body, pre, (f"({yes}) or result == 0", f"({no}) or result == 1"))])
        checked = client.call("verify_workspace", PRICE["scope"](edited))["report"]["report"]
        assert checked["status"] == "VERIFIED"
        ir, = (contract for partitions in checked["contract_ir"].values() for contract in partitions.values())
        client.call("commit_workspace", PRICE["scope"](edited))
        result[name] = {"ids": edited["identities"], "contract_ir": ir}
    return result


def generated(bindings):
    """Project required result-zero implications into TLA eligibility guards."""
    rows = []
    for name, record in bindings.items():
        ir = record["contract_ir"]
        choices, index = next((item["args"], i) for item in ir["ensures"] if item["op"] == "or"
                              for i, expr in enumerate(item["args"]) if expr["op"] == "==" and
                              expr["args"][0].get("name") == "result" and expr["args"][1].get("value") == "0")
        props = r" \/ ".join(SUPPORT["translate"](expr) for i, expr in enumerate(choices) if i != index)
        params = ", ".join(param["name"] for param in ir["parameters"])
        rows.append(f"{name.title()}Guard({params}) == {props}")
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(rows))


def change(row, i, value):
    """Return one updated site tuple without mutating a prior observed state."""
    return (*row[:i], value, *row[i + 1:])


def reference(state):
    """Enumerate state-changing durable operations from exact previously sent messages."""
    stock, votes, held, confirmed, settled, recorded, decision, acknowledgements, sent = state
    if not decision:
        yield "Cancel", (*state[:6], 2, acknowledgements, sent)
    for message in MESSAGES:
        kind, index = divmod(message - 1, 2)
        site = index + 1
        if message not in sent:
            can_send = ((not decision and not recorded[index]), votes[index] != 0,
                        bool(decision and site not in acknowledgements), settled[index] != 0)
            if can_send[kind]:
                yield "Retry", (*state[:8], sent | {message})
            continue
        if kind == 0 and not votes[index] and not settled[index]:
            yield "Deliver", (stock, change(votes, index, 1 if stock[index] else 2),
                              change(held, index, stock[index]), *state[3:])
        elif kind == 1 and not decision and not recorded[index]:
            seen = change(recorded, index, votes[index])
            verdict = 0 if not all(seen) else 1 if seen == (1, 1) else 2
            yield "Deliver", (*state[:5], seen, verdict, acknowledgements, sent)
        elif kind == 2 and not settled[index]:
            want = held[index] if decision == 1 else 0
            yield "Deliver", (stock, votes, change(held, index, 0), change(confirmed, index, want),
                              change(settled, index, decision), *state[5:])
        elif kind == 3 and site not in acknowledgements:
            yield "Deliver", (*state[:7], acknowledgements | {site}, sent)


def graph():
    """Explore every exact reachable state for all initial capacity pairs."""
    zero = (0, 0)
    seen = {(stock, zero, zero, zero, zero, zero, 0, frozenset(), frozenset()) for stock in product((0, 1), repeat=2)}
    pending, transitions = deque(sorted(seen)), set()
    while pending:
        current = pending.popleft()
        for action, after in reference(current):
            transitions.add((current, action, after))
            if after not in seen:
                pending.append(after)
                seen.add(after)
    return seen, transitions


def decode(text):
    """Read TLC's concrete durable and sent-bit state from one graph or witness label."""
    found = dict(re.findall(r"\b(stock|votes|held|confirmed|settled|recorded|decision|acknowledged|sent) = "
                            r"(<<[^>]*>>|\{[^}]*\}|\d+)", text))
    array = lambda name: tuple(map(int, re.findall(r"\d+", found[name])))
    return (*(array(name) for name in ("stock", "votes", "held", "confirmed", "settled", "recorded")), int(found["decision"]),
            frozenset(array("acknowledged")), frozenset(array("sent")))


def compare(path, reference_graph):
    """Match labeled TLC graph states and successors including sent-bit changes."""
    states, rows = {}, []
    for line in path.read_text().splitlines():
        arrow = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if arrow:
            rows.append(arrow.groups())
        elif node:
            states[node[1]] = decode(json.loads(node[2]))
    names = {tag: tag for tag in ("Cancel", "Deliver", "Retry")} | {"RetryAny": "Retry", "DeliverAny": "Deliver"}
    edges = {(states[left], names[action], states[right]) for left, right, action in rows}
    assert set(states.values()) == reference_graph[0] and edges == reference_graph[1], (len(states), len(edges))
    return {"states": len(states), "edges": len(edges), "edge_rows": len(rows), "by_action": Counter(label for _, label, _ in edges)}


def tlc(jar, directory, model, case):
    """Run one exact model configuration and preserve a normalized TLC witness."""
    directory.mkdir()
    spec, omitted, fair, expected = CONFIGS[case]
    config = (f"SPECIFICATION {spec}\nCONSTANTS OmitAbortMarker = {str(omitted).upper()} FairDelivery = {str(fair).upper()}"
              "\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n")
    if spec == "ProgressSpec":
        config += "PROPERTY EventuallyFinal\n"
    (directory / "TwoPhase.tla").write_text(model)
    (directory / f"{case}.cfg").write_text(config)
    command = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        command.extend(("-dump", "dot,actionlabels", "graph.dot"))
    command.append("TwoPhase")
    run = subprocess.run(command, cwd=directory, capture_output=True, text=True, timeout=100)
    lines = run.stdout.splitlines()
    counts = [match for row in lines if (match := SUPPORT["COUNTS"].search(row))]
    witness = []
    if expected:
        assert run.returncode != 0 and expected in run.stdout, run.stdout + run.stderr
        first = next(i for i, row in enumerate(lines) if expected in row)
        last = next(i for i in range(first, len(lines)) if SUPPORT["COUNTS"].search(lines[i]))
        witness = [row for row in lines[first:last] if not row.startswith("Finished checking temporal")]
    else:
        assert run.returncode == 0 and "No error has been found" in run.stdout, run.stdout + run.stderr
    assert counts
    return {"version": lines[0], "exit": run.returncode, "distinct": int(counts[-1][2]), "witness": witness}


class Cancellation(RUNTIME["Simulation"]):
    """Extend the three SQLite authorities with durable cancellation and untouched-site abort."""

    def cancel(self, cut=False):
        """Persist Abort on the coordinator before returning the separate cancellation response."""
        with self.nodes[0] as db:
            current, = db.execute("SELECT decision FROM request WHERE id=1").fetchone()
            if current == "Commit":
                return "TooLate"
            if current is None:
                db.execute("UPDATE request SET decision='Abort' WHERE id=1")
        if cut:
            self.restart(0)
        else:
            self.resend()
        return "Accepted"

    def coordinator(self, message, forget):
        """Ignore a delayed vote when a cancellation or vote has already fixed the decision."""
        decided, = self.nodes[0].execute("SELECT decision FROM request WHERE id=1").fetchone()
        if decided is not None and message[0] == "vote":
            self.metrics["ignored_late_vote"] += 1
            if not forget:
                self.resend()
            return
        super().coordinator(message, forget)

    def participant(self, message, forget):
        """Persist an abort even for an untouched site and keep its closed reply separate."""
        kind, site, data = message
        db = self.nodes[site]
        vote, settled = db.execute("SELECT vote,settlement FROM stock WHERE id=1").fetchone()
        if kind == "prepare" and settled == "Abort" and vote is None:
            self.metrics["closed_late_prepare"] += 1
            return "Closed"
        if kind == "decision" and data == "Abort" and vote is None:
            with db:
                db.execute("UPDATE stock SET settlement='Abort' WHERE id=1")
            self.send(("ack", site, data), forget)
            return None
        return super().participant(message, forget)


def run_history(path, case):
    """Replay directed actual durable deliveries and cuts with exact permitted terminal states."""
    simulation = Cancellation(path, (1, 1), (1, 1), "reference")
    observed = []
    try:
        simulation.resend()

        def delivery(message, cut=False):
            """Deliver an exact queued message and record its effect before any later resend."""
            index = simulation.pending.index(message)
            simulation.act("cut" if cut else "deliver", index)
            observed.append(("cut" if cut else "deliver", message, simulation.observe()))

        if case != "vote_first":
            delivery(("prepare", 1, 1), True)
            cancel = simulation.cancel(True)
            assert cancel == "Accepted"
            simulation.resend()
            if case == "abort_before_prepare":
                delivery(("decision", 2, "Abort"), True)
                delivery(("prepare", 2, 1))
                assert simulation.metrics["closed_late_prepare"] == 1
            else:
                delivery(("prepare", 2, 1))
                delivery(("vote", 2, 1))
                assert simulation.metrics["ignored_late_vote"] == 1
                delivery(("decision", 2, "Abort"), True)
            delivery(("decision", 1, "Abort"), True)
            expected = "Abort"
        else:
            delivery(("prepare", 1, 1))
            delivery(("prepare", 2, 1))
            delivery(("vote", 1, 1), True)
            delivery(("vote", 2, 1), True)
            cancel = simulation.cancel()
            assert cancel == "TooLate"
            expected = "Commit"
        old_decision = simulation.observe()
        assert old_decision["result"] == "Pending" and old_decision["decision"] == expected
        for steps in range(25):
            simulation.resend()
            if not simulation.pending:
                break
            simulation.act("deliver", 0)
            observed.append(("drain", None, simulation.observe()))
        final = simulation.observe()
        assert steps < 24 and final["result"] == expected and len(final["acks"]) == 2
        assert all(row[:3] == ((1, 0, 0) if expected == "Abort" else (0, 0, 1)) for row in final["local"])
        for _, _, entry in observed:
            for available, held, confirmed, _, vote, settled in entry["local"]:
                assert min(available, held, confirmed) >= 0 and available + held + confirmed == 1
                assert not held or (settled is None and vote == 1)
                assert not confirmed or settled == "Commit"
            if entry["result"] != "Pending":
                assert len(entry["acks"]) == 2
        assert simulation.cancel() == ("Accepted" if expected == "Abort" else "TooLate")
        return {"cancel_reply": cancel, "before_drain": old_decision, "final": final,
                "observed": observed, "metrics": simulation.metrics}
    finally:
        simulation.close()


def main():
    """Check typed guard projection, arbitrary replay model and two directed durable histories."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t37-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "toolchain") as client:
                bindings = guards(client)
        finally:
            PRICE["shutdown_suite_daemons"]()
        model = generated(bindings)
        checked = {case: tlc(args.tlc, work / case, model, case) for case in CONFIGS}
        verified = compare(work / "safety" / "graph.dot", graph())
        late = decode("\n".join(checked["omit_abort"]["witness"]))
        assert any(hold and state == 2 for hold, state in zip(late[2], late[4], strict=True))
        assert any("Stuttering" in line for line in checked["no_delivery"]["witness"])
        pending = decode("\n".join(checked["no_delivery"]["witness"]))
        assert pending[7] != frozenset(SITES)
        assert "Retry" not in {action for action, _ in reference(pending)}
        runtime = {case: run_history(work, case) for case in ("abort_before_prepare", "prepare_before_abort", "vote_first")}
        if args.generated:
            args.generated.mkdir()
            (args.generated / "TwoPhase.tla").write_text(model)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "server_sha256": digest(args.server.read_bytes()), "tlc_sha256": digest(args.tlc.read_bytes()),
                      "bindings": bindings, "model_sha256": digest(model.encode()), "graph": verified, "tlc": checked,
                      "runtime": runtime, "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, T24, ROOT / "agent-test-tasks/examples/T37-two-phase-commit.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
