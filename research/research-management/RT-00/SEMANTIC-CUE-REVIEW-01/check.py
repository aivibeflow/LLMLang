"""Reconstruct nominated pairs and recheck semantic scope from immutable inputs."""

from collections import Counter
import csv
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PIN = "bd87b16ad9690f912fdb02d22f63f78a082d2fdb"
BASE = "c85c8a892d035670601ee456259013083dc5a555"
REVIEW = "ed47c9fde55b0fa52cc119adaf37ef195a5fb6af"
RT00 = "research/research-management/RT-00"
PROTO = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
STRONG = {"conflict", "replacement"}
INPUTS = {}


def git(*args):
    """Read tracked Git objects."""
    return subprocess.check_output(["git", *args])


def pinned(path, revision=PIN):
    """Archive exact inputs without materializing the historical tree."""
    data = git("show", f"{revision}:{path}")
    INPUTS[f"{revision}:{path}"] = sha256(data).hexdigest()
    return data


def receipt(name):
    """Load one pinned relationship receipt."""
    return json.loads(pinned(f"{RT00}/{name}/evidence.json"))


def strong(row):
    """Use the original eligible replacement and conflict cue types."""
    return bool(STRONG.intersection(row["cues"]))


def exact_text(row):
    """Bind an original cue to its historical source block."""
    path = row["source"]
    start, end = row["lines"]
    assert git("rev-parse", f"{BASE}:{path}").decode().strip() == row["blob"]
    text = pinned(path, BASE).decode().splitlines()
    actual = "\n".join(text[start - 1:end]).encode()
    assert sha256(actual).hexdigest() == row["raw_block_sha256"]
    return row["raw_block_sha256"]


def adjudications(pair_rows, occurrences):
    """Independently reconcile the four nonoverlapping tranches by exact unordered pairs."""
    eligible = {tuple(sorted(row["paths"])): i for i, row in enumerate(pair_rows, 1)
                if row["state"] == "pending" and strong(row)}
    visited = set()
    sizes = []
    for name, key in (("PLAN-AUTHORITY", "review"), ("RUNTIME-GATE", "reviewed"),
                      ("VERIFICATION-BOUNDARY", "reviewed")):
        evidence = receipt(f"{name}-RELATIONSHIPS-01")
        entries = [tuple(sorted(row["paths"])) for group in evidence[key].values() for row in group["pairs"]]
        assert len(entries) == len(set(entries))
        assert set(entries) <= eligible.keys() - visited
        sizes.append(len(entries))
        visited.update(entries)
    assert len(eligible) == 138 and sizes == [26, 29, 51]
    expected = {eligible[paths]: paths for paths in eligible.keys() - visited}
    review = receipt("STRONG-CUE-QUEUE-CLOSURE-01")
    judged = {int(key): row for key, row in review["dispositions"].items()}
    assert len(expected) == 32 and judged.keys() == expected.keys()
    table = pinned(f"{RT00}/STRONG-CUE-QUEUE-CLOSURE-01/review.tsv").decode().splitlines()
    assert sha256(("\n".join(table) + "\n").encode()).hexdigest() == review["review_tsv_sha256"]
    annotations = {int(row["ordinal"]): row for row in csv.DictReader(table, delimiter="\t")}
    assert annotations.keys() == expected.keys()
    results = {}
    for number, row in sorted(judged.items()):
        assert tuple(sorted(endpoint["path"] for endpoint in row["endpoints"])) == expected[number]
        endpoints = []
        for endpoint, field in zip(row["endpoints"], ("first_marker", "second_marker"), strict=True):
            path, line = endpoint["path"], endpoint["line"]
            marker = annotations[number][field]
            old = pinned(path, REVIEW).decode().splitlines()
            current = pinned(path).decode().splitlines()
            assert marker in old[line - 1]
            assert sha256(old[line - 1].encode()).hexdigest() == endpoint["line_sha256"]
            current_matches = [line_number for line_number, text in enumerate(current, 1) if marker in text]
            assert len(current_matches) == 1, (number, path, current_matches)
            endpoints.append({"path": path, "historical_line": line, "current_lines": current_matches,
                              "exact_line_retained": old[line - 1] in current})
        for cue in row["cue_blocks"]:
            assert exact_text(occurrences[cue["id"]]) == cue["sha256"]
        assert annotations[number]["disposition"] == row["disposition"]
        results[number] = {"disposition": row["disposition"], "endpoints": endpoints}
    return results


def source_roles(occurrences):
    """Check that the independent source reading covers the exact complement."""
    original = {identifier: row for identifier, row in occurrences.items() if strong(row) and not row["targets"]}
    earlier = receipt("UNBOUND-CUE-RECOVERY-01")
    assert set(map(int, earlier["rows"])) == original.keys()
    expected = {i for i, row in original.items() if not row["source"].startswith("research/research-management/")}
    assert len(original) == 379 and len(expected) == 222
    local = list(csv.DictReader((HERE / "roles.tsv").read_text().splitlines(), delimiter="\t"))
    assigned = {int(row["id"]): row["role"] for row in local}
    assert assigned.keys() == expected and len(assigned) == len(local)
    result = {}
    for identifier, role in sorted(assigned.items()):
        row = original[identifier]
        assert exact_text(row) == earlier["rows"][str(identifier)]["raw_block_sha256"]
        result[identifier] = {"role": role, "path": row["source"], "lines": row["lines"],
                              "blob": row["blob"], "sha256": row["raw_block_sha256"]}
    return result


