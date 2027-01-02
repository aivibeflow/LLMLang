"""Offline audit. Reuse the independent finite state oracle, never the generator or collector."""
import copy
import hashlib
import json
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent
ORACLE = runpy.run_path(str(HERE.parent / "VCG-MODULAR-WAVE-01/audit.py"))
BODY = {k: v["canonicalBody"] for k, v in json.loads((HERE / "inputs.json").read_bytes()).items()}
ROLES = ["initiation", "body", "preservation", "progress", "rank_domain", "rank_decrease", "exit"]
LABELS = ["single", "double", "stall", "wrong", "reference", "provider", "path"]


def digest(*args):
    return hashlib.sha256(json.dumps(args, separators=(",", ":"), ensure_ascii=False).encode()).hexdigest()


def loop(label, event, review, impl, cold):
    goals = review["goals"]
    assert [g["role"] for g in goals] == ROLES
    wires = [g["wire"] for g in goals]
    actual = list(ORACLE["queries"](event))
    assert actual[-7:] == wires
    prefix, marker = wires[0].split("(assert (or ", 1)[0], "(assert (or "
    assert all(w.startswith(prefix + marker) and w.endswith("))") for w in wires)
    combined = prefix + marker + "\n".join(wires[i][len(prefix + marker):-2] for i in [0, 1, 2, 3, 6]) + "))"
    if cold:
        assert combined in actual[:-7]
    # Mathematical integers, including the last legal Usize transition.
    stride = int(label != "stall")
    factor = 2 if label == "double" else 1
    failures = set()
    for length in [1, 2, 19, (1 << 64) - 1]:
        for cursor in [0, length - 1]:
            before = factor * (length - cursor)
            after = factor * (length - cursor - stride)
            assert 0 <= after and before > 0
            if after >= before:
                failures.update(["progress", "rank_decrease"])
            if label == "wrong" and cursor + 1 != cursor:
                failures.add("body")
    def measure(index):
        value = f"(- len {index})"
        return f"(* 2 {value})" if factor == 2 else value
    pre, post = measure("cursor"), measure(f"(+ cursor {stride})")
    assert f"(not (and (<= 0 {pre}) (<= 0 {post})))" in wires[4]
    assert f"(not (< {post} {pre}))" in wires[5]
    for i, g in enumerate(goals):
        assert g["status"] == ("SAT" if g["role"] in failures else "UNSAT")
        assert g["index"] == i and g["implementation"] == impl
        assert g["id"] == digest("llmlang-byte-vc/v1", impl, g["rule"], g["combined"], i, g["role"], wires[i])
    return combined


