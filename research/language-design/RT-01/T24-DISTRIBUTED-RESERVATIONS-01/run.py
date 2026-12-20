"""Test persisted two-site reservation decisions under simulated loss, duplicates and restart."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import random
import sqlite3
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
NODES = (1, 2)
TYPES = ("prepare", "vote", "decision", "ack")
VARIANTS = ("reference", "duplicate_votes", "early_reply", "stranded_hold")


def digest(data):
    """Identify exact fixture sources and ordered observations."""
    return sha256(data).hexdigest()


class Simulation:
    """Keep three real durable stores and an independent deterministic message queue."""

    def __init__(self, directory, stock, demand, variant):
        self.variant = variant
        self.paths = [directory / f"node-{node}.sqlite" for node in range(3)]
        self.nodes = [sqlite3.connect(path) for path in self.paths]
        self.pending, self.sent = [], []
        self.metrics = Counter()
        with self.nodes[0] as co:
            co.executescript("""DROP TABLE IF EXISTS request;
                DROP TABLE IF EXISTS votes;
                DROP TABLE IF EXISTS acknowledgements;
                CREATE TABLE request(id INTEGER PRIMARY KEY CHECK(id=1), demand_a INTEGER NOT NULL,
                    demand_b INTEGER NOT NULL, decision TEXT, noted INTEGER NOT NULL);
                CREATE TABLE votes(site INTEGER PRIMARY KEY CHECK(site IN (1,2)), yes INTEGER NOT NULL);
                CREATE TABLE acknowledgements(site INTEGER PRIMARY KEY CHECK(site IN (1,2)), decision TEXT NOT NULL);""")
            co.execute("INSERT INTO request VALUES(1,?,?,NULL,0)", demand)
        for site, quantity in zip(NODES, stock, strict=True):
            with self.nodes[site] as db:
                db.executescript("""DROP TABLE IF EXISTS stock;
                    CREATE TABLE stock(id INTEGER PRIMARY KEY CHECK(id=1),
                      available INTEGER NOT NULL CHECK(available>=0), provisional INTEGER NOT NULL CHECK(provisional>=0),
                      confirmed INTEGER NOT NULL CHECK(confirmed>=0), demand INTEGER, vote INTEGER, settlement TEXT);""")
                db.execute("INSERT INTO stock VALUES(1,?,0,0,NULL,NULL,NULL)", (quantity,))

    def close(self):
        """Close all node handles before the next isolated history resets its stores."""
        for db in self.nodes:
            db.close()

    def send(self, message, forget):
        """Queue the exact message or cut the responder after its durable write and before send."""
        if forget:
            self.metrics[f"cut_before_send:{message[0]}"] += 1
            return
        self.metrics[f"sent:{message[0]}"] += 1
        self.sent.append(message)
        if message not in self.pending:
            self.pending.append(message)

    def resend(self):
        """Advance only durable missing obligations and a persisted decision."""
        co = self.nodes[0]
        a, b, decision, _ = co.execute("SELECT demand_a,demand_b,decision,noted FROM request WHERE id=1").fetchone()
        if decision is None:
            votes = dict(co.execute("SELECT site,yes FROM votes"))
            for site, amount in zip(NODES, (a, b), strict=True):
                if site not in votes:
                    self.send(("prepare", site, amount), False)
        else:
            acks = dict(co.execute("SELECT site,decision FROM acknowledgements"))
            for site in NODES:
                if site not in acks:
                    self.send(("decision", site, decision), False)

    def participant(self, message, forget):
        """Atomically publish voted or settled stock and independently send the reply."""
        kind, site, data = message
        with self.nodes[site] as db:
            available, held, confirmed, demand, vote, settled = db.execute(
                "SELECT available,provisional,confirmed,demand,vote,settlement FROM stock WHERE id=1").fetchone()
            if kind == "prepare":
                if settled is not None:
                    self.metrics["stale_prepare_after_settlement"] += 1
                if vote is None:
                    vote = int(available >= data)
                    taken = vote * data
                    db.execute("UPDATE stock SET available=?,provisional=?,demand=?,vote=? WHERE id=1",
                               (available - taken, taken, data, vote))
                else:
                    assert demand == data
                reply = ("vote", site, vote)
            else:
                assert vote is not None and (settled is None or settled == data)
                if settled is None:
                    returned = held if data == "Abort" and self.variant != "stranded_hold" else 0
                    reserved = held if data == "Commit" else 0
                    remaining = held - returned - reserved
                    db.execute("UPDATE stock SET available=?,provisional=?,confirmed=?,settlement=? WHERE id=1",
                               (available + returned, remaining, confirmed + reserved, data))
                reply = ("ack", site, data)
        self.send(reply, forget)

    def coordinator(self, message, forget):
        """Persist distinct votes and acknowledgements and publish only one decision."""
        kind, site, data = message
        with self.nodes[0] as db:
            decision, noted = db.execute("SELECT decision,noted FROM request WHERE id=1").fetchone()
            if kind == "vote":
                old = db.execute("SELECT yes FROM votes WHERE site=?", (site,)).fetchone()
                assert old is None or old == (data,)
                db.execute("INSERT OR IGNORE INTO votes VALUES(?,?)", (site, data))
                votes = dict(db.execute("SELECT site,yes FROM votes"))
                noted += 1
                trigger = noted if self.variant == "duplicate_votes" else len(votes)
                if trigger >= 2 and decision is None:
                    decision = "Commit" if all(votes.values()) else "Abort"
                db.execute("UPDATE request SET decision=?,noted=? WHERE id=1", (decision, noted))
            else:
                assert data == decision
                db.execute("INSERT OR IGNORE INTO acknowledgements VALUES(?,?)", (site, data))
            acknowledged, = db.execute("SELECT count(*) FROM acknowledgements").fetchone()
        if decision is not None and acknowledged < 2:
            if forget:
                self.metrics["cut_before_send:decision"] += 1
            else:
                self.resend()

    def restart(self, node):
        """Reopen a node from its durable store and leave transport state intact."""
        self.nodes[node].close()
        self.nodes[node] = sqlite3.connect(self.paths[node])
        self.metrics[f"restart:{node}"] += 1

    def act(self, action, selector):
        """Apply one scheduled message delivery, duplicate, loss, restart or resend."""
        if action == "restart":
            self.restart(selector % 3)
        elif action == "resend":
            self.resend()
        elif action == "duplicate":
            if self.sent:
                message = self.sent[selector % len(self.sent)]
                self.pending.append(message)
                self.metrics[f"duplicate:{message[0]}"] += 1
        elif self.pending:
            kind, site, payload = message = self.pending.pop(selector % len(self.pending))
            self.metrics[f"{action}:{kind}"] += 1
            if action != "drop":
                cut = action == "cut"
                if kind in ("prepare", "decision"):
                    self.participant(message, cut)
                    if cut:
                        self.restart(site)
                else:
                    self.coordinator(message, cut)
                    if cut:
                        self.restart(0)

    def observe(self):
        """Read all durable rows and the reportable outcome independently of queued messages."""
        coordinator = self.nodes[0]
        decision, = coordinator.execute("SELECT decision FROM request WHERE id=1").fetchone()
        votes = tuple(coordinator.execute("SELECT site,yes FROM votes ORDER BY site"))
        acks = tuple(coordinator.execute("SELECT site,decision FROM acknowledgements ORDER BY site"))
        local = tuple(self.nodes[site].execute(
            "SELECT available,provisional,confirmed,demand,vote,settlement FROM stock WHERE id=1").fetchone()
                      for site in NODES)
        result = decision if decision and (len(acks) == 2 or self.variant == "early_reply") else "Pending"
        return {"decision": decision, "votes": votes, "acks": acks, "local": local, "result": result,
                "pending": tuple(self.pending)}


def violations(stock, demand, view, prior):
    """Check durable invariants under arbitrary delivery order and monotonic publication."""
    required = "Commit" if all(a >= b for a, b in zip(stock, demand, strict=True)) else "Abort"
    bad = []
    votes, acks = dict(view["votes"]), dict(view["acks"])
    decision = view["decision"]
    if decision is not None and (len(votes) != 2 or decision != required):
        bad.append("decision_without_distinct_votes")
    if view["result"] != "Pending" and (len(acks) != 2 or view["result"] != required):
        bad.append("result_before_distinct_acknowledgements")
    if prior and prior["decision"] is not None and prior["decision"] != decision:
        bad.append("changed_durable_decision")
    for index, local in enumerate(view["local"]):
        available, held, confirmed, amount, vote, settled = local
        site = index + 1
        original = stock[index]
        needed = demand[index]
        right_vote = int(original >= needed)
        if vote is None:
            expected = (original, 0, 0)
        elif settled is None:
            expected = (original - right_vote * needed, right_vote * needed, 0)
        elif settled == "Abort":
            expected = (original, 0, 0)
        else:
            expected = (original - needed, 0, needed)
        if (available, held, confirmed) != expected or min(available, held, confirmed) < 0:
            bad.append("wrong_local_stock_effect")
        if vote is not None and (vote != right_vote or amount != needed):
            bad.append("wrong_stable_vote")
        if site in votes and votes[site] != vote:
            bad.append("coordinator_vote_disagrees")
        if settled is not None and settled != decision:
            bad.append("wrong_settlement")
        if site in acks and (acks[site] != decision or acks[site] != settled):
            bad.append("acknowledgement_without_settlement")
        if prior:
            previous = prior["local"][index]
            if previous[4] is not None and previous[4] != vote or previous[5] is not None and previous[5] != settled:
                bad.append("nonmonotonic_participant")
    return bad


def schedules():
    """Generate bounded fault prefixes and deterministic random choices independent of message values."""
    seeded = random.Random(19)
    commands = ("deliver", "drop", "cut", "restart", "resend", "duplicate")
    profiles = [tuple((seeded.choice(commands), seeded.randrange(96)) for _ in range(32)) for _ in range(24)]
    profiles.extend(((), (("resend", 0), ("deliver", 0), ("deliver", 1), ("duplicate", 2), ("deliver", 1)),
                     (("resend", 0), ("cut", 0), ("restart", 2), ("resend", 0), ("deliver", 0)),
                     (("resend", 0), ("deliver", 1), ("resend", 0), ("duplicate", 2), ("deliver", 0))))
    profiles.append((("resend", 0), ("deliver", 0), ("deliver", 0), ("deliver", 0), ("deliver", 0),
                     ("deliver", 0), ("restart", 1), ("deliver", 0), ("deliver", 0), ("deliver", 0),
                     ("duplicate", 0), ("deliver", 0), ("deliver", 0)))
    return profiles


def exercise(directory, stock, demand, prefix, variant):
    """Check each intermediate durable snapshot and reliably drain within the declared bound."""
    sim = Simulation(directory, stock, demand, variant)
    history = []
    try:
        initial = sim.observe()
        assert len(initial["pending"]) == 0 and initial["result"] == "Pending"
        prior = initial
        stage = "prefix"
        drain_steps = 0
        failure = None
        actions = iter(prefix)
        for step in range(len(prefix) + 48):
            action = next(actions, None)
            if action is None:
                stage = "drain"
                if not sim.pending:
                    if prior["result"] != "Pending":
                        break
                    action = ("resend", 0)
                else:
                    action = ("deliver", 0)
                drain_steps += 1
            sim.act(*action)
            seen = sim.observe()
            history.append((stage, action, seen))
            faults = violations(stock, demand, seen, prior)
            if faults:
                failure = {"step": step + 1, "action": action, "violations": faults, "before": prior, "after": seen}
                break
            prior = seen
        if not failure:
            assert prior["result"] in ("Commit", "Abort") and len(prior["acks"]) == 2 and not sim.pending
            assert drain_steps <= 48
        return history, failure, drain_steps, sim.metrics
    finally:
        sim.close()


def main():
    """Run exact capacity combinations and chronological fault histories over durable nodes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    profile = schedules()
    normal = [(stock, demand, ()) for stock, demand in product(product(range(6), repeat=2), product(range(1, 6), repeat=2))]
    stressed = [(stock, demand, schedule) for (stock, demand), schedule in product((
        ((3, 1), (2, 2)), ((3, 2), (2, 2)), ((0, 0), (1, 1)), ((5, 5), (5, 5))), profile)]
    results, streams = {}, {}
    with TemporaryDirectory(prefix="llmlang-t24-") as folder:
        for variant in VARIANTS:
            counts, metrics = Counter(), Counter()
            first = None
            complete = []
            for stock, demand, prefix in (normal + stressed if variant == "reference" else stressed):
                observations, failure, drain, exercised = exercise(Path(folder), stock, demand, prefix, variant)
                counts.update(histories=1, actions=len(observations), divergent=bool(failure))
                counts["maximum_drain_steps"] = max(counts["maximum_drain_steps"], drain)
                metrics.update(exercised)
                if not failure:
                    counts[observations[-1][2]["result"]] += 1
                elif first is None:
                    first = {"initial_stock": stock, "demand": demand, "prefix": prefix, "failure": failure}
                complete.append(json.dumps((stock, demand, prefix, observations), separators=(",", ":")))
            assert bool(counts["divergent"]) == (variant != "reference")
            if variant == "reference":
                assert metrics["stale_prepare_after_settlement"] >= 4
                assert all(metrics[f"{action}:{kind}"] for action, kind in product(("drop", "duplicate", "cut"), TYPES))
            raw = ("\n".join(complete) + "\n").encode()
            results[variant] = dict(counts) | {"schedule_coverage": metrics, "first_divergence": first, "sha256": digest(raw)}
            streams[variant] = raw
    if args.generated:
        args.generated.mkdir()
        for variant, raw in streams.items():
            (args.generated / f"{variant}.jsonl.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "random_seed": 19, "drain_limit": 48, "capacity_matrix": len(normal), "fault_histories": len(stressed),
                      "results": results,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), ROOT / "agent-test-tasks/examples/T24-distributed-reservations.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
