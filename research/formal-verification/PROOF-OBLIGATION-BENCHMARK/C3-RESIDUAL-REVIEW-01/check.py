"""Reclassify the residual POB rows after checking the exact new source-route evidence."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import subprocess
import sys


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
SOURCE = PLAN["audit_baseline"]
FILES = json.loads((HERE / "sources.json").read_bytes())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"


def sha(data):
    """Identify exact archived and executable content."""
    return sha256(data).hexdigest()


def pinned(checkout, path):
    """Read a repository-backed input without trusting current working bytes."""
    return subprocess.check_output(["git", "-C", checkout, "show", f"{SOURCE}:{BENCH}/{path}"], timeout=30)


def evidence(checkout, spec):
    """Read an immutable producer blob or require exact matching supplied bytes."""
    got = subprocess.run(["git", "-C", checkout, "cat-file", "blob", spec["blob"]],
                         capture_output=True, timeout=30)
    payload = got.stdout if got.returncode == 0 else (checkout / BENCH / spec["path"]).read_bytes()
    assert sha(payload) == spec["sha256"]
    return decompress(payload) if spec["path"].endswith(".gz") else payload


def cleanup_trace(n, failure, route):
    """Derive the full event order and descriptor masks from the ownership stack."""
    live = list(range(n))
    events = [100 + slot for slot in live]
    events.append(900 + int(failure))
    masks = {events[-1]: (1 << n) - 1, 960: 0}
    retained = [live.pop()] if route == "deferred" and failure and live else []
    while live:
        events.append(200 + live.pop())
    events.append(950)
    masks[950] = sum(1 << slot for slot in retained)
    events.extend(200 + slot for slot in retained)
    events.append(960)
    output = "".join(f"e:{event}\n" + (f"live:{masks[event]}\n" if event in masks else "")
                     for event in events)
    return events, retained, output.encode("ascii").hex()


def cleanup(raw, ledger):
    """Compare all three ownership and contract pairings against the raw process output."""
    routes = {"reference/reference", "deferred/reference", "deferred/deferred"}
    if raw["rows"].keys() != routes or ledger.keys() != routes:
        raise ValueError("POB-006: incomplete or unexpected route roster")
    expected = set(product(range(4), (False, True)))
    checked = {}
    for label, variant in raw["rows"].items():
        route, claim = label.split("/")
        assert variant["formal_status"] == "ASSUMPTIONS_RECORDED"
        assert variant["pending"] == "PROCESS_CASES_PENDING"
        boundary, = variant["primitive_boundaries"]
        assert boundary["primitive"] == "c_import" and boundary["status"] == "ASSUMED"
        rows = ledger[label]["cases"]
        if len(rows) != len(expected) or {(r["n"], r["failure"]) for r in rows} != expected:
            raise ValueError(f"{label}: incomplete or repeated cleanup case")
        receipts = {entry["case"]["id"]: entry for entry in variant["process_cases"]}
        if len(variant["process_cases"]) != len(expected) or receipts.keys() != {
                f"cleanup-{n}-{int(failure)}" for n, failure in expected}:
            raise ValueError(f"{label}: incomplete or repeated process receipt")
        holds = 0
        for row in rows:
            n, failure = row["n"], row["failure"]
            identity = f"cleanup-{n}-{int(failure)}"
            entry = receipts[identity]
            events, retained, observed = cleanup_trace(n, failure, route)
            _, _, claimed = cleanup_trace(n, failure, claim)
            status = "PASSED" if observed == claimed else "FAILED"
            if row["events"] != events or row["retained_at_inner"] != retained or row["cleanup_o1"] != (not retained):
                raise ValueError(f"{label}/{identity}: incorrect close order, count or lifetime")
            if (entry["observed"]["stdout"] != observed or entry["case"]["stdout"] != claimed
                    or entry["status"] != status or row["process_status"] != status):
                raise ValueError(f"{label}/{identity}: process output or decision disagrees with cleanup")
            assert entry["implementation_hash"] == variant["pins"]["main"]["implementation"]
            assert entry["contract_hash"] == variant["pins"]["process_contract"]
            assert entry["contract_role"] == "provided"
            holds += not retained
        assert holds == (8 if route == "reference" else 5)
        assert variant["process_gate"] == ("published" if route == claim else "VerificationFailed")
        checked[label] = {"inner_O1": holds, "backend": variant["formal_status"],
                          "ordinary_process_gate": variant["process_gate"]}
    strict, truthful = (raw["rows"][label]["pins"]["main"] for label in ("deferred/reference", "deferred/deferred"))
    assert strict["canonical_sha256"] == truthful["canonical_sha256"]
    assert strict["implementation"] != truthful["implementation"]
    return checked


def decode_countdown(packet):
    """Decode the complete trace including its original input and terminal state."""
    payload, terminal = divmod(packet, 16)
    steps, complete = divmod(terminal, 2)
    states = []
    for _ in range(steps + 1):
        payload, digit = divmod(payload, 8)
        states.append(digit)
    assert payload == 0
    return {"states": list(reversed(states)), "steps": steps, "complete": bool(complete)}


def countdown(raw, ledger):
    """Match exactly linked calls and native result for all admissible initial states."""
    reference = raw["claims"]["reference"]
    edge, = reference["call_graph"]
    assert edge["caller"] == reference["subjects"]["trace"]["implementation"]
    assert edge["callee"] == reference["subjects"]["step"]["implementation"]
    assert edge["required_contract_hash"] == reference["subjects"]["step"]["contract"]
    assert reference["gate"] == "published" and reference["report"]["status"] == "VERIFIED"
    assert ledger["ordinary"]["reference"]["call_compatibility"] == "VERIFIED"
    native = raw["native"]["reference"]
    assert native["O0"]["rows"] == native["O3"]["rows"] and len(native["O0"]["rows"]) == 6
    assert native["O0"]["snapshot"] == native["O3"]["snapshot"] == reference["snapshot"]
    for n, packet in native["O0"]["rows"]:
        states = list(range(n, -1, -1))
        fixed = {"states": states, "steps": n, "complete": True}
        assert decode_countdown(packet) == fixed == ledger["decoded"]["reference"][str(n)]["trace"]
        actual = ledger["decoded"]["reference"][str(n)]["precondition_checked_events"]
        assert actual == [list(pair) for pair in zip(states, states[1:])]
    assert ledger["ordinary"]["stutter_strict"]["body"] == "REJECTED"
    assert ledger["ordinary"]["loop_reference"]["body"] == ledger["ordinary"]["loop_reference"]["call_compatibility"] == "UNSUPPORTED"
    return {"states": 6, "linked_reference_events": sum(range(6)), "source_bound_gate": reference["gate"],
            "loop": ledger["ordinary"]["loop_reference"]}


def typed(raw, ledger):
    """Keep exact unsupported direct typed claims apart from the observed neighbor."""
    qualifiers = {}
    for name, entry in raw["direct_proofs"].items():
        proof = entry["report"]["report"]
        assert proof["status"] == "UNSUPPORTED" and entry["gate"] == "VerificationFailed"
        assert {row["kind"] for row in proof["unsupported"]} == {"body_conformance", "public_refinement"}
        assert not entry["assertions"]
        assert all(row["implementation_hash"] == entry["ids"][name] for row in proof["unsupported"])
        rules = {row["predicate"]["expression"] for row in entry["stored_rules"]}
        assert {"0 <= i and i < (slice::len(bytes) as I64)", "result == 256 * i + (bytes[i] as I64)"} <= rules
        qualifiers[name] = ledger["direct"]["O0"][name]
        assert qualifiers[name] == ledger["direct"]["O3"][name]
        assert qualifiers[name]["corpus"]["admitted"] == 6 and qualifiers[name]["varied"]["admitted"] == 102
    assert qualifiers["direct_shifted"]["varied"]["same_byte_different_address"] == 21
    source = raw["scan"]["scan_reference"]
    assert source["status"] == "VERIFIED" and source["implementation"] not in {
        item["ids"][name] for name, item in raw["direct_proofs"].items()
    }
    assert ledger["scan"]["scan_reference"]["exact_smt_replay"] == "unsat"
    assert ledger["scan"]["scan_shifted"]["exact_smt_replay"] == "sat"
    assert ledger["scan"]["scan_shifted"]["counts"]["bound_violations"] == 0
    neighbor = {name: {"counts": row["counts"], "exact_smt_replay": row["exact_smt_replay"]}
                for name, row in ledger["scan"].items()}
    return {"direct_proof": "UNSUPPORTED", "direct_assertions": 0, "typed_counts": qualifiers,
            "neighbor_scan": neighbor}


def joint(raw, ledger):
    """Recompute exact marginal and product semantics and inspect the ordinary guard."""
    positives = raw["accepted"]
    assert positives["status"] == "VERIFIED" and positives["commit"] == "published"
    assert raw["column_order"] == ["histogram", "joint_or", "joint_nonzero", "first_only", "marginals_only"]
    variables = ("a", "b", "c", "d")
    for name in ("joint_or", "joint_nonzero"):
        source = positives["scope"][name]
        assert source["function"]["implHash"] == source["binding"]["implHash"]
        assert positives["checks"][name]["body"] == positives["checks"][name]["refinement"] == "verified"
    rules = positives["scope"]["joint_or"]["rules"]
    assert rules == positives["scope"]["joint_nonzero"]["rules"]
    expression = rules["ensures"]
    assert re.fullmatch(r"[a-d0-9 resulton()=!-]+", expression)
    relation = compile(expression, "<exact replayed finite contract>", "eval")
    seen = set()
    categories = Counter()
    for sample in raw["roster"]:
        point = tuple(sample["pairs"])
        assert point not in seen
        seen.add(point)
        n0, n1, n2, n3 = histogram = [point.count(i) for i in range(4)]
        first, second = n2 + n3, n1 + n3
        balanced = first == second == 2
        product_law = n0 * n3 == n1 * n2
        admitted = balanced and product_law
        assert admitted == (len(set(point)) == 4)
        expected = [sum(count * 8 ** i for i, count in enumerate(histogram)),
                    4 - n0 if admitted else -1, 4 - n0 if admitted else -1,
                    first if admitted else -1, 4 - n0 if balanced else -1]
        assert sample["observed_O0"] == sample["observed_O3"] == expected
        for result in range(-1, 5):
            assert eval(relation, {"__builtins__": {}}, dict(zip(variables, point), result=result)) == (result == expected[1])
        categories["admitted"] += admitted
        categories["balanced_correlated"] += balanced and not product_law
    assert seen == set(product(range(4), repeat=4))
    assert categories == {"admitted": 24, "balanced_correlated": 12}
    assert ledger["exact_product_rosters"] == 24 and ledger["native_values"] == 2560
    assert all(row["commit"] == "VerificationFailed" for row in raw["rejected"].values())
    return {"rosters": len(seen), "admitted": 24, "balanced_correlated": 12,
            "reference_route": "verified ordinary Boogie body, public refinement and linked calls"}


def scanner(raw, ledger, compiler_files):
    """Check the same proved scanner source in both exact recorded compiler inputs."""
    positives = raw["proof"]["accepted"]
    assert positives["gate"] == "published" and positives["evidence"]["status"] == "VERIFIED"
    checks = positives["evidence"]
    scope = positives["expected_scope"]
    for name in ("reference", "countdown"):
        subject = scope[name]
        labels = {key for key, _ in subject["rules"]}
        assert labels == {"ensures", "requires"} and sum(key == "ensures" for key, _ in subject["rules"]) == 2
        matching = [row for row in checks["checks"]
                    if checks["checks_to_subject"][row["function"]]["implementation_hash"] == subject["implementation"]]
        assert len(matching) == 1 and matching[0]["body"] == matching[0]["refinement"] == "verified"
    for mode in ("O0", "O3"):
        selected = raw["native"][mode]
        assert selected["compiler"]["sha256"] == sha(compiler_files[mode])
        for name, rows in selected["rows"].items():
            symbol = "llmlang_c_" + name
            call, = re.findall(r'# \[export_name = "' + symbol +
                               r'"\].*?\{ match llmlang_source_([a-f0-9]{64})', compiler_files[mode].decode())
            assert call == selected["bindings"][symbol] == scope[name]["implementation"]
            assert len(rows) == 48 and {tuple(row[:-1]) for row in rows} == set(product(range(6), range(4), range(2)))
            for n, cost, selector, value in rows:
                completed = max(n - 1, 0) if name == "omission" else n
                visits = n * n if name == "rescan" else completed
                assert value == (visits if selector else 128 * completed + visits * cost)
    assert ledger["proofs"]["omission_full"]["omission"]["O1_failures"] == 15
    assert ledger["proofs"]["rescan_full"]["rescan"]["O2_failures"] == 7
    assert ledger["loop"]["code"] == "ValidationFailed"
    return {"native_rows": 384, "full_correct": 2, "while": ledger["loop"]["code"],
            "full_mutant_refusals": 2}


DECISIONS = {
    "POB-006": {"O1": "projection_only"},
    "POB-023": {"O1": "bounded_full"},
    "POB-025": {"O1": "projection_only", "O2": "projection_only"},
    "POB-039": {"O1": "conditional", "O2": "bounded_full"},
    "POB-040": {"O1": "bounded_full", "O2": "bounded_full"},
}


READERS = {"006": cleanup, "023": countdown, "025": typed, "039": joint, "040": scanner}


def validate_roster():
    """Require the entire protocol and all input roles before attempting any replay."""
    expected = {case.removeprefix("POB-") for case in DECISIONS}
    if not (FILES.keys() == PLAN["inputs"]["patches"].keys() == READERS.keys() == expected):
        raise ValueError("residual review: protocol, source, reader and decision rosters must match")
    for case, members in FILES.items():
        required = {"audit", "bodies", "preregistration", "receipt", "report"}
        if case == "040":
            required.update(("O0.rs.gz", "O3.rs.gz"))
        if members.keys() != required:
            raise ValueError(f"POB-{case}: incomplete or unexpected evidence roles")


def run(checkout):
    """Preserve every previously audited row and substitute only eligible residual evidence."""
    if not __debug__:
        raise RuntimeError("replay requires Python assertions")
    validate_roster()
    relative = PLAN["inputs"]["source"]
    original = pinned(checkout, relative)
    runner = str(Path(relative).parent / "check.py")
    assert pinned(checkout, runner) == (checkout / BENCH / runner).read_bytes()
    generated = subprocess.check_output([sys.executable, "-B", checkout / BENCH / runner, checkout],
                                        cwd=checkout, timeout=60)
    assert original == generated
    old = json.loads(original)
    if old["scope_gaps"] != {case: list(rows) for case, rows in DECISIONS.items()}:
        raise ValueError("residual decisions differ from the prior obligation roster")
    results = {}
    for case, members in FILES.items():
        material = {name: evidence(checkout, spec) for name, spec in members.items()}
        assert f"POB-{case}".encode() in material["report"]
        json.loads(material["bodies"])
        arguments = [json.loads(material[name]) for name in ("receipt", "audit")]
        if case == "040":
            arguments.append({mode: material[mode + ".rs.gz"] for mode in ("O0", "O3")})
        results["POB-" + case] = READERS[case](*arguments)
    if results.keys() != DECISIONS.keys() or not all(results.values()):
        raise ValueError("every residual case requires a successful evidence review")
    before, after = Counter(), Counter()
    changes = []
    for case in old["cases"]:
        case_id = case["id"]
        seed = pinned(checkout, "cases/" + case_id + ".json")
        assert sha(seed) == case["case_sha256"]
        current = {row["id"]: row for row in json.loads(seed)["obligations"]}
        for row in case["obligations"]:
            identity = row["id"]
            assert all(row[key] == expected for key, expected in current[identity].items())
            new = DECISIONS.get(case_id, {}).get(identity, row["coverage"])
            before[row["coverage"]] += 1
            after[new] += 1
            if case_id in DECISIONS and identity in DECISIONS[case_id]:
                changes.append({"case": case_id, **current[identity], "before": row["coverage"], "after": new})
    reviewed = {(entry["case"], entry["id"]) for entry in changes}
    expected = {(case, key) for case, rows in DECISIONS.items() for key in rows}
    if reviewed != expected or len(changes) != len(expected):
        raise ValueError("missing or repeated residual obligation")
    assert sum(before.values()) == sum(after.values()) == 56 and len(changes) == 8
    return {"previous_audit_sha256": sha(original), "reviewed_material": FILES,
            "original_scope_counts": before, "revalidated_scope_counts": after,
            "residual_review": changes, "exact_receipt_checks": results,
            "criterion_met": after["projection_only"] == 0 and after["missing"] == 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda value: Path(value).resolve())
    print(json.dumps(run(parser.parse_args().checkout), indent=2, sort_keys=True))
