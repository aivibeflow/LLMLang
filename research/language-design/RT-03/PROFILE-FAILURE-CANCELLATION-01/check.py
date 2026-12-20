"""Check combined failure and cancellation in the four parsed resource profiles."""

from argparse import ArgumentParser
from collections import Counter
from dataclasses import dataclass, replace
from hashlib import sha256
from itertools import permutations, product
import json
from pathlib import Path
import platform
import runpy
import subprocess
import sys
from unittest.mock import patch

BASELINE = "f25984aa44fd6294f31c4b1700fb23e963d99f24"
AREA = "research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01"
PREVIOUS = "research/language-design/RT-03/COMMON-RESOURCE-PROFILES-01/check.py"
PROFILES = ("pure", "linear_owner", "actor", "handler")
FAILURES = ("none", "before-release", "after-release")
ORDERS = tuple(permutations("abx"))


@dataclass(frozen=True)
class Case:
    """Scope an injected cleanup fault to one of two fixed requests."""

    initial: int
    jobs: tuple
    target: str
    permitted: frozenset
    failed_role: str
    fault: str

    def job(self, role):
        return self.jobs["ab".index(role)]


def applies(case, primitive, role):
    """Inject failure only when the selected request actually settles."""
    return primitive == "settle" and case.fault != "none" and role == case.failed_role


def disposition(case):
    """Use distinct settlement results for live and released ownership."""
    return "failed-live" if case.fault == "before-release" else "failed-released"


@dataclass(frozen=True)
class Observed:
    """Keep unfinished lease ownership separate from terminal delivery."""

    balance: int
    trace: tuple
    retained: frozenset
    pending: frozenset


def adapters(engine):
    """Wrap the maintained immutable and mutable routes at their effect boundary."""
    class Pure(engine["Pure"]):
        def __init__(self, case):
            super().__init__(case)
            self.pending = frozenset()

        def observation(self):
            current = super().observation()
            return Observed(current.balance, current.trace, current.retained, self.pending)

        def dispatch(self, name, args):
            role = args[0]
            if not applies(self.case, name, role):
                return super().dispatch(name, args)
            frame = self.frame
            assert role not in frame.completed
            result = disposition(self.case)
            if self.case.fault == "before-release":
                self.pending = self.pending | {role}
            self.frame = replace(frame, completed=frame.completed | {role}, trace=frame.trace + (
                ("cleanup_failure", role, self.case.fault), ("settle", role, args[1], result)))
            return engine["Settlement"](args[1], result)

    class Owner(engine["Owner"]):
        def __init__(self, case):
            super().__init__(case)
            self.pending = set()

        def observation(self):
            current = super().observation()
            return Observed(current.balance, current.trace, current.retained, frozenset(self.pending))

        def dispatch(self, name, args):
            role = args[0]
            if not applies(self.case, name, role):
                return super().dispatch(name, args)
            self.outstanding.remove(role)
            if self.case.fault == "before-release":
                self.pending.add(role)
            result = disposition(self.case)
            self.trace.extend((("cleanup_failure", role, self.case.fault), ("settle", role, args[1], result)))
            return engine["Settlement"](args[1], result)

    return Pure, Owner


def independent(case, order):
    """Compute the reference values and ordered effects from delivery positions."""
    balance = case.initial
    events, outcomes, returned, live = [], [], [], []
    cancel_position = order.index("x")
    for position, command in enumerate(order):
        if command == "x":
            accepted = cancel_position < order.index(case.target)
            events.append(("cancel", case.target, accepted))
            continue
        job = case.jobs[0 if command == "a" else 1]
        available = balance + job.delta
        if command == case.target and cancel_position < position:
            outcome = "cancelled"
        elif command not in case.permitted:
            outcome = "denied"
        elif available < 0:
            outcome = "underflow"
        else:
            outcome = "committed"
            events.append(("write", command, balance, available))
            balance = available
        if command == case.failed_role and case.fault == "before-release":
            events.append(("cleanup_failure", command, "before-release"))
            result = "failed-live"
            live.append(command)
        elif command == case.failed_role and case.fault == "after-release":
            events.append(("cleanup_failure", command, "after-release"))
            result = "failed-released"
        elif job.retain:
            returned.append(command)
            result = "returned"
        else:
            result = "released"
        events.append(("settle", command, outcome, result))
        outcomes.append((outcome, result))
    return balance, tuple(events), sorted(returned), sorted(live), outcomes


