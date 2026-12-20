"""Resolve the frozen RT-13 adjacency stratum and recompute selected observations."""

from collections import Counter, defaultdict
import csv
import ctypes
from fractions import Fraction
from functools import cache
from hashlib import sha256
import io
from itertools import product
import json
import math
from pathlib import Path, PurePosixPath
from statistics import median, quantiles
import struct
import subprocess

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BASE = PLAN["baseline"]
QUEUE = PLAN["original_queue"]
LEDGER = PLAN["queue_ledger"]
RT00 = "research/research-management/RT-00"
RT13 = "research/compiler-and-translation/RT-13"
PROTOS = "research/compiler-and-translation/PROTOTYPES/LLVM-PRESERVATION-01"
URL = "https://github.com/aivibeflow/LLMLang/blob"
NAN = 0x7FF8000000000000


def git(*args, input=None):
    return subprocess.run(["git", *args], input=input, capture_output=True, check=True).stdout


@cache
def blob(path, revision=BASE):
    return git("show", f"{revision}:{path}")


def digest(raw):
    return sha256(raw).hexdigest()


@cache
def identified(path, revision=BASE):
    data = blob(path, revision)
    name = git("rev-parse", f"{revision}:{path}").decode().strip()
    assert name == git("hash-object", "--stdin", input=data).decode().strip()
    return {"path": path, "revision": revision, "blob": name, "sha256": digest(data)}


def read(path):
    return json.loads(blob(path))


def direct_rt13(path):
    return PurePosixPath(path).parent == PurePosixPath(RT13)


def lines(path, start, end, revision=BASE):
    text = blob(path, revision).decode().splitlines()
    assert 1 <= start <= end <= len(text)
    return "\n".join(text[start - 1:end])


def anchored(path, start, end, revision=BASE):
    return {**identified(path, revision), "lines": [start, end],
            "text": lines(path, start, end, revision),
            "url": f"{URL}/{revision}/{path}#L{start}-L{end}"}


def queue():
    raw_previous = f"{RT00}/LANGUAGE-ADJACENCY-01/evidence.json"
    previous = read(raw_previous)["adjacency"]
    paths = [f"{RT00}/SUPERSESSION-CONTRADICTION-01/{name}.jsonl" for name in ("pairs", "occurrences")]
    payloads = [blob(path, LEDGER) for path in paths]
    assert all(digest(data) == previous["input_digests"][key]
               for key, data in zip(("pairs", "occurrences"), payloads, strict=True))
    assert previous["frozen_queue"] == QUEUE and previous["ledger_commit"] == LEDGER
    pairs = list(map(json.loads, payloads[0].splitlines()))
    cues = {row["id"]: row for row in map(json.loads, payloads[1].splitlines())}
    pending = {i for i, row in enumerate(pairs, 1)
               if row["state"] == "pending" and row["cues"] == ["adjacency"]}
    scenario = read(f"{RT00}/SCENARIO-ADJACENCY-01/evidence.json")
    toolchain = read(f"{RT00}/TOOLCHAIN-ADJACENCY-01/evidence.json")["relations"]
    earlier = [set(map(int, scenario["reviews"])), {int(row["ordinal"]) for row in toolchain["rows"]},
               {row["ordinal"] for row in previous["reviewed"]}]
    assert [len(group) for group in earlier] == [83, 18, 24] and len(set.union(*earlier)) == 125
    assert len(pending) == 494 and set.union(*earlier) <= pending
    still_open = pending - set.union(*earlier)
    assert still_open == set(previous["retained_outside"])
    selector = [i for i in sorted(still_open) if all(map(direct_rt13, pairs[i - 1]["paths"]))]
    with (HERE / "review.tsv").open(newline="") as handle:
        reviews = list(csv.DictReader(handle, delimiter="\t"))
    assert [int(row["ordinal"]) for row in reviews] == selector
    result = []
    for entry in reviews:
        pair = pairs[int(entry["ordinal"]) - 1]
        endpoints = {}
        for side, path in zip(("left", "right"), pair["paths"], strict=True):
            start, stop = map(int, entry[f"{side}_lines"].split("-"))
            current = anchored(path, start, stop)
            assert current["text"].strip()
            endpoints[side] = {"current": current, "original": identified(path, QUEUE),
                               "changed": blob(path) != blob(path, QUEUE)}
        exact_cues = []
        for cue_id in pair["occurrences_by_signal"]["source_target"]:
            cue = cues[cue_id]
            path = cue["source"]
            assert path in pair["paths"]
            other, = set(pair["paths"]) - {path}
            assert other in {value[0] for value in cue["targets"]}
            precise = anchored(path, *cue["lines"], revision=QUEUE)
            assert digest(precise["text"].encode()) == cue["raw_block_sha256"]
            assert precise["blob"] == cue["blob"]
            exact_cues.append({"id": cue_id, **precise})
        assert exact_cues and entry["relation"] in ("refinement", "complement")
        result.append({"ordinal": int(entry["ordinal"]), "endpoints": endpoints, "frozen_cues": exact_cues,
                       **{key: entry[key] for key in ("relation", "affected_claim", "outstanding", "falsifier")}})
    return {"frozen_queue": QUEUE, "prior_adjacency": identified(raw_previous), "currently_resolved": result,
            "remaining_no_reading": sorted(still_open - set(selector))}


