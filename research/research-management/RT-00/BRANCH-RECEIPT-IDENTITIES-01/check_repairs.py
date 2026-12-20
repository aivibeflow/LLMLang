"""Verify scoped provenance repairs against immutable prior numeric and categorical results."""

from hashlib import sha256
import json

from run import PIN, git

REPAIR_PIN = "887585573d1ea76844e7e73060ade0c440e56157"
REPLAYS = {
    "formal-verification/RT-07/DAFNY-P01-OVERLAP-01": ("source_sha256", False),
    "formal-verification/RT-34/INFERENCE-ADJUDICATION-01": ("source_sha256", False),
    "language-design/RT-01/CONTRACT-STUDY-HARNESS-01": ("sources", False),
    "language-design/RT-01/OUTLINES-SCALAR-REPLAY-01": ("source_sha256", False),
    "language-design/RT-01/T33-NATIVE-TRANSITIONS-01": ("sources", True),
}
SCALE = "research/packages-and-ecosystem/RT-12/PUBLIC-SNAPSHOT-SCALE-01"


def receipt(revision, path):
    """Read the published result from the original or repaired tree."""
    return json.loads(git("show", f"{revision}:{path}"))


def qualified(items):
    """Verify the repaired paths against the source bytes published with those repairs."""
    for name, expected in items.items():
        assert name.startswith(("research/", "draft/", "agent-test-tasks/")), name
        assert sha256(git("show", f"{REPAIR_PIN}:{name}")).hexdigest() == expected, name
    return len(items)


def structure(row):
    """Keep measured categorical identities and work counts without comparing host timing."""
    return {key: value for key, value in row.items() if not key.endswith(("_ns", "_rss_kib"))}


def main():
    """Reconcile five exact replay reports and one separately timed package rerun."""
    results = {}
    for folder, (field, native_artifact_noise) in REPLAYS.items():
        path = f"research/{folder}/evidence.json"
        former, repaired = receipt(PIN, path), receipt(REPAIR_PIN, path)
        old_fields, new_fields = former.pop(field), repaired.pop(field)
        if native_artifact_noise:
            former.pop("artifacts")
            repaired.pop("artifacts")
        assert former == repaired, path
        results[folder.rsplit("/", 1)[-1]] = {"old_field_count": len(old_fields),
                                              "verified_qualified_source_count": qualified(new_fields)}
    original = receipt(PIN, f"{SCALE}/evidence.json")
    fresh = receipt(REPAIR_PIN, f"{SCALE}/qualified-paths-evidence.json")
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
