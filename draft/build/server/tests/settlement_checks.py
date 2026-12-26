"""Check the MCP terminal transition table against a symbolic map and count."""

from copy import deepcopy

import z3

from completion_protocol_checks import digest, solve

STATES = {"Running(false)", "Running(true)", "Waiting", "Cleaning", "Terminal", "Runnable"}


def violation(rows):
    assert len(rows) == 48
    assert {(s, m) for s, m, _ in rows} == {(s, m) for s in STATES for m in range(8)}
    # Array equality covers all keys at once. Negative values denote absence
    # only for the distinguished -1. Other values are opaque waiter identities.
    initial = z3.Array("registrations", z3.IntSort(), z3.IntSort())
    empty = z3.K(z3.IntSort(), z3.IntVal(-1))
    outstanding = z3.Int("outstanding")
    bad = []
    for before, mask, trace in rows:
        publish = before == "Cleaning" and mask == 7
        count, slot, local, after = outstanding, initial, empty, before
        assert trace[-1] in ("return_waiters", "return_empty", "reject")
        for action in trace[:-1]:
            if action == "take_all":
                slot, local = empty, slot
            elif action == "terminal":
                after = "Terminal"
            elif action == "decrement":
                count = count - 1
            else:
                raise AssertionError(action)
        returned = local if trace[-1] == "return_waiters" else empty
        accepted = trace[-1] != "reject"
        bad.append(z3.And(outstanding >= int(publish), outstanding < 2**64,
                          z3.Or(accepted != publish,
                                after != ("Terminal" if publish else before),
                                count < 0, count != outstanding - int(publish),
                                slot != (empty if publish else initial),
                                returned != (initial if publish else empty))))
    return z3.Or(*bad)


def check_settlement(protocol, boundaries):
    check_handoff(protocol)
    table = protocol["model"]["settlement"]
    assert table["profile"] == "llmlang.terminal-dispatch/v1"
    assert table == protocol["syntax"]["settlement"]
    key = digest([protocol["profile"], protocol["model"]])
    assert key == protocol["model_hash"]
    assert all(row["completion_protocol"]["model_hash"] == key for row in boundaries)
    rows = table["rows"]
    solve(violation(rows), z3.unsat)
    for state, mask, change in [
        ("Cleaning", 7, lambda t: t.remove("take_all")),
        ("Cleaning", 7, lambda t: t.insert(0, "take_all")),
        ("Cleaning", 7, lambda t: t.remove("terminal")),
        ("Cleaning", 7, lambda t: t.insert(-1, "decrement")),
        ("Cleaning", 7, lambda t: t.__setitem__(-1, "return_empty")),
        ("Cleaning", 3, lambda t: t.insert(0, "take_all")),
        ("Terminal", 7, lambda t: t.__setitem__(-1, "return_waiters")),
    ]:
        mutant = deepcopy(rows)
        trace, = [t for s, m, t in mutant if (s, m) == (state, mask)]
        change(trace)
        solve(violation(mutant), z3.sat)



