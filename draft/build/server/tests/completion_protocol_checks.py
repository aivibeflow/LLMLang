"""Independent safety checks on the finite projection reported by the server.

These obligations cover all steps of the reported relation. They do not
axiomatize Rust, mutex synchronization, OS dispatch or scheduling progress.
"""

from copy import deepcopy
from hashlib import sha256
import json

import z3


def digest(data):
    return sha256(json.dumps(data, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()


def obligations(machine):
    s, t, peer = z3.Ints("slot successor peer")
    taken = z3.Bool("taken")
    valid = lambda v: z3.And(v >= 0, v <= 15)
    terminal = lambda v: z3.Or(*[v == x for x in machine["terminal"]])
    action = z3.String("action")
    edge = z3.Or(*[z3.And(s == x, t == y, action == label)
                   for x, label, y in machine["slot_edges"]])
    # Each phase has one cleanup obligation. Value and cancellation use
    # distinct tracks throughout teardown, storage and terminal publication.
    actions = ["drop_frame", "clear_locals", "leave_task", "drop_context", "store_result", "publish"]
    allowed = z3.Or(z3.And(s == 0, action == "request", t == 1),
                    z3.And(z3.Or(s == 0, s == 1), action == "return", t == 2),
                    z3.And(s == 1, action == "cancel", t == 3),
                    *[z3.And(s / 2 == i, action == label, t == s + 2)
                      for i, label in enumerate(actions, 1)])
    take = z3.Or(*[z3.And(s == a, peer == b, taken == used)
                   for (a, b), used in machine["pair_take_from"]])
    pair = z3.And(terminal(s), terminal(peer))
    invariant = z3.And(valid(s), valid(peer), z3.Implies(taken, pair))
    # Either slot may step. The guard is symmetric, so use s for the
    # selected slot. A pair transfer leaves both terminal views intact.
    result = {
        "initial": z3.Not(z3.substitute(invariant, (s, z3.IntVal(0)), (peer, z3.IntVal(0)),
                                       (taken, z3.BoolVal(False)))),
        "slot_relation": edge != allowed,
        "terminal_after_storage": z3.And(valid(s), terminal(s) != (s >= 14)),
        "terminal_sticky": z3.And(edge, terminal(s)),
        "outcome_preserved": z3.And(edge, s >= 2, t % 2 != s % 2),
        "slot_step": z3.And(invariant, edge, z3.Not(z3.substitute(invariant, (s, t)))),
        "pair_transfer": take != z3.And(pair, z3.Not(taken)),
        "transfer_step": z3.And(invariant, take, z3.Not(z3.substitute(invariant, (taken, z3.BoolVal(True))))),
    }
    expired, cancel = z3.Bools("expired cancel")
    expected = z3.If(cancel, "cancel", z3.If(terminal(s), "ready", z3.If(expired, "timeout", "park")))
    mask = z3.If(terminal(s), 1, 0) + z3.If(expired, 2, 0) + z3.If(cancel, 4, 0)
    assert len(machine["observations"]) == 8
    result["checkpoint_and_deadline"] = z3.Or(*[
        z3.And(valid(s), mask == i, expected != observation)
        for i, observation in enumerate(machine["observations"])])
    return result


def solve(predicate, expected):
    solver = z3.Solver()
    solver.set(timeout=10000)
    solver.add(predicate)
    status = solver.check()
    assert status == expected, (status, solver.reason_unknown(), predicate)
    if status == z3.sat:
        assert z3.is_true(solver.model().eval(predicate, model_completion=True))


def verify_model(protocol):
    assert protocol["implementation_status"] == "ASSUMED"
    syntax = protocol["syntax"]
    assert syntax["source_hash"] == digest(syntax["functions"])
    model = protocol["model"]
    assert protocol["model_hash"] == digest([protocol["profile"], model])
    assert (model["reachable_pairs"], model["pair_edges"]) == (260, 516)
    checks = obligations(model)
    for check in checks.values():
        solve(check, z3.unsat)
    mutations = {
        "early_publish": ("slot_relation", lambda m: m["slot_edges"].append([2, "publish", 14])),
        "manufactured_success": ("outcome_preserved", lambda m: m["slot_edges"].append([13, "publish", 14])),
        "expired_before_ready": ("checkpoint_and_deadline", lambda m: m["observations"].__setitem__(3, "timeout")),
        "ignored_cancel": ("checkpoint_and_deadline", lambda m: m["observations"].__setitem__(7, "ready")),
        "early_transfer": ("transfer_step", lambda m: m["pair_take_from"].append([[12, 15], False])),
        "retake": ("pair_transfer", lambda m: m["pair_take_from"].append([[15, 14], True])),
    }
    for key, mutate in mutations.values():
        changed = deepcopy(model)
        mutate(changed)
        solve(obligations(changed)[key], z3.sat)
    return {"solver": z3.get_version_string(), "unsat": sorted(checks), "sat": sorted(mutations)}


def replace_receipts(directory, checks):
    """Replace six private test receipts, retaining valid envelope digests."""
    files = {path: path.read_bytes() for path in directory.iterdir() if path.is_file()}
    drivers = iter(c for c in checks if c["completion"]["workers"])
    originals = {}
    for field in ["runtime_digest", "source_hash", "model_hash", "binding_hash", "body_hash", "target"]:
        check = next(drivers)
        assumption = check["primitive_assumptions"][0]
        worker = next(iter(check["completion"]["workers"].values()))
        if field == "body_hash":
            before = worker[field]
        elif field == "target":
            before = check["target"]["os"]
        elif field == "runtime_digest":
            before = assumption[field]
        else:
            before = assumption["protocol"][field]
        after = "macos" if field == "target" else before[:-1] + ("1" if before.endswith("0") else "0")
        assert len(before) == len(after) and before != after
        changed = json.loads(json.dumps(check).replace(before, after))
        path, = [p for p, raw in files.items() if digest([p.name, check]).encode() in raw]
        old = digest([path.name, check])
        new = digest([path.name, changed])
        data = files[path]
        assert before.encode() in data and old != new
        corrupted = data.replace(before.encode(), after.encode()).replace(old.encode(), new.encode())
        assert path not in originals
        originals[path] = data
        path.write_bytes(corrupted)
    return originals
