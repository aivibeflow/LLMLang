"""Independently check numerical and status claims from eight pinned continuation studies."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from math import comb, factorial, isnan
from pathlib import Path
from statistics import median
import struct
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
REVISION = "095bf98a0b7da7ee71f6c5f75249bf3c5a116fdc"
RT01 = "research/language-design/RT-01"
RT31 = "research/language-design/RT-31"
DAFNY = "research/formal-verification/RT-07"
RT13 = "research/compiler-and-translation/RT-13"
SOURCES = {
    "pricing": f"{RT01}/T05-T06-PROVIDER-REPLAY-01",
    "scalar_profiles": f"{RT31}/PRODUCTION-SCALAR-PROFILES-01",
    "rounding": f"{RT13}/LLMLANG-F64-ROUNDING-01",
    "sort": f"{DAFNY}/DAFNY-P03-NATIVE-SORT-01",
    "links": f"{DAFNY}/DAFNY-P04-NATIVE-LINK-01",
    "tree": f"{DAFNY}/DAFNY-P05-NATIVE-TREE-01",
    "tokens": f"{RT31}/CONTEXT-TOKENIZATION-01",
    "cancellation": f"{RT01}/T33-RUNTIME-CANCELLATION-PROJECTION-01",
}


def pinned(path):
    """Read exact archive bytes by repository path."""
    return subprocess.check_output(("git", "-C", str(ROOT), "show", f"{REVISION}:{path}"), timeout=30)


def hash_bytes(raw):
    """Identify a ledger or raw source artifact."""
    return sha256(raw).hexdigest()


def examine_pricing(doc):
    """Reconcile package admission labels and total full-domain native requests."""
    result = doc["results"]
    assert result["native"]["base"] == result["native"]["equivalent"]
    assert result["native"]["base"]["pricing"] == result["native"]["weaker"]["pricing"]
    dispositions = {case: [row["status"] for _, row in sorted(arm.items())]
                    for case, arm in result["candidates"].items()}
    assert dispositions == {"equivalent": ["VERIFIED"] * 2, "positive_gross": ["REJECTED"] * 2,
                            "weaker": ["UNKNOWN"] * 2}
    normal = (2001 * 20 * 2 + (40000 * 2 + 2) * 2) * 4
    extra = (40000 * 2 + 40001 * 2) * 2
    total = sum(row["cases"] for arm in result["native"].values() for subject in arm.values()
                for row in subject.values())
    assert total == normal + extra
    return {"native_requests": total, "candidate_caller_dispositions": dispositions}


def examine_scalar(doc):
    """Check exact procedure renaming, native matches and source-sensitive identity."""
    calls = 0
    for variants in doc["programs"].values():
        exact = [variants[name] for name in ("structured", "roundtrip", "compact", "comment")]
        assert len({row["implementation"] for row in exact}) == 3
        canonical = []
        for record in exact:
            path = f"{SOURCES['scalar_profiles']}/captured/{record['boogie_source_sha256']}.bpl"
            raw = pinned(path)
            assert hash_bytes(raw) == record["boogie_source_sha256"]
            stem = record["procedure"].removeprefix("body_").encode()
            assert stem in raw
            canonical.append(raw.replace(stem, b"function_research_subject"))
            assert hash_bytes(canonical[-1]) == record["procedure_renamed_sha256"]
            assert record["native"] == exact[0]["native"]
            calls += sum(map(len, record["native"].values()))
        assert all(raw == canonical[0] for raw in canonical)
        assert variants["mutation"]["status"] == "REJECTED" and variants["mutation"]["witnesses"]
    return {"matched_native_calls": calls, "independent_procedure_comparisons": len(doc["programs"])}


def examine_rounding(doc):
    """Recompute normalized native digests with CPython's separate binary64 operators."""
    operands = [int(word, 16) for word in doc["input_words"]]
    operands = [struct.unpack(">d", word.to_bytes(8, "big"))[0] for word in operands]
    outputs = {"split": [], "reassociated": []}
    for a, b, c in product(operands, repeat=3):
        for name, expression in (("split", (a * b) + c), ("reassociated", a * (b + c))):
            outputs[name].append(bytes.fromhex("7ff8000000000000") if isnan(expression)
                                 else struct.pack(">d", expression))
    differences = sum(left != right for left, right in zip(*outputs.values(), strict=True))
    for name, words in outputs.items():
        results = doc["native"][name]["results"]
        assert {row["normalized_sha256"] for row in results.values()} == {hash_bytes(b"".join(words))}
        assert {row["disagreements_from_split"] for row in results.values()} == {
            0 if name == "split" else differences
        }
    statuses = Counter(row["status"] for example in doc["proofs"]["bounded"].values()
                       for row in example["checks"].values())
    assert statuses == {"VERIFIED": 6, "REJECTED": 4}
    assert doc["proofs"]["unrestricted_classification"]["status"] == "UNKNOWN"
    return {"native_inputs_per_expression": len(outputs["split"]), "changed_by_regrouping": differences,
            "finite_proof_statuses": statuses}


