"""Independently recompute exact action-key and complete-result recovery claims."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re


def checked(raw):
    """Compare logical result identity independent of the service's fresh storage suffix."""
    action = bytes.fromhex(raw["exact_reapi_action_hex"])
    result = bytes.fromhex(raw["exact_reapi_result_hex"])
    assert sha256(action).hexdigest() == raw["input_identity"]["Action"]["sha256"]
    assert len(action) == raw["input_identity"]["Action"]["bytes"]
    assert sha256(result).hexdigest() == raw["action_result_sha256"]
    target = raw["output_identity"]["choice.o"]
    stored = raw["removed_blob_storage_path"]
    assert re.fullmatch(rf"cas\.v2/{target['sha256'][:2]}/{target['sha256']}-{target['bytes']}-[0-9]+", stored)
    expected_results = [37 if value < 0 else 81 for value in raw["probe_inputs"]]
    assert expected_results == raw["native_expected_outputs"]
    assert raw["clean_compiler_outputs_match"] and raw["original_backup_unchanged"]
    observed = raw["cases"]
    assert len(observed) == 4 and raw["origin_initial_action_status"] == 404
    complete = [name for name, row in observed.items() if row["reusable"]]
    assert set(complete) == {"origin", "independent_complete_backup", "repaired_via_ordinary_put"}
    for row in observed.values():
        assert row["input_hits"] == {role: 200 for role in raw["input_identity"]}
        assert row["output_status"]["choice.h"] == 200
        expected_status = 200 if row["reusable"] else 404
        assert row["action_status"] == row["output_status"]["choice.o"] == expected_status
    for label in ("independent_complete_backup", "repaired_via_ordinary_put"):
        assert observed[label]["native_outputs"] == expected_results
    repaired = observed["repaired_via_ordinary_put"]
    assert repaired["action_after_blob_only"] == 200 and repaired["action_rewrite"] is None
    # These eight files are seven distinct CAS objects plus one result record. The
    # header counts once when it is both an action input and a delivered output.
    cached = {item["sha256"] for group in ("input_identity", "output_identity") for item in raw[group].values()}
    assert raw["original_file_count"] == len(cached) + 1 == 8
    normalized = {name: value for name, value in raw.items() if name != "removed_blob_storage_path"}
    return normalized | {"removed_blob_sha256": target["sha256"], "cached_content_objects": len(cached),
                         "qualified_result_cases": len(complete)}


def main():
    """Require the two independent executions to agree on all logical observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    a, b = [checked(json.loads(path.read_text())) for path in (args.first, args.second)]
    assert a == b
    print(json.dumps(a, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
