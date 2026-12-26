"""Focused exact-revision floating checks on the unchanged linux-core publication."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
from time import monotonic

from check_extended_float_calls import GROUPS, PINS, apply, lib, scope, session

DEFERRED = "deferred by floating proof focus"


def reconcile(original, directory):
    # Compare the complete rows first. Dropping context is only a diagnostic
    # for the unmatched remainder. It cannot establish proof equivalence.
    baseline = json.loads((lib.io.ROOT / "draft/reports/implementation-080-extended-float.json").read_bytes())
    published = original["verification_obligations"]
    expected = {k for g in baseline["groups"].values() for k in g["obligations"]}
    isolated = {}
    for path in directory.rglob("obligations.json"):
        for key, row in json.loads(path.read_bytes()).items():
            if key in expected:
                assert isolated.setdefault(key, row) == row
    assert isolated.keys() == expected
    assert all(isolated[k] == published[k] for k in isolated.keys() & published.keys())

    def endpoints(row):
        return tuple(sorted((k, v) for k, v in row.items()
                            if k not in ("verificationContextHash", "obligationHash")))

    def partition(source, target):
        keys = {endpoints(row) for row in target.values()}
        groups = {}
        for key, row in source.items():
            if key in target:
                match = "identical"
            elif endpoints(row) in keys:
                match = "same endpoints, different context"
            else:
                match = "different endpoints"
            groups.setdefault(match + " " + row["kind"], []).append(key)
        return {k: sorted(v) for k, v in groups.items()}

    return dict(active=partition(published, isolated), isolated=partition(isolated, published))


def selection():
    # Only small closures. In particular, the sqrt_f80 refinement checks
    # contract implication alone. Neither root implementation is scheduled.
    names = [name for group in ("root", "words", "convert", "integers", "widen", "narrow", "extended")
             for name in GROUPS[group]]
    names.extend(["to_f64_f16", "from_f64_f16"])
    selected = {PINS[name][0] for name in names}
    roster = json.loads((lib.io.ROOT / "draft/reports/implementation-080-extended-float.json").read_bytes())
    bindings = roster["inventory"]["bindings"]
    public = {bindings[n][0] for n in ("sqrt_f80", "sqrt_f64")}
    assert not selected & public
    return selected, public


def read_workspace(c, ws):
    return c.call("inspect_spg", {"workspace_id": ws["workspace_id"], "mode": "raw"})["tables"]


def verify(c, ws, root, label, original):
    start = monotonic()
    reply = c.call("verify_workspace", scope(ws))
    wall = round(monotonic() - start, 3)
    report = reply["report"]["report"]
    rows = report["floating_checks"]
    fresh = read_workspace(c, ws)
    runs = [fresh["verification_runs"][run] for run in reply["run_ids"]]
    results = dict(wall=wall, status=report["status"], rows=rows, runs=runs, cache=reply["cache_stats"])
    (root / (label + ".json")).write_text(json.dumps(results, sort_keys=True))
    checked = [r for r in rows if r.get("diagnostic") != DEFERRED]
    current = original["verification_obligations"]
    print(label, wall, report["status"], len(rows), Counter(r["status"] for r in checked),
          len(runs), Counter(r["status"] for r in runs),
          sum(r["obligationHash"] in current for r in runs),
          reply["cache_stats"]["direct_z3_checks_started"], flush=True)
    assert not reply["report"]["ok"] and report["status"] == ("REJECTED" if label == "wrong" else "UNKNOWN")
    assert all(r["status"] == "UNKNOWN" and not r.get("reused")
               for r in rows if r.get("diagnostic") == DEFERRED)
    return results


def audit(results, original):
    selected, public = selection()
    obligations = original["verification_obligations"]
    expected = set()
    for phase in ("cold", "warm", "restart"):
        batch = results[phase]
        runs = {r["obligationHash"]: r["status"] for r in batch["runs"]}
        assert len(runs) == len(batch["runs"]) == 388 and runs.keys() == obligations.keys()
        assert all(r["runId"] not in original["verification_runs"] for r in batch["runs"])
        assert batch["status"] == "UNKNOWN"
        assert Counter(runs.values()) == {"VERIFIED": 155, "UNKNOWN": 233}
        passed = {k for k, status in runs.items() if status == "VERIFIED"}
        if phase == "cold":
            expected = passed
        assert passed == expected
        assert (batch["cache"]["direct_z3_checks_started"] > 0) == (phase == "cold")
        assert batch["cache"]["verification_runs"]["package_rows"] == 0
        assert len(batch["rows"]) == 362
        bodies, refinements = set(), set()
        for row in batch["rows"]:
            impl = row["implementation_hash"]
            owner = row.get("caller_impl_hash", impl) if row["kind"] == "call_refinement" else impl
            if owner in selected or (owner in public and row["kind"] == "public_refinement"):
                assert row["status"] == "VERIFIED", row
                assert bool(row.get("reused")) == (phase != "cold")
                if row["kind"] == "body_conformance":
                    bodies.add(impl)
                if row["kind"] == "public_refinement":
                    refinements.add(impl)
            else:
                assert row["status"] == "UNKNOWN" and row["diagnostic"] == DEFERRED
                assert not row.get("reused")
        assert bodies == selected and public <= refinements
        for k, record in obligations.items():
            if record["callerImplHash"] in public and record["kind"] == "body_conformance":
                assert runs[k] == "UNKNOWN"
    wrong = results["wrong"]
    assert wrong["status"] == "REJECTED" and wrong["cache"]["direct_z3_checks_started"] > 0
    assert wrong["cache"]["verdicts"]["misses"] == 1
    assert {r["obligationHash"] for r in wrong["runs"]} & obligations.keys() == {
        k for k, row in obligations.items() if row["kind"] == "call_compatibility"}
    failed, = [r for r in wrong["rows"] if r["status"] == "REJECTED"]
    assert failed["failed"] == "provider-guarantee" and not failed.get("reused")
    return sorted(expected)


def controls(c, ws, root, original):
    # Both functions have the same signature. Absolute value does not
    # refine the public square-root relation, even if its own body is proved.
    provider, required = PINS["sqrt_e4m3fn"]
    other = PINS["abs_e4m3fn"][0]
    api, = [key for key, row in original["interfaces"].items() if row["name"] == "libm.sqrt_e4m3fn"]
    stale = apply(c, ws, "stale", [
        dict(op="bind", interface=api, implementation=provider, expected_implementation=other)
    ], succeeds=False)
    assert stale["code"] == "Conflict" and other in stale["message"] and provider in stale["message"]
    assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    changed = apply(c, ws, "wrong-provider", [
        dict(op="bind", interface=api, implementation=other, expected_implementation=provider)
    ])
    bad = verify(c, changed, root, "wrong", original)
    row, = [r for r in bad["rows"] if r.get("interface_hash") == api]
    assert row["implementation_hash"] == other and row["contract_hash"] == required
    assert row["status"] == "REJECTED" and not row.get("reused"), row
    assert c.call("commit_workspace", scope(changed), succeeds=False)["code"] == "VerificationFailed"
    return bad


def exercise(binary, root, store, isolated=None):
    root.mkdir(parents=True)
    selected, public = selection()
    os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ",".join(sorted(selected | {"public:" + k for k in public}))
    with session(binary, root / "state", store) as (c, _):
        lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
        original = lib.package_tables(c, "libm")
        if isolated is not None:
            (root / "comparison.json").write_text(json.dumps(reconcile(original, isolated), sort_keys=True))
        ws = c.call("open_workspace", dict(package_name="libm"))
        (root / "ws.json").write_text(json.dumps(ws))
        cold = verify(c, ws, root, "cold", original)
        warm = verify(c, ws, root, "warm", original)
    with session(binary, root / "state", store) as (c, _):
        restart = verify(c, ws, root, "restart", original)
        bad = controls(c, ws, root, original)
        audit(dict(cold=cold, warm=warm, restart=restart, wrong=bad), original)
        untouched = c.call("open_workspace", dict(package_name="libm"))
        assert c.call("commit_workspace", scope(untouched), succeeds=False)["code"] == "VerificationFailed"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("--isolated", type=Path, help="prior extended group result directories")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    exercise(args.binary.resolve(), args.root.resolve(), args.store, args.isolated)
