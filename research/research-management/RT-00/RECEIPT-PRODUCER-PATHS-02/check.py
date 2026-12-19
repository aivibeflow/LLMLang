"""Extend the archived producer path audit with a disjoint complete-map cohort."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import platform
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "RECEIPT-PRODUCER-PATHS-01"

GROUPS = {
    "ALLOCATOR-CONCURRENT-01": ("run.py", "sources_sha256"),
    "ANALOGUE-DISPATCH-01": ("run.py", "sources_sha256"),
    "ATTRIBUTION-CAPTURE-LIMITS-01": ("run.py", "source_sha256"),
    "AUDIT-CHAIN-01": ("check.py", "sources_sha256"),
    "AUTHORIZED-INDEX-01": ("check.py", "sources"),
    "BOUNDED-TRAVERSAL-FALLBACK-01": ("run.py", "sources_sha256"),
    "CACHE-INDEX-MERGE-01": ("run.py", "source_sha256"),
    "CANONICAL-WIRE-01": ("run.py", "source_sha256"),
    "CHANNEL-COST-01": ("measure.py", "sources"),
    "CLEANUP-IDENTITY-01": ("run.py", "source_sha256"),
    "COMPONENT-ALLOCATOR-01": ("run.py", "sources"),
    "CONTEXTUAL-SUBSTITUTION-01": ("run.py", "sources_sha256"),
    "CONTRACT-BODY-MERGES-01": ("run.py", "source_sha256"),
    "CONTRACT-INFERENCE-01": ("run.py", "sources_sha256"),
    "CROSS-SYNTAX-SPG-01": ("observe.py", "fixture_sha256"),
    "DAFNY-TRANSFER-BOUNDARIES-01": ("run.py", "source_sha256"),
    "DIFFERENCE-CERTIFICATE-01": ("run.py", "source_sha256"),
    "DIGEST-MIGRATION-01": ("run.py", "source_sha256"),
    "DURABLE-MIGRATION-01": ("check.py", "sources"),
    "FFI-BSD-ANDROID-LINK-01": ("run.py", "sources"),
    "GENERATED-CPP-INTEGERS-01": ("run.py", "input_sha256"),
    "GENERATED-GO-INTEGERS-01": ("run.py", "input_sha256"),
    "GENERATED-JAVA-INTEGERS-01": ("run.py", "input_sha256"),
    "GENERATED-RUST-INTEGERS-01": ("run.py", "input_sources_sha256"),
    "INDEX-INTEGRITY-01": ("sparse.py", "source_sha256"),
    "INDEXED-JOURNAL-RECOVERY-01": ("run.py", "source_digests"),
    "LLVM-F64-I64-LOWERING-01": ("run.py", "source_sha256"),
    "LLVM-FP-FLAGS-01": ("run.py", "source_sha256"),
    "MODERN-TCMALLOC-01": ("run.py", "source_sha256"),
    "NATIVE-INPUT-RECOMPUTATION-01": ("run.py", "sources"),
    "NAVIGATION-DELTA-01": ("run.py", "source_sha256"),
    "OFFLINE-SEMANTIC-CLONE-01": ("run.py", "source_sha256"),
    "OPERATION-LIFETIME-01": ("run.py", "source_sha256"),
    "PACKAGE-CONTENT-01": ("check.py", "source_sha256"),
    "PLAN-NAVIGATION-01": ("run.py", "source_sha256"),
    "PRIMITIVE-ERROR-DOMAINS-01": ("run.py", "source_sha256"),
    "PROFILE-PUBLICATION-AUDIT-01": ("run.py", "sources"),
    "QFLIA-RESOURCE-CONTROLS-01": ("run.py", "source_sha256"),
    "RECURSIVE-TOPOLOGY-EDITS-01": ("run.py", "source_sha256"),
    "REGISTRY-ACTION-BOUNDARIES-01": ("run.py", "source_sha256"),
    "REPOSITORY-RANGE-01": ("run.py", "sources"),
    "ROUTE-RESOURCE-GATE-01": ("check.py", "source_sha256"),
    "SCOPED-REGISTRY-01": ("check.py", "sources"),
    "SIGNED-PUBLICATION-LEDGER-01": ("run.py", "source_sha256"),
    "SOURCE-DIFFERENCE-ROUTES-01": ("run.py", "source_sha256"),
    "SOURCE-OWNERSHIP-GRANT-01": ("check.py", "sources"),
    "T04-NATIVE-QUALIFICATION-01": ("run.py", "source_sha256"),
    "T51-PUBLICATION-QUALIFICATION-01": ("run.py", "sources"),
    "WIRE-SUITE-01": ("check.py", "source_sha256"),
}


def identity(row):
    """Identify a digest field by its archived receipt and the producer's label."""
    return row["receipt"], row["field"], row["label"]


def main():
    """Compare every declared map and preserve all unresolved fields outside this cohort."""
    audit = runpy.run_path(str(PREVIOUS / "check.py"))
    original_raw = audit["PRIOR"].read_bytes()
    previous_raw = (PREVIOUS / "evidence.json").read_bytes()
    original = json.loads(original_raw)
    previous = json.loads(previous_raw)
    assert previous["archived_tree"] == original["review_tree"]
    assert previous["previous_audit_sha256"] == sha256(original_raw).hexdigest()
    candidates = {identity(row): row for row in original["results"] if row["disposition"] == "content-candidates"}
    closed = {identity(row) for row in previous["fields"]}
    assert closed <= candidates.keys()
    residual = [row for key, row in candidates.items() if key not in closed]
    assert len(residual) == previous["remaining_candidates"]
    rows = [row for row in residual if PurePosixPath(row["receipt"]).parent.name in GROUPS]
    assert {PurePosixPath(row["receipt"]).parent.name for row in rows} == GROUPS.keys()
    producers, results = audit["record_cohorts"](original["review_tree"], rows, GROUPS)
    verified = {identity(row) for row in results}
    pending = sorted((row for row in residual if identity(row) not in verified), key=identity)
    assert len(candidates) == len(closed) + len(verified) + len(pending)
    counts = Counter(PurePosixPath(row["receipt"]).parts[1] for row in results)
    print(json.dumps({
        "archived_tree": original["review_tree"],
        "previous_audit_sha256": sha256(previous_raw).hexdigest(),
        "python": platform.python_version(),
        "git": subprocess.check_output(["git", "--version"], text=True).strip(),
        "previous_candidates": len(residual),
        "verified_paths": len(results),
        "remaining_candidates": len(pending),
        "complete_map_fields": sum(meta["complete_map_fields"] for meta in producers.values()),
        "results_by_direction": dict(counts),
        "complete_maps": producers,
        "fields": results,
        "remaining_fields": pending,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
