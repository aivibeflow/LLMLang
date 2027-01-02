"""Replay the ten public T52 queue controls with checked native guards and TLC."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from threading import Barrier, Event

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STUDY = HERE.parent / "T52-GENERATION-QUEUE-01"
PIN = "2b26f744402f0b9c1d773636b9b8de4f3af9c517"
CASES = {
    1: ((1, 1, 1), "P Q Q+ D C P+ D C", "Reserved Reserved Published Waiting Waiting Published Taken Taken"),
    2: ((1, 0, 1), "P Q Q- R P+ C R", "Reserved Reserved Cancelled Full Published Taken Reserved"),
    3: ((0, 0, 1), "P Q Q- P- D R R+ C", "Reserved Reserved Cancelled Cancelled Empty Reserved Published Taken"),
    4: ((1, 1, 1), "P Q P+ C R P+ Q+ D C", "Reserved Reserved Published Taken Reserved Stale Published Taken Waiting"),
    5: ((1, 0, 1), "Q P P+ Q-", "Reserved Reserved Published Cancelled"),
    6: ((1, 1, 1), "R P R+ P+ D Q Q+ C D", "Reserved Reserved Published Published Taken Reserved Published Taken Taken"),
    7: ((0, 0, 1), "P Q P- R R+ Q- Q- C D", "Reserved Reserved Cancelled Reserved Published Cancelled Stale Taken Empty"),
    8: ((1, 1, 1), "P Q P+ C R P+", "Reserved Reserved Published Taken Reserved Stale"),
    9: ((1, 1, 1), "P Q Q+ C", "Reserved Reserved Published Waiting"),
    10: ((1, 1, 1), "P Q Q+", "Reserved Reserved Published"),
}
ACTORS = {"P": 1, "Q": 2, "R": 3, "C": 1, "D": 2}


def digest(path):
    """Identify the exact archival or generated file."""
    return sha256(path.read_bytes()).hexdigest()


def public_rows():
    """Bind the hand-transcribed schedules to the text of the ten exposed rows."""
    key = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = {line[2:8].decode(): sha256(line).hexdigest() for line in key.splitlines()
            if re.match(rb"^\| T52\.\d{2} \|", line)}
    assert list(rows) == [f"T52.{n:02}" for n in range(1, 11)]
    return rows


def perform(queue, action):
    """Dispatch one public action with the original generation for repeat resolutions."""
    client = action[0]
    actor = ACTORS[client]
    if client in "CD":
        return queue.action("Take", actor)
    if len(action) == 1:
        return queue.action("Reserve", actor)
    assert queue.choices[actor - 1] == (action[1] == "+")
    return queue.action("Resolve", actor, queue.tokens[actor - 1])


def validate(record, expected, edges):
    """Check successful edge membership and refusals with no physical state change."""
    kind, _, _, result, before, after = record
    assert result[0] == expected, (kind, result, expected)
    if expected in ("Reserved", "Published", "Cancelled", "Taken"):
        assert (before, kind, after) in edges
    else:
        assert before == after


def selected_race(factory, guards, edges):
    """Start two real consumer threads and force each winning order in its own run."""
    histories = {}
    for winner in ("C", "D"):
        choices, prefix, expected = CASES[5]
        queue = factory(choices, guards)
        for action, status in zip(prefix.split(), expected.split(), strict=True):
            validate(perform(queue, action), status, edges)
        start, won = Barrier(2), Event()

        def take(client):
            """Coordinate simultaneous starts and keep the two result orders reproducible."""
            start.wait(timeout=4)
            if client != winner:
                assert won.wait(timeout=4)
            outcome = perform(queue, client)
            if client == winner:
                won.set()
            return outcome

        with ThreadPoolExecutor(max_workers=2) as pool:
            first, second = pool.map(take, (winner, "D" if winner == "C" else "C"), timeout=10)
        validate(first, "Taken", edges)
        validate(second, "Empty", edges)
        assert first[3] == ("Taken", 1) and first[5] == second[4]
        assert queue.log == [(ACTORS[winner], 1)]
        histories[winner] = [first, second]
    return histories


def trace_controls(fixture, guards):
    """Check exact prefixes and separate the two concrete controls from the references."""
    factory, edges = fixture["PhysicalQueue"], fixture["reference"]()[1]
    cases, queues = {}, {}
    for row, (choices, prefix, statuses) in CASES.items():
        queue = factory(choices, guards)
        queues[row] = queue
        observed = []
        for action, expected in zip(prefix.split(), statuses.split(), strict=True):
            record = perform(queue, action)
            validate(record, expected, edges)
            observed.append(record)
        cases[f"T52.{row:02}"] = {"actions": observed, "log": queue.log}
    assert queues[1].log == [(2, 1), (1, 2)]
    assert queues[2].tokens[2] == 2 and queues[2].slots[0] == (3, 2, 1)
    assert cases["T52.02"]["actions"][3][5][2] == 2
    assert queues[3].log == [(1, 3)] and queues[3].tokens[2] == 2
    assert queues[4].log == [(1, 1), (2, 2)] and queues[4].slots[0] == (3, 2, 1)
    cases["T52.05"]["ordered_races"] = selected_race(factory, guards, edges)
    assert queues[6].log == [(2, 3), (1, 1), (2, 2)] and queues[6].tokens == [1, 2, 0]
    assert queues[7].log == [(1, 3)] and queues[7].head == queues[7].next == 3

    mutant = factory(CASES[8][0], guards)
    for action in CASES[8][1].split()[:-1]:
        perform(mutant, action)

    def slot_only(_owner, _generation, state, _producer, _token):
        """Seed the host replacing a native token check with physical-slot readiness."""
        return state == 1

    mutant.guards = mutant.guards | {"token": slot_only}
    changed = perform(mutant, "P+")
    assert changed[3] == ("Published", 0) and changed[4][3][0] == (3, 2, 1)
    assert changed[5][3][0] == (3, 2, 2) and (changed[4], changed[0], changed[5]) not in edges
    cases["T52.08"]["slot_only_host"] = changed

    wrong_projection = [slot for slot in queues[9].slots if slot[2] == 2]
    assert wrong_projection == [(2, 1, 2)]
    assert queues[9].slots[0] == (1, 0, 1) and not queues[9].log
    cases["T52.09"]["omits_unresolved"] = {"projected_head": wrong_projection[0],
                                            "projected_take": ["Taken", 2], "legal_at_concrete_prefix": False}

    parked = queues[10]
    full, waiting = perform(parked, "R"), perform(parked, "C")
    validate(full, "Full", edges)
    validate(waiting, "Waiting", edges)
    cases["T52.10"]["blocked_actions"] = [full, waiting]
    return cases, parked.snapshot()


def selected_fairness(fixture, jar, work, model, parked):
    """Check the exact reached head-blocked state with only P resolution fairness removed."""
    (work / "Queue.tla").write_text(model)
    shutil.copyfile(HERE / "Parked.tla", work / "Parked.tla")
    evidence = {}
    for spec in ("ParkedFullFair", "ParkedWithoutPResolve"):
        config = work / f"{spec}.cfg"
        config.write_text(f"SPECIFICATION {spec}\nCONSTANTS SlotOnly = FALSE FairResolution = TRUE\n"
                          "INVARIANT Safety\nCHECK_DEADLOCK FALSE\nPROPERTY Drain\n")
        command = ["java", "-Xmx128m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
                   "-workers", "1", "-seed", "5503", "-fp", "0", "-config", config.name,
                   "-metadir", spec, "Parked"]
        run = subprocess.run(command, cwd=work, capture_output=True, text=True, timeout=40, check=False)
        counts = re.findall(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue", run.stdout)
        assert counts, run.stdout
        full = spec == "ParkedFullFair"
        outcome = "No error has been found" if full else "Temporal properties were violated"
        assert outcome in run.stdout and (run.returncode == 0) == full, run.stdout
        evidence[spec] = {"outcome": outcome, "exit": run.returncode, "counts": list(map(int, counts[-1]))}
        if not full:
            assert "Stuttering" in run.stdout
            last = re.split(r"State \d+:", run.stdout)[-2]
            assert fixture["decode_state"](last) == parked
            evidence[spec]["stutter_state"] = parked
    return evidence


def main():
    """Bind both native builds and the exact parked-state model to archived evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "tlc"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    prior_path = STUDY / "evidence.json"
    prior = json.loads(prior_path.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "tlc")}
    assert all(prior["tools"][name] == value for name, value in tools.items())
    fixture = runpy.run_path(str(STUDY / "run.py"))
    support = fixture["PRICE"]
    rows = public_rows()
    with TemporaryDirectory(prefix="llmlang-t52-controls-") as temporary:
        work = Path(temporary)
        try:
            with support["server"](args.server, work / "catalog") as client:
                model, binding, compiled = fixture["publish"](client)
        finally:
            support["shutdown_suite_daemons"]()
        assert binding == prior["bindings"] and model == (STUDY / "generated/Queue.tla").read_text()
        ordinary, parked = trace_controls(fixture, compiled[False])
        optimized, again = trace_controls(fixture, compiled[True])
        assert ordinary == optimized and parked == again and ordinary.keys() == rows.keys()
        ordinary["T52.10"]["tlc"] = selected_fairness(fixture, args.tlc, work, model, parked)
    print(json.dumps({
        "source_revision": PIN, "public_rows_sha256": rows,
        "scope": "public development rows using the exact native guards at O0 and O3",
        "original_receipt_sha256": digest(prior_path), "source_model_sha256": prior["model_sha256"],
        "parked_model_sha256": digest(HERE / "Parked.tla"), "tools_sha256": tools,
        "python": platform.python_version(), "java": subprocess.run(
            ["java", "-version"], text=True, capture_output=True, check=True).stderr.splitlines()[0],
        "optimizations_agree": True, "cases": ordinary,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
