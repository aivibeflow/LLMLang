"""Independently check decoded artifacts and the exact v1/v2 negative control."""

from hashlib import sha256
import json
from pathlib import Path
import re
import sys


def main(path):
    """Recompute root, dependency and item comparisons from the exact stdout."""
    receipt = json.loads(path.read_bytes())
    output = receipt["decoded"]
    base, warm, fresh = (output[route] for route in ("warm_base", "warm_edited", "fresh_edited"))

    for recorded in output.values():
        for section in recorded.values():
            stdout = section["stdout"]
            assert section["sha256"] == sha256(stdout.encode()).hexdigest()
            assert section["lines"] == len(stdout.splitlines())
    assert set(warm) == set(fresh) == set(base) == {"root", "items", "features", "lang_items", "all"}
    assert all(warm[key]["stdout"] == fresh[key]["stdout"] for key in warm)

    dependency_marker = "=External Dependencies="
    root_before, root_after = (row["root"]["stdout"].splitlines() for row in (base, warm))
    assert len(root_before) == len(root_after)
    changed_root = [[a, b] for a, b in zip(root_before, root_after, strict=True) if a != b]
    assert len(changed_root) == 1 and all(line.startswith("hash ") for line in changed_root[0])
    deps = [line for line in root_after[root_after.index(dependency_marker) + 1:] if re.match(r"^\d+ ", line)]

    item_before, item_after = (row["items"]["stdout"].splitlines() for row in (base, warm))
    assert len(item_before) == len(item_after)
    changed_items = [[a, b] for a, b in zip(item_before, item_after, strict=True) if a != b]
    assert len(changed_items) == 6
    assert sum(" Fn " in pair[1] for pair in changed_items) == 3
    assert sum(" Struct " in pair[1] for pair in changed_items) == 3
    assert base["features"] == warm["features"] and base["lang_items"] == warm["lang_items"]
    root_meta_warm, root_meta_fresh = (receipt["headers"][label] for label in ("warm_edited", "fresh_edited"))
    assert root_meta_warm["sha256"] != root_meta_fresh["sha256"]
    assert root_meta_warm["crate_hash"] == root_meta_fresh["crate_hash"] == changed_root[0][1].split()[1]
    differences = {key: root_meta_warm[key] - root_meta_fresh[key] for key in ("bytes", "root_offset")}
    assert differences == {"bytes": 1792, "root_offset": 1791}
    assert receipt["archives"]["warm_edited"]["sha256"] != receipt["archives"]["fresh_edited"]["sha256"]
    print(json.dumps({"v2_exact_diagnostic_views": sorted(warm), "dependency_records": len(deps),
                      "diagnostic_lines_v2": {key: value["lines"] for key, value in warm.items()},
                      "v1_v2_root_change": changed_root, "v1_v2_item_changes": changed_items,
                      "warm_fresh_serialized_deltas": differences,
                      "remaining_unprinted_metadata": "unresolved"}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
