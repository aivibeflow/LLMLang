"""Exercise compiled quota guards and materialized counters through actual host races."""

from concurrent.futures import ThreadPoolExecutor
import ctypes as c
from itertools import product
from threading import Barrier, Event, Lock

from model import State, apply, patch, projected, SAMPLE

SPECS = {
    "move": ("(charge: I64, amount: I64, cap: I64) -> I64",
             "0 <= charge <= 5 and 0 <= amount <= 3 and 1 <= cap <= 5",
             ("(charge + amount <= cap) or result == 0", "(charge + amount > cap) or result == 1"),
             "{ if charge + amount <= cap { return 1; } return 0; }"),
    "use": ("(amount: I64, rest: I64) -> I64", "1 <= amount <= 3 and 0 <= rest <= 3",
            ("(amount <= rest) or result == 0", "(amount > rest) or result == 1"),
            "{ if amount <= rest { return 1; } return 0; }"),
    "prior": ("(saved: I64, closed: I64) -> I64", "0 <= saved <= 6 and 0 <= closed <= 2",
              ("saved == 0 or result == saved", "saved > 0 or closed == 0 or result == 1",
               "saved > 0 or closed > 0 or result == 0"),
              "{ if saved > 0 { return saved; } if closed > 0 { return 1; } return 0; }"),
    "delta": ("(operation: I64, node: I64, rest: I64) -> I64",
              "1 <= operation <= 3 and 0 <= node <= 2 and 0 <= rest <= 3",
              ("operation != 1 or node != 2 or result == rest",
               "operation != 1 or node != 1 or result == 0 - rest",
               "operation != 3 or node == 2 or result == 0 - rest",
               "(operation == 1 and node > 0) or (operation == 3 and node < 2) or result == 0"),
              "{ if operation == 1 { if node == 2 { return rest; } if node == 1 { return 0 - rest; } } "
              "if operation == 3 { if node < 2 { return 0 - rest; } } return 0; }"),
}


def publish(client, price, translate, template):
    """Bind each native operation to its verified exact typed contract and publish scalar guards."""
    modes = {"O0": {}, "O3": {}}
    bindings, declarations = {}, []
    for name, (signature, requires, ensures, body) in SPECS.items():
        package = "t53_" + name
        workspace = client.call("create_package", {"name": package, "language_version": price["VERSION"]})
        staged = price["change"](client, workspace, name, [price["edition"]("1"), *price["declaration"](
            package, name, signature, body, requires, ensures)])
        checked = client.call("verify_workspace", price["scope"](staged))["report"]["report"]
        assert checked["status"] == "VERIFIED"
        ir, = [entry for contracts in checked["contract_ir"].values() for entry in contracts.values()]
        bindings[name] = {"identities": staged["identities"], "status": checked["status"], "contract_ir": ir}
        if name in ("move", "use"):
            guards = [(row["args"], i) for row in ir["ensures"] if row["op"] == "or"
                      for i, member in enumerate(row["args"]) if member["op"] == "==" and
                      any(value.get("name") == "result" for value in member["args"]) and
                      any(value.get("value") in ("0", 0) for value in member["args"])]
            (clauses, result), = guards
            parameters = ", ".join(field["name"] for field in ir["parameters"])
            declarations.append(f"{name.title()}Guard({parameters}) == "
                                + r" \/ ".join(translate(clause) for i, clause in enumerate(clauses) if i != result))
        published = client.call("commit_workspace", price["scope"](staged))
        for label in modes:
            compiled = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                     "artifact_kind": "c_shared", "optimize": label == "O3"})
            call = getattr(c.CDLL(compiled["artifact"]), f"llmlang_c_{package}_{name}")
            call.restype = c.c_int64
            call.argtypes = [c.c_int64] * len(ir["parameters"])
            modes[label][name] = call
    return template.replace("@GENERATED_GUARDS@", "\n".join(declarations)), bindings, modes