def verify_matrix(engine, program):
    """Check every profile's exact trace and progress over the frozen population."""
    Job = engine["REF"]["Job"]
    Pure, Owner = adapters(engine)
    counts, examples = Counter(), {}
    outcomes = sha256()
    enact = engine["enact"]
    with patch.dict(enact.__globals__, {"Pure": Pure, "Owner": Owner}):
        for start, grants, retirement, fault, role, target, depths in product(
                (0, 4), ("a", "b", "ab"), (False, True), FAILURES, "ab", "ab", ((0, 0), (1, 2), (2, 1))):
            case = Case(start, (Job(-3, False), Job(2, retirement)), target, frozenset(grants), role, fault)
            for order in ORDERS:
                expected = independent(case, order)
                for mode in PROFILES:
                    observed, journal, pending, settlements = enact(program, case, order, depths, mode)
                    trace = observed.trace
                    got = (observed.balance, trace, sorted(observed.retained), sorted(observed.pending),
                           [(item.outcome, item.disposition) for item in settlements])
                    scope = [start, grants, retirement, fault, role, target, depths, order, mode]
                    assert got == expected, (scope, got, expected)
                    assert pending == ([3, 2, 1, 0] if mode == "actor" else [])
                    visits = [row[1] for row in journal if row[0] == "cleanup"]
                    assert visits == [level for job in order if job != "x"
                                      for level in range(depths["ab".index(job)], -1, -1)]
                    outcomes.update(json.dumps((scope, got, pending), separators=(",", ":")).encode() + b"\n")
                    counts[mode] += 1
                    if any(outcome == "cancelled" and result.startswith("failed") for outcome, result in got[-1]):
                        counts[f"{mode}:cancelled-failed-cleanup"] += 1
                        examples.setdefault(fault, {"scope": scope, "observation": got, "queue": pending})
    return {"counts": counts, "ordered_observations_sha256": outcomes.hexdigest(), "examples": examples}


def unfinished_controls(engine, program):
    """Read actual partial state after controlled denial and exhausted cleanup."""
    Job = engine["REF"]["Job"]
    subject = Case(4, (Job(-3, False), Job(2, False)), "b", frozenset("ab"), "a", "none")
    _, Owner = adapters(engine)
    controls = {}
    for label, omitted, budget, diagnostic in (
        ("missing-handler-effect", "settle", 4, "unhandled effect: settle"),
        ("execution-budget", None, 2, "function entry budget exhausted"),
    ):
        owner, journal = Owner(subject), []

        def dispatch(name, arguments):
            if name == omitted:
                raise ValueError(f"unhandled effect: {name}")
            return owner.dispatch(name, arguments)

        try:
            engine["interpret"](program, "request", ("a", 2), dispatch, journal, budget)
        except (ValueError, AssertionError) as error:
            assert str(error) == diagnostic
        else:
            raise AssertionError("unfinished request reported success")
        assert owner.balance == 1 and owner.trace == [("write", "a", 4, 1)]
        assert owner.outstanding == {"a", "b"} and not owner.retained
        controls[label] = {"diagnostic": diagnostic, "journal": journal, "trace": owner.trace,
                           "outstanding": sorted(owner.outstanding), "balance": owner.balance}
    return controls


def main():
    """Bind the source fixture to Git and verify the expanded finite comparison."""
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    names = [f"{AREA}/{name}" for name in ("workload.py", "parser.py", "run.py")] + [PREVIOUS]
    sources = {}
    for name in names:
        exact = subprocess.check_output(["git", "-C", args.checkout, "show", f"{BASELINE}:{name}"])
        assert exact == (args.checkout / name).read_bytes()
        sources[name] = sha256(exact).hexdigest()
    sys.path.insert(0, str(args.checkout / AREA))
    engine = runpy.run_path(args.checkout / AREA / "run.py")
    program, static = engine["read"]((args.checkout / AREA / "workload.py").read_text())
    result = verify_matrix(engine, program)
    receipt = {"baseline": BASELINE, "python": platform.python_version(), "sources_sha256": sources,
               "parsed_occurrences": {"calls": len(static["calls"]), "branches": len(static["branches"])},
               "inputs": {"initial": [0, 4], "grants": ["a", "b", "ab"], "retirement": [False, True],
                          "profiles": PROFILES, "faults": FAILURES, "roles": ["a", "b"],
                          "cleanup_depths": [[0, 0], [1, 2], [2, 1]], "orders": ORDERS},
               "results": result, "unfinished": unfinished_controls(engine, program)}
    print(json.dumps(receipt, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
