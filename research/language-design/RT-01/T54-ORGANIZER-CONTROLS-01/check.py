"""Replay the public T54 payment controls against two durable SQLite stores."""

import argparse
from contextlib import closing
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
STUDY = HERE.parent / "T54-DISTRIBUTED-PAYMENT-01"
PIN = "865b61b6a9ca6cb5e6e63b727b1c2fd07b166b1d"
sys.path.insert(0, str(STUDY))
from durable import Stores

ACTION = {
    "start": "Start", "dispatch": "Dispatch", "send": "SendInstruction",
    "deliver": "DeliverInstruction", "reply": "SendReply", "settle": "DeliverReply",
    "restart": "Restart", "drop": "LoseReply", "cancel": "Cancel",
}
CASES = {
    1: ((1, 3, 2), "start restart cancel", "Insufficient", (1, 3, 0)),
    2: ((3, 3, 2), "start cancel restart", "Cancelled", (3, 3, 0)),
    3: ((3, 2, 2), "start dispatch cancel restart send deliver reply settle", "Paid", (1, 4, 0)),
    4: ((2, 3, 2), "start dispatch send deliver reply drop restart cancel reply settle", "Rejected", (2, 3, 0)),
    5: ((3, 0, 1), "start dispatch send deliver send deliver send deliver reply settle", "Paid", (2, 1, 0)),
    6: ((3, 3, 3), "start dispatch send deliver reply settle restart reply settle", "Rejected", (3, 3, 0)),
    7: ((3, 1, 3), "start dispatch send deliver send reply settle deliver", "Paid", (0, 4, 0)),
    8: ((2, 2, 2), "start dispatch send deliver cancel", "Pending", (0, 4, 2)),
    9: ((3, 2, 3), "start dispatch send deliver restart", "Pending", (0, 2, 3)),
    10: ((2, 1, 1), "start dispatch send deliver reply send deliver send deliver", "Pending", (1, 2, 1)),
}


def digest(path):
    """Identify exact source, tool or receipt bytes."""
    return sha256(path.read_bytes()).hexdigest()


def public_rows():
    """Identify the exact ten organizer rows in the public development key."""
    data = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = {row[2:8].decode(): sha256(row).hexdigest() for row in data.splitlines()
            if re.match(rb"^\| T54\.\d{2} \|", row)}
    assert list(rows) == [f"T54.{n:02}" for n in range(1, 11)]
    return rows


def trace(fixture, stores, schedule):
    """Run a named prefix, checking exact local histories and admitted transitions."""
    observed = []
    for alias in schedule.split():
        action = ACTION[alias]
        # Explicit restart observations reopen the durable data. A killed committing
        # child immediately before a selected restart separately tests after-commit recovery.
        cut = "after" if action == "DeliverInstruction" and not stores.snapshot()["state"][7] else None
        before, after = stores.ordinal(action, cut)
        label = "Lose" if alias == "drop" else action
        assert (label, after["state"]) in set(fixture["edges"](before["state"]))
        observed.append({"action": action, "exit_after_commit": cut is not None, "observation": after})
    return observed


def fault_refund(stores):
    """Commit an incorrect local refund after durable credit and read both database files."""
    with closing(sqlite3.connect(stores.sender)) as sender, closing(sqlite3.connect(stores.recipient)) as bank:
        wallet, escrow, stage = sender.execute("SELECT wallet,escrow,stage FROM payment").fetchone()
        balance, verdict = bank.execute("SELECT * FROM bank").fetchone()
        assert (wallet, balance, escrow, stage, verdict) == (0, 4, 2, 2, 1)
        with sender:
            sender.execute("UPDATE payment SET wallet=wallet+escrow,escrow=0,stage=4,cancel=1")
            sender.execute("INSERT INTO history VALUES ('Cancelled',?,-?)", (escrow, escrow))
    with closing(sqlite3.connect(stores.sender)) as sender:
        paid, hold = sender.execute("SELECT wallet,escrow FROM payment").fetchone()
    assert (paid, balance, hold) == (2, 4, 0) and paid + balance == 6
    try:
        stores.snapshot()
    except AssertionError:
        return {"amounts": (paid, balance, hold), "economic_total": paid + balance,
                "opening_total": sum(stores.initial[:2]), "invariant_accepts": False}
    raise AssertionError("the erroneous committed refund was not detected")


def fault_verdict(stores):
    """Drop the stored refusal in a distinct persisted subject and reopen its file."""
    with closing(sqlite3.connect(stores.recipient)) as bank, bank:
        assert bank.execute("SELECT * FROM bank").fetchone() == (2, 2)
        bank.execute("UPDATE bank SET verdict=0")
    before, after = stores.ordinal("Restart")
    assert before == after and after["state"][3:6] == (0, 2, 3) and after["state"][7] == 0
    assert after["histories"][1] == (("Refuse", 0, 0),)
    return after


