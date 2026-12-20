"""Replay five cumulative public maintenance releases against one durable fixture."""

import argparse
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import sqlite3
import struct
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T29 = HERE.parent / "T29-INTERACTING-RULES-01"
FROZEN_CLIENTS = ("reserve", "cancel", "ship", "receipt")
RELEASES = {1: ("policy4", 4), 2: ("renew", 4), 3: ("inspect", 4), 4: ("policy5", 5), 5: ("due_by", 5)}


def digest(data):
    """Identify exact source and history observations."""
    return sha256(data).hexdigest()


def frozen_pricing():
    """Read the exact published policy-3 native outcomes for the starting fixture."""
    raw = gzip.decompress((T29 / "generated/reference.words.gz").read_bytes())
    assert digest(raw) == json.loads((T29 / "evidence.json").read_bytes())["outcomes"]["reference"]["sha256"]
    return raw


def quote(raw, gross, member, policy):
    """Preserve original policy pricing and apply only the new declared gross rules."""
    if policy == 3:
        code, = struct.unpack_from(">q", raw, (2 * gross + member) * 8)
        period, total = divmod(code, 100000)
        return total, 5 + 3 * period
    ordinary = 150 if gross >= 1500 else 0
    earned = min(gross // 12, 250) if member else 0
    net = gross - max(ordinary, earned)
    duration = 8 if earned > ordinary or policy == 5 and ordinary == earned and ordinary > 0 else 5
    return net + (80 if net < 1400 else 0), duration


def snapshot(db):
    """Read every durable row observed by the frozen clients and new read APIs."""
    orders = tuple(db.execute("SELECT * FROM orders ORDER BY id"))
    meta, = db.execute("SELECT release,policy,tick,slots,held,shipped,paused,admitted FROM service")
    replies = tuple((key, tuple(json.loads(payload)), tuple(json.loads(reply))) for key, payload, reply in
                    db.execute("SELECT id,payload,reply FROM journal ORDER BY id"))
    return {"meta": meta, "orders": orders, "journal": replies,
            "events": tuple(db.execute("SELECT ordinal,tick,order_id FROM events ORDER BY ordinal")),
            "features": tuple(db.execute("SELECT release,feature,candidate FROM releases ORDER BY release"))}


def boot(path):
    """Create the initial reviewed SQLite fixture with no open requests."""
    with sqlite3.connect(path, isolation_level=None) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.executescript("""CREATE TABLE service(release INTEGER NOT NULL, policy INTEGER NOT NULL, tick INTEGER NOT NULL,
          slots INTEGER NOT NULL, held INTEGER NOT NULL, shipped INTEGER NOT NULL, paused INTEGER NOT NULL, admitted INTEGER NOT NULL);
          INSERT INTO service VALUES(0,3,0,8,0,0,0,0);
          CREATE TABLE orders(id INTEGER PRIMARY KEY, gross INTEGER NOT NULL, member INTEGER NOT NULL,
             policy INTEGER NOT NULL, total INTEGER NOT NULL, created INTEGER NOT NULL, deadline INTEGER NOT NULL, phase TEXT NOT NULL);
          CREATE TABLE journal(id INTEGER PRIMARY KEY, payload TEXT NOT NULL, reply TEXT NOT NULL);
          CREATE TABLE events(ordinal INTEGER PRIMARY KEY, tick INTEGER NOT NULL, order_id INTEGER NOT NULL);
          CREATE TABLE releases(release INTEGER PRIMARY KEY,feature TEXT NOT NULL,candidate TEXT NOT NULL);""")


def durable_view(path):
    """Reopen committed records through a fresh connection."""
    with sqlite3.connect(path) as db:
        return snapshot(db)


def expire(db, tick):
    """Expire held orders in original identifier order before request lookup."""
    expired = [key for key, in db.execute("SELECT id FROM orders WHERE phase='Held' AND deadline<=? ORDER BY id", (tick,))]
    for order in expired:
        db.execute("UPDATE orders SET phase='Expired' WHERE id=?", (order,))
        db.execute("INSERT INTO events(tick,order_id) VALUES(?,?)", (tick, order))
    db.execute("UPDATE service SET tick=?,slots=slots+?,held=held-?", (tick, len(expired), len(expired)))


def fresh(db, raw, tick, payload, release, policy, available):
    """Apply a fresh operation under the active release and preserve exact error precedence."""
    action, order, *fields = payload
    found = db.execute("SELECT member,deadline,phase FROM orders WHERE id=?", (order,)).fetchone()
    if action == "reserve":
        gross, member = fields
        if found:
            return ("Duplicate",)
        if not available:
            return ("Shortage",)
        total, duration = quote(raw, gross, member, policy)
        db.execute("INSERT INTO orders(id,gross,member,policy,total,created,deadline,phase) VALUES(?,?,?,?,?,?,?,'Held')",
                   (order, gross, int(member), policy, total, tick, tick + duration))
        db.execute("UPDATE service SET slots=slots-1,held=held+1")
        return ("Held", total)
    if not found:
        return ("Missing",)
    member, deadline, phase = found
    if phase != "Held":
        return ("Closed",)
    if action == "renew":
        assert release >= 2
        if not member:
            return ("NotMember",)
        renewed, = db.execute("SELECT renewed FROM orders WHERE id=?", (order,)).fetchone()
        if renewed:
            return ("AlreadyRenewed",)
        db.execute("UPDATE orders SET deadline=deadline+2,renewed=1 WHERE id=?", (order,))
        return ("Renewed", deadline + 2)
    assert action in ("ship", "cancel")
    if action == "ship":
        db.execute("UPDATE service SET held=held-1,shipped=shipped+1")
        phase = "Shipped"
    else:
        db.execute("UPDATE service SET held=held-1,slots=slots+1")
        phase = "Cancelled"
    db.execute("UPDATE orders SET phase=? WHERE id=?", (phase, order))
    return (phase,)


def submit(db, raw, tick, key, payload):
    """Advance logical time, then replay or atomically journal the first fresh response."""
    db.execute("BEGIN IMMEDIATE")
    release, policy, clock, paused = db.execute("SELECT release,policy,tick,paused FROM service").fetchone()
    assert not paused and tick >= clock
    expire(db, tick)
    available, = db.execute("SELECT slots FROM service").fetchone()
    if payload is None:
        answer = None
    else:
        previous = db.execute("SELECT payload,reply FROM journal WHERE id=?", (key,)).fetchone()
        if previous is not None:
            answer = tuple(json.loads(previous[1])) if tuple(json.loads(previous[0])) == payload else ("Conflict",)
        else:
            answer = fresh(db, raw, tick, payload, release, policy, available)
            db.execute("INSERT INTO journal VALUES(?,?,?)", (key, json.dumps(payload), json.dumps(answer)))
    db.commit()
    slots, held, shipped = db.execute("SELECT slots,held,shipped FROM service").fetchone()
    assert min(slots, held, shipped) >= 0 and slots + held + shipped == 8
    return answer


def query(db, operation, identifier, variant=None):
    """Read a frozen receipt or new view and expose any accidental write to the harness."""
    release, clock = db.execute("SELECT release,tick FROM service").fetchone()
    if operation == "due_by":
        assert release >= 5
        if variant == "advance_on_read":
            expire(db, max(clock, identifier))
        return tuple(key for key, in db.execute(
            "SELECT id FROM orders WHERE phase='Held' AND deadline<=? ORDER BY deadline,id", (identifier,)))
    if operation == "inspect":
        assert release >= 3
        result = db.execute("SELECT policy,total,deadline,phase FROM orders WHERE id=?", (identifier,)).fetchone()
        return result or ("Missing",)
    assert operation == "receipt"
    result = db.execute("SELECT total FROM orders WHERE id=?", (identifier,)).fetchone()
    return ("Receipt", result[0]) if result else ("Missing",)


def stage(db, release, candidate):
    """Stage a frozen public release and commit only when old observations stay intact."""
    initial = snapshot(db)
    feature, policy = RELEASES[release]
    active, _, _, _, _, _, paused, admitted = initial["meta"]
    assert active + 1 == release
    if not paused or admitted:
        return "DrainRequired"
    db.execute("BEGIN IMMEDIATE")
    if release == 2:
        db.execute("ALTER TABLE orders ADD COLUMN renewed INTEGER NOT NULL DEFAULT 0 CHECK(renewed IN (0,1))")
    if candidate == "lost_renewal":
        db.execute("UPDATE orders SET renewed=0,deadline=deadline-2 WHERE renewed=1")
    if candidate == "retroactive_deadline":
        db.execute("UPDATE orders SET deadline=created+8 WHERE member=1")
    db.execute("UPDATE service SET release=?,policy=?,paused=0", (release, policy))
    db.execute("INSERT INTO releases VALUES(?,?,?)", (release, feature, candidate))
    proposed = snapshot(db)
    projection = tuple((*row, 0) for row in initial["orders"]) if release == 2 else initial["orders"]
    preserved = proposed["orders"] == projection and all(proposed[name] == initial[name] for name in ("journal", "events"))
    if release == 5 and candidate == "advance_on_read":
        queried = snapshot(db)
        query(db, "due_by", 15, candidate)
        preserved = preserved and queried == snapshot(db)
    if not preserved:
        db.rollback()
        assert snapshot(db) == initial
        return "Refused"
    db.commit()
    return "Accepted"


def expect(db, raw, trace, snapshots):
    """Compare exact public command and query replies and retain each full durable prefix."""
    for action in trace:
        if action[0] == "query":
            _, kind, identifier, expected = action
            before = snapshot(db)
            actual = query(db, kind, identifier)
            assert before == snapshot(db)
        else:
            _, tick, key, body, expected = action
            actual = submit(db, raw, tick, key, body)
        assert actual == expected, (action, actual)
        snapshots.append({"action": action, "reply": actual, "store": snapshot(db)})


def scripts():
    """Pin the public order of commands and each stage's independent expected replies."""
    return {
        0: (("submit", 0, 1, ("reserve", 8, 1600, False), ("Held", 1530)),),
        1: (("submit", 1, 2, ("reserve", 7, 1600, False), ("Held", 1450)),
            ("submit", 4, 3, ("reserve", 2, 1800, True), ("Held", 1650)),
            ("query", "receipt", 8, ("Receipt", 1530))),
        2: (("submit", 6, 4, ("renew", 2), ("Renewed", 11)),
            ("submit", 6, 5, ("renew", 2), ("AlreadyRenewed",)),
            ("submit", 6, 6, ("renew", 7), ("Closed",)),
            ("submit", 6, 7, ("renew", 6), ("Missing",))),
        3: (("query", "inspect", 2, (4, 1650, 11, "Held")),
            ("query", "inspect", 8, (3, 1530, 5, "Expired"))),
        4: (("submit", 7, 8, ("reserve", 1, 1800, True), ("Held", 1650)),
            ("submit", 7, 9, ("reserve", 3, 0, True), ("Held", 80)),
            ("submit", 7, 10, ("reserve", 4, 0, False), ("Held", 80)),
            ("submit", 7, 11, ("renew", 4), ("NotMember",))),
        5: (("query", "due_by", 15, (2, 3, 4, 1)),
            ("query", "due_by", 11, (2,)),
            ("query", "due_by", 12, (2, 3, 4)),
            ("submit", 11, 4, ("renew", 2), ("Renewed", 11)),
            ("query", "due_by", 15, (3, 4, 1)),
            ("query", "inspect", 2, (4, 1650, 11, "Expired")),
            ("query", "receipt", 2, ("Receipt", 1650)),
            ("submit", 1000, 12, ("reserve", 5, 1800, True), ("Held", 1650)),
            ("submit", 1000, 13, ("renew", 5), ("Renewed", 1010)),
            ("query", "due_by", 1010, (5,))),
    }


def frozen_client_checks(db, raw):
    """Replay unchanged receipt, reserve, cancel and ship calls on copies of the accepted state."""
    before = snapshot(db)
    histories = []
    for outcome, expected in (("cancel", "Cancelled"), ("ship", "Shipped")):
        with sqlite3.connect(":memory:", isolation_level=None) as clone:
            db.backup(clone)
            clock = before["meta"][2]
            replies = (query(clone, "receipt", 8), submit(clone, raw, clock, 14, ("reserve", 14, 1000, False)),
                       submit(clone, raw, clock, 15, (outcome, 14)), query(clone, "receipt", 14))
            assert replies == (("Receipt", 1530), ("Held", 1080), (expected,), ("Receipt", 1080))
            histories.append({"release": before["meta"][0], "outcome": outcome, "replies": replies})
    assert snapshot(db) == before
    return histories


def main():
    """Run one pinned public sequence with failed candidates and cold store reopens."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    raw = frozen_pricing()
    work = scripts()
    calls, trials, regressions = [], [], []
    with TemporaryDirectory(prefix="llmlang-t30-") as folder:
        path = Path(folder) / "releases.sqlite"
        boot(path)
        with sqlite3.connect(path, isolation_level=None) as db:
            expect(db, raw, work[0], calls)
        for release in RELEASES:
            with sqlite3.connect(path, isolation_level=None) as db:
                db.execute("UPDATE service SET paused=1,admitted=1")
                assert stage(db, release, "reference") == "DrainRequired"
                db.execute("UPDATE service SET admitted=0")
                first = {3: "lost_renewal", 4: "retroactive_deadline", 5: "advance_on_read"}.get(release, "reference")
                before = snapshot(db)
                response = stage(db, release, first)
                trials.append({"release": release, "candidate": first, "result": response})
                if first != "reference":
                    assert response == "Refused" and snapshot(db) == before
                    assert durable_view(path) == before
                    response = stage(db, release, "reference")
                    trials.append({"release": release, "candidate": "reference", "result": response})
                assert response == "Accepted"
                accepted = snapshot(db)
            assert durable_view(path) == accepted
            with sqlite3.connect(path, isolation_level=None) as db:
                expect(db, raw, work[release], calls)
                regressions.extend(frozen_client_checks(db, raw))
    assert len(trials) == 8 and len(calls) == sum(map(len, work.values()))
    result = (json.dumps({"calls": calls, "attempts": trials, "client_regressions": regressions},
                         sort_keys=True, separators=(",", ":")) + "\n").encode()
    if args.generated:
        args.generated.mkdir()
        (args.generated / "history.json.gz").write_bytes(gzip.compress(result, mtime=0))
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "frozen_operations": FROZEN_CLIENTS, "attempts": trials, "commands_and_reads": len(calls),
                      "accepted_releases": len(RELEASES), "client_regressions": len(regressions), "observations_sha256": digest(result),
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T29 / "evidence.json", T29 / "generated/reference.words.gz",
                          ROOT / "agent-test-tasks/examples/T30-longitudinal-maintenance.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
