"""Verify scoped provenance repairs against immutable prior numeric and categorical results."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess

from run import PIN, ROOT

REPLAYS = {
    "formal-verification/RT-07/DAFNY-P01-OVERLAP-01": ("source_sha256", False),
    "formal-verification/RT-34/INFERENCE-ADJUDICATION-01": ("source_sha256", False),
    "language-design/RT-01/CONTRACT-STUDY-HARNESS-01": ("sources", False),
    "language-design/RT-01/OUTLINES-SCALAR-REPLAY-01": ("source_sha256", False),
    "language-design/RT-01/T33-NATIVE-TRANSITIONS-01": ("sources", True),
}
SCALE = "research/packages-and-ecosystem/RT-12/PUBLIC-SNAPSHOT-SCALE-01"


def past(path):
    """Read one result as it was published before the source-map repair."""
    return json.loads(subprocess.check_output(["git", "-C", str(ROOT), "show", f"{PIN}:{path}"]))


def qualified(items):
    """Require each qualified source path to address the exact recorded byte source."""
    for name, expected in items.items():
        assert name.startswith(("research/", "draft/", "agent-test-tasks/")), name
        assert sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
    return len(items)


def structure(row):
    """Keep measured categorical identities and work counts without comparing host timing."""
    return {key: value for key, value in row.items() if not key.endswith(("_ns", "_rss_kib"))}


def main():
    """Reconcile five exact replay reports and one separately timed package rerun."""
    results = {}
    for folder, (field, native_artifact_noise) in REPLAYS.items():
        path = f"research/{folder}/evidence.json"
        former, latest = past(path), json.loads((ROOT / path).read_text())
        old_fields, new_fields = former.pop(field), latest.pop(field)
        if native_artifact_noise:
            former.pop("artifacts")
            latest.pop("artifacts")
        assert former == latest, path
        results[folder.rsplit("/", 1)[-1]] = {"old_field_count": len(old_fields),
                                              "verified_qualified_source_count": qualified(new_fields)}
    original = past(f"{SCALE}/evidence.json")
    fresh = json.loads((ROOT / SCALE / "qualified-paths-evidence.json").read_text())
    assert len(original["trials"]) == 60 and len(fresh["trials"]) == 12
    original_cases = {(row["count"], row["provider"], row["index_record_budget"]): structure(row)
                      for row in original["trials"] if row["trial"] == 0}
    assert len(original_cases) == len(fresh["trials"])
    for row in fresh["trials"]:
        assert structure(row) == original_cases[row["count"], row["provider"], row["index_record_budget"]]
    results["PUBLIC-SNAPSHOT-SCALE-01"] = {
        "old_field_count": len(original["input_sha256"]),
        "verified_qualified_source_count": qualified(fresh["input_sha256"]),
        "matched_categorical_cases": len(fresh["trials"]),
    }
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
