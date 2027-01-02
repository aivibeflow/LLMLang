"""Audit recorded Git and semantic identities separately from the live runner."""

from collections import Counter
import json
from pathlib import Path
import re


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
ROUTES = ("http", "mcp-stdio")
COUNTS = Counter()
MODES = Counter()


for number, bodies in BODIES.items():
    data = json.loads((HERE / f"evidence-{number}.json").read_text())
    assert str(data["fixture"]) == number and data["binary"] == PROTOCOL["server_sha256"]
    assert data["baseline"] == PROTOCOL["baseline"] and data["mcp_sdk"] == PROTOCOL["mcp_sdk"]
    assert set(data["routes"]) == set(ROUTES)
    assert data["routes"][ROUTES[0]] == data["routes"][ROUTES[1]]
    for route in ROUTES:
        COUNTS["route_fixture_sequences"] += 1
        sample = data["routes"][route]
        old = sample["checkout_old"]
        fresh = sample["checkout_fresh"]
        assert old["head"] != fresh["head"] and old["tree"] != fresh["tree"]
        for tree in (old, fresh):
            assert tree["status"] == ""
            for name, info in tree["files"].items():
                assert name.split("/", 1)[0] in ("consumer", "dependency")
                assert re.fullmatch(r"[0-9a-f]{40}", info["oid"])
                assert re.fullmatch(r"[0-9a-f]{64}", info["sha256"])
                assert (int(info["mode"], 8) & 0o100 != 0) == (info["git_mode"] == "100755")
                MODES[info["mode"]] += 1
                COUNTS["tracked_blob_observations"] += 1
        assert old["files"].keys() == fresh["files"].keys()
        for name in ("consumer", "dependency"):
            old_source = sample["imported"][name]
            new_source = sample["refreshed"][name]
            assert old_source["spg"] == sample["old_after_restart"][name]
            assert old_source["git_source"]["snapshot"] != new_source["git_source"]["snapshot"]
            for phase, observed in (("old", old_source), ("fresh", new_source)):
                spg, git = observed["spg"], observed["git_source"]
                body = bodies[f"{name}_{phase}"]["canonicalBody"]
                assert spg["helper"] == git["helper"] == body and spg["main"] == git["main"]
                version = "1.0.0" if phase == "old" else "2.0.0"
                pins = {"dependency": version} if name == "consumer" else {}
                assert spg["manifest"]["dependencies"] == git["dependencies"] == pins
                assert {"name": name, "version": version, "snapshot_id": git["snapshot"]} in sample["catalog_entries"]
                COUNTS["git_to_spg_matches"] += 1
        initial = sample["workspaces_before"]
        assert initial == sample["workspaces_after"]
        assert initial["edited"]["base"] == initial["sibling"]["base"]
        assert initial["edited"]["revision"] == 1 and initial["sibling"]["revision"] == 0
        assert initial["edited"]["spg"]["helper"] == bodies["local_edit"]["canonicalBody"]
        assert initial["sibling"]["spg"]["helper"] == bodies["consumer_old"]["canonicalBody"]
        assert {branch["spg"]["manifest"]["dependencies"]["dependency"] for branch in initial.values()} == {"1.0.0"}
        assert sample["stale"]["code"] == "StaleRevision"
        assert sample["old_endpoint_mode"] == sample["new_endpoint_mode"] == "0600"
        COUNTS["workspace_retention_matches"] += 2
        COUNTS["stale_refusals"] += 1
        COUNTS["endpoint_mode_observations"] += 2

print(json.dumps({"counts": COUNTS, "filesystem_modes": MODES}, indent=2, sort_keys=True))
