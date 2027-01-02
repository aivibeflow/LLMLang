"""Audit fixed POB case identities and independently recompute archived route observations."""
from collections import Counter, defaultdict
from fractions import Fraction
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "preregister.json").read_text())
BASE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/"
COHORT = {
    7: ("POB-007-TRANSFER-COMPOSITION.md", "POB007-TRANSFER-COMPOSITION-01", "raw-37.json"),
    9: ("POB009-BOUNDED-PROGRESS.md", "POB009-BOUNDED-PROGRESS-01", "evidence.json"),
    10: ("POB010-ARITHMETIC-ROUTING.md", "POB010-ARITHMETIC-ROUTING-01", "raw-37.json"),
    12: ("POB012-FOUR-BIT-ROUTING.md", "POB012-FOUR-BIT-ROUTING-01", "raw-37.json"),
    13: ("TOOLCHAIN-ROUTING.md", "TOOLCHAIN-ROUTING-01", "raw-37.json"),
    14: ("POB014-OPTION-ROUTING.md", "POB014-OPTION-ROUTING-01", "evidence.json"),
    15: ("POB015-DEFINED-DIVISION.md", "POB015-DEFINED-DIVISION-01", "results.json"),
    16: ("POB016-CALL-PRECONDITION.md", "POB016-CALL-PRECONDITION-01", "evidence.json"),
    17: ("POB017-DURABLE-RETRY.md", "POB017-DURABLE-RETRY-01", "evidence.json"),
    18: ("POB018-NEAREST-EVEN.md", "POB018-NEAREST-EVEN-01", "raw-37.json"),
    19: ("POB019-EXACT-MASS.md", "POB019-EXACT-MASS-01", "evidence.json"),
    21: ("POB021-WIRE-DEFAULT.md", "POB021-WIRE-DEFAULT-01", "evidence.json"),
    24: ("TOOLCHAIN-ROUTING.md", "TOOLCHAIN-ROUTING-01", "raw-37.json"),
}


def git(*args):
    return subprocess.check_output(["git", *args], timeout=20)


def blob(path):
    if path in PLAN["producer_pins_override"]:
        return git("cat-file", "blob", PLAN["producer_pins_override"][path])
    return git("show", f"{PLAN['baseline']}:{BASE}{path}")


def sha(payload):
    return sha256(payload).hexdigest()


def ledger(case):
    _, folder, filename = COHORT[case]
    return json.loads(blob(f"{folder}/{filename}"))


def wire(case, label, identity, extension="bpl"):
    folder = COHORT[case][1]
    archived = blob(f"{folder}/captured/{label}.{extension}")
    assert sha(archived) == identity, (case, label)
    return archived.decode()


def verdict(positive, negative, refusal):
    assert positive in ("VERIFIED", "verified")
    assert negative in ("REJECTED", "error")
    assert refusal == "VerificationFailed"


def transfer():
    data = ledger(7)
    rows = list(product(range(4), range(4), range(5), (0, 1), (0, 1)))
    decoded = {}
    assert sha(blob(COHORT[7][1] + "/Oracle.lean")) == data["lean_source_sha256"]
    assert len(data["kernel_axioms"]) == 4 and all("sorryAx" not in row for row in data["kernel_axioms"])
    for name, state in data["ordinary"].items():
        wire(7, name, state["boogie_sha256"])
        other = data["why3"][name]
        wire(7, name, other["whyml_sha256"], "mlw")
        for goal, details in other["goals"].items():
            label = name + "-" + goal.replace("'", "-")
            wire(7, label, details["exact_smt2_sha256"], "smt2")
            failed = name in ("rollback", "frame") and goal.startswith("transfer")
            assert details["z3_replay"] == ("sat" if failed else "unsat")
            assert details["answer"] == ("Unknown\n(sat)" if failed else "Valid")
        targets = {}
        for a, b, amount, denied, frame in rows:
            approved = not denied and amount <= a
            right = (int(approved), a - amount if approved else a, b + amount if approved else b, frame)
            result = list(right)
            if name == "rollback" and denied and amount <= a:
                result[1] -= amount
            if name.startswith("frame") and approved:
                result[3] = 1 - frame
            targets[a, b, amount, denied, frame] = (right, result)
        count = sum(list(want) != got for want, got in targets.values())
        assert count == data["oracle_counts"][name]["combined_mismatches"]
        if name in ("reference", "frame_projection"):
            assert state["ordinary"] == "VERIFIED" and state["commit"] == "published"
            raw = state["native"]["values"]
            assert len(raw) == len(rows) == 320
            assert set(map(tuple, (x for x, _ in raw))) == set(rows)
            for args, observed in raw:
                ok, remainder = divmod(observed, 64)
                left, remainder = divmod(remainder, 16)
                right, flag = divmod(remainder, 2)
                assert [ok, left, right, flag] == targets[tuple(args)][1]
        else:
            verdict(data["ordinary"]["reference"]["ordinary"], state["ordinary"], state["commit"])
            assert state["native"] is None and len(state["counterexamples"]) == 1
            witness = state["counterexamples"][0]
            good, got = targets[tuple(witness["input"])]
            assert list(good) == witness["oracle"] and got == witness["observed"] and good != tuple(got)
        decoded[name] = count
    return {"native_rows": 640, "mutant_disagreements": decoded,
            "separate_backend": {"Why3_SMT": "six UNSAT and two SAT", "Lean": "bounded independent tuples"},
            "limit": "Pure packed refinement, no atomic native storage. Finance-only publication omits the frame."}


