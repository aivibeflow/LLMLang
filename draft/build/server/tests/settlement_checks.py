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
