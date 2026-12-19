"""Check the exact public T51 ledger rows with native, SQLite, and TLC observations."""

import argparse
from contextlib import closing
from dataclasses import asdict
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import shutil
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STUDY = HERE.parent / "T51-JOINT-LEDGER-01"
PIN = "a0361d7e65eea50854cb29fe4348a030b884f22c"
sys.path.insert(0, str(STUDY))
from ledger import concrete, contents, make, reset
from model import CLIENTS, EMPTY, Snapshot, decision, safe, transition
from native import build, shutdown_suite_daemons

CASES = {
    1: ((2, 4), (3, -2), "X Y"),
    2: ((4, 4), (2, -1), "rX rY pX pY Y"),
    3: ((1, 4), (3, -3), "rX Y pX X"),
    4: ((5, 0), (4, 2), "rX rY pY pX X"),
    5: ((3, 3), (2, -2), "rX rY pX pY Y"),
    6: ((0, 0), (4, -4), "rY X pY"),
    7: ((5, 5), (-1, 1), "Y X"),
    8: ((4, 0), (4, 3), "rY X pY"),
    9: ((2, 2), (1, -1), "X Y"),
    10: ((3, 1), (-1, 1), "Y rX"),
}
RECEIPTS = {
    1: (("X", "Insufficient", 2, 4, 1), ("Y", "Posted", 4, 2, 2)),
    2: (("X", "Full", 4, 4, 1), ("Y", "Posted", 5, 3, 2)),
    3: (("Y", "Posted", 4, 1, 1), ("X", "Posted", 1, 4, 2)),
    4: (("Y", "Posted", 3, 2, 1), ("X", "Insufficient", 3, 2, 2)),
    5: (("X", "Posted", 1, 5, 1), ("Y", "Posted", 3, 3, 2)),
    6: (("X", "Insufficient", 0, 0, 1),),
    7: (("Y", "Full", 5, 5, 1), ("X", "Full", 5, 5, 2)),
    8: (("X", "Posted", 0, 4, 1),),
    9: (("X", "Posted", 1, 3, 1), ("Y", "Posted", 2, 2, 2)),
    10: (("Y", "Posted", 2, 2, 1),),
}
HISTORICAL = "SELECT client,status,a,b,rev FROM receipts WHERE client=?"
CURRENT_LANES = """SELECT receipts.client,receipts.status,current.a,current.b,receipts.rev
                   FROM receipts CROSS JOIN current WHERE client=?"""


def digest(path):
    """Bind exact producer, tool and receipt bytes."""
    return sha256(path.read_bytes()).hexdigest()


