"""Replay the public T55 split scheduler controls against both native guard builds."""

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
import sys
from tempfile import TemporaryDirectory
from threading import Barrier, Event

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STUDY = HERE.parent / "T55-SCHEDULER-REFINEMENT-01"
PIN = "0b313f36e1f24163de02709f3fc0e3b15eef7b62"
sys.path.insert(0, str(STUDY))
from model import Job, enumerate_abstract
from native import Executor

# Each step begins with a task, then an action, then any required worker or epoch.
ROUND1 = "AcU ArU1 AmU1 Aw1"
ROUND2 = "AcV ArV2 AmV2 Aw2"
CASES = {
    1: ("AcU ArU1 Aw1 Aw1 Ap AmU1", "Claimed Disposed Latched NoChange Pending Disposed"),
    2: (ROUND1 + " AcU ArU2 AmU1 Aw1 AmU2",
        "Claimed Disposed Disposed Resumed Claimed Disposed NoChange NoChange Disposed"),
    3: ("Aw1 AcU ArU1 Aw2 AmU1 Aw1 Aw1", "NoChange Claimed Disposed NoChange Disposed Resumed NoChange"),
    4: ("AcU ArU1 Ax Aw1 Ap AmU1 Aw1 Af Ap As Ap",
        "Claimed Disposed Accepted Latched Pending Disposed NoChange Finished Pending Published Cancelled"),
    5: (ROUND1 + " " + ROUND2 + " AcU AtU3 Ax Af Ax As Ap",
        "Claimed Disposed Disposed Resumed Claimed Disposed Disposed Resumed "
        "Claimed Disposed NoChange Finished NoChange Published Completed"),
    6: (ROUND1 + " " + ROUND2 + " AcU Ax AtU3 Af As AtU3 Ap",
        "Claimed Disposed Disposed Resumed Claimed Disposed Disposed Resumed "
        "Claimed Accepted Disposed Finished Published NoChange Cancelled"),
    7: ("AcU BcV Ax Bx BcU", "Claimed Claimed Accepted Accepted NoChange"),
    8: ("AcU ArU1 Aw1 AmU1", "Claimed Disposed Latched Disposed"),
    9: ("Ax Ap Af Ap As Ap", "Accepted Pending Finished Pending Published Cancelled"),
    10: ("Bx Bf Bs", "Accepted Finished Published"),
}
ACTIONS = {"c": "claim", "r": "register", "m": "commit", "t": "return",
           "w": "wake", "x": "cancel", "f": "finish", "s": "publish", "p": "poll"}


def digest(path):
    """Identify exact artifact and tool bytes."""
    return sha256(path.read_bytes()).hexdigest()


def key_rows():
    """Identify all ten exact rows in the pinned public key."""
    data = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = {row[2:8].decode(): sha256(row).hexdigest() for row in data.splitlines()
            if re.match(rb"^\| T55\.\d{2} \|", row)}
    assert list(rows) == [f"T55.{n:02}" for n in range(1, 11)]
    return rows


def perform(host, step):
    """Dispatch the named task, worker, and epoch without interpreting stale rights anew."""
    name = ACTIONS[step[1]]
    task = "AB".index(step[0]) + 1
    worker = "UV".index(step[2]) + 1 if len(step) > 2 and step[2] in "UV" else 0
    epoch = int(step[-1]) if step[-1].isdigit() else 0
    return host.atomic(name, task, worker, epoch)


def validate(observation, expected, allowed):
    """Compare each native transition to the independent abstract graph."""
    assert observation["result"] == expected, (expected, observation)
    before, after = observation["before"], observation["after"]
    if expected in ("NoChange", "Pending", "Completed", "Cancelled"):
        assert before == after
    else:
        assert (before, after) in allowed
    assert observation["ready"] == [index for index, task in enumerate(after, 1) if task.phase == 0]


