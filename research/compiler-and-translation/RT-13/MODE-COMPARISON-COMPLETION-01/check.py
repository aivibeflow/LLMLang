"""Independently reconcile native, guest and maintenance receipts for RT-13 c3."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
from statistics import median
import subprocess

BASE = "dcfbc6680f71f4a2845737456602857d93d42d26"
AOT_REVISION = "f89651be7d9cf602a02099ae6d5d730431e6b691"
RT = Path("research/compiler-and-translation/RT-13")
AOT_SHA = ("f5d9d5b8451a18d6bdc854418f8b1bfebc5002fcae036dd1be6c40c6c924860c",
           "6faa44c603bfee8a460bc6a9209aa812b443d8e8b2e8549f8c70d8ed40637cfa")
PROFILES = {
    "aot_O0": "shared-llvm-debug-O0", "gnu_debug": "gcc-cpp-debug-Og",
    "aot_O3": "shared-llvm-release-O3", "rust_release": "rust-release-O3",
    "orc_O3": "llvm-orc-O3", "cranelift_speed": "cranelift-speed",
}
CHECKSUM = (82724185366951500, 165448370733903000)


def pin(root, relative, inventory, revision=BASE):
    """Read exact old ledgers without relying on the current worktree files."""
    path = relative if relative == "PLAN.md" or relative.startswith("research/") else RT / relative
    command = ["git", "-C", root]
    blob = subprocess.check_output([*command, "rev-parse", f"{revision}:{path}"], text=True).strip()
    data = subprocess.check_output([*command, "cat-file", "blob", blob])
    inventory[str(path)] = {"revision": revision, "git_blob": blob, "sha256": sha256(data).hexdigest()}
    return data


def values(rows):
    """Return raw extrema and midpoint for comparable samples in nanoseconds."""
    assert all(row > 0 for row in rows)
    return {"samples": len(rows), "min_ns": min(rows), "median_ns": median(rows), "max_ns": max(rows)}


def native(read, trace):
    """Recompute whole-process and common warm series separately."""
    fresh = {profile: [] for profile in PROFILES.values()}
    for name in ("evidence", "replay"):
        data = read(f"MATCHED-BACKEND-MODES-01/{name}.json")
        assert (data["inputs_sha256"], data["oracle_sha256"]) == trace
        assert set(data["profiles"]) == set(fresh)
        assert all(data["diagnostics"][profile]["mismatches"] == 3661 for profile in fresh)
        executions = Counter()
        for sample in data["samples"]:
            assert sample["cases"] == 4596 and sample["trace_sha256"] == trace[1]
            executions[(sample["trial"], sample["profile"])] += 1
            fresh[sample["profile"]].append(sample["process_ns"])
        assert executions == {(i, profile): 1 for i in range(1, 6) for profile in fresh}
    warm = {name: [] for name in ("aot_O0", "aot_O3", "orc_O3", "cranelift_speed")}
    materialization = {name: [] for name in ("orc_O3", "cranelift_speed")}
    for seed in (37, 91):
        shared = read(f"MODE-WARM-LOOP-01/{seed}.json")
        data = read(f"CRANELIFT-MATCHED-WARM-LOOP-01/{seed}.json")
        assert shared["shared_driver_object_sha256"] == data["shared_driver_sha256"]
        assert shared["oracle_table_sha256"] == data["oracle_table_sha256"]
        assert (data["input_sha256"], data["reference_sha256"]) == trace
        assert set(data["negative_controls"]) == set(warm)
        assert set(data["negative_controls"].values()) == {3661}
        assert data["correctness_cases"] == 4596 and data["timed_calls"] == 4596000 and data["warm_calls"] == 2298000
        batches = Counter()
        for sample in data["samples"]:
            mode = sample["mode"]
            assert (sample["warmup_sum"], sample["timed_sum"]) == CHECKSUM
            batches[sample["batch"], mode] += 1
            warm[mode].append(sample["warm_ns"])
            if mode in materialization:
                materialization[mode].append(sample["materialization_ns"])
            else:
                assert sample["materialization_ns"] is None
        assert batches == {(i, mode): 1 for i in range(7) for mode in warm}
    return {"whole_process": {profile: values(rows) for profile, rows in fresh.items()},
            "warm_common_driver": {PROFILES[mode]: values(rows) for mode, rows in warm.items()},
            "jit_materialization": {PROFILES[mode]: values(rows) for mode, rows in materialization.items()}}


def guest(read, archive, trace, driver_source):
    """Join all six guest profiles on the actual common driver and checked observations."""
    match = re.search(r"enum \{ CASES = (\d+), WARM = (\d+), TIMED = (\d+) \};", driver_source)
    cases, warm_count, timed_count = map(int, match.groups())
    assert (cases, warm_count, timed_count) == (4596, 500, 1000)
    assert driver_source.count("clock_gettime(CLOCK_MONOTONIC_RAW") == 2
    assert driver_source.index("check_oracle(entry, path)") < driver_source.index("uint64_t warm = repeat")
    profiles = {name: [] for name in PROFILES}
    runtime_members = {}
    previous = read("MATCHED-BACKEND-MODES-01/evidence.json")
    for seed, receipt in zip((37, 91), archive, strict=True):
        llvm = read(f"MODE-AARCH64-PORTABILITY-01/replay{seed}.json")
        alternative = read(f"CRANELIFT-AARCH64-PORTABILITY-01/replay{seed}.json")
        assert llvm["tool_hashes"]["qemu-aarch64"] == alternative["qemu_sha256"] == receipt["tools"]["qemu-aarch64"]
        assert llvm["guest_loader_sha256"] == alternative["loader_sha256"] == receipt["guest_loader_sha256"]
        assert llvm["common_driver_sha256"] == alternative["driver_sha256"] == receipt["driver_sha256"]
        assert (llvm["case_sha256"], llvm["reference_sha256"]) == trace
        for current in (alternative, receipt):
            assert (current["fixture_sha256"], current["oracle_sha256"]) == trace
            assert current["cases"] == cases and current["calls"] == cases * timed_count
            assert current["target"] == "aarch64-unknown-linux-gnu"
        observations = {}
        for name, sample in llvm["samples"].items():
            assert sample["retained_reference_cases"] == cases and sample["reversed_effect_mismatches"] == 3661
            observations[name] = (sample["warm_checksum"], sample["timed_checksum"], sample["warm_elapsed_ns"])
            runtime_members[name] = len(llvm["runtimes"][name]["dependencies"])
        reference = alternative["observations"]["reference"]
        assert alternative["observations"]["reverse"]["mismatches"] == 3661
        observations["cranelift_speed"] = (reference["warm_checksum"], reference["timed_checksum"], reference["warm_ns"])
        runtime_members["cranelift_speed"] = len(alternative["guest_dependencies"])
        for name, sample in receipt["profiles"].items():
            assert sample["source_sha256"] == previous["profiles"][PROFILES[name]]["generated_input_sha256"]
            assert sample["llmlang_origin_lines"] == [2, 7]
            assert receipt["controls"][name]["reverse_mismatches"] == 3661
            assert sample["runtime_dependencies"] == llvm["runtimes"]["aot_O0"]["dependencies"]
            observations[name] = (sample["warm_checksum"], sample["timed_checksum"], sample["warm_emulated_ns"])
            runtime_members[name] = len(sample["runtime_dependencies"])
        assert all(receipt["controls"]["rust_release"][key]
                   for key in ("crossed_debuglink_refused", "undelivered_sidecar_origins_unavailable"))
        assert set(observations) == set(profiles)
        for name, (warm, timed, elapsed) in observations.items():
            assert (warm, timed) == CHECKSUM
            profiles[name].append(elapsed)
    return {"calls_per_sample": cases * timed_count,
            "warm_common_driver": {PROFILES[name]: values(rows) | {"run_ns": rows} for name, rows in profiles.items()},
            "runtime_members_including_loader": {PROFILES[name]: count for name, count in runtime_members.items()}}


def maintenance(read, trace):
    """Derive change counts and evidence classes from the matched origin edit."""
    archive = read("MODE-ORIGIN-REFRESH-01/evidence.json")
    assert archive["input_sha256"] == trace[0]
    assert archive["expected_positions"] == {"base": [2, 7], "edit": [2, 9]}
    aot = {}
    for name, data in archive["aot"].items():
        before, after = (data["builds"][stage] for stage in ("base", "edit"))
        assert before["text"] == after["text"]
        assert data["stale_positions"] == [2, 7] and data["stale_matches"] is False
        for stage, observation in (("base", before), ("edit", after)):
            assert [row["origin"] for row in observation["locations"]] == archive["expected_positions"][stage]
            assert observation["observations"] == {"cases": 4596, "trace_sha256": trace[1]}
        carriers = [change for change in archive["generated_carrier_diff"][name]]
        mapping = before["source_map"] or {}
        assert mapping.keys() == (after["source_map"] or {}).keys()
        aot[name] = {"changed_artifacts": [key for key in ("object", "elf", "detached") if before[key] != after[key]],
                     "carrier_replacements": len(carriers),
                     "map_rows_replaced": sum(value != after["source_map"][key] for key, value in mapping.items())}
    old, edited = (archive["jit"][key] for key in ("base", "edit"))
    assert old["cranelift_outputs"] == edited["cranelift_outputs"]
    assert old["orc_input_sha256"] != edited["orc_input_sha256"]
    assert all(row[engine] == {"cases": 4596, "trace_sha256": trace[1]}
               for row in (old, edited) for engine in ("orc", "cranelift"))
    registration = read("MODE-ORC-REGISTERED-ORIGINS-01/evidence.json")["shared_stable_observations"]
    original, refreshed = (registration[key] for key in ("base", "edit"))
    assert original["text"] == refreshed["text"]
    assert [row["line"] for row in original["callback_sites"]] == [2, 7]
    assert [row["line"] for row in refreshed["callback_sites"]] == [2, 9]
    assert original["unregister_action"] == refreshed["unregister_action"] == 2
    return {"aot": aot, "changed_aot_artifact_identities": sum(len(row["changed_artifacts"]) for row in aot.values()),
            "orc_line_table_bytes": [original["line_table_bytes"], refreshed["line_table_bytes"]],
            "cranelift_fixed_outputs": [row["bytes"] for row in old["cranelift_outputs"]],
            "cranelift_linked_origin_observation": "unavailable"}


def normalize(raw, mapped):
    """Derive cross-root maintenance outcomes without pooling timing samples."""
    for original, comparison in zip(raw, mapped, strict=True):
        for field in ("cases", "calls", "driver_sha256", "oracle_sha256", "fixture_sha256",
                      "tools", "guest_loader_sha256", "target", "controls"):
            assert original[field] == comparison[field]
        for mode in original["profiles"]:
            first, second = (data["profiles"][mode] for data in (original, comparison))
            for key in ("callback_pcs", "llmlang_origin_lines", "debug_link", "origins", "source_sha256",
                        "runtime_dependencies", "warm_checksum", "timed_checksum"):
                assert first[key] == second[key]
    profiles = {}
    for mode in raw[0]["profiles"]:
        original = {data["profiles"][mode]["binary_sha256"] for data in raw}
        normalized = {data["profiles"][mode]["binary_sha256"] for data in mapped}
        profiles[PROFILES[mode]] = {"distinct_original_elf_digests": len(original),
                                    "distinct_normalized_elf_digests": len(normalized),
                                    "same_elf_across_original_and_normalized": original == normalized}
    assert profiles["gcc-cpp-debug-Og"] == {
        "distinct_original_elf_digests": 2, "distinct_normalized_elf_digests": 1,
        "same_elf_across_original_and_normalized": False}
    assert profiles["rust-release-O3"] == {
        "distinct_original_elf_digests": 1, "distinct_normalized_elf_digests": 1,
        "same_elf_across_original_and_normalized": True}
    sidecar = raw[0]["profiles"]["rust_release"]["debug_link"]["sidecar"]
    assert sidecar["bytes"] == 10352
    assert all(data["profiles"]["rust_release"]["debug_link"]["sidecar"] == sidecar for data in raw + mapped)
    return {"profiles": profiles, "rust_detached_bytes": sidecar["bytes"]}


def main():
    """Bind the completion decision to exact independent receipt checks."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    args = parser.parse_args()
    recorded = {}

    def read(relative):
        """Decode a pinned JSON receipt."""
        return json.loads(pin(args.checkout, relative, recorded))

    previous = read("MATCHED-BACKEND-MODES-01/evidence.json")
    trace = previous["inputs_sha256"], previous["oracle_sha256"]
    def guest_aot(name):
        return pin(args.checkout, f"SEPARATE-AOT-AARCH64-01/{name}", recorded, AOT_REVISION)

    original = [guest_aot(f"replay{seed}.json") for seed in (37, 91)]
    assert tuple(sha256(data).hexdigest() for data in original) == AOT_SHA
    raw = [json.loads(data) for data in original]
    mapped = [json.loads(guest_aot(f"normalized{seed}.json")) for seed in (37, 91)]
    guest_aot("protocol.json")
    guest_aot("debug-path-protocol.json")
    guest_aot("run.py")
    pin(args.checkout, "RT-13-SEPARATE-AOT-AARCH64.md", recorded, AOT_REVISION)
    registry = read("research/research-management/registry/stage-6.json")
    criterion, = [entry for entry in registry["studies"] if entry["id"] == "backend-mode-alternatives"]
    row, = [entry for entry in criterion["criteria"] if entry["id"] == "c3"]
    assert row["test"] == ("After checking correctness, compare performance, portability and maintenance costs "
                           "across all three modes under matched workload and timing boundaries.")
    plan = pin(args.checkout, "PLAN.md", recorded).decode()
    assert "Compare a shared backend with mode-specific alternatives for Debug, Release and JIT." in plan
    assert "For unavailable modes, document the missing capabilities and reproducible test inputs." in plan
    driver_source = pin(args.checkout, "MODE-WARM-LOOP-01/driver.c", recorded).decode()
    checked = {"native": native(read, trace), "guest": guest(read, raw, trace, driver_source),
               "maintenance": maintenance(read, trace), "guest_aot_normalization": normalize(raw, mapped)}
    print(json.dumps({"baseline": BASE, "criterion": row["test"], "new_aot_revision": AOT_REVISION,
                      "pinned": recorded, "checked": checked}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