def check(raw):
    assert list(raw["arms"]) == LABELS
    refs = {}
    totals = {"denied": 0, "published": 0, "deleted": 0, "calls": 0}
    for label, data in raw["arms"].items():
        assert "failure" not in data, data.get("failure")
        state = label in LABELS[4:]
        good = label not in ("wrong", "stall")
        profile = "state" if state else "double_remaining" if label == "double" else "remaining"
        events = data["events"]
        totals["calls"] += len(events)
        assert all(e["durationNs"] > 0 for e in events)
        ids = ORACLE["applied"]({"transcript": events})
        start = 4 if state else 3
        assert [e["tool"] for e in events[:start]] == ["create_package"] + ["apply_change_set"] * (start-2) + ["inspect_spg"]
        assert not any(e["isError"] for e in events[:start+2])
        tables = events[start-1]["response"]["tables"]
        if state:
            provider = BODY["replace" if label == "provider" else "base"]
            caller = BODY["redirect" if label == "path" else "write"]
            assert tables["functions"][ids["provider"]]["canonicalBody"] == provider
            assert tables["functions"][ids["caller"]]["canonicalBody"] == caller.replace(
                "@provider@", ids["provider"]).replace("@plain@", ids["plain"])
            rules = ORACLE["stored_rules"](tables, ids)
            expected = ORACLE["state_expected"](ids, rules, [("upper", 2), ("lower", int(label != "provider"))],
                                                 ("lower" if label == "path" else "upper", 1))
            assert len(expected) == 15 and not any(row[3] for row in expected)
        else:
            assert tables["functions"][ids["first_byte"]]["canonicalBody"] == BODY["source" if good else label]
        for n, phase in enumerate(("cold", "warm")):
            event = events[start+n]
            assert event["tool"] == "verify_workspace" and event["request"]["review_obligations"] == profile
            v = event["response"]
            review = v["obligation_review"]
            pin = v["required_obligations"]
            report = v["report"]["report"]
            assert review["verified"] is good and (report["status"] == "VERIFIED") == good
            program = data[phase]
            rows = program["tables"]
            runs = [rows["verification_runs"][r] for r in v["run_ids"]]
            assert len(runs) == (15 if state else 3 if good else 2)
            entries = []
            for rid, run in zip(v["run_ids"], runs, strict=True):
                oid = run["obligation_hash"]
                record = dict(rows["verification_obligations"][oid])
                assert record.pop("obligation_hash") == oid == digest("llmlang-verification-obligation/v1", record)
                assert run["run_id"] == rid == digest("llmlang-verification-run/v2", oid, run["status"],
                                                       run["toolchain_digest"], run["checked_at"])
                entries.append(digest("llmlang-reviewed-run/v1", oid, run["toolchain_digest"], run["status"]))
            if state:
                ORACLE["match_state_rows"](report["state_mutation_checks"], expected)
                assert review["goals"] == []
            else:
                combined = loop(label, event, review, ids["first_byte"], not n)
                manifest = program["manifest"]
                key = digest("llmlang-bool-enumeration/v1", manifest["language_version"],
                             manifest["language_component_registry_digest"], combined)
                body, = [c for c in report["sequence_checks"] if c["kind"] == "body_conformance"]
                assert key == body["history_query_digest"]
                assert all(g["combined"] == key and g["rule"] == body["rule_hash"] for g in review["goals"])
            roster = sorted(entries) + [g["id"] for g in review["goals"]]
            assert len(set(roster)) == len(roster) and roster == review["ids"] == pin["ids"]
            assert pin["profile"] == review["profile"] == profile and len(pin["subject"]) == 64
            assert pin["subject"] == digest("llmlang-obligation-preview/v1", event["request"]["workspace_id"],
                                            event["request"]["expected_revision"], False, program, v["run_ids"],
                                            v["report"], review)
            if n:
                assert review == events[start]["response"]["obligation_review"]
        refs[label] = roster
        scope = dict(event["request"])
        del scope["review_obligations"]
        challenges = []
        if good:
            challenges.extend(pin | {"ids": roster[:i]+roster[i+1:]} for i in range(len(roster)))
            totals["deleted"] += len(roster)
            challenges.extend([pin | {"ids": roster + roster[:1]}, pin | {"ids": roster[::-1]},
                               pin | {"subject": "0"*64}])
            if label in ("double", "provider", "path"):
                old = refs["reference" if state else "single"]
                if not state:
                    assert [i for i, pair in enumerate(zip(old, roster, strict=True)) if pair[0] != pair[1]] == [7, 8]
                i = next(i for i, x in enumerate(old) if x not in roster)
                challenges.extend([pin | {"ids": old}, pin | {"ids": roster[:i]+old[i:i+1]+roster[i+1:]}])
            if label in ("single", "reference"):
                damaged = data["damaged"]
                restored = copy.deepcopy(damaged["program"])
                if state:
                    removed = data["removed"]
                    assert removed["run_id"] == v["run_ids"][0]
                    assert removed["run_id"] not in restored["tables"]["verification_runs"]
                    restored["tables"]["verification_runs"][removed["run_id"]] = removed
                else:
                    assert data["removed"] == review["goals"][5]
                    stored = damaged["reports"][str(scope["expected_revision"])]["obligation_review"]
                    assert stored == review | {"goals": review["goals"][:5]+review["goals"][6:]}
                assert restored == program
                challenges.append(pin)
        else:
            challenges.append(pin)
        challenges.append(pin if good else None)
        tail = events[start+2:]
        assert len(tail) == 2*len(challenges)
        for i, expected_pin in enumerate(challenges):
            commit, view = tail[2*i:2*i+2]
            assert commit["tool"] == "commit_workspace" and view["tool"] == "inspect_workspace"
            assert commit["request"] == (scope if expected_pin is None else scope | {"required_obligations": expected_pin})
            success = good and i == len(challenges)-1
            assert commit["isError"] == (not success) and not view["isError"]
            assert view["response"]["state"] == ("committed" if success else "open")
            if success:
                totals["published"] += 1
                assert commit["response"]["obligation_review"] == review
                published = {r["obligationHash"] for r, _ in commit["published"] if r["status"] == "VERIFIED"}
                assert published == {run["obligation_hash"] for run in runs}
                if not state:
                    loop(label, commit, review, ids["first_byte"], False)
            else:
                totals["denied"] += 1
                code = "VerificationFailed" if expected_pin is None else "ObligationReviewFailed"
                assert commit["response"]["code"] == code
    return totals


if __name__ == "__main__":
    assert __debug__
    data = json.loads(Path(sys.argv[1]).read_bytes())
    assert data["sha"] == sys.argv[2]
    result = check(data)
    for key in ("role", "status", "wire", "implementation"):
        bad = copy.deepcopy(data)
        bad["arms"]["single"]["events"][3]["response"]["obligation_review"]["goals"][5][key] = "altered"
        try:
            check(bad)
        except AssertionError:
            continue
        raise AssertionError(key)
    print(json.dumps(result | {"rejectedMutations": 4}))
