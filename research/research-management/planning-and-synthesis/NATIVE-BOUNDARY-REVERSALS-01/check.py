"""Recheck exact reversal witnesses across selected research boundaries."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
DIRECT = json.loads((HERE / "direct-inputs.json").read_bytes())
BASE = PROTOCOL["baseline"]


def read(path):
    """Read an immutable observation and repository blob identity."""
    raw = subprocess.check_output(["git", "show", f"{BASE}:{path}"])
    blob = subprocess.check_output(["git", "rev-parse", f"{BASE}:{path}"], text=True).strip()
    return raw, {"path": path, "blob": blob, "sha256": sha256(raw).hexdigest()}


def compare_descriptor(raw, prior):
    """Test whether same status and bytes determine two descriptor cursors."""
    cases = Counter()
    lanes = raw["lanes"]
    modes = {row["profile"] for row in lanes}
    assert len(lanes) == 8 and len(modes) == 4

    def cursors(row):
        result = {event[1]: event[3] for event in row["events"] if event[0] == 5}
        assert len(result) == 2
        return result

    def next_byte(row):
        results = [event[4] for event in row["events"] if event[:4] == [6, 0, 0, 1]]
        assert len(results) == 1
        return results[0]

    for lane in lanes:
        cases["normal"] += len(lane["cases"])
        reference = lane["cases"]["replace-middle"]
        assert cursors(reference) == {0: 2, 1: 4} and next_byte(reference) == ord("c")
        assert len(lane["mutations"]) == 2
        for changed in lane["mutations"].values():
            assert changed["file"] == reference["file"] and changed["status"] == reference["status"]
            assert cursors(changed) == {0: 5, 1: 4} and next_byte(changed) == ord("f")
            cases["scalar_equal_controls"] += 1
            cases["same_cursor_controls"] += cursors(changed) == cursors(reference)
        cases["missing_imports"] += lane["missing_import"] is not None
    assert cases["normal"] == prior["checks"]["ordinary_cases"] == 56
    assert cases["scalar_equal_controls"] == prior["checks"]["cursor_controls_refused"] == 16
    assert cases["missing_imports"] == prior["checks"]["missing_imports_refused"] == 2
    return {"counts": cases, "profiles": sorted(modes), "optimizations": sorted({row["optimization"] for row in lanes})}


def compare_occurrences(raw, prior):
    """Count separate return/state and ordered-effect differences directly."""
    data = raw["modes"]["with_ir"]["native"]
    assert data == raw["modes"]["link_only"]["native"]
    observations = {}
    for key, rows in data.items():
        decoded = {tuple(row["input"]): row["observation"] for row in rows}
        assert set(decoded) == set(product(range(3), repeat=3)) and len(decoded) == len(rows)
        observations[key] = decoded
    result = {}
    for name, rows in observations.items():
        scalar = effects = 0
        for key, value in rows.items():
            reference = observations["preserving"][key]
            scalar += (value["returned"], value["cell"]) != (reference["returned"], reference["cell"])
            effects += value["effects"] != reference["effects"]
        result[name] = {"scalar_mismatches": scalar, "ordered_observation_mismatches": effects}
    assert result == prior["outcomes"]
    return {"inputs_per_export": 27, "result": result}


def compare_action_and_archive(raw, prior, cache):
    """Distinguish distributable bytes, observed consumer parity and cache authorization."""
    warm, fresh = (raw["routes"][route] for route in ("warm_edited", "fresh_edited"))
    warm_meta, fresh_meta = (raw["headers"][route] for route in ("warm_edited", "fresh_edited"))
    assert warm["sha256"] != fresh["sha256"]
    assert warm_meta["crate_hash"] == fresh_meta["crate_hash"] != raw["headers"]["warm_base"]["crate_hash"]
    results = Counter(row["exit"] == 0 for row in raw["cases"].values())
    assert results[True] == prior["positive_cases"] and results[False] == len(prior["refusals"])
    choices = cache["routes"]
    assert len({item["http_action_digest"] for item in choices.values()}) == len(choices) == 4
    assert len({item["input_root_digest"] for item in choices.values()}) == 4
    assert cache["authority_get_status"] == {"retained_reader": 200, "revoked": 401}
    assert cache["fresh_reader_hits"] == cache["local_producer_cache_misses"] == 4
    return {"native_archive_bytes_equal": False,
            "native_archive_difference_bytes": warm["bytes"] - fresh["bytes"],
            "same_tested_crate_identity": True, "consumer_passes": results[True], "consumer_refusals": results[False],
            "loopback_cache_hits": cache["fresh_reader_hits"], "loopback_distinct_action_keys": len(choices),
            "loopback_authority": cache["authority_get_status"]}


def compare_workspaces(readback, apply):
    """Keep separately observed exact imports and caller publication refusals separate."""
    assert readback["counts"]["git_to_spg_matches"] == 16
    assert readback["counts"]["stale_refusals"] == 4
    assert apply["stale_commit_refusals"] == apply["unverified_current_commit_refusals"] == 2
    assert apply["schema_controls"] == apply["exact_sibling_publications"] == 2
    return {"git_snapshot_readback": readback["counts"], "caller_publication": apply,
            "verified_joint_transaction": None}


def compare_policies(migration, mixed):
    """Separate checked scoped evidence from qualification of mandatory workloads."""
    assert len(migration["rows"]) == migration["required_graph"]["managed_provisioning_instances"] == 8
    assert migration["qualified_whole_managed_groups"] == 0
    row = migration["authoring_prefix_matched_route"]
    assert (row["restricted_first_status"], row["managed_first_status"]) == ("ERROR", "PARTIALLY_VERIFIED")
    assert row["same_conditional_syscall_rows"] == 6
    assert mixed["automatic_export_hole_steps"] == [2, 2]
    assert mixed["detached"]["original"]["checker_stdout"] == "valid"
    assert mixed["detached"]["lower_omitted"]["checker_stdout"] == "invalid"
    return {"mandatory_managed_groups": len(migration["rows"]),
            "whole_replacements_qualified": migration["qualified_whole_managed_groups"],
            "same_conditional_prefix_rows": row["same_conditional_syscall_rows"],
            "restricted_then_managed": [row["restricted_first_status"], row["managed_first_status"]],
            "automatic_holes": mixed["automatic_export_hole_steps"],
            "pinned_certificate": "valid", "same_proof_omitting_lower_premise": "invalid"}


if __name__ == "__main__":
    docs = [read(path) for path in PROTOCOL["sources"] + DIRECT["sources"]]
    recommendations = docs[0][0].decode().splitlines()
    links = {}
    for question in PROTOCOL["questions"]:
        found = [(i, row) for i, row in enumerate(recommendations, 1) if row.startswith(f"| **{question}**")]
        assert len(found) == 1
        links[question] = {"line": found[0][0], "row_sha256": sha256(found[0][1].encode()).hexdigest()}
    a, b, c, d, e, f, g, h, i, j, k = (json.loads(raw) for raw, _ in docs[1:])
    result = {"baseline": BASE, "pins": [record for _, record in docs], "recommendation_rows": links,
              "descriptor": compare_descriptor(a, b), "lowering": compare_occurrences(j, c),
              "cache_and_consumer": compare_action_and_archive(k, d, e), "workspace": compare_workspaces(f, g),
              "verification": compare_policies(h, i)}
    print(json.dumps(result, sort_keys=True, indent=2))
