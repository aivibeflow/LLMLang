"""Resolve all recognized flat input fields in the changed receipt cohort."""

from collections import Counter, defaultdict
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "BRANCH-RECEIPT-IDENTITIES-01/run.py"
BASE = "6361ff9c47719d6feb24b5839236895a4e2dd55b"
PIN = "2f4b35d46188399e53a9808362da1d29473aa636"
DAFNY = "research/formal-verification/RT-07/DAFNY-GUIDANCE-DIAGNOSTICS-01/"
CORPUS = "research/formal-verification/RT-07/DAFNY-ACCEPTANCE-01/"
SCALAR = "research/formal-verification/RT-33/"
CAPTURES = ("I64-PUBLIC-REFINEMENT-01", "I64-ERROR-REFINEMENT-01", "I64-CALL-ERROR-01")


def main():
    """Keep the old screen reproducible and independently resolve its newly flagged references."""
    module = runpy.run_path(str(PRIOR))
    git, archive, identities, classify = (module[name] for name in ("git", "archive", "identities", "classify"))
    current, receipts = archive(PIN)
    previous, past_receipts = archive(BASE)
    changed = {path: raw for path, raw in receipts.items() if raw != past_receipts.get(path)}
    names = defaultdict(list)
    for path in current:
        names[Path(path).name].append(path)

    @lru_cache(maxsize=None)
    def digest(path):
        """Read any explicitly requested blob from the frozen tree, independent of its filename suffix."""
        return sha256(git("show", f"{PIN}:{path}")).hexdigest()

    source = git("show", f"{PIN}:{DAFNY}run.py").decode().splitlines()
    alias_targets = {"Cases.dfy": (CORPUS + "Cases.dfy", 'source_path = CORPUS / "Cases.dfy"'),
                     "acceptance.json": (CORPUS + "evidence.json", 'ledger = CORPUS / "evidence.json"')}
    assert sum('CORPUS = HERE.parent / "DAFNY-ACCEPTANCE-01"' in line for line in source) == 1
    assert sum('(("run.py", Path(__file__)), ("Cases.dfy", source_path), ("acceptance.json", ledger))' in line
               for line in source) == 1
    rows = []
    for path, raw in sorted(changed.items()):
        document = json.loads(raw)
        if not isinstance(document, dict):
            continue
        for field, label, expected in identities(document):
            result = classify(path, label, expected, current, previous, names)
            old_status = result["status"]
            if (path == DAFNY + "evidence.json" and field == "sources_sha256" and label in alias_targets):
                target, declaration = alias_targets[label]
                producer_line, = (index for index, line in enumerate(source, 1) if declaration in line)
                disposition = "producer-bound-alias"
            else:
                target = result.get("path", result.get("path_candidate"))
                producer_line = None
                disposition = "verified-direct" if old_status == "exact-branch-match" else "verified-direct-outside-suffixes"
            assert target and digest(target) == expected, (path, field, label, target)
            rows.append({"receipt": path, "field": field, "label": label, "sha256": expected, "target": target,
                         "prior_screen": old_status, "disposition": disposition,
                         **({"producer_line": producer_line} if producer_line else {})})

    captured = []
    for study in CAPTURES:
        directory = SCALAR + study + "/"
        data = json.loads(changed[directory + "evidence.json"])
        for case, observation in data["observations"].items():
            for suffix, field in (("bpl", "boogie_sha256"), ("smt2", "smt2_sha256")):
                target = directory + f"generated/{case}.{suffix}"
                assert digest(target) == observation[field]
                captured.append({"receipt": directory + "evidence.json", "case": case, "target": target,
                                 "field": field, "sha256": observation[field]})
    counts = Counter(row["disposition"] for row in rows)
    assert len(receipts) == 799 and len(changed) == 53 and len(rows) == 178 and len(captured) == 26
    assert counts == {"verified-direct": 152, "verified-direct-outside-suffixes": 24, "producer-bound-alias": 2}
    print(json.dumps({"base": BASE, "pin": PIN, "receipts": len(receipts), "changed": len(changed),
                      "flat_counts": counts, "flat_source_fields": rows, "generated_artifact_fields": captured},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