def directed(host, row, allowed):
    """Replay all exact public actions for one native host instance."""
    steps, expected = CASES[row]
    observations = []
    for step, result in zip(steps.split(), expected.split(), strict=True):
        seen = perform(host, step)
        validate(seen, result, allowed)
        observations.append(seen)
    return observations


def claim_races(guards, allowed):
    """Exercise both controlled overlapping claim attempts for epoch 2."""
    histories = {}
    for first in ("U", "V"):
        host = Executor(guards)
        directed(host, 1, allowed)
        barrier, won = Barrier(2), Event()

        def claim(worker):
            """Start both workers but select the first completion order explicitly."""
            barrier.wait(timeout=4)
            if worker != first:
                assert won.wait(timeout=4)
            result = perform(host, "Ac" + worker)
            if worker == first:
                won.set()
            return result

        second = "V" if first == "U" else "U"
        with ThreadPoolExecutor(max_workers=2) as pool:
            won_step, refused = pool.map(claim, (first, second), timeout=10)
        validate(won_step, "Claimed", allowed)
        validate(refused, "NoChange", allowed)
        assert won_step["after"] == refused["before"] and refused["after"][0].epoch == 2
        histories[first] = [won_step, refused]
    return histories


class DropsSignal(Executor):
    """Seed the named host control that forgets a latched signal at commit."""

    def disposition(self, job, name):
        """Use the normal disposition after deleting a matching commit's pending bit."""
        if name == "commit":
            job = job._replace(pending=0)
        return super().disposition(job, name)


def cases(guards, allowed):
    """Check reference rows, the host fault and two explicit abstraction counterexamples."""
    evidence, hosts = {}, {}
    for row in CASES:
        host = Executor(guards)
        hosts[row] = host
        evidence[f"T55.{row:02}"] = {"steps": directed(host, row, allowed)}
    evidence["T55.01"]["races"] = claim_races(guards, allowed)
    steps = evidence["T55.01"]["steps"]
    holding = steps[4]["after"][0]
    assert holding.worker == 1 and holding.pending == 1 and holding.wakes == 1
    assert steps[5]["ready"] == [1, 2] and steps[5]["after"][0].worker == 0
    assert hosts[2].jobs[0].phase == 3 and hosts[2].jobs[0].registered == 2
    assert hosts[3].jobs[0].wakes == 1 and hosts[3].jobs[0].phase == 0
    steps = evidence["T55.04"]["steps"]
    assert steps[2]["after"][0].worker == 1 and steps[5]["after"][0] == Job(phase=4, epoch=1, cancel=1, decision=2, wakes=1)
    assert hosts[5].jobs[0].phase == 6 and hosts[5].jobs[0].decision == 1
    assert hosts[6].jobs[0].phase == 6 and hosts[6].jobs[0].decision == 2
    assert hosts[6].jobs[0].worker == 0 and 1 not in hosts[6].ready

    held = tuple(hosts[7].jobs)
    assert not hosts[7].ready and [job.worker for job in held] == [1, 2]
    extra_right = [2, 1, held[1].epoch + 1]
    authorized = [[task, job.worker, job.epoch] for task, job in enumerate(held, 1)]
    claims = authorized + [extra_right]
    assert sum(worker == 1 for _, worker, _ in claims) == 2 and sum(task == 2 for task, _, _ in claims) == 2
    evidence["T55.07"]["hypothetical_extra_grant"] = {"original_rights": authorized, "extra": extra_right,
                                                        "satisfies_worker_and_task_uniqueness": False}
    wrong = DropsSignal(guards)
    for step in CASES[8][0].split():
        faulty_commit = perform(wrong, step)
    assert hosts[8].jobs[0].phase == 0 and faulty_commit["after"][0].phase == 3
    assert (faulty_commit["before"], faulty_commit["after"]) not in allowed
    evidence["T55.08"]["lost_signal_host"] = faulty_commit
    first_poll = evidence["T55.09"]["steps"][1]
    assert first_poll["before"][0].decision == 2 and first_poll["before"][0].phase == 4
    assert first_poll["result"] == "Pending"
    evidence["T55.09"]["premature_projection"] = {"actual": first_poll["result"], "proposed": "Cancelled"}
    parked = tuple(hosts[10].jobs)
    assert hosts[10].ready == {1} and parked == (Job(), Job(phase=6, cancel=1, decision=2, cleaned=1))
    return evidence, parked


