"""Independent arithmetic and linear receipt checks for the selected runtime."""
from copy import deepcopy

import z3

from completion_protocol_checks import digest, solve


def grant_violation(model):
    rows = model["grant"]
    assert len(rows) == 5
    assert {tuple(r[:3]) for r in rows} == {
        (fair, measured, overflow)
        for fair in [False, True] for measured in [False, True]
        for overflow in ([True, False] if fair and measured else [False])}
    ns, quantum, group, identity = z3.Ints("ns quantum group identity")
    live = z3.Array("live", z3.IntSort(), z3.BoolSort())
    service = z3.Array("service", z3.IntSort(), z3.IntSort())
    old = service[group]
    limit = 2**64
    bad = []
    for fair, sampled, overflow, operation, charge, discard in rows:
        maximum = z3.And(fair, sampled, old + ns >= limit)
        eligible = z3.And(live[identity], ns >= 0, ns < limit, quantum > 0, quantum < limit,
                          old >= 0, old < limit, maximum == overflow)
        # Checked addition on an overflowing fair path leaves the token
        # live until the outer caller discards it. No second release.
        expected = z3.And(fair, sampled, z3.Not(maximum))
        account = z3.Store(service, group, (old + ns) % limit) if charge else service
        spent = int(operation == "settle") + int(discard)
        remaining = z3.Store(live, identity, False) if spent else live
        overrun = z3.If(ns < quantum, 0, ns - quantum) if model["overrun"] == "saturating_sub" else ns
        bad.append(z3.And(eligible, z3.Or(
            (operation == "overflow") != maximum,
            (operation == "skip") != (not sampled),
            discard != z3.Or(maximum, not sampled),
            spent != 1, remaining != z3.Store(live, identity, False),
            account != z3.If(expected, z3.Store(service, group, old + ns), service),
            z3.And(operation == "settle", overrun + z3.If(ns <= quantum, ns, quantum) != ns))))
    return z3.Or(*bad)


def receipt_violation(rows):
    # Token conservation, including completion with an empty payload.
    states = {"free", "pending", "abandoned", "empty", "value"}
    events = {"late", "finish_empty", "finish_value", "abandon", "poll", "cancel_poll"}
    assert len(rows) == 28
    table = {(s, e): (t, a) for s, e, t, a in rows}
    assert set(table) == {(s, e) for s in states for e in events if s != "free" or "poll" not in e}
    for s in states:
        live = s in {"pending", "abandoned"}
        if table[s, "late"] != (s, "ignore"):
            return True
        for result in ("empty", "value"):
            after, action = table[s, "finish_" + result]
            if not live:
                if (after, action) != (s, "ignore"):
                    return True
                continue
            if action != "wake" or after != ("free" if s == "abandoned" else result):
                return True
            if table[after, "finish_value"] != (after, "ignore"):
                return True
        if table[s, "abandon"][0] != ("abandoned" if live else "free"):
            return True
        if s != "free":
            for poll in ("poll", "cancel_poll"):
                reply = "empty" if poll == "cancel_poll" else s
                if table[s, poll] != ((s, "pending") if live else ("free", reply)):
                    return True
    return False


def check_deferred(protocol):
    model = protocol["model"]["deferred"]
    assert model == protocol["syntax"]["deferred"] and model["defer"] is True
    assert digest(model["methods"]) == "4fa381c6517c343bfbc508ea02b2567cfeaaccb169dedd6fdfd84379b074f9c2"
    # A non-resetting invocation counter is the premise for rejecting a
    # previously delivered ID after a slot is reused. Prove the checked
    # increment, then show why wrapping at exhaustion violates freshness relative to earlier counter values.
    n, old = z3.BitVecs("counter old", 64)
    fresh = z3.And(z3.ULE(old, n), n + 1 == old)
    solve(z3.And(n != 2**64 - 1, fresh), z3.unsat)
    solve(fresh, z3.sat)
    solve(grant_violation(model), z3.unsat)
    for index, field in [(4, 5), (4, 4), (3, 5), (0, 5)]:
        changed = deepcopy(model)
        row = changed["grant"][index]
        row[field] = not row[field]
        solve(grant_violation(changed), z3.sat)
    solve(grant_violation(dict(model, overrun="full")), z3.sat)
    rows = model["receipts"]
    assert not receipt_violation(rows)
    for state, event, replacement in [
        ("pending", "late", "value"), ("pending", "abandon", "free"),
        ("abandoned", "finish_value", "value"), ("empty", "finish_value", "value"),
        ("value", "cancel_poll", "value")]:
        changed = deepcopy(rows)
        row, = [r for r in changed if r[:2] == [state, event]]
        row[2] = replacement
        assert receipt_violation(changed)


def native_probe(fixture="deferred_grant.rs", function="probe_handoff"):
    import os
    from pathlib import Path
    import subprocess
    import tempfile

    here = Path(__file__).resolve()
    runtime = here.parents[3] / "src/server"
    probe = here.with_name("fixtures") / fixture
    prefix, brace, rest = (runtime / "native_local_tasks.rs").read_text().rpartition("}")
    assert brace and not rest.strip()
    with tempfile.TemporaryDirectory() as work:
        src = Path(work) / "probe.rs"
        src.write_text(f'#[path="{runtime / "heavy_policy.rs"}"] mod heavy_policy;\n' +
                       prefix + probe.read_text() + "}\nfn main(){__llmlang_local_tasks::" + function + "();}")
        for level in (0, 3):
            exe = Path(work) / f"grant-{level}"
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-Adead_code",
                            "--cfg", "llmlang_pinned_heavy_policy", "-C", f"opt-level={level}",
                            src, "-o", exe], check=True, timeout=90)
            subprocess.run([exe], check=True, timeout=15)


if __name__ == "__main__":
    native_probe()
