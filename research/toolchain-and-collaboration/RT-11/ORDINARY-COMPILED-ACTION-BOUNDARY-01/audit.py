"""Reconstruct the expected action relations, delivery identities and observed work."""

import argparse
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
FIXTURE = json.loads((HERE / "fixture.json").read_bytes())
BASELINE = "0bbc76a77fbe5ed0aae50bbfc78520784130edfa"
FIRST = ("warm_baseline", "warm_consumed", "clean_consumed", "warm_unconsumed",
         "clean_unconsumed", "warm_exact_repeat")
SECOND = ("warm_baseline", "clean_consumed", "warm_consumed", "clean_unconsumed",
          "warm_unconsumed", "warm_exact_repeat")
EXPECTED_VERSION = dict(zip(FIRST, "122333", strict=True))


def digest(data):
    return sha256(data).hexdigest()


def regular_outputs(row):
    return {role: (item["sha256"], item["bytes"]) for role, item in row["files"].items()}


def body_rows(tables):
    return {row["implHash"]: row["canonicalBody"] for row in tables["functions"]}


def source_id(row):
    source, = row["sources"]
    assert source["samples"] >= 2 and source["relative_path"].endswith("/package.rs")
    encoded = source["text"].encode()
    assert source["sha256"] == digest(encoded)
    return source["sha256"]


def declared_edge(cohort, version):
    row = cohort[version]
    provider, consumer = row["provider_tables"], row["consumer_tables"]
    ids = row["ids"]
    edge = (row["caller"], ids["supply"], ids["required"])
    authored_body = FIXTURE["consumerBody"]["canonicalBody"].replace("{implementation}", ids["supply"]).replace(
        "{requiredContract}", ids["required"])
    assert row["verified"]["status"] == "VERIFIED" and row["verified"]["source"] == authored_body
    assert body_rows(consumer) == {row["caller"]: authored_body}
    assert body_rows(provider) == {ids["supply"]: FIXTURE["providerBody"]["canonicalBody"]}
    assert {record["contractHash"] for record in provider["contracts"]} == {
        ids["provided"], ids["required"], ids["unused"]}
    assert consumer["manifest"]["dependencies"] == {FIXTURE["provider"]: version}
    for role, tables in (("provider", provider), ("consumer", consumer)):
        record = row[role]
        assert record["snapshot_id"] == tables["package"]["snapshot_id"]
        assert tables["package"]["selection"]["version"] == record["version"] == version
    binding, = consumer["bindings"]
    assert binding["implHash"] == edge[0] and binding["interfaceHash"] == row["interface"]
    assert row["verified"]["edge"] == dict(zip(
        ("caller_impl_hash", "callee_impl_hash", "required_contract_hash"), edge, strict=True))
    return edge


def action_oracle(cohort):
    """Derive finite action relations using exact published call edges and fixed delivery scope."""
    edges = {version: declared_edge(cohort, version) for version in "123"}
    assert edges["1"][0] != edges["2"][0] and edges["1"][2] != edges["2"][2]
    assert edges["1"][1] == edges["2"][1] and edges["2"] == edges["3"]
    for field in ("api", "provided", "supply"):
        assert len({row["ids"][field] for row in cohort.values()}) == 1
    assert len({row["interface"] for row in cohort.values()}) == 1
    assert cohort["1"]["ids"]["unused"] == cohort["2"]["ids"]["unused"] != cohort["3"]["ids"]["unused"]
    assert [op["op"] for op in cohort["3"]["authoring_operations"]] == ["set_version", "pin_dependency"]
    assert len({row["provider"]["snapshot_id"] for row in cohort.values()}) == 3
    assert len({row["consumer"]["snapshot_id"] for row in cohort.values()}) == 3
    return {
        "warm_baseline": "no incumbent",
        "warm_consumed": "invalidate consumed action",
        "clean_consumed": "no incumbent",
        "warm_unconsumed": "same projected action; different snapshot",
        "clean_unconsumed": "no incumbent",
        "warm_exact_repeat": "exact request and incumbent deliverables",
    }