def public_rows():
    """Identify the exact ten public key rows by their pinned bytes."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = {line[2:8].decode(): sha256(line).hexdigest() for line in raw.splitlines()
            if re.match(rb"^\| T51\.\d{2} \|", line)}
    assert list(rows) == [f"T51.{index:02}" for index in range(1, 11)]
    return rows


def execute(database, native, row, order=None):
    """Replay each specified phase step without resetting between transactions."""
    balances, commands, default = CASES[row]
    state = Snapshot(balances, commands, *balances, 0)
    reset(database, state)
    trace, previous = [], []
    for item in (order or default).split():
        actor = CLIENTS.index(item[-1])
        phases = {"r": ("pending",), "p": ("ready",), "": ("pending", "ready")}[item[:-1]]
        for phase in phases:
            assert state.phase[actor] == phase
            before = state
            _, expected = transition(state, actor)
            state = concrete(database, state, actor, native)
            assert state == expected
            safe(state)
            published = contents(database)
            assert published == ((state.a, state.b, state.rev), state.ledger)
            label = "Read" if phase == "pending" else "Retry" if before.rev == state.rev else state.ledger[-1][1]
            trace.append({"actor": CLIENTS[actor], "outcome": label, "snapshot": asdict(state)})
            previous.append(before)
    return state, trace, previous


def receipt_count_fault(native):
    """Retain a real refusal row while an SQLite trigger suppresses its revision advance."""
    with closing(make()) as database:
        ready, _, _ = execute(database, native, 7, "rY")
        database.executescript("""
            CREATE TRIGGER skip_refusal_revision AFTER INSERT ON receipts
            WHEN NEW.status <> 'Posted'
            BEGIN
              UPDATE current SET rev = NEW.rev - 1 WHERE id = 1;
            END;
        """)
        try:
            concrete(database, ready, 1, native)
        except AssertionError:
            actual = contents(database)
        else:
            raise AssertionError("the reference accepted the broken revision invariant")
        assert actual == ((5, 5, 0), (("Y", "Full", 5, 5, 1),))
        return {"current": actual[0], "receipts": actual[1], "revision_matches_receipt_count": False}


def selected_fairness(jar, work, parked):
    """Check the exact input under full and weakened weak fairness in TLC."""
    fixture = runpy.run_path(str(STUDY / "run.py"))
    shutil.copyfile(STUDY / "Ledger.tla", work / "Ledger.tla")
    shutil.copyfile(HERE / "Selected.tla", work / "Selected.tla")
    runs = {}
    for spec in ("SelectedFair", "SelectedWithoutXPublish"):
        config = work / f"{spec}.cfg"
        config.write_text(f"SPECIFICATION {spec}\nCONSTANT AllowStale = FALSE\n"
                          "INVARIANT Safety\nPROPERTY Complete\nCHECK_DEADLOCK FALSE\n")
        command = ["java", "-Xmx128m", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
                   "-seed", "51", "-fp", "0", "-config", config.name, "-metadir", spec, "Selected"]
        run = subprocess.run(command, cwd=work, capture_output=True, text=True, timeout=45, check=False)
        found = re.findall(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue", run.stdout)
        assert found, run.stdout
        full = spec == "SelectedFair"
        expected = "No error has been found" if full else "Temporal properties were violated"
        assert expected in run.stdout and (run.returncode == 0) == full
        runs[spec] = {"result": expected, "states": list(map(int, found[-1])), "exit": run.returncode}
        if not full:
            witness = fixture["witness"](run.stdout)
            assert witness[-1] == ("Stuttering", None) and witness[-2][1] == parked, witness
            runs[spec]["stutter_state"] = asdict(witness[-2][1])
    return runs


def observe(native, jar, work):
    """Check concrete receipts, both publication orders and named negative controls."""
    cases = {}
    with closing(make()) as database:
        for row in CASES:
            state, trace, before = execute(database, native, row)
            assert state.ledger == RECEIPTS[row]
            cases[f"T51.{row:02}"] = {"transactions": trace}
            if row in (2, 3, 4, 5, 6, 8):
                assert sum(step["outcome"] == "Retry" for step in trace) == 1
            if row == 2:
                retry = next(previous for previous, observed in zip(before, trace, strict=True)
                             if observed["outcome"] == "Retry")
                assert retry.saved[1] == (4, 4, 0) and (retry.a, retry.b, retry.rev) == (4, 4, 1)
                cases["T51.02"]["retry_saved_and_current"] = [retry.saved[1], (retry.a, retry.b, retry.rev)]
            if row == 4:
                historical = database.execute(HISTORICAL, ("Y",)).fetchone()
                assert historical == state.ledger[0]
                cases["T51.04"]["queried_receipt"] = historical
            if row == 6:
                assert state.phase == ("done", "pending") and state.saved[1] == EMPTY
            if row == 8:
                reset(database, before[-1])
                stale = concrete(database, before[-1], 1, native, allow_stale=True)
                assert (stale.a, stale.b) == (1, 3) and stale.a + stale.b == sum(stale.initial)
                assert stale.ledger[-1] == ("Y", "Posted", 1, 3, 2)
                assert decision(0, 4, 3) == ("Insufficient", 0, 4)
                cases["T51.08"]["stale_gate_disabled"] = asdict(stale)
            if row == 9:
                good = database.execute(HISTORICAL, ("X",)).fetchone()
                wrong = database.execute(CURRENT_LANES, ("X",)).fetchone()
                assert good == ("X", "Posted", 1, 3, 1) and wrong == ("X", "Posted", 2, 2, 1)
                cases["T51.09"]["queries"] = {"stored_lanes": good, "substituted_current_lanes": wrong,
                                             "query_text_changed": HISTORICAL != CURRENT_LANES}
            if row == 10:
                assert state.phase == ("ready", "done") and (state.a, state.b) == (2, 2)
                cases["T51.10"]["tlc"] = selected_fairness(jar, work, state)
        reversed_state, trace, _ = execute(database, native, 5, "rY rX pY pX X")
        assert reversed_state.ledger == (("Y", "Posted", 5, 1, 1), ("X", "Posted", 3, 3, 2))
        assert sum(step["outcome"] == "Retry" for step in trace) == 1
        cases["T51.05"]["reversed_publication_order"] = trace
        cases["T51.07"]["suppress_refusal_revision"] = receipt_count_fault(native)
    return cases


def main():
    """Build the pinned scalar decision and emit the complete normalized evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "tlc"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    prior_path = STUDY / "evidence.json"
    prior = json.loads(prior_path.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "tlc")}
    assert tools == {name: prior["tools_sha256"][name] for name in tools}
    key = public_rows()
    with TemporaryDirectory(prefix="llmlang-t51-controls-") as temporary:
        work = Path(temporary)
        try:
            native, typed = build(args.server, work / "catalog")
            archived = prior["typed_subject"]
            assert {k: v for k, v in typed.items() if k != "elf_sha256"} == {
                k: v for k, v in archived.items() if k != "elf_sha256"
            }
            cases = observe(native, args.tlc, work)
        finally:
            shutdown_suite_daemons()
    assert cases.keys() == key.keys()
    print(json.dumps({
        "source_revision": PIN, "public_rows_sha256": key,
        "scope": "public development controls using native decisions and SQLite transactions",
        "original_receipt_sha256": digest(prior_path), "typed_subject": typed["identities"],
        "tools_sha256": tools, "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "java": subprocess.run(["java", "-version"], text=True, capture_output=True, check=True).stderr.splitlines()[0],
        "selected_tla_sha256": digest(HERE / "Selected.tla"), "cases": cases,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
