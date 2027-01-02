"""Audit the finite benchmark, actual MCP subjects, generated procedures and routes."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
STRICT = BENCH / "C3-MAINTAINED-TOOLCHAIN-01"
# Main callable of each fixture. Joint packages have additional checked helpers.
SUBJECTS = """scalar_reference reference scalar_reference scalar_ref rotate - caller queue_step
stepper left pair sum admit tagged scalar negative_first guarded sum tally probe
materialize_impl pair trace translate - reference reference probe ref majority step
reference reference ordered_checks reference operation reference reference joint_or reference""".split()
SPECIAL = {2: ("sequence_checks", 2), 5: ("state_construction_checks", 4),
           20: ("concurrency_checks", 2), 28: ("managed_region_checks", 11),
           36: ("floating_checks", 2)}
KEYS = [str(i) for i in range(1, 41) if i not in (5, 6, 25)]
KEYS += [f"5-{i}" for i in range(10)]
KEYS += ["1-drop", "2-skip", "31-locate", "29-O2", "32-O2", "34-O2"]


def read(file):
    return json.loads(file.read_bytes())


def run(file, *args):
    return subprocess.check_output([sys.executable, "-B", file, *args])


def compare(key, raw, route):
    n = int(key.split("-")[0])
    subject = {"1-drop": "scalar_drop_last", "2-skip": "skip_first",
               "31-locate": "locate"}.get(key, SUBJECTS[n - 1])
    assert raw["profile"] == key
    *writes, (method, request, reply) = raw["calls"]
    assert method == "verify_workspace"
    assert request["workspace_id"] == reply["workspace_id"] == writes[-1][2]["workspace_id"]
    assert request["expected_revision"] == reply["revision"] == writes[-1][2]["revision"]
    ids = {}
    all_ids = []
    for operation, edit, result in writes:
        assert operation == "apply_change_set"
        if "revision" not in result:
            assert n == 16 and "code" in result
            continue
        assert edit["workspace_id"] == result["workspace_id"]
        assert edit["expected_revision"] + 1 == result["revision"]
        ids.update(result["identities"])
        all_ids.extend(result["identities"].values())
    assert any(op.get("id") == subject and op["op"] == "put_function"
               for _, edit, _ in writes for op in edit["operations"])
    target = ids[subject]
    report = reply["report"]["report"]
    expected = {"1-drop": "REJECTED", "2-skip": "UNKNOWN", "20": "PARTIALLY_VERIFIED"}.get(key, "VERIFIED")
    assert report["status"] == expected
    assert reply["report"]["ok"] == (key not in ("1-drop", "2-skip"))
    if n in SPECIAL:
        field, count = SPECIAL[n]
        rows = report[field]
        assert not raw["boogie"] and not report["checks"]
        assert len(rows) == count
        assert all(row["implementation_hash"] == target and row["contract_hash"] in all_ids
                   and row["status"] == ("UNKNOWN" if key == "2-skip" else "VERIFIED") for row in rows)
        if n in (2, 20, 36):
            assert sorted(row["kind"] for row in rows) == ["body_conformance", "public_refinement"]
        if n == 5:
            assert len({row["rule_hash"] for row in rows}) == 4
        if n == 28:
            assert Counter(row["phase"] for row in rows) == dict(admission=4, publication=6, arithmetic=1)
        if n == 20:
            assert all(row["possible_results"] == [-1, 6, 9, 10] for row in rows)
            assert report["primitive_boundaries"] and not raw["z3"]
            assert all(row["model"] == "llmlang.adr-052.bounded.v1" for row in rows)
        else:
            stream = "".join(raw["z3"])
            assert "(assert " in stream and "(check-sat)" in stream
        actual = {"sequence_checks": "z3.sequence", "state_construction_checks": "z3.state",
                  "managed_region_checks": "z3.state", "floating_checks": "z3.f64",
                  "concurrency_checks": "bounded.concurrency"}[field]
    else:
        actual = "boogie.scalar"
        wire, = raw["boogie"]
        assert not raw["z3"] and sha256(wire.encode()).hexdigest() == report["boogie_source_sha256"]
        rows = report["checks"]
        assert len({row["function"] for row in rows}) == len(rows)
        subjects = set()
        for row in rows:
            ident = report["identities"][row["function"]]
            subjects.add(ident["implementation_hash"])
            assert ident["provided_contract_hash"] in all_ids
            assert ident["required_or_public_contract_hash"] in all_ids
            for role in ("body", "refinement"):
                procedure = row[role + "_procedure"]
                assert procedure == role + "_" + row["function"]
                assert wire.count("procedure " + procedure + "(") == 1
                assert row[role] == ("error" if key == "1-drop" and role == "body" else "verified")
        assert target in subjects
        if n == 16:
            assert len(report["calls"]) == 2
            assert all(call["callee_impl_hash"] == ids["square"] for call in report["calls"])
    assert actual == route
    return [key, subject, actual, expected, len(rows)]


def main(folder):
    assert __debug__
    assert run(HERE / "freeze.py") == (HERE / "expected.json").read_bytes()
    roster = read(HERE / "expected.json")
    records = json.loads(run(BENCH / "run.py", "run"))["records"]
    assert records == read(HERE / "finite.json")["records"]
    assert [(r["case_id"], r["variant"], r["status"]) for r in records] == [
        (row["case"], name, status) for row in roster for name, status in row["controls"].items()]
    assert {p.stem for p in folder.glob("*.json")} == set(KEYS + ["strict"])
    summary = []
    for key in KEYS:
        raw = read(folder / (key + ".json"))
        route = roster[int(key.split("-")[0]) - 1]["route"]
        summary.append(compare(key, raw, route))
        # Exact reproducibility check separate from the prospective verdict above.
        original = read(HERE / "raw" / (key + ".json"))
        for field in ("boogie", "z3"):
            assert raw[field] == original[field], (key, field)
        assert [x[1]["operations"] for x in raw["calls"][:-1]] == [
            x[1]["operations"] for x in original["calls"][:-1]], key
    strict = json.loads(run(STRICT / "check_observations.py", folder / "strict.json"))
    for name in ("omit", "duplicate", "stale", "swap", "verdict", "wire"):
        raw = deepcopy(read(folder / "1.json"))
        _, request, response = raw["calls"][-1]
        report = response["report"]["report"]
        checks = report["checks"]
        if name == "omit":
            checks.clear()
        elif name == "duplicate":
            checks.append(checks[0])
        elif name == "stale":
            request["expected_revision"] += 1
        elif name == "swap":
            report["identities"][checks[0]["function"]]["implementation_hash"] = "wrong"
        elif name == "verdict":
            checks[0]["body"] = "error"
        else:
            raw["boogie"][0] += " "
        try:
            compare("1", raw, "boogie.scalar")
        except AssertionError:
            continue
        raise ValueError(name)
    # Preserve an obligation-level join without crediting helper procedures as extra obligations.
    bindings = {}
    for n, case in enumerate(roster, 1):
        for obligation in case["obligations"]:
            oid = obligation["id"]
            if n in (6, 25):
                keys = ["strict"]
            elif n == 5:
                keys = [f"5-{i}" for i in range(10)]
            elif n in (29, 32, 34) and oid == "O2":
                keys = [f"{n}-O2"]
            elif n == 31 and oid == "O2":
                keys = ["31", "31-locate"]
            else:
                keys = [str(n)]
            bindings[case["case"] + "/" + oid] = keys
    assert len(bindings) == 56 and set(sum(bindings.values(), [])) == set(KEYS + ["strict"]) - {"1-drop", "2-skip"}
    print(json.dumps(dict(bindings=bindings, finite=Counter(r["status"] for r in records),
                          obligations=sum(len(r["obligations"]) for r in roster),
                          routes=Counter(r[2] for r in summary), profiles=summary,
                          residuals=strict), indent=2))


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "raw")