def examine_sort(doc):
    """Count all valid slices and budget placements by closed-form combinations."""
    supplied = [(length, 3 ** length) for length in range(7)] + [(8, 1), (16, 1)]
    complete = sum(size * comb(length + 2, 2) for length, size in supplied)
    all_prefixes = sum(size * comb(length + 3, 3) for length, size in supplied)
    for case in doc["variants"].values():
        for profile in case["native"].values():
            assert profile["counts"]["complete"] == complete
            assert profile["counts"]["executions"] == all_prefixes
    return {"complete_per_variant_and_optimization": complete, "prefixes_per_variant_and_optimization": all_prefixes}


def examine_links(doc):
    """Count valid finite arenas using matchings between left-out and right-in free sets."""
    accepted, framed = 0, 0
    for size in (3, 4, 5):
        endpoints = size * (size - 1) * (size - 2)
        accepted += endpoints * sum(comb(size - 1, edges) ** 2 * factorial(edges) for edges in range(size))
        framed += endpoints * sum(comb(size - 2, edges - 1) * comb(size - 1, edges) * factorial(edges)
                                  for edges in range(1, size))
    for name, record in doc["variants"].items():
        for profile in record["native"].values():
            assert profile["counts"]["cases"] == accepted
            assert profile["counts"]["frame_failures"] == (framed if name == "delete_unrelated" else 0)
    return {"admitted_arenas_per_variant_and_optimization": accepted, "distinguishing_frame_deletions": framed}


def examine_tree(doc):
    """Count binary shapes and determine when repeating the left spine preserves count."""
    by_size = [Counter({0: 1})]
    catalan = [comb(2 * size, size) // (size + 1) for size in range(9)]
    for size in range(1, 9):
        distribution = Counter()
        for left_size in range(size):
            for depth, count in by_size[left_size].items():
                distribution[depth + 1] += count * catalan[size - left_size - 1]
        by_size.append(distribution)
        assert sum(distribution.values()) == catalan[size]
    same = sum(count for size, counts in enumerate(by_size) for depth, count in counts.items()
               if (1 << depth) - 1 == size)
    total = 2 * (sum(catalan) + 5)
    failures = total - 2 * same
    for profile in doc["runs"]["wrong_child"]["native"].values():
        assert profile["cases"] == total and profile["wrong_counts"] == failures
    return {"full_inputs_per_variant_and_optimization": total, "wrong_child_distinguishing_inputs": failures}


def examine_tokens(doc):
    """Recompute every paired public cost difference and scope recovery count."""
    common = [r for r in doc["packets"] if r["family"] == "public_packet"]
    assert len(common) == 73
    pairs = {}
    for encoding in ("cl100k_base", "o200k_base"):
        deltas = [r["profiles"]["compact_json"]["tokens"][encoding] -
                  r["profiles"]["literal_text"]["tokens"][encoding] for r in common]
        assert min(deltas) > 0
        pairs[encoding] = {"smallest_saving": min(deltas), "median_saving": median(deltas),
                           "largest_saving": max(deltas)}
    scopes = [r for r in doc["packets"] if r["family"] == "pinned_context"]
    missing = sum(not ({*r["required_roles"]} <= {f["role"] for f in r["facts"]}) for r in scopes)
    assert len(scopes) == 16 and missing == 4
    return {"public_packet_savings": pairs, "pinned_views_without_required_fact": missing}


def examine_cancellation(doc):
    """Recompute which last-cancel observations remain after dropping one field."""
    histories = doc["histories"]
    assert len({tuple(row[k] for k in ("pending_first", "pre", "body", "cleanup", "post"))
                for row in histories}) == 512
    flag = sum((row["flag_at_drop_end"], row["flag_after_settlement"]) != (row["flag_at_drop_start"],) * 2
               for row in histories)
    ack = sum(bool(row["cleanup_accepts"]) for row in histories)
    jointly = sum(bool(row["cleanup_accepts"]) and row["flag_after_settlement"] != row["flag_at_drop_start"]
                  for row in histories)
    assert (flag, ack, jointly) == (24, 24, 24)
    assert all(row["drops"] == 1 and not row["ready_at_drop"] and not row["post_accepts"] for row in histories)
    return {"histories_per_optimization": len(histories), "different_flag": flag,
            "different_acknowledgment": ack, "both": jointly}


def main():
    """Check each independently derived projection and retain its exact receipt identity."""
    checks = {"pricing": examine_pricing, "scalar_profiles": examine_scalar, "rounding": examine_rounding,
              "sort": examine_sort, "links": examine_links, "tree": examine_tree, "tokens": examine_tokens,
              "cancellation": examine_cancellation}
    results = {}
    for name, folder in SOURCES.items():
        raw = pinned(f"{folder}/evidence.json")
        results[name] = {"input": f"{folder}/evidence.json", "sha256": hash_bytes(raw),
                         "observations": checks[name](json.loads(raw))}
    print(json.dumps({"source_revision": REVISION, "results": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