def distribution(values):
    cuts = quantiles(values, n=10, method="inclusive")
    return {"p10": cuts[0], "median": float(median(values)), "p90": cuts[-1], "n": len(values)}


def csv_rows(path):
    return list(csv.DictReader(io.StringIO(blob(path).decode())))


def time_receipts():
    fresh = f"{RT13}/JIT-FRESH-PROCESS-01/evidence"
    inner = f"{RT13}/JIT-MATERIALIZATION-01/evidence"
    reported = read(f"{fresh}/summary.json")
    crops, configs = defaultdict(list), {}
    for seed in (37, 75):
        prefix = f"{fresh}/run-{seed}"
        cfg, csv_path = read(f"{prefix}/config.json"), f"{prefix}/samples.csv"
        rows = csv_rows(csv_path)
        assert len(rows) == 120 and cfg["batches"] == 30 and cfg["oracle_rows_per_sample"] == 4
        assert cfg["deltas"]["nr_throttled"] == 0
        assert digest(blob(csv_path)) == reported["runs"][f"run-{seed}"]["samples_sha256"]
        assert len({(r["batch"], r["profile"]) for r in rows}) == len(rows)
        for row in rows:
            assert int(row["process_ns"]) > int(row["jit_ns"])
            crops[row["profile"]].append(row)
        configs[seed] = {"identity": identified(f"{prefix}/config.json"), "data": identified(csv_path),
                         "cpu": cfg["cpu_model"], "probe_executables": cfg["executables"],
                         "lowered_ir_sha256": cfg["lowered_ir_sha256"]}
    fresh_stats = {profile: {metric: distribution([int(row[metric]) for row in rows])
                             for metric in ("process_ns", "jit_ns", "child_peak_kib")}
                   for profile, rows in crops.items()}
    for profile, values in fresh_stats.items():
        for metric, stat in values.items():
            assert all(math.isclose(stat[key], value) for key, value in reported["profiles"][profile][metric].items())
    output = {}
    for family, seeds in (("builds-paused", (20261125, 31261125)), ("concurrent", (20261124, 31261124))):
        summary = read(f"{inner}/{family}/summary.json")
        cohorts = defaultdict(list)
        histories = []
        for seed in seeds:
            prefix = f"{inner}/{family}/run-{seed}"
            cfg, csv_path = read(f"{prefix}/config.json"), f"{prefix}/samples.csv"
            rows = csv_rows(csv_path)
            assert len(rows) == 24 * 31 * 4 and len({(r["batch"], r["profile"], r["sample"]) for r in rows}) == len(rows)
            delta = cfg["cgroup_counter_delta"]["nr_throttled"]
            assert (delta == 0) == (family == "builds-paused")
            assert cfg["source_inputs_sha256"]["checked_add.ll"] == configs[37]["lowered_ir_sha256"]
            assert cfg["source_inputs_sha256"]["checked_add.ll"] == configs[75]["lowered_ir_sha256"]
            assert cfg["cpu_model"] != configs[37]["cpu"]
            assert cfg["probe_sha256"]["orc"] != configs[37]["probe_executables"]["llvm-orc"]["sha256"]
            assert cfg["probe_sha256"]["cranelift"] != configs[75]["probe_executables"]["cranelift"]["sha256"]
            for row in rows:
                key = "first" if row["sample"] == "0" else "subsequent"
                cohorts[row["profile"], key].append(int(row["elapsed_ns"]) / 1000)
            histories.append({"config": identified(f"{prefix}/config.json"), "data": identified(csv_path),
                              "cpu": cfg["cpu_model"], "throttled_periods": delta,
                              "probe_sha256": cfg["probe_sha256"]})
        stats = defaultdict(dict)
        for (profile, subgroup), vals in cohorts.items():
            values = distribution(vals)
            stat = {"p10_us": round(values["p10"], 1), "p50_us": round(values["median"], 1),
                    "p90_us": round(values["p90"], 1), "n": values["n"]}
            ref = summary["combined"][profile][subgroup]
            assert ref == stat, (family, profile, subgroup, ref, stat)
            stats[profile][subgroup] = stat
        output[family] = {"runs": histories, "microseconds": stats}
    return {"fresh_configs": configs, "fresh_units": "nanoseconds and KiB", "fresh": fresh_stats,
            "materialization": output}


