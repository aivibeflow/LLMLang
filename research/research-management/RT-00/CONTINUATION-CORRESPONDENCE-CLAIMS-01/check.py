#!/usr/bin/env python3
"""Independently reconcile six recent exact-source and finite-grid claims."""

from collections import Counter
from functools import cache
from hashlib import sha256
from itertools import product
import gzip
import json
import platform
import subprocess

REVISION = "2ec54cb6db1f4836550abecddcc36b71593a13de"
RT01 = "research/language-design/RT-01/"
RT07 = "research/formal-verification/RT-07/"
RT33 = "research/formal-verification/RT-33/"


def sha(raw):
    """Compute the exact content digest."""
    return sha256(raw).hexdigest()


@cache
def data(path):
    """Load one immutable Git artifact, independent of the working tree."""
    return subprocess.check_output(["git", "show", f"{REVISION}:{path}"])


def receipt(path):
    """Load a pinned machine-readable receipt."""
    return json.loads(data(path))


def cache_grid():
    """Use prefix-set membership to check stored pages and manager clipping."""
    folder = RT01 + "ENGINE-CACHE-STRUCTURES-01/"
    record = receipt(folder + "evidence.json")
    raw = gzip.decompress(data(folder + "observations.json.gz"))
    assert sha(raw) == record["matched_grid"]["observations_sha256"]
    rows = json.loads(raw)
    alphabet = (1, 2)
    words = {word for n in range(6) for word in product(alphabet, repeat=n)}
    covered = set()
    totals = {}
    for page, left, query, salt, tree, pool, manager in rows:
        left, query = tuple(left), tuple(query)
        subject = page, left, query, salt
        assert subject not in covered and left in words and query in words and salt in ("a", "b")
        covered.add(subject)
        lengths = set(range(0, len(left) + 1, page))
        valid = {n for n in lengths if query[:n] == left[:n] and n <= len(query) and salt == "a"}
        lower = max({0} | valid)
        capped = max({0} | {n for n in valid if n < len(query)}) if query else None
        assert tree == pool == lower and manager == capped
        counts = totals.setdefault(page, Counter())
        counts.update(cases=1, sglang_nonzero=int(lower > 0),
                      vllm_manager_nonzero=int(capped is not None and capped > 0),
                      manager_reserved_boundary=int(capped is not None and capped != lower),
                      manager_empty_stimuli_excluded=int(not query))
    assert set(totals) == {1, 2, 4}
    assert {str(key): value for key, value in totals.items()} == record["matched_grid"]["pages"]
    assert len(covered) == 3 * len(words)**2 * 2
    return {"cases": len(covered), "shortened": sum(c["manager_reserved_boundary"] for c in totals.values())}


def ledger_grid():
    """Recompute each receipt using candidate balances and explicit refusal precedence."""
    folder = RT01 + "T51-OVERLAPPING-WRITERS-01/"
    record = receipt(folder + "evidence.json")
    raw = gzip.decompress(data(folder + "observations.json.gz"))
    assert sha(raw) == record["observation_grid_sha256"]
    rows = json.loads(raw)
    moves = set(range(-4, 5)) - {0}
    subjects = set()
    outcomes = Counter()
    for a, b, x, y, first, history in rows:
        key = a, b, x, y, first
        assert set((a, b)) <= set(range(6)) and x in moves and y in moves
        assert key not in subjects and first in ("X", "Y")
        subjects.add(key)
        other = "X" if first == "Y" else "Y"
        commands = {"X": x, "Y": y}
        expected = []
        for revision, client in enumerate((first, other), 1):
            candidate = a - commands[client], b + commands[client]
            if min(candidate) < 0:
                result = "Insufficient"
            elif max(candidate) > 5:
                result = "Full"
            else:
                result = "Posted"
                a, b = candidate
            expected.append([client, result, a, b, revision])
        assert history == expected
        outcomes[f"{history[0][1]} then {history[1][1]}"] += 1
    assert len(subjects) == record["histories"] == 2 * 36 * len(moves)**2
    assert outcomes == record["outcomes"]
    assert record["stale_control"]["stale_write"][0] == [0, 1, 2]
    assert record["stale_control"]["legal_stale_attempt"]["rev"] == 1
    return {"histories": len(subjects), "receipts": 2 * len(subjects)}


