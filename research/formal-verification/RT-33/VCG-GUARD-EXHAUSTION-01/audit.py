"""Reconstruct guard semantics from stored sources and replay the recorded queries."""
from copy import deepcopy
import hashlib
import json
import operator
from pathlib import Path
import re
import runpy
import subprocess
import sys

here = Path(__file__).resolve().parent
oracle = runpy.run_path(str(here.parent / "VCG-RANK-ADMISSION-01/audit.py"))
digest = oracle["digest"]
queries = oracle["ORACLE"]["queries"]
cases = json.loads((here / "cases.json").read_bytes())
roles = "initiation rank_entry rank_exhaustion body preservation progress rank_domain rank_decrease exit".split()


def guard(source, goals):
    cursor, length, lhs, op, rhs = re.search(
        r"let mut (\w+): Usize = 0;\s+let (\w+) = slice::len\(bytes\);\s+while (\w+) (<=|<|>) (\w+) \{", source
    ).groups()
    names = {cursor: "cursor", length: "len"}
    term = f"({op} {names[lhs]} {names[rhs]})"
    compare = {"<": operator.lt, ">": operator.gt, "<=": operator.le}[op]
    fails = [0, 0]
    for n in range(9):
        for j in range(n+1):
            values = {length: n, cursor: j}
            enters = compare(values[lhs], values[rhs])
            fails[0] += enters and j == n
            fails[1] += not enters and j < n
    for g, claim, count in zip(goals[1:3], [
        f"(=> {term} (> (- len cursor) 0))",
        f"(=> (not {term}) (= (- len cursor) 0))",
    ], fails, strict=True):
        assert g["wire"].endswith(f"(not {claim}))))")
        assert g["status"] == ("SAT" if count else "UNSAT")
    return fails


def check(data):
    assert list(data["cases"]) == list(cases)
    summary = {}
    for label, arm in data["cases"].items():
        events = arm["events"]
        assert [e["tool"] for e in events[:4]] == ["create_package", "apply_change_set", "inspect_spg", "verify_workspace"]
        assert not any(e["isError"] for e in events[:4])
        impl = events[1]["response"]["identities"]["first_byte"]
        source = events[2]["response"]["tables"]["functions"][impl]["canonicalBody"]
        assert source == cases[label] == arm["program"]["tables"]["functions"][impl]["canonical_body"]
        preview = events[3]
        scope = dict(preview["request"])
        assert scope.pop("review_obligations") == "guarded_remaining"
        v = preview["response"]
        review, pin = v["obligation_review"], v["required_obligations"]
        goals = review["goals"]
        assert [g["role"] for g in goals] == roles
        fails = guard(source, goals)
        good = not any(fails)
        assert good == (label in ("normal", "reverse")) == review["verified"]
        report = v["report"]["report"]
        assert (report["status"] == "VERIFIED") == good
        body, = [c for c in report["sequence_checks"] if c["kind"] == "body_conformance"]
        assert body["implementation_hash"] == impl
        wires = [g["wire"] for g in goals]
        actual = list(queries(preview))
        assert actual[-9:] == wires
        marker = "(assert (or "
        base = wires[0].split(marker)[0] + marker
        combined = base + "\n".join(wires[i][len(base):-2] for i in [0,3,4,5,8]) + "))"
        assert combined in actual[:-9]
        manifest = arm["program"]["manifest"]
        key = digest("llmlang-bool-enumeration/v1", manifest["language_version"],
                     manifest["language_component_registry_digest"], combined)
        assert key == body["history_query_digest"]
        for i, g in enumerate(goals):
            assert (g["index"], g["implementation"], g["rule"], g["combined"]) == (i, impl, body["rule_hash"], key)
            assert g["id"] == digest("llmlang-byte-vc/v1", impl, g["rule"], key, i, roles[i], wires[i])
            assert g["status"] in ("SAT", "UNSAT")
        assert goals[7]["status"] == "UNSAT"
        assert pin["subject"] == digest("llmlang-obligation-preview/v1", scope["workspace_id"],
            scope["expected_revision"], False, arm["program"], v["run_ids"], v["report"], review)
        ids = pin["ids"]
        assert ids == review["ids"] and len(ids) == len(set(ids))
        assert ids[-9:] == [g["id"] for g in goals]
        ballots = []
        if good:
            for g in goals[1:3]:
                ballots.append([x for x in ids if x != g["id"]])
            ballots.extend([ids + [goals[1]["id"]], ids[::-1]])
            if label == "reverse":
                ballots.append([old if x == goals[1]["id"] else x for x in ids])
            old = goals[1]["id"]
        ballots.append(ids)
        for e, xs in zip(events[4:], ballots, strict=True):
            assert e["tool"] == "commit_workspace"
            assert e["request"] == scope | {"required_obligations": pin | {"ids": xs}}
            success = good and ids == xs
            assert e["isError"] != success
            if success:
                assert e["response"]["obligation_review"] == review
                assert list(queries(e))[-9:] == wires
            else:
                assert e["response"]["code"] == "ObligationReviewFailed"
        summary[label] = dict(failing_heads=fails, sat=[g["role"] for g in goals if g["status"]=="SAT"],
                              refusals=len(ballots)-int(good), published=good)
    return summary


raw = json.loads(Path(sys.argv[1]).read_bytes())
summary = check(raw)
assert hashlib.sha256(Path(sys.argv[2]).read_bytes()).hexdigest() == raw["solver"]
for arm in raw["cases"].values():
    for g in arm["events"][3]["response"]["obligation_review"]["goals"]:
        result = subprocess.check_output([sys.argv[2], "-in", "-smt2"], text=True,
                        input=g["wire"]+"\n(check-sat)\n", timeout=7)
        assert result.strip().upper() == g["status"]
for change in ["status", "implementation", "duplicate", "omit", "stale"]:
    bad = deepcopy(raw)
    goals = bad["cases"]["normal"]["events"][3]["response"]["obligation_review"]["goals"]
    if change == "duplicate":
        goals.append(goals[1])
    elif change == "omit":
        goals.pop(2)
    elif change == "stale":
        goals[1] = bad["cases"]["reverse"]["events"][3]["response"]["obligation_review"]["goals"][1]
    else:
        goals[1][change] = "SAT" if change == "status" else "0"*64
    try:
        check(bad)
    except AssertionError:
        continue
    raise AssertionError(change)
print(json.dumps(summary, indent=2))
