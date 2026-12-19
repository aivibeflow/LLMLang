"""Compare four finite execution policies over one parsed, typed resource program."""

from collections import Counter, deque
from dataclasses import dataclass, replace
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy

from parser import PRIMITIVES, interpret, read

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "COMMON-RESOURCE-PROFILES-01/check.py"
REF = runpy.run_path(str(PREVIOUS))
PROFILES = ("pure", "linear_owner", "actor", "handler")


@dataclass(frozen=True)
class Frame:
    """Immutable state and ordered effect descriptions."""

    balance: int
    completed: frozenset = frozenset()
    cancelled: frozenset = frozenset()
    retained: frozenset = frozenset()
    trace: tuple = ()


@dataclass(frozen=True)
class Settlement:
    """Return the outcome with the exact lease disposition consumed by the caller."""

    outcome: str
    disposition: str


class Pure:
    """Thread an immutable frame and collect effect descriptions."""

    def __init__(self, case):
        self.case = case
        self.frame = Frame(case.initial)

    def dispatch(self, name, args):
        role, *extra = args
        frame = self.frame
        if name == "request_cancel":
            accepted = role not in frame.completed
            self.frame = replace(frame, cancelled=frame.cancelled | ({role} if accepted else set()),
                                 trace=frame.trace + (("cancel", role, accepted),))
            return accepted
        if name == "is_cancelled":
            return role in frame.cancelled
        if name == "has_grant":
            return role in self.case.permitted
        if name == "can_update":
            return frame.balance + self.case.job(role).delta >= 0
        if name == "update":
            following = frame.balance + self.case.job(role).delta
            self.frame = replace(frame, balance=following, trace=frame.trace + (("write", role, frame.balance, following),))
            return "committed"
        assert name == "settle" and role not in frame.completed, name
        outcome, = extra
        keep = self.case.job(role).retain
        disposition = "returned" if keep else "released"
        self.frame = replace(frame, completed=frame.completed | {role}, retained=frame.retained | ({role} if keep else set()),
                             trace=frame.trace + (("settle", role, outcome, disposition),))
        return Settlement(outcome, disposition)

    def observation(self):
        frame = self.frame
        assert frame.completed == set("ab")
        return REF["Result"](frame.balance, frame.trace, frame.retained)


class Owner:
    """Maintain mutable state with one owner for both sequential and actor runs."""

    def __init__(self, case):
        self.case = case
        self.balance = case.initial
        self.outstanding = set("ab")
        self.cancelled = set()
        self.retained = set()
        self.trace = []

    def dispatch(self, name, args):
        role = args[0]
        if name == "request_cancel":
            accepted = role in self.outstanding
            if accepted:
                self.cancelled.add(role)
            self.trace.append(("cancel", role, accepted))
            return accepted
        if name == "is_cancelled":
            return role in self.cancelled
        if name == "has_grant":
            return role in self.case.permitted
        job = self.case.job(role)
        if name == "can_update":
            return self.balance >= -job.delta
        if name == "update":
            before = self.balance
            self.balance += job.delta
            self.trace.append(("write", role, before, self.balance))
            return "committed"
        assert name == "settle", name
        self.outstanding.remove(role)
        if job.retain:
            self.retained.add(role)
        result = Settlement(args[1], "returned" if job.retain else "released")
        self.trace.append(("settle", role, result.outcome, result.disposition))
        return result

    def observation(self):
        assert not self.outstanding
        return REF["Result"](self.balance, tuple(self.trace), frozenset(self.retained))


def enact(program, case, order, hops, policy, omitted=None):
    """Interpret the parsed program with policy-specific dispatch and delivery."""
    owner = Pure(case) if policy == "pure" else Owner(case)
    clauses = set(PRIMITIVES) - {omitted}
    journal, at_delivery, settlements = [], [], []
    remaining = deque(order)

    def apply(name, args):
        if policy == "handler" and name not in clauses:
            raise ValueError(f"unhandled effect: {name}")
        value = owner.dispatch(name, args)
        kind = PRIMITIVES[name].result
        if kind == "Outcome":
            assert type(value) is str and value == "committed"
        elif kind == "Settlement":
            assert isinstance(value, Settlement)
        else:
            assert type(value) is bool
        return value

    if policy == "actor":
        def next_message():
            for count in range(len(remaining), 0, -1):
                assert len(remaining) == count
                at_delivery.append(count)
                yield remaining.popleft()
            at_delivery.append(len(remaining))

        delivery = next_message()
    else:
        delivery = iter(order)

    for command in delivery:
        if command == "x":
            interpret(program, "cancel", (case.target,), apply, journal, budget=1)
        else:
            entry = command, hops["ab".index(command)]
            settlements.append(interpret(program, "request", entry, apply, journal, budget=4))
    return owner.observation(), journal, at_delivery, settlements