def threaded_grid():
    """Check exhaustive coverage and order constraints from raw lifecycle labels."""
    record = receipt(RT01 + "T33-THREADED-WAKE-01/evidence.json")
    subjects = set()
    counters = Counter()
    lines = []
    for item in record["histories"]:
        early, low, obsolete, high = (item[key] for key in (
            "first_signal_before_return", "first_signal_count", "obsolete_signal_count",
            "second_signal_count"))
        key = early, low, obsolete, high
        assert key not in subjects
        subjects.add(key)
        trace = item["trace"]
        assert len(trace) == len(set(trace)) == 9
        assert [x for x in trace if x.startswith("poll")] == ["poll1", "poll2", "poll3"]
        first = f"current1_{'before' if early else 'after'}_return"
        assert trace.index("poll1") < trace.index(first) < trace.index("poll2")
        assert trace.index("poll2") < trace.index("old_while_second_waits") < trace.index("current2_after_return")
        assert trace.index("current2_after_return") < trace.index("poll3")
        assert trace[-3:] == ["drop_before_ready", "ready_after_drop", "terminal_unchanged"]
        counters.update(cases=1, old_unique_cases=int(obsolete > 0),
                        threaded_current_waker_invocations=low + high,
                        threaded_old_invocations_while_parked=obsolete,
                        threaded_terminal_waker_invocations=obsolete + high)
        counters["first_wake_before_return" if early else "first_wake_after_return"] += 1
        lines.append(f"{int(early)} {low} {obsolete} {high} {','.join(trace)}\n")
    assert subjects == set(product((False, True), (1, 2, 4), (0, 1, 2, 4), (1, 2, 4)))
    assert counters == record["counts_per_optimization"]
    assert sha("".join(lines).encode()) == record["raw_transcript_sha256"]
    assert all(control["wrong_current_interval_refused"] and control["exit_status"] != 0
               for control in record["falsifying_control"].values())
    return {"histories_per_optimization": len(subjects), "old_nonzero": counters["old_unique_cases"]}


