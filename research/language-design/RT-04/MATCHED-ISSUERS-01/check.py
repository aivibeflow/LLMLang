"""Replay synthetic issuer, delegation and revocation schedules in local SQLite WAL."""

from collections import Counter
from contextlib import closing, contextmanager
from hashlib import sha256
from itertools import product
import json
import multiprocessing
import os
from pathlib import Path
import platform
import runpy
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "2093c13d05c6b7728b8cc2cbdf0071aefbb1274f"
PLAN = "af7ae81742ad25cb9675175012b43613dcefb0d8d13d3a1f4f0f5360e0684de1"
PRIOR = "research/language-design/RT-04/GRANT-REVOCATION-01/run.py"
ISSUERS = ("authority-A", "authority-B")
LANE = {"authority-A": "bench/red", "authority-B": "bench/blue"}
SHARED = "bench/shared"
ROLES = (*ISSUERS, "holder", "receiver")
TRUST = {
    "pinned-A": {"authority-A": (SHARED, LANE["authority-A"])},
    "both-scoped": {issuer: (SHARED, LANE[issuer]) for issuer in ISSUERS},
    "split-lanes": {issuer: (LANE[issuer],) for issuer in ISSUERS},
}
SCHEDULES = {
    "ordinary-shared": ("shared", None),
    "ordinary-owned": ("owned", None),
    "foreign-grant-scope": ("foreign", None),
    "transfer-outside-parent": ("owned", None),
    "effect-outside-child": ("owned", None),
    "withdraw-issuer-before-grant": ("owned", ("grant", "withdraw")),
    "withdraw-issuer-before-transfer": ("owned", ("transfer", "withdraw")),
    "withdraw-issuer-before-effect": ("owned", ("effect", "withdraw")),
    "unrelated-issuer-before-effect": ("owned", ("effect", "other-withdraw")),
    "reissue-issuer-before-effect": ("owned", ("effect", "reissue")),
    "revoke-parent-before-effect": ("owned", ("effect", "parent")),
    "revoke-child-before-effect": ("owned", ("effect", "child")),
    "withdraw-issuer-after-effect": ("owned", ("after", "withdraw")),
}
SCHEMA = """
CREATE TABLE authority (name TEXT PRIMARY KEY, revision INTEGER NOT NULL,
                        live INTEGER NOT NULL CHECK(live IN (0, 1)));
CREATE TABLE trust (issuer TEXT NOT NULL, scope TEXT NOT NULL, PRIMARY KEY (issuer, scope));
CREATE TABLE grant_state (kind TEXT PRIMARY KEY, issuer TEXT NOT NULL, issuer_revision INTEGER NOT NULL,
                          holder TEXT NOT NULL, scope TEXT NOT NULL, revision INTEGER NOT NULL,
                          parent_revision INTEGER, live INTEGER NOT NULL CHECK(live IN (0, 1)));
CREATE TABLE effect (marker TEXT PRIMARY KEY, issuer TEXT NOT NULL, scope TEXT NOT NULL,
                     issuer_revision INTEGER NOT NULL, child_revision INTEGER NOT NULL);
"""
connection = None
covers = None


def need(condition, why):
    """Fail a changed premise or a mismatch against the frozen experiment."""
    if not condition:
        raise ValueError(why)


def digest(blob):
    """Identify fixture bytes exactly."""
    return sha256(blob).hexdigest()