def progress():
    def trace(inputs):
        tick = next((i for i, value in enumerate(inputs, 1) if value), None)
        return 1 if tick is None else 2 * tick + 2**(tick + 2)
    r = ledger(9)["results"]
    observations = 0
    all_inputs = list(product((0, 1), repeat=3))
    admitted = [args for args in all_inputs if sum(args[:2])]
    for arm, row in r.items():
        wire(9, arm, row["wire_sha256"])
        if arm in ("ignored", "status_only"):
            verdict(r["fair"]["proof"]["body"], row["proof"]["body"], row["published"])
            assert {tuple(x[:3]) for x in row["oracle_disagreements"]} == set(admitted)
            for a, b, c, good, mutant in row["oracle_disagreements"]:
                expected = trace((a, b, c))
                changed = trace((0, 0, c)) if arm == "ignored" else 2 if a else 4
                assert (good, mutant) == (expected, changed) and good != mutant
        else:
            assert row["proof"]["refinement"] == "verified"
            for run in row["native"].values():
                expected = [list(args) + [trace(args)] for args in (admitted if arm == "fair" else all_inputs)]
                assert run["results"] == expected
                observations += len(expected)
    return {"native_rows": observations, "mutant_disagreements": {"ignored": 6, "status_only": 6},
            "limit": "Supplied three-tick schedule; cooperative bounded premise only."}


def reassociation():
    data = ledger(10)
    positive, negative = data["reference"], data["mutant"]
    verdict(positive["route"]["report"], negative["route"]["report"], negative["publication"])
    wire(10, "left_right", positive["route"]["boogie_sha256"])
    wire(10, "mutant", negative["route"]["boogie_sha256"])
    xs = product(range(-2, 3), repeat=3)
    expected = [(a, b, c, a + b + c) for a, b, c in xs]
    for mode in positive["native"].values():
        for trace in mode["observations"].values():
            assert list(map(tuple, trace)) == expected
    wrong = [[a, b, c, want, a + b - c] for a, b, c, want in expected if want != a + b - c]
    assert wrong == negative["oracle_disagreements"] and len(wrong) == 100
    return {"native_rows": 500, "mutant_disagreements": 100, "limit": "No I64 overflow within finite bounds."}