def f64():
    contracted = read(f"{RT13}/BINARY64-CONTRACTION-01/evidence.json")
    typed = read(f"{RT13}/LLMLANG-F64-ROUNDING-01/evidence.json")
    words = [int(x, 16) for x in contracted["operand_bits"]]
    assert words == [int(x, 16) for x in typed["input_words"]]
    assert len(set(words)) == 19
    numbers = [struct.unpack(">d", struct.pack(">Q", x))[0] for x in words]
    fma = ctypes.CDLL("libm.so.6").fma
    fma.argtypes, fma.restype = [ctypes.c_double] * 3, ctypes.c_double
    answers = defaultdict(list)

    def normalized_bits(x):
        return NAN if math.isnan(x) else struct.unpack(">Q", struct.pack(">d", x))[0]

    for a, b, c in product(numbers, repeat=3):
        answers["split"].append(normalized_bits((a * b) + c))
        answers["reassociated"].append(normalized_bits(a * (b + c)))
        answers["fused"].append(normalized_bits(fma(a, b, c)))
    hashes = {}
    for label, values in answers.items():
        hashes[label] = digest(b"".join(struct.pack(">Q", value) for value in values))
        if label != "fused":
            actual = typed["native"][label]["results"]
            for row in actual.values():
                assert row["cases"] == len(values)
                assert row["normalized_sha256"] == hashes[label]
                assert row["nan_results"] == values.count(NAN)
                assert row["disagreements_from_split"] == sum(a != b for a, b in zip(answers["split"], values))
    differences = sum(a != b for a, b in zip(answers["split"], answers["fused"], strict=True))
    assert differences == contracted["distinct_split_and_fused_rows"] == 77
    assert answers["fused"].count(NAN) == contracted["fused_nan_rows"] == 2943
    exact = (1 + Fraction(1, 2**27)) * (1 - Fraction(1, 2**27)) - 1
    assert exact == Fraction(-1, 2**54)
    witness = contracted["witnesses"]["one-round-versus-two"]
    assert int(witness["expected"][1], 16) == normalized_bits(float(exact))
    distinct = {x for x in hashes.values()}
    assert len(distinct) == 3 and contracted["queries"] == len(answers["split"])
    return {"input_triples": len(answers["split"]), "normalized_hashes": hashes, "fma_differences": differences,
            "reassociated_differences": sum(a != b for a, b in zip(answers["split"], answers["reassociated"])),
            "rational_witness": str(exact), "fused_nan_rows": answers["fused"].count(NAN),
            "archive_sources": [identified(f"{RT13}/{name}/evidence.json") for name in (
                "BINARY64-CONTRACTION-01", "LLMLANG-F64-ROUNDING-01")]}


def proofs():
    paths = [f"{PROTOS}/checked-add-results.json", f"{PROTOS}/checked-add-certificate-results.json",
             f"{RT13}/LLVM-CHECKED-ADD-LEAN-01/evidence.json"]
    base, cpc, lean = map(read, paths)
    assert lean["prior_ledger_sha256"] == digest(blob(paths[0]))
    results = {}
    for level in ("O0", "O3"):
        source = base["modules"]["preserving"][level]
        certificate = cpc["certificates"][level]
        lrat = lean["artifacts"][f"preserving_{level}"]
        assert source["ir_sha256"] == certificate["ir_sha256"] == lrat["ir_sha256"]
        assert source["complete_mismatch"]["sha256"] == certificate["smt_sha256"] == lrat["query_sha256"]["complete_mismatch"]
        assert certificate["bound_verdict"] == "correct"
        assert set(source["complete_mismatch"]["outcomes"].values()) == {"unsat"}
        results[level] = {"native_ir_sha256": source["ir_sha256"], "mismatch_formula_sha256": certificate["smt_sha256"],
                          "cpc_steps": certificate["proof_steps"]}
    counts = Counter(row["replay"] for row in lean["theorems"].values())
    assert counts == {"bv_check": 12, "bv_normalize": 8}
    for name, theorem in lean["theorems"].items():
        if theorem["replay"] == "bv_check":
            assert len([x for x in theorem["axioms"] if "._native." in x]) == 1
            raw = blob(f"{RT13}/LLVM-CHECKED-ADD-LEAN-01/lrat/{name}.lrat")
            assert len(raw) == theorem["certificate_bytes"]
            assert digest(raw) == theorem["certificate_sha256"]
    return {"matched_preserving_subjects": results, "theorem_class_counts": counts,
            "exact_archives": [identified(path) for path in paths]}