def scalar_arithmetic():
    """Match the archived executable statements and separately check native results."""
    folder = RT33 + "SCALAR-WIDE-CORRESPONDENCE-01/"
    prior = RT33 + "SCALAR-BACKEND-CORRESPONDENCE-01/captured/"
    record = receipt(folder + "evidence.json")
    codes = Counter()
    for name, row in record["cases"].items():
        raw = data(prior + name + ".bpl")
        assert sha(raw) == row["capture_sha256"]
        body = raw.split(b"\n{\n", 1)[1].split(b"\n}\n", 1)[0]
        generated = data(folder + "generated/" + name + ".bpl")
        assert sha(generated) == row["source_sha256"]
        assert generated.count(b"\n{\n" + body + b"\n}") == len(row["procedures"])
        codes.update(row["procedures"].values())
    max_i64 = 2**63 - 1
    expected = {
        "asymmetric": lambda n: max(-n, n + 1),
        "quotient": lambda n: (n // 3) + int(n < 0 and n % 3 != 0),
        "saturating": lambda n: min(max_i64, n + 1),
    }
    rows = 0
    for case, variant in record["widened_native"].items():
        for runs in variant["native"].values():
            for x, y in runs:
                assert variant["input_domain"][0] <= x <= variant["input_domain"][1]
                assert y == expected[case](x)
                rows += 1
    assert codes == {"verified": 6, "counterexample": 9} and rows == 986
    return {"archived_procedures": sum(codes.values()), "dispositions": codes, "native_rows": rows}


def proof_bindings():
    """Compare each generated theorem's subjects with the earlier typed receipts."""
    copy = RT01 + "T42-OPERATIONAL-COPY-01/"
    copy_record = receipt(copy + "evidence.json")
    copy_prior = receipt(RT01 + "T42-TYPED-COPY-REPLAY-01/evidence.json")
    lean = data(copy + "Subject.lean")
    assert sha(lean) == copy_record["generated_sha256"]
    for name, current in copy_record["subjects"].items():
        archived = copy_prior["observations"][name]["subject"]
        for key in ("impl_hash", "content_hash", "signature_hash", "provided_contract_hash", "write_displacement"):
            assert current[key] == archived[key]
        assert current["impl_hash"].encode() in lean
        assert current["body_sha256"] == sha(archived["ordered_source"].encode())
    tree = RT07 + "DAFNY-P05-ARENA-PROOF-01/"
    tree_record = receipt(tree + "evidence.json")
    tree_prior = receipt(RT07 + "DAFNY-P05-NATIVE-TREE-01/evidence.json")
    lean = data(tree + "Subjects.lean")
    assert sha(lean) == tree_record["generated_sha256"]
    for name, current in tree_record["subjects"].items():
        archived = tree_prior["runs"][name]["subject"]
        assert current["implementation"] == archived["identities"]["count"] == current["self_callee"]
        assert current["contract"] == archived["required_contract"]
        assert current["typed_subject_sha256"] == archived["subject_sha256"]
        assert current["conditional_status"] == archived["status"] == "ASSUMPTIONS_RECORDED"
        assert current["implementation"].encode() in lean
    assert data(tree + "Arena.lean").count(b"#print axioms ") == len(tree_record["proof"]["arena_theorems"])
    return {"T42_subjects": len(copy_record["subjects"]), "P05_subjects": len(tree_record["subjects"]),
            "T42_reported_axiom_results": len(copy_record["axioms"]),
            "P05_reported_axiom_results": sum(map(len, tree_record["proof"].values()))}


def main():
    findings = {"engine_cache": cache_grid(), "ledger": ledger_grid(), "scheduler": threaded_grid(),
                "scalar": scalar_arithmetic(), "proof_bindings": proof_bindings()}
    print(json.dumps({"baseline": REVISION, "python": platform.python_version(),
                      "checks": findings, "git": subprocess.check_output(["git", "--version"], text=True).strip(),
                      "input_sha256": {name: sha(data(name)) for name in data_paths()}}, sort_keys=True, indent=2))


def data_paths():
    """List the exact report inputs so independent replay can review provenance."""
    yield RT01 + "ENGINE-CACHE-STRUCTURES-01/evidence.json"
    yield RT01 + "ENGINE-CACHE-STRUCTURES-01/observations.json.gz"
    yield RT01 + "T51-OVERLAPPING-WRITERS-01/evidence.json"
    yield RT01 + "T51-OVERLAPPING-WRITERS-01/observations.json.gz"
    yield RT01 + "T33-THREADED-WAKE-01/evidence.json"
    for path in ("T42-OPERATIONAL-COPY-01/evidence.json", "T42-OPERATIONAL-COPY-01/Subject.lean",
                 "T42-TYPED-COPY-REPLAY-01/evidence.json"):
        yield RT01 + path
    for path in ("DAFNY-P05-ARENA-PROOF-01/evidence.json", "DAFNY-P05-ARENA-PROOF-01/Subjects.lean",
                 "DAFNY-P05-ARENA-PROOF-01/Arena.lean", "DAFNY-P05-NATIVE-TREE-01/evidence.json"):
        yield RT07 + path
    path = RT33 + "SCALAR-WIDE-CORRESPONDENCE-01/evidence.json"
    yield path
    for label in receipt(path)["cases"]:
        yield RT33 + "SCALAR-BACKEND-CORRESPONDENCE-01/captured/" + label + ".bpl"
        yield RT33 + "SCALAR-WIDE-CORRESPONDENCE-01/generated/" + label + ".bpl"


if __name__ == "__main__":
    main()