def handoff_violation(model):
    """Compare measured effects to an independent full-width accounting spec."""
    p = model["permit"]
    start, last, finish, charged, live = z3.Ints("start last finish charged live")
    entered, sampled, failed = z3.Bools("entered sampled failed")
    worker = z3.Int("worker")
    history = z3.Array("last_finish", z3.IntSort(), z3.IntSort())
    assert p["sample_guard"] in ("gt", "ge") and p["delta"] in ("elapsed", "absolute")
    valid = z3.And(entered, sampled, last <= finish)
    measured = z3.And(entered, sampled, finish >= last if p["sample_guard"] == "ge" else finish > last)
    ns = finish - start if p["delta"] == "elapsed" else finish
    after, recorded = charged, history
    for op in p["measured"]:
        if op == "record_finish":
            recorded = z3.Store(recorded, worker, finish)
        elif op == "add_charge":
            after = after + ns
        else:
            raise AssertionError(op)
    end = z3.If(measured, after, charged)
    count = live - p["live_decrement"]
    fault = z3.Or(failed, z3.And(z3.Not(measured), "clock_failed" in p["missing_or_regressed"]))
    accounting = z3.And(
        start >= 0, start <= last, last < 2**64, finish >= 0, finish < 2**64,
        live > 0, live < 2**64, charged >= 0, charged < 2**128,
        z3.Implies(valid, charged + finish - start < 2**128),
        z3.Or(count < 0, count != live - 1,
              z3.And(measured, z3.Or(ns < 0, ns >= 2**64)),
              end >= 2**128, end != charged + z3.If(valid, finish - start, 0),
              fault != z3.Or(failed, z3.Not(valid)),
              z3.If(measured, recorded, history) != z3.If(valid, z3.Store(history, worker, finish), history)))
    rows = model["cancel"]
    assert len(rows) == 24
    assert {(s, r, b) for s, r, b, _ in rows} == {
        (s, r, b) for s in STATES for r in (False, True) for b in (False, True)}
    bad = [accounting, not model["defer_if_pending"], model["ready"] != ["clear_blocking", "cleaning"]]
    for state, requested, blocked, response in rows:
        # Only an unblocked waiter can be added to the runnable queue.
        accepted = not requested and state != "Terminal"
        bad.extend([(response is not None) != accepted,
                    (response is True) != (accepted and state == "Waiting" and not blocked)])
    return z3.Or(*bad)


def check_handoff(protocol):
    model = protocol["model"]["handoff"]
    assert model == protocol["syntax"]["handoff"]
    assert model["profile"] == "llmlang.local-handoff/v1"
    assert set(model["support"]) == {"Slot.blocking_pending", "State.running_slot", "State.running_dispatch"}
    assert digest(model["support"]) == "944055ba4b3ad5cc7b3fe03404e82f5364e03b6e1712dc1ef18d171167ec9b48"
    solve(handoff_violation(model), z3.unsat)
    for field, value in (("live_decrement", 2), ("sample_guard", "gt"), ("delta", "absolute"),
                         ("measured", ["add_charge"]), ("missing_or_regressed", []),
                         ("measured", ["record_finish", "add_charge", "add_charge"])):
        mutant = deepcopy(model)
        mutant["permit"][field] = value
        solve(handoff_violation(mutant), z3.sat)
    for state, blocked, response in (("Waiting", True, True), ("Terminal", False, False)):
        mutant = deepcopy(model)
        row, = [r for r in mutant["cancel"] if r[:3] == [state, False, blocked]]
        row[-1] = response
        solve(handoff_violation(mutant), z3.sat)
    # Witness why merely having two samples and a nondecreasing finish
    # relative to last_cpu cannot replace either arithmetic premise.
    start, last, finish, charged = z3.Ints("start last finish charged")
    solve(z3.And(start < 2**64, last >= 0, finish >= last, finish < start), z3.sat)
    solve(z3.And(0 <= start, start <= last, last <= finish, finish < 2**64,
                 charged < 2**128, charged + finish - start >= 2**128), z3.sat)


def native_dispatch(work):
    import os
    from pathlib import Path
    import subprocess

    here = Path(__file__).resolve()
    runtime = here.parents[3] / "src/server/native_local_tasks.rs"
    probe = here.with_name("fixtures") / "terminal_dispatch.rs"
    source = work / "dispatch.rs"
    prefix, brace, tail = runtime.read_text().rpartition("}")
    assert brace and not tail.strip()
    source.write_text(prefix + probe.read_text() + "}\nfn main(){ __llmlang_local_tasks::check_dispatch(); }")
    for level in (0, 3):
        binary = work / f"terminal-{level}"
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-Adead_code",
                        "-C", f"opt-level={level}", source, "-o", binary], check=True, timeout=90)
        subprocess.run([binary], check=True, timeout=15)


if __name__ == "__main__":
    from pathlib import Path
    from tempfile import TemporaryDirectory

    with TemporaryDirectory() as work:
        native_dispatch(Path(work))