class Broker:
    """Maintain atomically visible counters and immutable replies through compiled decision rules."""

    def __init__(self, initial, calls):
        self.record = initial
        self.calls = calls
        self.lock = Lock()
        data = projected(initial)
        self.charged = list(data[6])
        self.spent = list(data[7])

    def issue(self, job, command):
        """Apply one guarded operation and validate reply, replay and every per-node observation."""
        with self.lock:
            before = self.record
            index = 3 * job + command
            saved = before.replies[index]
            result = self.calls["prior"](saved, before.status[job])
            original = before.group[job]
            destination = 3 - original
            remaining = before.left[job]
            candidate = before
            if not result:
                if command == 0:
                    if self.calls["move"](self.charged[destination], remaining, before.caps[destination]):
                        result = 3
                        candidate = before._replace(group=patch(before.group, job, destination))
                    else:
                        result = 4
                elif command == 1:
                    amount = before.use_amount[job]
                    if self.calls["use"](amount, remaining):
                        result = 5
                        self.spent[original - 1] += amount
                        candidate = before._replace(left=patch(before.left, job, remaining - amount),
                                                    events=tuple(sorted((*before.events, (job, original, amount)))))
                    else:
                        result = 2
                else:
                    result = 6
                    candidate = before._replace(status=patch(before.status, job, before.outcome[job]),
                                                left=patch(before.left, job, 0))
                if result in (3, 5, 6):
                    for role, node in enumerate((0, original, destination)):
                        self.charged[node] += self.calls["delta"](command + 1, role, remaining)
            if not saved:
                self.record = candidate._replace(replies=patch(before.replies, index, result))
            expected, reply, replay = apply(before, job, command)
            view = projected(expected)
            assert self.record == expected and result == reply
            assert tuple(self.charged) == view[6] and tuple(self.spent) == view[7]
            return {"job": job, "command": command, "reply": result, "replayed": replay,
                    "before": projected(before), "after": view}


def native_histories(calls):
    """Check scalar domains, both competing capacity orders and a close racing a move."""
    combinations = {}
    move = list(product(range(6), range(4), range(1, 6)))
    use = list(product(range(1, 4), range(4)))
    prior = list(product(range(7), range(3)))
    delta = list(product(range(1, 4), range(3), range(4)))
    for a, b, cap in move:
        assert calls["move"](a, b, cap) == int(a + b <= cap)
    for amount, rest in use:
        assert calls["use"](amount, rest) == int(amount <= rest)
    for saved, closed in prior:
        assert calls["prior"](saved, closed) == (saved if saved else int(closed > 0))
    for operation, node, rest in delta:
        expected = rest if operation == 1 and node == 2 else -rest if (
            operation == 1 and node == 1 or operation == 3 and node < 2) else 0
        assert calls["delta"](operation, node, rest) == expected
    combinations.update(move=len(move), use=len(use), prior=len(prior), delta=len(delta))

    def race(broker, orders, first):
        """Start both actual callers before imposing one controlled arrival order."""
        barrier, committed = Barrier(2), Event()

        def thread(order):
            """Complete one atomic operation with the scheduled initial arrival."""
            barrier.wait(timeout=3)
            if order != first:
                assert committed.wait(timeout=3)
            result = broker.issue(*order)
            if order == first:
                committed.set()
            return result

        with ThreadPoolExecutor(max_workers=2) as pool:
            records = list(pool.map(thread, orders, timeout=8))
        first_record, second_record = sorted(records, key=lambda row: (row["job"], row["command"]) != first)
        assert first_record["after"] == second_record["before"]
        return [first_record, second_record]

    capacity = State((4, 3, 2), (1, 1), (1, 2), (1, 1), (2, 1))
    series = {}
    for first in ((0, 0), (1, 0)):
        broker = Broker(capacity, calls)
        records = race(broker, ((0, 0), (1, 0)), first)
        assert [observation["reply"] for observation in records] == [3, 4]
        assert all(record["after"][6][0] == 3 for record in records)
        series[f"capacity_{first[0]}"] = records + [broker.issue(1 - first[0], 0)]
    for first in ((0, 0), (0, 2)):
        broker = Broker(SAMPLE, calls)
        used = broker.issue(0, 1)
        observed = race(broker, ((0, 0), (0, 2)), first)
        assert [row["reply"] for row in observed] == ([3, 6] if first[1] == 0 else [6, 1])
        replay = broker.issue(0, 1)
        assert all(row["after"][7] == (2, 0) for row in (used, *observed, replay))
        assert replay["reply"] == 5 and replay["replayed"]
        series[f"close_or_move_{first[1]}"] = [used, *observed, replay]
    return {"complete_domains": combinations, "histories": series}