def liveness(fixture, jar, work, source, parked):
    """Check the native-reached parked point with only A claim fairness removed."""
    (work / "Concrete.tla").write_text(source)
    shutil.copyfile(STUDY / "generated/Abstract.tla", work / "Abstract.tla")
    shutil.copyfile(HERE / "Selected.tla", work / "Selected.tla")
    results = {}
    for spec in ("SelectedFullFair", "SelectedWithoutAClaim", "SelectedStutter"):
        config = work / f"{spec}.cfg"
        config.write_text(f"SPECIFICATION {spec}\nCONSTANTS LostWake = FALSE DoubleClaim = FALSE "
                          "EarlyPublish = FALSE FairDispatch = TRUE\n"
                          "INVARIANT Safety\nPROPERTY Settled\nCHECK_DEADLOCK FALSE\n")
        run = subprocess.run(
            ["java", "-Xmx128m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
             "-seed", "5503", "-fp", "0", "-config", config.name, "-metadir", spec, "Selected"],
            cwd=work, capture_output=True, text=True, timeout=60, check=False,
        )
        full = spec == "SelectedFullFair"
        outcome = "No error has been found" if full else "Temporal properties were violated"
        assert outcome in run.stdout and (run.returncode == 0) == full, run.stdout
        counts = re.findall(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue", run.stdout)
        assert counts
        result = {"outcome": outcome, "exit": run.returncode, "counts": list(map(int, counts[-1]))}
        if not full:
            assert "Stuttering" in run.stdout
            state = fixture["decode"](run.stdout.rsplit("State ", 2)[-2])
            assert state[0].phase == 0 and state[1] == parked[1]
            if spec == "SelectedStutter":
                assert state == parked
            result["stutter_state"] = state
        results[spec] = result
    return results


def main():
    """Bind exact rebuilt guard identities to the public schedules and finite control model."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "tlc"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    archive = STUDY / "evidence.json"
    previous = json.loads(archive.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "tlc")}
    assert all(previous["tools"][name] == value for name, value in tools.items())
    fixture = runpy.run_path(str(STUDY / "run.py"))
    price = fixture["PRICE"]
    public = key_rows()
    _, edges = enumerate_abstract()
    with TemporaryDirectory(prefix="llmlang-t55-controls-") as temporary:
        work = Path(temporary)
        try:
            with price["server"](args.server, work / "catalog") as client:
                source, binding, native = fixture["publish"](
                    client, price, fixture["SUPPORT"]["translate"], fixture["TEMPLATE"].read_text())
        finally:
            price["shutdown_suite_daemons"]()
        assert binding == previous["bindings"] and source == (STUDY / "generated/Concrete.tla").read_text()
        evidence, parked = cases(native["O0"], edges)
        assert (evidence, parked) == cases(native["O3"], edges)
        assert evidence.keys() == public.keys()
        evidence["T55.10"]["tlc"] = liveness(fixture, args.tlc, work, source, parked)
    print(json.dumps({
        "source_revision": PIN, "public_rows_sha256": public, "cases": evidence,
        "archive_receipt_sha256": digest(archive), "selected_model_sha256": digest(HERE / "Selected.tla"),
        "optimizations": ["O0", "O3"], "tools_sha256": tools, "python": platform.python_version(),
        "java": subprocess.run(["java", "-version"], text=True, capture_output=True, check=True).stderr.splitlines()[0],
    }, sort_keys=True, separators=(",", ":")))


if __name__ == "__main__":
    main()
