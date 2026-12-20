"""Derive restored action identity, dependency differences and authority from raw evidence."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ORACLE = json.loads((HERE / "inputs.json").read_bytes())["oracle"]
CHANGES = {"header": "choice.h", "registry": "registry.txt", "tool": "tool.json"}


def encode(value):
    """Encode stable named action fields independently of the Bazel Action protobuf."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def inputs(route):
    """Read all exact project and Bazel-provided input digests."""
    return {value["path"]: value["digest"] for value in route["spawn"]["inputs"]}


def action(name, case):
    """Validate actual Action identity and exact published and restored records."""
    writer, reader, clean = (case[key] for key in ("writer", "reader", "clean"))
    assert writer["exit"] == reader["exit"] == 0
    assert not writer["spawn"]["cacheHit"] and reader["spawn"]["cacheHit"]
    before, after = writer["spawn"], reader["spawn"]
    for key in ("commandArgs", "actualOutputs"):
        assert before[key] == after[key]
    assert inputs(writer) == inputs(reader)
    desired = ORACLE[name]
    native = [value + desired["order_weight"] + desired["header_bias"] for value in ORACLE["input_values"]]
    assert reader["probe"] == clean["probe"] == native
    evidence = case["actual_action"]
    key = evidence["key"]
    assert sha256(bytes.fromhex(evidence["action_hex"])).hexdigest() == key
    context = evidence["encoding"]
    assert all(row["key"] == key for route in (writer, reader) for row in route["cache_requests"] if row["kind"] == "ac")
    http = [{(entry["method"], entry["status"]) for entry in row["cache_requests"] if entry["kind"] == "ac"}
            for row in (writer, reader)]
    assert {("GET", 404), ("PUT", 200)} <= http[0] and ("GET", 200) in http[1]
    assert sha256(encode({"inputs": inputs(writer), "commands": before["commandArgs"]})).hexdigest() == case["named_candidate_key"]
    assert clean["source_discovery"]["project_reads"] == clean["receipt"]["discovered_project_inputs"] == ["action.c", "choice.h"]
    assert clean["source_discovery"]["observed_host_files"]
    object_digest, = [row["digest"]["hash"] for row in after["actualOutputs"] if row["path"].endswith("/choice.o")]
    assert object_digest == clean["receipt"]["object"]["sha256"]
    refs = evidence["dependencies"]
    assert refs["Directory"]["status"] == 404 and refs["Command"]["status"] == 200
    assert refs["Directory"]["digest"] == context["inputRootDigest"]["hash"]
    assert refs["Command"]["digest"] == context["commandDigest"]["hash"]
    assert refs["Command"]["decoded"]["arguments"] == before["commandArgs"]
    return {"http_action_digest": key, "named_input_digest": case["named_candidate_key"],
            "command_digest": refs["Command"]["digest"], "input_root_digest": refs["Directory"]["digest"],
            "distinct_observed_host_files": len(clean["source_discovery"]["observed_host_files"]),
            "object": clean["receipt"]["object"], "probe": native}


def summarize(raw):
    """Report the exact finite action cohort and observed authority dispositions."""
    cases = raw["cases"]
    results = {name: action(name, row) for name, row in cases.items()}
    baseline = cases["baseline"]["writer"]
    for name, edited in CHANGES.items():
        changed = cases[name]["writer"]
        assert changed["spawn"]["commandArgs"] == baseline["spawn"]["commandArgs"]
        difference = {path for path, digest in inputs(baseline).items() if inputs(changed)[path] != digest}
        assert difference == {edited}
        results[name]["only_changed_declared_input"] = edited
        results[name]["projection_omitting_changed_input_aliases_baseline"] = True
    for key in ("http_action_digest", "named_input_digest", "input_root_digest"):
        assert len({row[key] for row in results.values()}) == len(cases)
    assert len({row["command_digest"] for row in results.values()}) == 1
    for name in ("header", "registry"):
        assert results[name]["object"] != results["baseline"]["object"]
        assert results[name]["probe"] != results["baseline"]["probe"]
    assert results["tool"]["probe"] == results["baseline"]["probe"]
    authority = raw["authority"]
    assert authority["direct_ac_status"] == {"retained_reader": 200, "revoked": 401}
    assert authority["retained_reader"]["spawn"]["cacheHit"]
    revoked = authority["revoked"]
    assert revoked["exit"] or not revoked["spawn"]["cacheHit"]
    return {"routes": results, "local_producer_cache_misses": len(results), "fresh_reader_hits": len(results),
            "revoked_client": "local fallback" if revoked["exit"] == 0 else "refusal",
            "revoked_client_exit": revoked["exit"], "retained_reader_cache_hit": True,
            "authority_get_status": authority["direct_ac_status"],
            "complete_ordinary_toolchain_remote_authority": "open"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path, nargs="?", default=HERE / "replay.json")
    args = parser.parse_args()
    result = summarize(json.loads(args.evidence.read_bytes()))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
