"""Replay the proof joins from retained audit, mapping and verification records."""
import copy
import gzip
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from proof_workload import ensure_proof, pair_projection


def schedule():
    for n in (10, 100):
        for proof in (False, True, True, False, False, True):
            yield n, proof


def check_arm(row, n, proof, tools):
    t, p = row["timings"], row["package"]
    assert t["n"] == p["n"] == n and t["seed"] == 0
    assert t["converted_version_hash"] == p["version_hash"]
    assert p["table_rows"]["functions"] == n+1
    assert ("functional_proof" in t) == ("proof_audit" in p) == proof
    stages = "server_open authoring_create authoring_apply verification verification2 authoring_commit migration migrated_load".split()
    first = "build rebuild graph closure hash publish resolve".split()
    stages += first + [s+"2" for s in first]
    assert [m["stage"] for m in row["markers"]] == stages
    assert set(stages) == t["stages_ns"].keys() == t["heap_bytes"].keys()
    end = 0
    for marker in row["markers"]:
        key = marker["stage"]
        assert end <= marker["start_ns"]
        end = marker["end_ns"]
        assert 0 < t["stages_ns"][key] <= end - marker["start_ns"]
        start, peak = t["heap_bytes"][key]
        assert 0 <= start <= peak
    assert [r["operation"] for r in row["cache"]] == ["verify_workspace"]*2 + ["commit_workspace", "build_verification"]
    if proof:
        ensure_proof(t, p, bytes.fromhex(row["mapping_hex"]), n, tools)
        for body in p["proof_audit"]["body_checks"].values():
            assert body["seeded_value"] >= -1


def replay(data):
    assert __debug__ and "failure" not in data
    projections = {}
    for (n, proof), row in zip(schedule(), data["rows"], strict=True):
        check_arm(row, n, proof, data["tools"])
        assert row["timings"]["revision"] == data["base"]
        projection = pair_projection(row) if proof else row["package"]
        assert projections.setdefault((n, proof), projection) == projection
    controls = data["controls"]
    for shape in ("wide", "chain"):
        assert [entry["n"] for entry in controls[shape]] == [100, 1000, 5000]
    assert [(x["saved"]["functions"], x["rejected"]["functions"]) for x in controls["boundary"]] == [
        (7820, 7821), (15877, 15878), (7820, 7820)]
    for x in controls["boundary"]:
        assert x["saved"]["raw_bytes"] <= 2**20 < x["rejected"]["raw_bytes"]
    x = controls["boundary"][-1]
    assert (x["saved"]["raw_bytes"], x["rejected"]["raw_bytes"]) == (2**20, 2**20+1)


def negatives(data):
    for fault in ("omit", "duplicate", "stale", "subject", "verdict", "mapping"):
        changed = copy.deepcopy(data)
        row = changed["rows"][1]
        proof = row["timings"]["functional_proof"]
        checks = proof["checks"]
        first, second = list(checks)[:2]
        if fault == "omit":
            del checks[first]
        elif fault == "duplicate":
            checks[first] = checks[second]
        elif fault == "stale":
            proof["boogie_source_sha256"] = "0"*64
        elif fault == "subject":
            row["package"]["version_hash"] = "0"*64
        elif fault == "verdict":
            checks[first]["body"] = "failed"
        else:
            row["mapping_hex"] += "00"
        try:
            replay(changed)
        except (ValueError, AssertionError):
            continue
        raise RuntimeError("accepted " + fault)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    with gzip.open(sys.argv[1]) as stream:
        data = json.load(stream)
    replay(data)
    negatives(data)
    print("12 arms and controls passed, six mutations rejected")
