"""Resolve exact receipt inputs and distinguish archived matches from content candidates."""

from collections import Counter, defaultdict
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path, PurePosixPath
import re

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parent / "BRANCH-RECEIPT-IDENTITIES-01/run.py"
SPEC = spec_from_file_location("receipt_inventory", PRIOR)
audit = module_from_spec(SPEC)
SPEC.loader.exec_module(audit)
PIN = "6361ff9c47719d6feb24b5839236895a4e2dd55b"
FP = "research/compiler-and-translation/RT-13"
MANAGEMENT = "research/research-management/RT-00"
LANGUAGE = "research/language-design/RT-01"
FORMAL = "research/formal-verification"
ALIASES = (
    (f"{FORMAL}/CONTRACT-CNL-MUTATION-MATRIX-01", "source_sha256", "original_runner",
     'SOURCE = HERE.parent / "CONTRACT-CNL-01/run.py"', '"original_runner": digest(SOURCE.read_bytes())',
     f"{FORMAL}/CONTRACT-CNL-01/run.py"),
    (f"{FORMAL}/CONTRACT-CNL-MUTATION-MATRIX-01", "source_sha256", "differential_runner",
     None, '"differential_runner": digest(Path(__file__).read_bytes())',
     f"{FORMAL}/CONTRACT-CNL-MUTATION-MATRIX-01/run.py"),
    (f"{LANGUAGE}/BAML-SCALAR-REPLAY-01", "source_sha256", "toolchain_control",
     'SOURCE = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"', '("toolchain_control", SOURCE)',
     f"{LANGUAGE}/XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"),
    (f"{LANGUAGE}/BAML-SCALAR-REPLAY-01", "source_sha256", "runner",
     None, '("runner", Path(__file__))', f"{LANGUAGE}/BAML-SCALAR-REPLAY-01/run.py"),
    (f"{LANGUAGE}/GUIDANCE-DEPENDENT-EDITS-01", "sources", "scalar_fixture",
     'REPLAY = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"', '"scalar_fixture": content(REPLAY)',
     f"{LANGUAGE}/XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"),
    (f"{LANGUAGE}/GUIDANCE-DEPENDENT-EDITS-01", "sources", "runner",
     None, '"runner": content(Path(__file__))', f"{LANGUAGE}/GUIDANCE-DEPENDENT-EDITS-01/run.py"),
)
PROTOCOL = f"{MANAGEMENT}/EVIDENCE-PROTOCOL-BOUNDARY-01"


def pinned(revision, path):
    """Read the exact Git object at a specified path and revision."""
    return audit.git("show", f"{revision}:{path}")


def anchors(source, *snippets):
    """Record each unique source line connecting an alias to a digest input."""
    result = []
    for snippet in filter(None, snippets):
        candidates = [index for index, line in enumerate(source.splitlines(), 1) if snippet in line]
        number, = candidates
        result.append(number)
    return result


def alias_map():
    """Verify a deliberately small cohort of manually followed renderer and fixture aliases."""
    resolved = {}
    for directory, field, label, definition, read, target in ALIASES:
        runner = f"{directory}/run.py"
        source = pinned(PIN, runner)
        receipt = json.loads(pinned(PIN, f"{directory}/evidence.json"))
        assert sha256(pinned(PIN, target)).hexdigest() == receipt[field][label]
        resolved[f"{directory}/evidence.json", field, label] = {
            "classification": "verified-producer-alias", "verified_path": target,
            "runner": runner, "runner_sha256": sha256(source).hexdigest(),
            "runner_lines": anchors(source.decode(), definition, read),
        }
    return resolved


def historical_protocol(files):
    """Verify the pinned input map of the historical protocol evidence check."""
    source = pinned(PIN, f"{PROTOCOL}/check.py").decode()
    receipt = json.loads(pinned(PIN, f"{PROTOCOL}/evidence.json"))
    revision = receipt["base"]
    assert re.fullmatch(r"[0-9a-f]{40}", revision)
    lines = anchors(source, f'BASE = "{revision}"', '["git", "show", f"{BASE}:{path}"]')
    resolved = {}
    for path, expected in sorted(receipt["input_sha256"].items()):
        raw = pinned(revision, path)
        assert sha256(raw).hexdigest() == expected
        if files.get(path) != expected:
            resolved[f"{PROTOCOL}/evidence.json", "input_sha256", path] = {
                "classification": "verified-historical-path", "verified_path": path,
                "revision": revision, "runner_lines": lines,
            }
    assert len(resolved) == 3
    return resolved


def repaired_fp():
    """Verify that the new receipt changes only source identity presentation."""
    directory = f"{FP}/LLVM-FP-FLAGS-01"
    reference = f"{FP}/BINARY64-CONTRACTION-01/run.py"
    earlier = json.loads(pinned(PIN, f"{directory}/evidence.json"))
    fresh = json.loads((ROOT / directory / "evidence.json").read_bytes())
    old = earlier.pop("source_sha256")
    qualified = fresh.pop("source_sha256")
    assert earlier == fresh
    assert set(qualified) == {reference, *(f"{directory}/{name}" for name in ("run.py", "host.c", "operations.ll"))}
    assert all(digest == sha256((ROOT / path).read_bytes()).hexdigest() for path, digest in qualified.items())
    assert qualified[reference] == old["run.py"]
    return {"archived_path_label": "run.py", "identified_archived_path": reference,
            "ordered_result_digests": {level: data["raw_rows_sha256"] for level, data in fresh["profiles"].items()},
            "concrete_inputs_per_profile": fresh["rows_per_profile"], "qualified_source_sha256": qualified}


def main():
    """Classify unmatched fields from the earlier and exact current research archives."""
    current, receipts = audit.archive(PIN)
    previous, _ = audit.archive(audit.BASE)
    by_digest, by_name = defaultdict(list), defaultdict(list)
    for path, content in current.items():
        by_digest[content].append(path)
        by_name[PurePosixPath(path).name].append(path)
    checked = alias_map() | historical_protocol(current)
    counts, pending = Counter(), []
    recognized = 0
    for path, raw in sorted(receipts.items()):
        doc = json.loads(raw)
        if not isinstance(doc, dict):
            continue
        for field, label, digest in audit.identities(doc):
            recognized += 1
            prior = audit.classify(path, label, digest, current, previous, by_name)
            if prior["status"] in ("exact-branch-match", "exact-prior-match"):
                counts["verified-direct-path"] += 1
                continue
            row = {"receipt": path, "field": field, "label": label, "sha256": digest, "initial_status": prior["status"]}
            resolved = checked.pop((path, field, label), None)
            if resolved is None:
                candidates = sorted(by_digest[digest])
                resolved = {"classification": ("single-content-candidate" if len(candidates) == 1 else
                                               "multiple-content-candidates" if candidates else "no-content-candidate"),
                            "candidate_paths": candidates}
            pending.append({**row, **resolved})
            counts[resolved["classification"]] += 1
    assert not checked and sum(counts.values()) == recognized
    print(json.dumps({"tree": PIN, "base": audit.BASE, "receipts": len(receipts),
                      "recognized_fields": recognized, "counts": dict(counts),
                      "classified_fields_without_direct_match": pending, "llvm_repair": repaired_fp()},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
