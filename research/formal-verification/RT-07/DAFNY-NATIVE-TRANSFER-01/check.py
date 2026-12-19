"""Recalculate the five-case Dafny comparison from proof, source and native receipts."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FIXTURES = {
    "Dafny": "DAFNY-ACCEPTANCE-01",
    "P01-overlap": "DAFNY-P01-OVERLAP-01",
    "P01-snapshot": "DAFNY-P01-SNAPSHOT-FAULT-01",
    "P02": "DAFNY-P02-NATIVE-SEARCH-01",
    "P03": "DAFNY-P03-NATIVE-SORT-01",
    "P04": "DAFNY-P04-NATIVE-LINK-01",
    "P05": "DAFNY-P05-NATIVE-TREE-01",
}


def read(name):
    """Read the named source receipt and validate all declared source files."""
    folder = HERE.parent / FIXTURES[name]
    file = folder / "evidence.json"
    content = file.read_bytes()
    obj = json.loads(content)
    for label, expected in (obj.get("source_sha256") or obj["sources"]).items():
        local = folder / label if name == "Dafny" else ROOT / label
        assert sha256(local.read_bytes()).hexdigest() == expected, local
    return obj, sha256(content).hexdigest()


def check_dafny(doc):
    """Recalculate original reference, mutation, and proof-guidance outcomes."""
    counts = Counter()
    for observation in doc["observations"]:
        variant = observation["variant"]
        outcome = "refuted" if observation["errors"] else "verified"
        assert (outcome == "refuted") == (variant == "fault")
        assert observation["exit"] == (4 if outcome == "refuted" else 0)
        if observation["case"] == "all":
            assert observation["verified"] == 149
        counts[variant] += 1
        counts[outcome] += 1
    assert counts["verified"] == 16 and counts["refuted"] == 10
    return {"observations": len(doc["observations"]), "counts": counts,
            "removed_guidance_by_case": {case: len(hints) for case, hints in doc["removed_guidance"].items()}}


def compare_variants(name, data):
    """Read both observed optimization levels and the scoped Toolchain disposition."""
    selected = data.get("variants") or data.get("runs") or data["cases"]
    result = {}
    for variant, row in selected.items():
        subject = row["subject"]
        assert (subject.get("status") or subject["verdict"]) == "ASSUMPTIONS_RECORDED"
        native = row["native"]
        assert set(native) == {"0", "3"} and native["0"] == native["3"]
        summary = native["0"]
        if "counts" in summary:
            count = summary["counts"].get("cases") or summary["counts"]["executions"]
        else:
            count = summary.get("cases") or summary.get("executions") or 0
        result[variant] = {"cases_per_optimization": count, "projection": summary}
    assert "reference" in result, name
    return result


def main():
    """Check source bindings, replay counts and same-mechanism failure witnesses."""
    raw, sources, candidates = {}, {}, {}
    for key in FIXTURES:
        raw[key], sources[key] = read(key)
        if key != "Dafny":
            candidates[key] = compare_variants(key, raw[key])
    dafny = raw["Dafny"]["manual_source_witnesses"]
    p01 = candidates["P01-snapshot"]["shifted"]["projection"]["dafny_input"]
    assert p01["expected"][:-1] == dafny["P01"]["correct"]
    assert p01["observed"][:-1] == dafny["P01"]["fault"]
    p02 = candidates["P02"]["stalled_lower"]["projection"]
    assert p02["termination"] == "deadline-after-native-entry"
    assert p02["values"] == dafny["P02"]["input"]["a"] and p02["key"] == dafny["P02"]["input"]["key"]
    p03 = candidates["P03"]["duplicate_write"]["projection"]["counts"]
    assert p03["complete_multiplicity_failures"] == 8697
    p04 = candidates["P04"]["unilateral"]["projection"]["counts"]
    assert p04["reciprocity_failures"] == p04["cases"]
    p05 = candidates["P05"]["wrong_child"]["projection"]["first_wrong_count"]
    assert p05["expected"] == dafny["P05"]["correct"] and p05["observed"] == dafny["P05"]["fault"]
    count = 2 * sum(variant["cases_per_optimization"]
                    for case in candidates.values() for variant in case.values())
    assert count == 468468
    print(json.dumps({"receipt_sha256": sources, "dafny": check_dafny(raw["Dafny"]),
                      "native": candidates, "native_enumerated_calls": count,
                      "native_extra_controls": {"empty_null_copy": 8, "stalled_search": 2}}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
