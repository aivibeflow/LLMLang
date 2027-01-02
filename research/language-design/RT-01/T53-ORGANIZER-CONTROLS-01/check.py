"""Replay public T53 quota transfers with verified native guards and targeted TLC checks."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Barrier, Event

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STUDY = HERE.parent / "T53-QUOTA-TRANSFERS-01"
PIN = "adf9b3614b448c43dcff0aee012899218a2d122f"
sys.path.insert(0, str(STUDY))
from model import State, projected
from native import Broker

CASES = {
    1: (State((5, 3, 3), (2, 1), (2, 1), (1, 2), (3, 2)), "XU XM XC", (5, 3, 6)),
    2: (State((5, 3, 3), (1, 1), (1, 1), (1, 2), (2, 3)), "XM YC XM", (4, 6, 4)),
    3: (State((4, 3, 2), (2, 1), (1, 1), (1, 2), (2, 2)), "XU XM XC", (5, 3, 6)),
    4: (State((4, 3, 2), (2, 1), (1, 1), (1, 2), (3, 1)), "XU XC XU XM", (5, 6, 5, 1)),
    5: (State((4, 3, 2), (1, 1), (1, 1), (1, 1), (2, 1)), "", ()),
    6: (State((5, 3, 3), (1, 1), (1, 1), (1, 2), (2, 2)), "", ()),
    7: (State((4, 3, 2), (3, 3), (1, 1), (1, 2), (1, 2)), "XC XU YU YC YU", (6, 1, 2, 6, 2)),
    8: (State((5, 3, 3), (1, 1), (1, 1), (1, 2), (2, 1)), "XU XM", (5, 3)),
    9: (State((5, 3, 3), (2, 1), (1, 1), (1, 2), (3, 2)), "XU XM", (5, 3)),
    10: (State((4, 3, 2), (1, 1), (1, 1), (1, 2), (1, 1)), "XC YU YU", (6, 5, 5)),
}
COMMAND = {"M": 0, "U": 1, "C": 2}
BALANCES = {
    1: ((2, 0), (0, 2), (2, 2)),
    2: ((0, 2), (0, 0), (0, 2)),
    3: ((2, 0), (0, 2), (2, 2)),
    4: ((2, 0), (0, 1), (2, 1)),
    7: ((0, 0), (0, 0), (0, 0)),
    8: ((1, 0), (0, 2), (1, 2)),
    9: ((2, 0), (0, 3), (2, 3)),
    10: ((0, 0), (1, 0), (1, 0)),
}


def digest(path):
    """Identify exact prior, tool and source bytes."""
    return sha256(path.read_bytes()).hexdigest()


def key_rows():
    """Identify every exact public organizer row at the source pin."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = {line[2:8].decode(): sha256(line).hexdigest() for line in raw.splitlines()
            if re.match(rb"^\| T53\.\d{2} \|", line)}
    assert list(rows) == [f"T53.{n:02}" for n in range(1, 11)]
    return rows


def address(action):
    """Resolve a named command to its stable job and command indices."""
    return "XY".index(action[0]), COMMAND[action[1]]


def motion(view):
    """Return the A, B, and root pairs of spent and remaining reservation."""
    charges, spent = view[6], view[7]
    return ((spent[0], charges[1] - spent[0]), (spent[1], charges[2] - spent[1]),
            (sum(spent), charges[0] - sum(spent)))


def race(initial, calls, first, second):
    """Start both real threads and force the named command order."""
    broker = Broker(initial, calls)
    barrier, committed = Barrier(2), Event()

    def compete(action):
        """Run one contender through the exact locked native-guard path."""
        barrier.wait(timeout=4)
        if action != first:
            assert committed.wait(timeout=4)
        row = broker.issue(*address(action))
        if action == first:
            committed.set()
        return row

    with ThreadPoolExecutor(max_workers=2) as pool:
        left, right = pool.map(compete, (first, second), timeout=10)
    assert left["after"] == right["before"]
    return broker, [left, right]


def replay(calls):
    """Match every named action and alternate order against the native broker's oracle."""
    rows, states = {}, {}
    for case, (initial, schedule, replies) in CASES.items():
        broker = Broker(initial, calls)
        trace = [broker.issue(*address(action)) for action in schedule.split()]
        assert tuple(row["reply"] for row in trace) == replies
        if case in BALANCES:
            assert motion(projected(broker.record)) == BALANCES[case]
        rows[f"T53.{case:02}"] = {"actions": trace}
        states[case] = broker.record
    for first, other in (("XM", "YM"), ("YM", "XM")):
        broker, trace = race(CASES[5][0], calls, first, other)
        assert [step["reply"] for step in trace] == [3, 4]
        wanted = ((0, 1), (0, 2), (0, 3)) if first == "XM" else ((0, 2), (0, 1), (0, 3))
        assert motion(projected(broker.record)) == wanted
        rows["T53.05"][first] = trace
    for first, other in (("XM", "YC"), ("YC", "XM")):
        broker, trace = race(CASES[6][0], calls, first, other)
        refused = first == "XM"
        assert [step["reply"] for step in trace] == ([4, 6] if refused else [6, 3])
        replayed = broker.issue(*address("XM"))
        assert replayed["replayed"] and replayed["reply"] == (4 if refused else 3)
        assert broker.record.group[0] == (1 if refused else 2)
        assert motion(projected(broker.record))[-1] == (0, 2)
        rows["T53.06"][first] = trace + [replayed]
    assert rows["T53.02"]["actions"][2]["replayed"] and states[2].group[0] == 1
    assert states[3].group[0] == 2 and states[3].status[0] == 1
    assert rows["T53.04"]["actions"][2]["replayed"] and rows["T53.07"]["actions"][-1]["replayed"]
    parked = rows["T53.10"]["actions"][-1]
    assert parked["replayed"] and parked["before"] == parked["after"]
    assert states[10].status == (1, 0) and states[10].left == (0, 0)

    broken = Broker(CASES[9][0], calls)
    broken.issue(*address("XU"))

    def double_charge_root(_charge, delta, _cap):
        """Feed the native guard the shared root as if it received an extra charge."""
        return calls["move"](broken.charged[0], delta, broken.record.caps[0])

    broken.calls = calls | {"move": double_charge_root}
    try:
        broken.issue(*address("XM"))
    except AssertionError:
        assert broken.record.replies[0] == 4 and broken.record.group[0] == 1
    else:
        raise AssertionError("the root double-charge was not rejected")
    rows["T53.09"]["wrong_root_check"] = projected(broken.record)
    return rows, projected(states[10]), rows["T53.08"]["actions"][-1]["before"]