def closures():
    paths = [f"{RT13}/{folder}/evidence.json" for folder in (
        "FFI-HOSTED-PROFILE-MATRIX-01", "FFI-BIDIRECTIONAL-HOSTED-01", "FFI-BSD-ANDROID-LINK-01")]
    matrix, linked, extended = map(read, paths)
    keys = set(matrix["profiles"])
    assert len(keys) == 16 and keys == linked["profiles"].keys()
    assert digest(blob(paths[0])) == linked["matrix_sha256"] == extended["matrix_sha256"]
    split = 0
    defaults = Counter()
    for name, item in extended["profiles"].items():
        assert name in keys and item["triple"] == matrix["profiles"][name]["triple"]
        archive, shared, alternate = [item["links"][key] for key in ("archive", "shared", "alternate")]
        assert archive["needed"] == []
        assert shared["needed"] == ["libtransition.so"]
        assert shared["symbols"]["transition"] == ["UND"]
        assert shared["sha256"] == alternate["sha256"]
        assert item["provider"]["sha256"] != item["alternate_provider"]["sha256"]
        assert item["missing_provider"] == item["foreign_architecture"] == "refused"
        split += 1
        control = item["compiler_default"]
        defaults[(control["stage"], int(control["exit"] != 0))] += 1
    assert split == 8 and defaults == {("link", 0): 6, ("link", 1): 1, ("compile", 1): 1}
    assert linked["native_total"] == len(linked["native_reference"]) * 2 * 2 == 96
    return {"matrix_cells": len(keys), "artifact_provider_separation": split,
            "link_refusal_controls": split * 2, "native_observations": linked["native_total"],
            "compiler_defaults": {f"{stage}/{status}": count for (stage, status), count in defaults.items()},
            "sources": [identified(path) for path in paths]}


def go():
    path = f"{RT13}/GO-DEFERRED-RESOURCE-CAPTURE-01/evidence.json"
    raw = read(path)
    expected_live = {}
    for version, profile in raw["profiles"].items():
        assert len({(row["mode"], row["count"]) for row in profile["cases"]}) == len(profile["cases"]) == 20
        live_count = 0
        for row in profile["cases"]:
            size = row["count"]
            captured_same = row["mode"] == "assigned-loop-capture" or (
                row["mode"] == "declared-loop-capture" and version == "go1.21")
            ids = [size] * size if captured_same else list(range(size, 0, -1))
            live = set(range(1, size + 1))
            observed = []
            for item in ids:
                observed.append({"id": item, "status": "closed" if item in live else "already-closed"})
                live.discard(item)
            assert observed == row["closes"] and sorted(live) == row["live_after_scope"], row
            live_count += bool(live)
        assert live_count == profile["cases_with_live_descriptors"]
        expected_live[version] = live_count
    return {"case_count": 40, "scope_leaves_live_descriptors": expected_live, "source": identified(path)}


def main():
    data = {
        "baseline": BASE, "queue": queue(), "independent_checks": {
            "time_receipts": time_receipts(), "f64": f64(), "proof_attribution": proofs(),
            "ffi_closure": closures(), "go_capture": go(),
        }
    }
    data["negative_controls"] = {}
    f64_measure = data["independent_checks"]["f64"]
    assert f64_measure["normalized_hashes"]["fused"] != f64_measure["normalized_hashes"]["reassociated"]
    data["negative_controls"]["reassociation_cannot_substitute_for_fused_operation"] = True
    cohort = data["independent_checks"]["time_receipts"]
    assert cohort["fresh_configs"][37]["cpu"] != cohort["materialization"]["builds-paused"]["runs"][0]["cpu"]
    data["negative_controls"]["fresh_process_cannot_substitute_for_old_materialization_population"] = True
    print(json.dumps(data, indent=2, sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    main()