def pinned(path):
    """Verify the reused local candidate input against its immutable revision."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    need(blob == (ROOT / path).read_bytes(), f"changed source: {path}")
    return blob


@contextmanager
def atomic(db):
    """Check authorization and change the synthetic store in one ordered write transaction."""
    db.execute("BEGIN IMMEDIATE")
    try:
        yield
        db.execute("COMMIT")
    except BaseException:
        db.execute("ROLLBACK")
        raise


def initialize(path, policy):
    """Create a fresh initial store with two separate issuer states and explicit trust roots."""
    with closing(connection(path)) as db:
        need(db.execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",), "WAL unavailable")
        db.executescript(SCHEMA)
        db.executemany("INSERT INTO authority VALUES (?,1,1)", ((name,) for name in ISSUERS))
        db.executemany("INSERT INTO trust VALUES (?,?)",
                       ((issuer, scope) for issuer, scopes in TRUST[policy].items() for scope in scopes))


def allowed_root(db, issuer, scope):
    """Read only the generation and scope authorized by the independently configured root policy."""
    current = db.execute("SELECT revision, live FROM authority WHERE name=?", (issuer,)).fetchone()
    valid_scope = any(covers(parent, scope) for parent, in db.execute(
        "SELECT scope FROM trust WHERE issuer=?", (issuer,)))
    return current[0] if current and current[1] and valid_scope else None


def issue(db, issuer, scope):
    """Issue one narrower synthetic grant as the authority assigned to this process."""
    with atomic(db):
        revision = allowed_root(db, issuer, scope)
        if revision is None:
            return False
        db.execute("INSERT INTO grant_state VALUES ('parent', ?, ?, 'holder', ?, 1, NULL, 1)",
                   (issuer, revision, scope))
    return True


def grant_row(db, kind):
    """Read the exact current grant and its generation if it exists."""
    return db.execute("SELECT * FROM grant_state WHERE kind=?", (kind,)).fetchone()


def parent_live(db, root):
    """Require the same current issuer generation and authorized root scope."""
    return (root is not None and root["live"] and root["holder"] == "holder" and
            root["issuer_revision"] == allowed_root(db, root["issuer"], root["scope"]))


def transfer(db, scope):
    """Delegate an attenuated child by the grant-holding process."""
    with atomic(db):
        root = grant_row(db, "parent")
        if not parent_live(db, root) or not covers(root["scope"], scope):
            return False
        db.execute("INSERT INTO grant_state VALUES ('child', ?, ?, 'receiver', ?, 1, ?, 1)",
                   (root["issuer"], root["issuer_revision"], scope, root["revision"]))
    return True


def effect(db, target):
    """Serialize current issuer, parent and child checks with the only fixture effect."""
    with atomic(db):
        root, child = grant_row(db, "parent"), grant_row(db, "child")
        allowed = (parent_live(db, root) and child is not None and child["live"] and
                   child["holder"] == "receiver" and child["issuer"] == root["issuer"] and
                   child["issuer_revision"] == root["issuer_revision"] and
                   child["parent_revision"] == root["revision"] and
                   covers(root["scope"], child["scope"]) and covers(child["scope"], target))
        if not allowed:
            return False
        db.execute("INSERT INTO effect VALUES ('completed', ?, ?, ?, ?)",
                   (root["issuer"], target, root["issuer_revision"], child["revision"]))
    return True


def revise(db, issuer, action):
    """Apply a fixture revocation as the holder of the corresponding administrative role."""
    with atomic(db):
        if action in ("withdraw", "reissue"):
            updated = db.execute("UPDATE authority SET live=0, revision=revision+1 WHERE name=?", (issuer,))
            need(updated.rowcount == 1, "unknown synthetic issuer")
            if action == "reissue":
                restored = db.execute("UPDATE authority SET live=1, revision=revision+1 WHERE name=?", (issuer,))
                need(restored.rowcount == 1, "fixture reissue failed")
            return True
        changed = db.execute("UPDATE grant_state SET live=0, revision=revision+1 WHERE kind=? AND issuer=?",
                             (action, issuer))
        return changed.rowcount == 1


def serve(path, role, child_end):
    """Execute only the narrow local operations assigned to a single live process."""
    try:
        with closing(connection(path)) as db:
            db.row_factory = sqlite3.Row
            with child_end:
                child_end.send((role, os.getpid()))
                while True:
                    command, value = child_end.recv()
                    if command == "stop":
                        return
                    if role in ISSUERS and command == "grant":
                        result = issue(db, role, value)
                    elif role in ISSUERS and command == "update":
                        result = revise(db, role, value)
                    elif role == "holder" and command == "transfer":
                        result = transfer(db, value)
                    elif role == "receiver" and command == "effect":
                        result = effect(db, value)
                    else:
                        raise ValueError(f"operation not assigned to this fixture actor: {role}/{command}")
                    child_end.send(result)
    except EOFError:
        raise ValueError(f"coordination link closed early for {role}") from None


def receive(channel):
    """Await a local process barrier with a liveness guard outside the measured criterion."""
    need(channel.poll(5), "actor did not acknowledge")
    return channel.recv()


@contextmanager
def actors(path):
    """Start four independent native processes with fixed administrative or holder roles."""
    ctx = multiprocessing.get_context("fork")
    processes, channels, identities = {}, {}, {}
    try:
        for role in ROLES:
            channel, child_end = ctx.Pipe()
            worker = ctx.Process(target=serve, args=(path, role, child_end), name=role)
            worker.start()
            child_end.close()
            channels[role], processes[role] = channel, worker
            reported_role, reported_pid = receive(channel)
            need((reported_role, reported_pid) == (role, worker.pid), "fixture role process mismatch")
            identities[role] = reported_pid
        need(len(set(identities.values())) == 4, "fixture requires four live processes")
        yield channels
    finally:
        for channel in channels.values():
            try:
                channel.send(("stop", None))
            except (BrokenPipeError, EOFError):
                pass
        for worker in processes.values():
            worker.join(5)
            if worker.is_alive():
                worker.terminate()
                worker.join(5)
        for channel in channels.values():
            channel.close()
        need(all(worker.exitcode == 0 for worker in processes.values()), "fixture actor did not exit cleanly")


def request(channels, role, operation, value):
    """Place one native coordination barrier between adjacent operations."""
    channel = channels[role]
    channel.send((operation, value))
    result = receive(channel)
    need(type(result) is bool, f"bad response from {role}")
    return result


def abstract_outcomes(issuer, policy, scenario):
    """Calculate decisions from an independent finite phase table, without database or prefix helpers."""
    scope_membership = {
        "pinned-A": {"authority-A": {"shared", "owned"}, "authority-B": set()},
        "both-scoped": {"authority-A": {"shared", "owned"}, "authority-B": {"shared", "owned"}},
        "split-lanes": {"authority-A": {"owned"}, "authority-B": {"owned"}},
    }
    requested_class = "shared" if scenario == "ordinary-shared" else (
        "foreign" if scenario == "foreign-grant-scope" else "owned")
    issued = requested_class in scope_membership[policy][issuer] and scenario != "withdraw-issuer-before-grant"
    delegated = issued and scenario not in {"transfer-outside-parent", "withdraw-issuer-before-transfer"}
    marked = delegated and scenario not in {
        "effect-outside-child", "withdraw-issuer-before-effect", "reissue-issuer-before-effect",
        "revoke-parent-before-effect", "revoke-child-before-effect"}
    return {"grant": issued, "transfer": delegated, "effect": marked}


def durable(path):
    """Use a fresh connection after actor shutdown to inspect durable synthetic state."""
    with closing(connection(path)) as db:
        return {
            "authority": db.execute("SELECT name, revision, live FROM authority ORDER BY name").fetchall(),
            "grants": db.execute("SELECT * FROM grant_state ORDER BY kind").fetchall(),
            "markers": db.execute("SELECT * FROM effect ORDER BY marker").fetchall(),
        }



def assert_durability(observed, issuer, sibling, scenario, expected, parent_scope, child_scope, target):
    """Verify live generations, transferred lineage and the independent durable marker."""
    generations = {name: (1, 1) for name in ISSUERS}
    if scenario in {"withdraw-issuer-before-grant", "withdraw-issuer-before-transfer",
                    "withdraw-issuer-before-effect", "withdraw-issuer-after-effect"}:
        generations[issuer] = (2, 0)
    if scenario == "unrelated-issuer-before-effect":
        generations[sibling] = (2, 0)
    if scenario == "reissue-issuer-before-effect":
        generations[issuer] = (3, 1)
    current = [(name, *generations[name]) for name in sorted(ISSUERS)]
    need(observed["authority"] == current, f"wrong durable authority revision: {scenario}")
    grants = []
    if expected["transfer"]:
        live = scenario != "revoke-child-before-effect"
        grants.append(("child", issuer, 1, "receiver", child_scope, 1 if live else 2, 1, int(live)))
    if expected["grant"]:
        live = scenario != "revoke-parent-before-effect"
        grants.append(("parent", issuer, 1, "holder", parent_scope, 1 if live else 2, None, int(live)))
    need(observed["grants"] == grants, f"wrong durable parent/child lineage: {scenario}")
    marks = [("completed", issuer, target, 1, 1)] if expected["effect"] else []
    need(observed["markers"] == marks, f"wrong durable effect: {issuer}/{scenario}")


def run_case(path, issuer, policy, scenario):
    """Execute the exact scheduled root updates and check the persisted observed effects."""
    sibling, = (name for name in ISSUERS if name != issuer)
    role_scope, mutation = SCHEDULES[scenario]
    scope = {"shared": SHARED, "owned": LANE[issuer], "foreign": LANE[sibling]}[role_scope]
    child = "bench/different/section" if scenario == "transfer-outside-parent" else scope + "/section"
    target = "bench/different/marker" if scenario == "effect-outside-child" else child + "/marker"
    initialize(path, policy)
    log = []
    with actors(path) as channels:

        def update(phase):
            """Sequence the current case's distinct issuer or grant revision at the selected phase."""
            if mutation is None or mutation[0] != phase:
                return
            action = mutation[1]
            owner = sibling if action == "other-withdraw" else issuer
            op = "withdraw" if action == "other-withdraw" else action
            log.append(["update", phase, owner, op, request(channels, owner, "update", op)])

        update("grant")
        grant = request(channels, issuer, "grant", scope)
        log.append(["grant", issuer, scope, grant])
        update("transfer")
        moved = request(channels, "holder", "transfer", child)
        log.append(["transfer", "holder", child, moved])
        update("effect")
        committed = request(channels, "receiver", "effect", target)
        log.append(["effect", "receiver", target, committed])
        update("after")
    observed = durable(path)
    decisions = {"grant": grant, "transfer": moved, "effect": committed}
    expected = abstract_outcomes(issuer, policy, scenario)
    need(decisions == expected, f"independent policy disagreement: {issuer}/{policy}/{scenario}: {decisions}")
    assert_durability(observed, issuer, sibling, scenario, expected, scope, child, target)
    return {"issuer": issuer, "trust_policy": policy, "scenario": scenario, "log": log,
            "decisions": decisions, "oracle": expected, "fresh_reader": observed}