def selected_model(fixture, jar, work, model, parked, before_move):
    """Check exact native-reached start states for relocation and close fairness in TLC."""
    def state_formula(name, state):
        """Constrain every state field to the observed finite prefix."""
        fields = ["    /\\ " + field + " = <<" + ",".join(map(str, values)) + ">>"
                  for field, values in zip(fixture["FIELDS"], state, strict=True)]
        return f"{name} ==\n" + "\n".join(fields)

    (work / "Transfers.tla").write_text(model)
    selected = ("---- MODULE Selected ----\nEXTENDS Transfers\n"
                + state_formula("BeforeMove", before_move) + "\n"
                + state_formula("Parked", parked) + "\n"
                "ObserveMove == BeforeMove /\\ [][First(1,1)]_vars\n"
                "AllCloseFair == Parked /\\ [][Next]_vars /\\ WF_vars(CloseX) /\\ WF_vars(CloseY)\n"
                "NoYCloseFair == Parked /\\ [][Next]_vars /\\ WF_vars(CloseX)\n"
                "ReplayOnly == Parked /\\ [][Replay(2,2)]_vars /\\ WF_vars(CloseX)\n====\n")
    (work / "Selected.tla").write_text(selected)
    evidence = {}
    for spec, expected in (
        ("ObserveMove", "Invariant Safety is violated"),
        ("AllCloseFair", "No error has been found"),
        ("NoYCloseFair", "Temporal properties were violated"),
        ("ReplayOnly", "Temporal properties were violated"),
    ):
        name = f"{spec}.cfg"
        model_only = spec == "ObserveMove"
        config = (f"SPECIFICATION {spec}\nCONSTANTS RelocateSpending = {'TRUE' if model_only else 'FALSE'} "
                  "FairCloseX = TRUE\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n")
        if not model_only:
            config += "PROPERTY Settled\n"
        (work / name).write_text(config)
        run = subprocess.run(
            ["java", "-Xmx128m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
             "-seed", "5503", "-fp", "0", "-config", name, "-metadir", spec, "Selected"],
            cwd=work, capture_output=True, text=True, timeout=40, check=False,
        )
        assert expected in run.stdout and (run.returncode == 0) == (spec == "AllCloseFair"), run.stdout
        counts = re.findall(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue", run.stdout)
        assert counts
        observation = {"result": expected, "exit": run.returncode, "counts": list(map(int, counts[-1]))}
        if model_only:
            state = fixture["decode"](run.stdout.rsplit("State ", 1)[-1])
            assert motion(state) == ((0, 0), (1, 2), (1, 2)) and state[8] == (1, 0)
            observation["faulty_move"] = state
        if spec in ("NoYCloseFair", "ReplayOnly"):
            state = fixture["decode"](run.stdout.rsplit("State ", 2)[-2])
            assert "Stuttering" in run.stdout and state[5] == (1, 0)
            if spec == "ReplayOnly":
                assert state == parked
            observation["stutter_state"] = state
        evidence[spec] = observation
    return evidence, selected


def main():
    """Join the verified source model and both native guard builds with the exact controls."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "tlc"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    receipt = STUDY / "evidence.json"
    prior = json.loads(receipt.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "tlc")}
    assert all(prior["tools"][name] == value for name, value in tools.items())
    fixture = runpy.run_path(str(STUDY / "run.py"))
    price = fixture["PRICE"]
    public = key_rows()
    with TemporaryDirectory(prefix="llmlang-t53-controls-") as temporary:
        work = Path(temporary)
        try:
            with price["server"](args.server, work / "catalog") as client:
                model, exact, compiled = fixture["publish"](
                    client, price, fixture["translate"], fixture["TEMPLATE"].read_text())
        finally:
            price["shutdown_suite_daemons"]()
        assert exact == prior["production"] and model == (STUDY / "generated/Transfers.tla").read_text()
        ordinary = replay(compiled["O0"])
        assert ordinary == replay(compiled["O3"])
        rows, parked, before_move = ordinary
        assert rows.keys() == public.keys()
        tlc, selected = selected_model(fixture, args.tlc, work, model, parked, before_move)
    # Preserve the complete observations and generated model as deterministic JSON.
    print(json.dumps({
        "source_revision": PIN, "public_rows_sha256": public, "cases": rows, "tlc": tlc,
        "selected_tla": selected, "archive_receipt_sha256": digest(receipt), "tools_sha256": tools,
        "optimizations": ["O0", "O3"], "python": platform.python_version(),
        "java": subprocess.run(["java", "-version"], text=True, capture_output=True, check=True).stderr.splitlines()[0],
    }, sort_keys=True, separators=(",", ":")))


if __name__ == "__main__":
    main()
