"""Compare profile_portable_f64 run directories named LABEL-STORE-GROUP."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path


def digest(value):
    wire = json.dumps(value, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(wire).hexdigest()


def summarize(folder, identities):
    checks = json.loads((folder / "checks.json").read_bytes())
    m = json.loads((folder / "metrics.json").read_bytes())
    assert folder.name.endswith(f"-{m['store']}-{m['group']}")
    assert Counter(r["status"] for r in checks) == m["counts"]
    assert not m["cache"]["verdicts"]["hits"]
    assert not m["cache"]["verification_runs"]["lookups"]["hits"]
    assert not m["cache"]["certificates"]["replayed"]
    fields = ("kind", "implementation_hash", "contract_hash", "provided_contract_hash",
              "caller_impl_hash", "callee_impl_hash", "interface_hash")
    keys = [tuple(row.get(k) for k in fields) for row in checks]
    assert len(set(keys)) == len(checks)
    identity = digest([keys, m["providers"], m["callers"]])
    assert identity == identities.setdefault(m["group"], identity), folder

    # These cold groups have one planning pass and one proof pass in report order.
    groups = []
    quarters = []
    whole = {}
    for line in (folder / "journal").read_text().splitlines():
        e = json.loads(line)
        if e["step"] == "floating contract obligations":
            groups.append([0, 0, 0])
        elif e["category"] == "solver" and e["step"] == "Z3":
            groups[-1][0] += 1
            groups[-1][1] += e["elapsed_ns"]
        elif e["step"] == "whole guarded F64 sqrt":
            job = checks[len(groups) - 1 - len(checks)]
            assert job["kind"] == "body_conformance"
            whole.setdefault(job["implementation_hash"], []).append(round(e["elapsed_ns"] / 1e9, 4))
        elif e["step"] == "F64 quarter":
            quarters.append(round(e["elapsed_ns"] / 1e9, 4))
        elif e["step"] == "identical F64 query UNSAT":
            groups[-1][2] += 1
    assert len(groups) == 2 * len(checks) and not any(any(g) for g in groups[:len(checks)])
    groups = groups[len(checks):]
    assert m["solver_commands"] == m["cache"]["direct_z3_checks_started"] == sum(g[0] for g in groups)
    assert m["solver_ns"] == sum(g[1] for g in groups)
    shared = sum(g[2] for g in groups)
    assert shared == m.get("shared", shared)
    detail = {r["implementation_hash"][:10]: [starts, round(ns / 1e9, 3), hits, r["status"]]
              for (starts, ns, hits), r in zip(groups, checks)
              if r["kind"] == "body_conformance" and (ns >= 1_000_000_000 or hits)}
    result = dict(verified_evidence=digest([r for r in checks if r["status"] == "VERIFIED"]),
                server=m["image"], identity=identity, wall=round(m["wall_ns"] / 1e9, 3),
                solver_seconds=round(m["solver_ns"] / 1e9, 3), cpu=round(m["server_cpu_ns"] / 1e9, 3),
                status=m["counts"], z3=m["solver_commands"], shared=shared,
                prior=m["cache"]["verdicts"], bodies=detail, quarters=quarters)
    if m["group"] == "sqrt64":
        result["whole_guard_seconds"] = whole
        provider = "f90f7f390fcb960b10ace69420f8a072a933a1a6d34b8dd7af6264b966e02a20"
        roots = {provider, m["callers"]["sqrt_f64"]}
        assert provider in m["providers"] and set(whole) <= roots
        result["roots"] = [r for r in checks if r["kind"] == "body_conformance"
                           and r["implementation_hash"] in roots]
        assert len(result["roots"]) == 2
        if m["status"] != "VERIFIED":
            # A partial run cannot establish solver savings.
            result["z3"] = None
            for body in detail.values():
                body[0] = None
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    identities = {}
    results = {p.parent.name: summarize(p.parent, identities)
               for p in sorted(args.root.glob("*-*/metrics.json"))}
    assert results
    args.output.write_text(json.dumps(results, sort_keys=True, indent=2) + "\n")