def inspect(rows, schedule, cohort):
    assert tuple(row["role"] for row in rows) == schedule
    slots = {row["role"]: row for row in rows}
    translations, outputs, measurements = {}, {}, {}
    for role, row in slots.items():
        version = EXPECTED_VERSION[role]
        subject = cohort[version]
        assert row["coordinate"] == version
        assert row["request"] == FIXTURE["build"] | {"snapshot_id": subject["consumer"]["snapshot_id"]}
        response = row["response"]
        assert response["snapshot_id"] == row["request"]["snapshot_id"]
        assert response["target"] == row["request"]["target"]
        assert response["verification_status"] == "unchecked"
        assert not {"runtime_provider", "debug_artifact", "native_imports"} & response.keys()
        compiler_records = [event for event in row["timing"]
                            if (event["category"], event["step"]) == ("compiler", "rustc")]
        stage, = compiler_records
        assert stage["status"] == "passed" and 0 < stage["elapsed_ns"] <= row["wall_ns"]
        assert row["proof"] == []
        assert row["probe"] == {"exit": 0, "stdout": "41\n", "stderr": ""}
        translations[role] = source_id(row)
        emitted = row["sources"][0]["text"]
        assert "llmlang_source_" + subject["caller"] in emitted
        assert "llmlang_source_" + subject["ids"]["supply"] in emitted
        assert subject["ids"]["unused"] not in emitted
        assert FIXTURE["symbol"] in row["header_text"]
        assert digest(row["header_text"].encode()) == row["files"]["header"]["sha256"]
        outputs[role] = regular_outputs(row)
        assert set(outputs[role]) == {"artifact", "header"}
        measurements[role] = {"build_ns": row["wall_ns"], "rustc_ns": stage["elapsed_ns"]}
    assert translations["warm_consumed"] == translations["clean_consumed"]
    assert translations["warm_unconsumed"] == translations["clean_unconsumed"]
    assert translations["warm_consumed"] == translations["warm_unconsumed"] == translations["warm_exact_repeat"]
    assert translations["warm_baseline"] != translations["warm_consumed"]
    assert len({tuple(sorted(items.items())) for items in outputs.values()}) == 1
    repeat, incumbent = slots["warm_exact_repeat"], slots["warm_unconsumed"]
    assert repeat["request"] == incumbent["request"] and repeat["file_paths"] == incumbent["file_paths"]
    assert repeat["prior_inodes"] == {role: item["inode"] for role, item in incumbent["files"].items()}
    assert all(repeat["files"][role]["inode"] != inode for role, inode in repeat["prior_inodes"].items())
    return translations, outputs["warm_consumed"], measurements


def analyze(raw):
    assert raw["baseline"] == BASELINE and raw["seed"] == "37" and "failure" not in raw
    assert set(raw["repetitions"]) == {"1", "2"} and set(raw["authored"]) == set("123")
    oracle = action_oracle(raw["authored"])
    first = inspect(raw["repetitions"]["1"], FIRST, raw["authored"])
    second = inspect(raw["repetitions"]["2"], SECOND, raw["authored"])
    assert first[:2] == second[:2]
    time_samples = {}
    for _, _, timing in (first, second):
        for role, measurements in timing.items():
            time_samples.setdefault(role, []).append(measurements)
    costs = {}
    for role, samples in time_samples.items():
        costs[role] = {
            key: {"samples_ns": values, "median_ns": median(values), "min_ns": min(values), "max_ns": max(values)}
            for key in ("build_ns", "rustc_ns") for values in ([item[key] for item in samples],)
        }
    return {"cells": sum(len(row) for row in raw["repetitions"].values()),
            "compiler_invocations": 12, "build_verification_events": 0,
            "native_action_admissions_observed": 0,
            "reference_predictions": oracle, "translations": first[0], "complete_deliverable_ids": first[1],
            "fresh_comparisons": 4, "exact_repeat_rebuilds": 2, "unconsumed_rebuilds": 2, "costs": costs}


def controls(raw):
    def omitted(rows):
        rows.pop()

    def stale(rows):
        rows[1]["sources"] = rows[0]["sources"]

    def false_skip(rows):
        rows[-1]["timing"] = []

    def changed_header(rows):
        rows[-1]["header_text"] = "different"

    for mutate in (omitted, stale, false_skip, changed_header):
        attempt = deepcopy(raw)
        mutate(attempt["repetitions"]["1"])
        try:
            analyze(attempt)
        except (AssertionError, ValueError):
            continue
        raise AssertionError(f"Accepted altered evidence from {mutate.__name__}")
    return 4


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    raw = json.loads(gzip.decompress(args.raw.read_bytes()))
    print(json.dumps(analyze(raw) | {"negative_controls": controls(raw)}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