def bounded_semantics():
    """Compare archived claims against independently constructed cardinalities and outcomes."""
    zip_report = json.loads(pinned("research/language-design/RT-04/LENGTH-REFINEMENT-01/evidence.json"))
    counts = [2 ** size for size in range(zip_report["input_length_bound"] + 1)]
    population = sum(counts) ** 2
    equal_lengths = sum(size ** 2 for size in counts)
    derived = {"list_pairs": population, "relational_admissions": equal_lengths,
               "local_bound_admissions": population, "local_admissions_that_truncate": population - equal_lengths,
               "declared_length_cases": population * len(counts), "declared_length_admissions": equal_lengths,
               "equal_length_pairs_with_a_rejected_declaration": equal_lengths}
    assert zip_report["totals"] == derived

    wake = json.loads(pinned("research/language-design/RT-01/T33-THREADED-WAKE-01/evidence.json"))
    histories = {(row["first_signal_before_return"], row["first_signal_count"],
                  row["second_signal_count"], row["obsolete_signal_count"]): row["trace"] for row in wake["histories"]}
    grid = set(product((False, True), (1, 2, 4), (1, 2, 4), (0, 1, 2, 4)))
    assert set(histories) == grid and len(wake["histories"]) == len(grid)
    for trace in histories.values():
        assert [value for value in trace if value.startswith("poll")] == ["poll1", "poll2", "poll3"]
        assert trace.index("drop_before_ready") < trace.index("ready_after_drop")
        assert trace[-1] == "terminal_unchanged"
    old_nonempty = sum(old != 0 for _, _, _, old in grid)
    assert old_nonempty == wake["counts_per_optimization"]["old_unique_cases"]
    assert all(item["wrong_current_interval_refused"] for item in wake["falsifying_control"].values())

    git_receipt = json.loads(pinned("research/toolchain-and-collaboration/RT-19/COHERENT-MULTIREF-01/observations.json"))
    discovered = set()
    counts = Counter()
    for profile in git_receipt["profiles"]:
        discovered.add((profile["object_format"], profile["ref_format"]))
        for mode, rows in profile["schedules"].items():
            counts["schedules"] += len(rows)
            for row in rows:
                if mode.endswith("/pinned"):
                    assert row["pair"][0] == row["pair"][1]
                    assert row["coherent"] and row["matches_pinned_receipt"]
                    counts["exact_pinned"] += 1
                    counts["no_longer_current"] += not row["fresh_at_recheck"]
                elif row["pair"][0] != row["pair"][1]:
                    counts["mixed_unpinned"] += 1
        assert profile["controls"]["prepared_transaction_visibility"] == {"prepared": "old", "committed": "new"}
    assert len(discovered) == 4 and counts["exact_pinned"] == 96 and counts["no_longer_current"] == 44
    return {"zip": derived, "wake": {"histories": len(grid), "old_nonempty": old_nonempty,
                                     "refusals": len(wake["falsifying_control"])},
            "git": dict(counts)}


def focused_tests():
    """Compare the current executable test population with dated prose counts."""
    path = "research/formal-verification/RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md"
    prose = pinned(path).decode()
    assert "30 focused tests pass" in prose and "**27 tests passed**" in prose
    assert "Implement a strict Lean-side decoder" in prose and "has now been added" in prose
    decoder = pinned(f"{PROTO}/logos_binding/LLMLangLogosBinding.lean").decode()
    assert "partial def decodeQueryTerm" in decoder
    tree = git("rev-parse", f"{PIN}:{PROTO}").decode().strip()
    repo = Path(git("rev-parse", "--show-toplevel").decode().strip())
    assert not git("diff", PIN, "--", f"{PROTO}/src", f"{PROTO}/tests/test_qf_lia_profile.py")
    run = subprocess.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests", "-p", "test_qf_lia_profile.py"],
                         cwd=repo / PROTO, check=True, text=True, capture_output=True)
    count = re.search(r"Ran (\d+) tests? in ", run.stderr)
    assert count and run.stderr.endswith("\nOK\n")
    return {"pinned_prototype_tree": tree, "passed": int(count[1]), "historical_counts": [27, 30]}


def main():
    """Collect source bindings and validated semantic observations."""
    archive = f"{RT00}/SUPERSESSION-CONTRADICTION-01"
    pair_rows = [json.loads(line) for line in pinned(f"{archive}/pairs.jsonl").splitlines()]
    cues = [json.loads(line) for line in pinned(f"{archive}/occurrences.jsonl").splitlines()]
    cue_by_id = {row["id"]: row for row in cues}
    assert len(cue_by_id) == len(cues) == 767
    pairs = adjudications(pair_rows, cue_by_id)
    roles = source_roles(cue_by_id)
    scopes = bounded_semantics()
    executable = focused_tests()
    print(json.dumps({"baseline": PIN, "original_queue": BASE, "adjudication_baseline": REVIEW,
                      "pairs": pairs, "source_roles": roles, "semantic_checks": scopes,
                      "role_counts": Counter(row["role"] for row in roles.values()), "focused_tests": executable,
                      "inputs": INPUTS, "python": platform.python_version(),
                     "git": git("--version").decode().strip()}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
