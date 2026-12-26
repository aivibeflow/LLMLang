"""Check raw captures against the pinned authoring inputs and direct semantics."""
import copy
import hashlib
import json
from pathlib import Path
import sys

from exercise import fixture


def canonical(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def audit(folder):
    def load(name):
        return json.loads((folder / (name + ".json")).read_bytes())

    development = folder.name == "development"
    work = load("authored")
    source = load("input")
    ids = work["identities"]
    assert canonical(source["operations"]) == canonical(fixture(folder.name))
    assert source["workspace_id"] == work["workspace_id"]
    assert load("request") == {"workspace_id": work["workspace_id"], "expected_revision": work["revision"]}
    receipt = load("receipt")
    original, = receipt["rows"]
    assert original["struct_impl_hash"] == ids["outer"]
    assert original["status"] == "VERIFIED"
    # In the development case, false forces amount < 1, while amount >= 0.
    # In both prospective layouts, !left.active forces the unsigned left
    # value to zero, hence right = 0 + 2 and right.active is true.
    expected = ({"part": {"amount": 0, "active": False}} if development else
                {"left": {"amount": 0, "active": False}, "right": {"amount": 2, "active": True}})
    assert canonical(original["witness"]) == canonical(expected)
    paths = [[], [], ["part"], ["part"]] if development else [[], [], ["left"], ["right"]]
    rules = original["rules"]
    assert [r["component_path"] for r in rules] == paths
    for rule, path in zip(rules, paths):
        assert rule["struct_impl_hash"] == ids["leaf" if path else "outer"]
        assert rule["contract_hash"] == ids["leaf_rule" if path else "root_rule"]
    if not development:
        assert rules[2]["rule_hash"] == rules[3]["rule_hash"]
    edits = ({"development": [("witness/part/active", True)]} if development else {
        "flip": [("witness/right/active", False)],
        "swap": [("witness/right", expected["left"]), ("witness/left", expected["right"])],
        "sort": [("witness/left/amount", False)],
        "range": [("witness/left/amount", -1), ("witness/right/amount", 1)],
        "missing": [("witness/right/active", None)],
        "extra": [("witness/other", 0)],
        "origin": [("rules/3/component_path", ["left"])],
        "rule": [("rules/0/rule_hash", rules[3]["rule_hash"])],
        "root": [("struct_impl_hash", ids["leaf"])],
        "duplicate": [],
    })
    for name in ["fresh", "warm", *edits, "restored"]:
        rows = [copy.deepcopy(original)]
        if name == "duplicate":
            rows.append(original)
        for path, value in edits.get(name, []):
            *parts, key = path.split("/")
            node = rows[0]
            for part in parts:
                node = node[int(part)] if isinstance(node, list) else node[part]
            if value is None:
                del node[key]
            else:
                node[key] = value
        data = load(name + "-input") if name in edits else receipt
        assert canonical(data["rows"]) == canonical(rows)
        assert data["digest"] == hashlib.sha256(canonical([receipt["key"], rows])).hexdigest()
        raw = load(name)
        assert (raw["workspace_id"], raw["revision"]) == (work["workspace_id"], work["revision"])
        result = raw["report"]
        report = result["report"]
        row, = report["state_composition_checks"]
        assert result["ok"] is (name not in edits)
        assert report["reused_state_checks"] == (2 if name in edits else 0 if name == "fresh" else 3)
        if name in edits:
            assert row == {"status": "UNKNOWN", "struct_impl_hash": ids["outer"],
                           "reason": "joint state model replay failed or exceeded its budget"}
        else:
            assert canonical(row) == canonical(original)
    print(folder.name, "checked", len(edits) + 3, "responses")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("requires Python assertions")
    base = Path(sys.argv[1])
    for label in (["development"] if sys.argv[2:] == ["--development"] else ["embedded", "parent"]):
        audit(base / label)