def reference_control(case, order, observed, journal, branches, depths, settlements):
    """Check exact branches and return values against an independent trace checker."""
    REF["check_trace"](case, order, observed)
    expected_outcomes = [row[2] for row in observed.trace if row[0] == "settle"]
    actual = [value.outcome for value in settlements]
    assert actual == expected_outcomes
    assert [value.disposition for value in settlements] == [row[3] for row in observed.trace if row[0] == "settle"]
    locations = {entry["guard"]: location for location, entry in branches.items()}
    expected = []
    recursions = []
    for role, outcome in zip((x for x in order if x != "x"), expected_outcomes, strict=True):
        for guard, matching in (("is_cancelled(job)", "cancelled"), ("not has_grant(job)", "denied"),
                                ("not can_update(job)", "underflow")):
            expected.append(("branch", locations[guard], outcome == matching))
            if outcome == matching:
                break
        depth = depths["ab".index(role)]
        expected.extend(("branch", locations["hops == 0"], n == 0) for n in range(depth, -1, -1))
        recursions.extend(range(depth, -1, -1))
    assert [row for row in journal if row[0] == "branch"] == expected
    assert [row[1] for row in journal if row[0] == "cleanup"] == recursions


def digest(value):
    """Hash one deterministic JSON observation."""
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def main():
    """Check all observed paths and retain the exact finite corpus and negative controls."""
    source = (HERE / "workload.py").read_text()
    program, static = read(source)
    options = [REF["Job"](*entry) for entry in product((-2, 2), (False, True))]
    coverage = {name: Counter() for name in PROFILES}
    records = []
    for balance, first, second, target, grants, depths in product(
            (0, 2), options, options, "ab", ("", "a", "b", "ab"), ((0, 0), (1, 2), (2, 1))):
        case = REF["Input"](balance, (first, second), target, frozenset(grants))
        traces = []
        for order in REF["ORDERS"]:
            expected = REF["describe_pure"](case, order)
            observations = set()
            for policy in PROFILES:
                observed, journal, pending, settlements = enact(program, case, order, depths, policy)
                assert observed == expected, (policy, observed, expected)
                assert pending == ([3, 2, 1, 0] if policy == "actor" else [])
                reference_control(case, order, observed, journal, static["branches"], depths, settlements)
                for kind, *data in journal:
                    if kind in ("call", "branch"):
                        coverage[policy][f"{kind}:{data[0]}:{data[1]}"] += 1
                observations.add(digest([REF["encode_result"](observed), journal]))
            actual, = observations
            traces.append(actual)
        records.append({"balance": balance, "jobs": [[job.delta, job.retain] for job in (first, second)],
                        "target": target, "grants": grants, "depths": depths, "ordered_trace_digests": traces})

    expected_branches = {f"branch:{site}:{flag}" for site in static["branches"] for flag in (True, False)}
    expected_calls = {f"call:{site}:{meta['callee']}" for site, meta in static["calls"].items()}
    assert all(set(seen) == expected_branches | expected_calls for seen in coverage.values())
    test = REF["Input"](2, (options[2], options[3]), "b", frozenset("ab"))
    controls = {}
    for name, action in (
        ("wrong_role_type", lambda: read(source.replace("update(job)", "update(hops)"))),
        ("nondecreasing_cleanup", lambda: read(source.replace("hops - 1", "hops"))),
        ("missing_settlement_handler", lambda: enact(program, test, ("a", "x", "b"), (0, 0), "handler", "settle")),
        ("out_of_bound_cleanup", lambda: enact(program, test, ("a", "x", "b"), (3, 0), "linear_owner")),
    ):
        try:
            action()
        except (AssertionError, ValueError) as error:
            controls[name] = type(error).__name__
        else:
            raise AssertionError(f"Unrefused control: {name}")
    print(json.dumps({"python": platform.python_version(), "input_cases": len(records),
        "ordered_observations": len(records) * len(REF["ORDERS"]) * len(PROFILES), "orders": REF["ORDERS"],
        "source_sha256": {str(path.relative_to(HERE.parents[3])): sha256(path.read_bytes()).hexdigest() for path in (
            Path(__file__), HERE / "parser.py", HERE / "workload.py", PREVIOUS,
        )},
        "static": static, "coverage": coverage, "controls": controls, "records": records,
    }, separators=(",", ":")))


if __name__ == "__main__":
    main()