def arithmetic(case):
    data = ledger(case)
    positive, negative = data["results"]["reference"], data["results"]["mutant"]
    verdict(positive["verdict"], negative["verdict"], negative["publication"])
    wire(case, "reference", positive["wire_sha256"])
    wire(case, "mutant", negative["wire_sha256"])
    if case == 12:
        expected = [[a, b, a + b if -8 <= a+b < 8 else 8] for a, b in product(range(-8, 8), repeat=2)]
        differences = [[a, b, a+b] for a, b, result in expected if result == 8]
        assert {tuple(row[:2]) for row in differences} == {tuple(row[:2]) for row in data["oracle_overflows"]}
    else:
        expected = [[x, round(Fraction(x, 2))] for x in range(-7, 8)]
        differences = [[x, ((abs(x)+1)//2) * (-1 if x < 0 else 1)] for x, y in expected
                       if ((abs(x)+1)//2) * (-1 if x < 0 else 1) != y]
        assert {row[0] for row in differences} == {row[0] for row in data["oracle_mutant_disagreements"]}
    count, = negative["procedure_check"]["body_counterexamples"]
    assert count["status"] == "confirmed-source"
    assert any(count["arguments"] == ({"a": row[0], "b": row[1]} if case == 12 else {"n": row[0]}) for row in differences)
    for run in positive["native"].values():
        assert run["observations"] == expected and run["status"] == "unchecked"
    return {"native_rows": 2 * len(expected), "mutant_disagreements": len(differences),
            "limit": "I64 carrier of four-bit output/error tag." if case == 12 else "Exact halves encoded without a native IEEE operation."}


def acceptance(case):
    data = ledger(case)
    branch = "empty_accept" if case == 13 else "dropped_upper"
    label = "admit" if case == 13 else "translate"
    positive, negative = data["reference"], data["revisions"][branch]
    verdict(positive["report"]["status"], negative["report"]["status"], negative["commit"])
    wire(case, "reference", positive["report"]["boogie_source_sha256"])
    wire(case, branch, negative["report"]["boogie_source_sha256"])
    target = f"POB-{case:03}"
    expected = [[x, int(x in (0, 1, 2))] for x in range(-2, 5)]
    assert data["oracle"][target]["reference"] == positive["native"]["truth_tables"][target] == expected
    wrong = [x for x, result in expected if (0 if case == 13 else int(x >= 0)) != result]
    assert wrong == data["oracle"][target]["different"]
    witness, = negative["report"]["checks"][label]["body_counterexamples"]
    assert witness["arguments"]["n"] in wrong and witness["status"] == "confirmed-source"
    if case == 24:
        assert data["foreign_partial"]["report"]["status"] == "PARTIALLY_VERIFIED"
        trial = data["revisions"]["foreign_unsupported"]
        assert trial["report"]["status"] == "UNSUPPORTED" and trial["commit"] == "VerificationFailed"
    return {"native_rows": 7, "mutant_disagreements": wrong,
            "limit": "Scalar admissibility predicate." if case == 13 else "Scalar predicate; foreign claim separately unsupported."}


def presence():
    data = ledger(14)
    typed, tagged, mutant = (data["strong_routes"][name] for name in ("typed", "tagged", "truthiness"))
    assert tagged["report"]["status"] == "VERIFIED" and tagged["ordinary_publication"] == "verified_and_published"
    archived = blob(COHORT[14][1]+"/tagged.bpl")
    assert sha(archived) == tagged["report"]["wire_sha256"]
    for alternative in (typed, mutant):
        assert alternative["report"]["status"] == "UNSUPPORTED" and not alternative["report"]["wire_sha256"]
        assert alternative["ordinary_publication"] == "VerificationFailed"
    expected = {"absent": -2, "present-negative": -1, "present-zero": 0, "present-positive": 1}
    for run in data["ordinary_native_fixture"]["runs"].values():
        assert run["artifact_status"] == "unchecked"
        for arm, observed in run["observations"].items():
            values = observed["observed_encoded_outcomes"]
            assert values == (expected | {"present-zero": -2} if arm == "truthiness" else expected)
    return {"native_rows": 24, "mismatch": "present-zero", "unsupported": ["typed Option", "typed mutation"],
            "limit": "Native typed observations use no-obligation contracts."}


def rational():
    data = ledger(15)
    scalar, typed, mutant = (data["strong"][name] for name in ("scalar", "typed", "zero_as_value"))
    verdict(scalar["route"]["status"], mutant["route"]["status"], mutant["ordinary_disposition"])
    assert typed["route"]["status"] == "UNSUPPORTED" and typed["ordinary_disposition"] == "VerificationFailed"
    assert typed["route"]["wire_sha256"] is None
    wire(15, "scalar", scalar["wire"]["sha256"])
    wire(15, "zero_as_value", mutant["wire"]["sha256"])
    total = 0
    for run in scalar["native"] + data["plain_experiment"]["native"]:
        for name, rows in run["observations"].items():
            assert {tuple(row["input"]) for row in rows} == set(product(range(-2, 3), repeat=2))
            for row in rows:
                n, d = row["input"]
                quotient = Fraction(n, d) if d else Fraction(0) if name == "zero_as_value" else None
                if quotient is None:
                    assert row["code"] == -1 and row["decoded"]["status"] == "DivisionByZero"
                else:
                    assert row["code"] == 16 * (quotient.numerator + 2) + quotient.denominator
                    assert row["decoded"] == {"status": "Value", "value": [quotient.numerator, quotient.denominator]}
                assert row["different"] == (name == "zero_as_value" and d == 0)
            total += len(rows)
    return {"native_rows": total, "mutant_disagreements": 5, "unsupported": ["typed Option"],
            "limit": "Exact bounded rational pair, explicit returned error tag rather than language effect."}


def calls():
    data = ledger(16)["result"]
    representation = data["admitted_representation"]
    assert representation == "multiplication"
    pos, neg = data["positive"][representation], data["mutant"]
    verdict(pos["route"]["status"], neg["route"]["status"], neg["disposition"])
    for key, row in (("positive", pos), ("raw_negative", neg)):
        wire(16, "multiplication_" + key, row["route"]["wire_sha256"])
        for name, outcomes in row["independent_query"].items():
            chosen = list(range(-2, 3)) if name == "raw_negative" else list(map(abs, range(-2, 3)))
            assert outcomes == [[x, arg, arg >= 0, arg**2] for x, arg in enumerate(chosen, start=-2)]
    for runs in (data["native"], data["numeric_only_control"]["native"]):
        for run in runs:
            assert all(rows == [[x, x*x] for x in range(-2, 3)] for rows in run["values"].values())
    return {"native_rows": 30, "mutant_illegal_arguments": [-2, -1],
            "limit": "One dynamically reached pure call; result equality hides illegal arguments."}


def retry():
    case = 17
    data = ledger(case)
    routes = data["routes"]
    verdict(routes["admitted"]["proof"]["status"], routes["refused"]["proof"]["status"], routes["refused"]["disposition"])
    for arm in ("admitted", "refused"):
        wire(case, arm, routes[arm]["proof"]["wire_sha256"])
    archive = blob(COHORT[case][1] + "/captured/histories.jsonl")
    assert sha(archive) == data["history_sha256"]
    covered = defaultdict(set)
    diffs = defaultdict(Counter)
    rows = list(map(json.loads, archive.splitlines()))
    for row in rows:
        path = tuple(row["input"])
        scope = row["arm"], row["optimize"]
        assert path not in covered[scope]
        covered[scope].add(path)
        mutant = row["arm"] == "increment_every"
        archived = row["reopened"]
        for i, step in enumerate(archived):
            key = path[i]
            prefix = path[:i+1]
            unique = list(dict.fromkeys(prefix))
            model_receipts = {item: (prefix.index(item) if mutant else unique.index(item)) + 1 for item in unique}
            hidden = prefix.count(key) == 1 and key in path[i+1:]
            credit = len(prefix) if mutant else len(unique)
            assert step == {"key": key, "durable_credit": credit, "receipts": [list(x) for x in sorted(model_receipts.items())],
                            "returned_result": model_receipts[key], "delivered_ack": None if hidden else model_receipts[key]}
            diffs[scope]["credit_prefix"] += credit != len(unique)
            diffs[scope]["withheld"] += hidden
        assert len(archived) == len(path) and row["final_credit"] == (len(path) if mutant else len(set(path)))
        differs = mutant and len(set(path)) != len(path)
        assert row["credit_disagreement"] == differs
        diffs[scope]["history"] += differs
    target = {path for n in range(5) for path in product((0, 1), repeat=n)}
    assert len(covered) == 6 and all(paths == target for paths in covered.values())
    assert all(outcomes == {"credit_prefix": 54 if arm == "increment_every" else 0,
                           "history": 26 if arm == "increment_every" else 0, "withheld": 32}
               for (arm, _), outcomes in diffs.items())
    return {"native_rows": sum(len(row["input"]) for row in rows), "histories": len(rows),
            "mutant_disagreements_per_mode": 26, "limit": "External SQLite commit and reopen supplied by fixture."}


def mass():
    data = ledger(19)
    weights = [Fraction(1, 4)] * 4
    mapped = {"low": [0, 1, 0, 1], "high": [0, 0, 1, 1], "biased": [0, 0, 0, 1]}
    for name, row in data["results"].items():
        wire(19, name, row["wire_sha256"])
        assert row["exact_occurrence_count"] == 4 and row["stored_edge_count"] == 1
        want = mapped[name]
        assert row["mass"] == {str(out): str(sum(w for bit, w in zip(want, weights, strict=True) if bit == out))
                               for out in (0, 1)}
        if name == "biased":
            assert row["ordinary_commit"] == "VerificationFailed"
            caller = row["body_checks"][row["subjects"]["tally"]]
            witness, = caller["body_counterexamples"]
            assert witness["observed_outcome"]["value"] == sum(want) == 1
        else:
            assert row["native"]["mapping"] == want and row["native"]["count"] == sum(want) == 2
    unequal = data["measure_check"]
    assert sum(Fraction(w) * bit for w, bit in zip(unequal["weights"], mapped["low"], strict=True)) == Fraction(3, 4)
    return {"native_rows": 10, "mutant_one_mass": "1/4", "changed_one_mass": "3/4",
            "limit": "Assumed finite measure, no runtime random-source proof."}


def migration():
    data = ledger(21)["result"]
    for key, label in (("earlier", "v1"), ("revised", "v2"), ("control", "truthiness")):
        wire(21, label, data[key]["proof"]["wire_sha256"])
    verdict(data["revised"]["proof"]["status"], data["control"]["proof"]["status"], data["control"]["disposition"])
    wrong = data["control"]["proof"]["checked"]["read"]["rows"]
    assert [(n, raw) for n, raw, good, actual in wrong if good != actual] == [(2, 0), (2, 1)]
    for mode in data["native"]:
        for tag, lane in mode["readers"].items():
            assert len(lane["rows"]) == 8
            for row in lane["rows"]:
                n, raw = row["input"]
                raw_bytes = raw.to_bytes(2, "little")
                if any(raw_bytes[n:]) or (tag == "old" and n == 2):
                    assert set(row["results"].values()) == {-1}
                    continue
                packet = raw_bytes[:n]
                assert row["relay_bytes"] == packet.hex()
                if tag == "new":
                    modern = packet if n == 2 else packet + b"\x01"
                    assert row["materialized_bytes"] == modern.hex()
                    assert row["results"]["read"] == 2 * modern[0] + modern[1]
                else:
                    assert row["results"]["read"] == 4 + packet[0]
            assert lane["materialized_packets_refused"] == (6 if tag == "old" else 0)
    return {"native_rows": 80, "additional_roundtrip_native_rows_reported": 52,
            "mutant_disagreements": 2, "limit": "Application envelope, no automatic schema migration."}


AUDITS = {7: transfer, 9: progress, 10: reassociation, 12: arithmetic, 13: acceptance, 14: presence,
          15: rational, 16: calls, 17: retry, 18: arithmetic, 19: mass, 21: migration, 24: acceptance}


def finite_seed_archive():
    """Re-execute the historical finite smoke independently of route evidence."""
    directory = HERE.parent
    pinned = ("run.py", "oracles.py", "extended_oracles.py", "composed_oracles.py",
              "coverage_matrix.py", "coverage-target.json", "taxonomy.json")
    for file in pinned:
        assert (directory / file).read_bytes() == blob(file)
    seeds = git("ls-tree", "-r", "--name-only", PLAN["baseline"], "--", BASE + "cases").decode().splitlines()
    assert len(seeds) == 40
    records = json.loads(subprocess.check_output([sys.executable, "-B", directory / "run.py", "run"], timeout=30))
    results = defaultdict(list)
    for r in records["records"]:
        results[r["case_id"]].append({"variant": r["variant"], "bounded_verdict": r["status"],
                                     "checked_inputs": r["evaluated_inputs"], "first_witness": r["counterexample"]})
    index = []
    for number in PLAN["case_index"]:
        identity = f"POB-{number:03}"
        path = f"cases/{identity}.json"
        original = blob(path)
        current = directory / path
        assert current.read_bytes() == original
        case = json.loads(original)
        assert case["id"] == identity and set(results[identity][i]["variant"] for i in range(len(results[identity]))) == {
            variant["id"] for variant in case["variants"]}
        row = {"id": identity, "title": case["title"], "revision": case["revision"],
               "scope": case["scope"], "case_sha256": sha(original), "finite_model": results[identity],
               "ordinary_route": None}
        if number in AUDITS:
            audit = AUDITS[number]
            summary = audit(number) if number in (12, 13, 18, 24) else audit()
            report, folder, receipt = COHORT[number]
            row["ordinary_route"] = {"report": report, "report_sha256": sha(blob(report)),
                                     "receipt": f"{folder}/{receipt}", "receipt_sha256": sha(blob(f"{folder}/{receipt}")),
                                     "scope_verdict": summary}
        index.append(row)
    assert sorted(AUDITS) == PLAN["fresh_cases"]
    covered = records["coverage_matrix"]["covered_cells"]
    assert covered == records["coverage_matrix"]["target_cells"] == 80
    assert len(records["records"]) == 108 and len(index) == 40
    return {"index": index, "seed_records": len(records["records"]), "finite_coverage_cells": covered,
            "no_exact_ordinary_route_in_frozen_scope": [row["id"] for row in index if row["ordinary_route"] is None],
            "ordinary_family_count": len(AUDITS),
            "independently_reconciled_native_rows": sum(row["ordinary_route"]["scope_verdict"]["native_rows"]
                                                       for row in index if row["ordinary_route"] is not None)}


if __name__ == "__main__":
    print(json.dumps(finite_seed_archive(), indent=2, sort_keys=True))
