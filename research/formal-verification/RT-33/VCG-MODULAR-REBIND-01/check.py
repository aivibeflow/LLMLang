"""Check both ordinary captures, including same-verdict substitutions."""
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import sys
from unittest.mock import patch

if not __debug__:
    raise RuntimeError("Assertions required")
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "VCG-MODULAR-WAVE-01"))
import audit as rules

plan = json.loads((HERE / "protocol.json").read_bytes())
rules.BODIES.update({k: v["canonicalBody"] for k, v in plan["bodies"].items()})
arms = rules.PLAN["arms"] | plan["extra"]


def preview(case):
    return rules.calls(case, "verify_workspace")[0]


def rows(case):
    return rules.report(preview(case))["state_mutation_checks"]


def history(case, role):
    commit, = rules.calls(case, "commit_workspace")
    subject = rules.applied(case)[role]
    return {o["obligationHash"] for _, o in commit["publishedRuns"]
            if o["kind"] == "structure_contract_check" and o["callerImplHash"] == subject}


def rank(case):
    request, = rules.calls(case, "apply_change_set")
    count, = [op for op in request["request"]["operations"] if op.get("id") == "count"]
    branch, = count["canonical_body"]
    assert branch[1] == ["bin", ">", ["var", "n"], ["i64", 0]]
    edge = branch[2][0][1]
    assert edge["callee_impl_hash"] == {"local": "count"}
    assert edge["required_contract_hash"] == count["provided_contract"] == {"local": "zero"}
    arg, = edge["arguments"]
    delta = 0 if arg == ["var", "n"] else 1
    if delta:
        assert arg == ["bin", "-", ["var", "n"], ["i64", 1]]
    return [n for n in range(1, 4) if not 0 <= n - delta < n]


def check(path, seed):
    raw = json.load(gzip.open(path))
    assert raw["seed"] == str(seed)
    assert raw["registration"] == "d6bebc8d84126507c4aba6a7a9465a35d0a34988"
    assert raw["collector"] == sha256((HERE / "collect.py").read_bytes()).hexdigest()
    assert raw["z3"] == rules.PLAN["toolchain"]["z3Sha256"]
    cases = raw["arms"]
    assert cases.keys() == arms.keys()
    ref = cases["call_reference"]
    ids = rules.applied(ref)
    results, rejected = {}, []

    def validate(label, case):
        assert "failure" not in case
        if label.startswith("call_"):
            subjects = rules.applied(case)
            roles = sorted(rules.role_plan(), key=lambda entry: subjects[entry[0]])
            with patch.object(rules, "role_plan", lambda: iter(roles)):
                result = rules.audit_state(case, label, arms[label], ids)
            # The old positional summary assumes provider-first order.
            result.pop("stateInputs")
            return result
        if label.startswith("position_"):
            return rules.audit_loop(case, label, arms[label])
        return rules.audit_scalar(case, label, arms[label])

    def challenge(label, name, mutate):
        changed = deepcopy(cases[label])
        mutate(changed)
        assert changed != cases[label]
        try:
            validate(label, changed)
        except AssertionError:
            rejected.append([label, name])
            return
        raise AssertionError((label, name))

    for label, case in cases.items():
        results[label] = validate(label, case)
        if label.startswith("scalar_") and label != "scalar_acyclic":
            failures = rank(case)
            assert failures == ([] if label == "scalar_decrease" else [1, 2, 3])
            results[label]["failedRankInputs"] = failures
        if label.startswith("position_"):
            for i in range(2):
                challenge(label, f"omit-{i}", lambda c: rules.report(preview(c))["sequence_checks"].pop(i))
        if label.startswith("call_") and arms[label]["publish"]:
            for i in range(len(rows(case))):
                challenge(label, f"omit-{i}", lambda c: rows(c).pop(i))
                challenge(label, f"duplicate-{i}", lambda c: rows(c).insert(i, rows(c)[i]))

    assert len({r["caller"] for r in results.values() if "caller" in r}) == 5
    nested = next(i for i, r in enumerate(rows(ref)) if r.get("callee_step") == 2)
    challenge("call_reference", "contract", lambda c: rows(c)[nested].update(required_contract_hash=ids["owner_rules"]))
    challenge("call_reference", "status", lambda c: rows(c)[nested].update(status="REJECTED"))
    challenge("call_safe_provider", "old-provider", lambda c: next(
        r for r in rows(c) if r.get("callee_step") == 2).update(callee_impl_hash=ids["provider"]))
    direct = next(i for i, r in enumerate(rows(ref)) if r["implementation_hash"] == ids["caller"]
                  and r["step"] == 2 and r["check_boundary"] == "write")
    challenge("call_safe_path", "old-path", lambda c: rows(c)[direct].update(writes=rows(ref)[direct]["writes"]))
    for label in plan["extra"]:
        case = cases[label]
        new = rules.applied(case)
        assert new["plain"] == ids["plain"]
        assert (new["provider"] == ids["provider"]) == (label == "call_safe_path")
        overlap = {}
        for role in ("caller", "provider"):
            old, fresh = history(ref, role), history(case, role)
            assert len(old) == len(fresh) == (12 if role == "caller" else 3)
            overlap[role] = len(old & fresh)
        results[label]["publicationOverlap"] = overlap

    def progress(case):
        wire, = rules.queries(preview(case))
        line, = re.findall(r"^.*\(not \(> \(\+ cursor [01]\) cursor\)\)\)$", wire, re.M)
        return line

    def swap(case):
        old = progress(case)
        replacement = progress(cases["position_reference"])
        streams = preview(case)["solverStreams"]
        assert sum(s.count(old) for s in streams) == 1
        streams[:] = [s.replace(old, replacement) for s in streams]

    challenge("position_stutter", "stale-progress", swap)
    return {"results": results, "rejected": sorted(rejected), "count": len(rejected)}


first, second = [check(p, seed) for p, seed in zip(sys.argv[1:], [37, 91], strict=True)]
assert first == second
print(json.dumps(first, indent=2, sort_keys=True))
