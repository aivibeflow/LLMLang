"""Count independently checked selected IDs. Never construct a package verdict."""
import argparse
from collections import Counter
import json
from pathlib import Path

from check_selected_float_groups import DEFERRED, GROUPS, ODD, lib

REPORTS = lib.io.ROOT / "draft/reports"


def read(path):
    return json.loads(path.read_bytes())


def dependency_closure(obligations, seeds):
    selected = set(seeds)
    for _ in range(len(obligations) + 1):
        extended = selected | {r["calleeImplHash"] for r in obligations.values()
                               if r["kind"] == "call_compatibility" and r["callerImplHash"] in selected}
        if selected == extended:
            return selected
        selected = extended
    raise AssertionError("closure did not stabilize")


def audit(batch, selected, obligations, provided, toolchain, *, cold=True):
    assert batch["status"] == "UNKNOWN" and len(batch["rows"]) == 362
    runs = {r["obligationHash"]: r for r in batch["runs"]}
    assert len(runs) == len(batch["runs"]) == 388 and runs.keys() == obligations.keys()
    assert all(r["toolchainDigest"] == toolchain for r in runs.values())
    assert not batch["cache"]["verification_runs"]["package_rows"]
    verified = {}
    direct = {}
    jobs = []
    pending = []
    for row in batch["rows"]:
        impl = row["implementation_hash"]
        subject = row["caller_impl_hash"] if row["kind"] == "call_refinement" else impl
        if subject not in selected:
            assert row["status"] == "UNKNOWN" and row["diagnostic"] == DEFERRED
            continue
        assert (not cold or not row.get("reused")) and row["provided_contract_hash"] == provided[impl]
        assert impl in selected and not row.get("bound_premises") and not row.get("primitive_assumptions")
        if row["status"] != "VERIFIED":
            assert row["status"] == "UNKNOWN" and row["diagnostic"] != DEFERRED
            pending.append(row)
            continue
        # Only earlier, independently verified bodies in this exact request
        # may provide direct summaries. Never fill gaps from another run.
        assert row.get("direct_summaries", {}) == row.get("summarized_bodies", {})
        for provider, contract in row.get("direct_summaries", {}).items():
            assert verified[provider] == contract
            direct.setdefault(subject, {})[provider] = contract
        if row["kind"] == "body_conformance":
            verified[impl] = provided[impl]
        jobs.append(row)
    checked = {}
    for key, row in obligations.items():
        caller = row["callerImplHash"]
        if caller not in selected:
            continue
        run = runs[key]
        if run["status"] != "VERIFIED":
            assert pending and run["status"] == "UNKNOWN"
            continue
        if row["kind"] == "body_conformance":
            assert caller in verified
        elif row["kind"] == "public_refinement":
            assert any(r["kind"] == "public_refinement" and r["implementation_hash"] == caller
                       and r["contract_hash"] == row["publicContractHash"] for r in jobs)
        else:
            assert row["kind"] == "call_compatibility"
            assert any(r["kind"] == "call_refinement" and r["caller_impl_hash"] == caller
                       and r["implementation_hash"] == row["calleeImplHash"]
                       and r["contract_hash"] == row["callerRequiredContractHash"] for r in jobs)
        checked[key] = run["runId"]
    return checked, direct, pending, jobs


def compare(root):
    prior = read(REPORTS / "implementation-080-selected-float.json")
    inventory = read(REPORTS / "implementation-080-extended-float.json")["inventory"]
    obligations = read(root / "file/obligations.json")
    assert obligations == read(root / "sqlite/obligations.json")
    assert set(prior["verified"]) | set(prior["unproved"]) == obligations.keys()
    toolchain = prior["file"]["cold"]["toolchain"]
    assert prior["sqlite"]["cold"]["toolchain"] == toolchain
    report = {"toolchain": toolchain, "groups": {}}
    open_ids = set(prior["unproved"])
    for group in [*GROUPS, "helpers", "odd"]:
        if group in GROUPS:
            seeds = [inventory["bindings"][n][0] for n in GROUPS[group]]
        else:
            seeds = inventory["helpers"] if group == "helpers" else [ODD]
        selected = dependency_closure(obligations, seeds)
        out = report["groups"][group] = {"closure": sorted(selected)}
        common = open_ids.copy()
        for store in ("file", "sqlite"):
            batch = read(root / store / group / "cold.json")
            checks, direct, pending, jobs = audit(batch, selected, obligations, inventory["provided"], toolchain)
            out[store] = dict(wall_s=batch["wall"], starts=batch["cache"]["direct_z3_checks_started"],
                              checked=len(checks), pending=pending, direct=direct,
                              runs={k: v for k, v in checks.items() if k in open_ids})
            if pending and (root / store / group / "resume.json").exists():
                retry = read(root / store / group / "resume.json")
                checks, direct, pending, jobs = audit(
                    retry, selected, obligations, inventory["provided"], toolchain, cold=False)
                out[store]["resume"] = dict(
                    wall_s=retry["wall"], starts=retry["cache"]["direct_z3_checks_started"],
                    cache=retry["cache"]["verdicts"], checked=len(checks), pending=pending,
                    direct=direct, runs={k: v for k, v in checks.items() if k in open_ids})
            common &= checks.keys()
            if store == "file":
                first = jobs
            elif not pending and not out["file"]["pending"]:
                # The exact inline fallback can prove the same obligation
                # without a previously checked provider summary. Retain both
                # derivations above and compare all remaining fields.
                def endpoints(rows):
                    return [{k: v for k, v in row.items()
                             if k not in ("direct_summaries", "summarized_bodies")} for row in rows]
                assert endpoints(first) == endpoints(jobs)
        out["new_ids"] = sorted(common)
        open_ids -= common
    report["controls"] = {}
    for store in ("file", "sqlite"):
        records = report["controls"][store] = {}
        for phase in ("words/warm", "words/restart", "control/before", "control/wrong"):
            path = root / store / (phase + ".json")
            if phase == "words/restart" and not path.exists():
                continue
            batch = read(path)
            records[phase] = dict(wall_s=batch["wall"], starts=batch["cache"]["direct_z3_checks_started"],
                                  cache=batch["cache"]["verdicts"], status=batch["status"])
            if phase == "words/warm":
                assert records[phase]["starts"] == 0 and batch["status"] == "UNKNOWN"
            if phase == "control/wrong":
                failed, = [row for row in batch["rows"] if row["status"] == "REJECTED"]
                assert not failed.get("reused") and failed["failed"] == "provider-guarantee"
                assert batch["status"] == "REJECTED" and records[phase]["starts"] > 0
                records[phase]["failure"] = failed
    report["still_open"] = {k: obligations[k] for k in sorted(open_ids)}
    report["newly_checked"] = len(prior["unproved"]) - len(open_ids)
    report["remaining_by_kind"] = Counter(v["kind"] for v in report["still_open"].values())
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    args.output.write_text(json.dumps(compare(args.root), indent=2, sort_keys=True) + "\n")