def run_cases(fixture, work, guards):
    """Check final and intermediate observations and apply the distinct local controls."""
    work.mkdir()
    result = {}
    parked = None
    for row, (initial, schedule, status, amounts) in CASES.items():
        stores = Stores(work / str(row), initial, guards)
        observations = trace(fixture, stores, schedule)
        state = observations[-1]["observation"]
        assert state["visible"] == status and state["state"][3:6] == amounts
        result[f"T54.{row:02}"] = {"steps": observations}
        if row in (1, 2):
            assert not state["state"][10] and not state["histories"][1]
        if row == 1:
            assert state["state"][8] == 2 and state["histories"][0][-1] == ("TooLate", 0, 0)
        if row == 2:
            assert all(name != "Dispatch" for name, _ in fixture["edges"](state["state"]))
            result["T54.02"]["dispatch_enabled"] = False
        if row == 3:
            after_cancel = observations[2]["observation"]
            assert after_cancel["visible"] == "Pending" and after_cancel["state"][3:6] == (1, 2, 2)
            assert after_cancel["state"][8] == 2 and not after_cancel["state"][10]
            assert observations[3]["observation"] == after_cancel
        if row == 4:
            after_cancel = observations[7]["observation"]
            assert after_cancel["visible"] == "Pending" and after_cancel["state"][3:6] == (0, 3, 2)
            assert after_cancel["state"][7:9] == (2, 2)
            assert state["histories"][1] == (("Refuse", 0, 0),)
            assert state["histories"][0].count(("Rejected", 2, -2)) == 1
        if row == 5:
            assert state["histories"][1] == (("Credit", 1, 0),)
        if row == 6:
            assert state["histories"][1] == (("Refuse", 0, 0),)
            assert state["histories"][0].count(("Rejected", 3, -3)) == 1
        if row == 7:
            assert observations[-2]["observation"]["visible"] == "Paid"
            assert state["histories"][1] == (("Credit", 3, 0),)
        if row == 8:
            assert state["state"][8] == 2
            wrong = Stores(work / "early-refund", initial, guards)
            trace(fixture, wrong, "start dispatch send deliver")
            result["T54.08"]["committed_wrong_refund"] = fault_refund(wrong)
        if row == 9:
            assert state["state"][7] == 2
            result["T54.09"]["restarted_without_refusal"] = fault_verdict(stores)
        if row == 10:
            parked = observations[4]["observation"]["state"]
            assert parked == observations[6]["observation"]["state"] == state["state"]
            assert parked[10] == {2} and state["histories"][1] == (("Credit", 1, 0),)
    return result, parked


def selected_fairness(fixture, jar, work, model, parked):
    """Check the exact pending-credit state under matched fair and unfair reply delivery."""
    (work / "Payment.tla").write_text(model)
    shutil.copyfile(HERE / "Selected.tla", work / "Selected.tla")
    evidence = {}
    for spec in ("SelectedFullFair", "SelectedWithoutReplyFair"):
        config = work / f"{spec}.cfg"
        config.write_text(f"SPECIFICATION {spec}\nCONSTANTS RefundAfterDispatch = FALSE FairReply = TRUE\n"
                          "INVARIANT Safety\nPROPERTY Finality\nCHECK_DEADLOCK FALSE\n")
        cmd = ["java", "-Xmx128m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", config.name,
               "-metadir", spec, "Selected"]
        run = subprocess.run(cmd, cwd=work, capture_output=True, text=True, timeout=45, check=False)
        full = spec == "SelectedFullFair"
        expected = "No error has been found" if full else "Temporal properties were violated"
        assert expected in run.stdout and (run.returncode == 0) == full, run.stdout
        counts = re.findall(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue", run.stdout)
        assert counts
        record = {"result": expected, "exit": run.returncode, "counts": list(map(int, counts[-1]))}
        if not full:
            loop = [fixture["decode"](block) for block in re.split(r"State \d+:", run.stdout)[1:]]
            assert "Back to state" in run.stdout and loop[0] == parked
            assert len(loop) == 2 and {state[10] for state in loop} == {frozenset({2}), frozenset({1, 2})}
            assert all(state[:10] == parked[:10] and not state[11] for state in loop)
            record["never_deliver_reply_cycle"] = loop
        evidence[spec] = record
    return evidence


def main():
    """Rebuild both exact scalar guards and archive concrete and temporal outcomes."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "tlc"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    receipt = STUDY / "evidence.json"
    prior = json.loads(receipt.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "tlc")}
    assert all(prior["tools"][name] == value for name, value in tools.items())
    fixture = runpy.run_path(str(STUDY / "run.py"))
    price = fixture["PRICE"]
    key = public_rows()
    with TemporaryDirectory(prefix="llmlang-t54-controls-") as temporary:
        work = Path(temporary)
        try:
            with price["server"](args.server, work / "catalog") as client:
                model, binding, native = fixture["publisher"](client)
        finally:
            price["shutdown_suite_daemons"]()
        assert binding == prior["bindings"] and model == (STUDY / "generated/Payment.tla").read_text()
        ordinary, parked = run_cases(fixture, work / "ordinary", native["O0"])
        assert (ordinary, parked) == run_cases(fixture, work / "optimized", native["O3"])
        assert ordinary.keys() == key.keys()
        ordinary["T54.10"]["tlc"] = selected_fairness(fixture, args.tlc, work, model, parked)
    print(json.dumps({
        "source_revision": PIN, "public_rows_sha256": key, "cases": ordinary,
        "archive_receipt_sha256": digest(receipt), "selected_model_sha256": digest(HERE / "Selected.tla"),
        "optimizations": ["O0", "O3"], "tools_sha256": tools,
        "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "java": subprocess.run(["java", "-version"], text=True, capture_output=True, check=True).stderr.splitlines()[0],
    }, sort_keys=True, separators=(",", ":"), default=sorted))


if __name__ == "__main__":
    main()