def main():
    """Replay all matched Linux process schedules and record every policy decision."""
    global connection, covers
    plan_blob = (HERE / "preregister.json").read_bytes()
    need(digest(plan_blob) == PLAN, "changed preregistration")
    plan = json.loads(plan_blob)
    need(tuple(plan["schedules_per_issuer_policy"]) == tuple(SCHEDULES) and
         tuple(plan["policy_choices"]) == tuple(TRUST), "changed fixture matrix")
    prior_blob = pinned(PRIOR)
    maintained = runpy.run_path(str(ROOT / PRIOR))
    connection, covers = maintained["connection"], maintained["covers"]
    results, totals = [], {}
    for issuer, policy in product(ISSUERS, TRUST):
        summary = Counter()
        for scenario in SCHEDULES:
            with TemporaryDirectory(prefix="llmlang-issuer-schedule-") as scratch:
                row = run_case(Path(scratch) / "state.sqlite", issuer, policy, scenario)
            results.append(row)
            for label, accepted in row["decisions"].items():
                summary[f"{label}-permit" if accepted else f"{label}-refuse"] += 1
        totals[f"{issuer}/{policy}"] = dict(summary)
    need(len(results) == 78, "incomplete schedule matrix")
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "kernel": platform.release(), "prior_source_sha256": digest(prior_blob),
        "preregister_sha256": digest(plan_blob), "runner_sha256": digest(Path(__file__).read_bytes()),
        "trust_rosters": TRUST, "actor_roles": ROLES, "schedules": results, "permit_or_refuse_counts": totals,
        "decision_count": 3 * len(results), "live_participants": 0, "external_effects": 0,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
