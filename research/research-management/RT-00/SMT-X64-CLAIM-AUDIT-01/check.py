"""Independently derive cross-study SMT and X64 claims from pinned artifacts."""

import argparse
from collections import Counter
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[4]
PIN = "45f641a812ce43edf711d76011b36383cc81135a"
SMT = "research/formal-verification/RT-33"
X64 = "research/runtime-and-systems/RT-38"


def archived(path):
    """Read material and verify the independent hash against the Git blob identifier."""
    ref = f"{PIN}:{path}"
    material = subprocess.check_output(["git", "show", ref], cwd=ROOT)
    blob = subprocess.check_output(["git", "rev-parse", ref], cwd=ROOT, text=True).strip()
    assert sha1(f"blob {len(material)}\0".encode() + material).hexdigest() == blob
    return material, {"blob": blob, "sha256": sha256(material).hexdigest()}


def incremental(receipt):
    """Track active assertion scopes from the archived line-delimited command stream."""
    scopes = [[]]
    selected = []
    depths = []
    resets = 0
    for line in receipt["persistent_wire"].splitlines():
        if line == "(push 1)":
            scopes.append([])
        elif line == "(pop 1)":
            assert len(scopes) > 1
            scopes.pop()
        elif line == "(reset)":
            assert scopes == [[]]
            resets += 1
        elif line.startswith("(assert "):
            scopes[-1].append(line)
        elif line == "(check-sat)":
            selected.append([assertion for level in scopes for assertion in level])
            depths.append(len(scopes) - 1)
    assert scopes == [[]] and depths == [2] * 6 + [1] and resets == 2
    assert len(set(map(tuple, selected))) == 6 and selected[0] == selected[-1]
    assert selected[0] != selected[1]
    witness_replies = 0
    for rows in receipt["outcomes"].values():
        assert len(rows) == len(selected)
        for row, statements in zip(rows, selected, strict=True):
            assert row["fresh"] == row["incremental"]
            if row["fresh"][0] == "sat":
                assert len(row["fresh"]) == 2
                value = int(row["fresh"][1].removeprefix("((n ").removesuffix("))"))
                assert value == (0 if "changed-guard-cut" == row["label"] else 2**63 - 1)
                witness_replies += 2
            else:
                assert row["fresh"] == ["unsat"]
            assert len(statements) == 2
    return {"active_contexts": 6, "scope_depths": depths, "resets": resets,
            "matching_transferred_value_replies": witness_replies}


def finite_arrays(frame, models):
    """Recompute each finite array observation and detect trailing solver statuses on errors."""
    counts = Counter()
    for name, case in models["cases"].items():
        original = frame["solver_results"][name]
        assert sha256(original["wire"].encode()).hexdigest() == case["source_query_sha256"]
        for record in case["models"].values():
            domain = record["interpretation"]
            value = domain["model"]
            memory, i, j, v, w = (value[key] for key in ("m", "i", "j", "v", "w"))
            assert set(memory) == set(domain["addresses"]) and set(memory.values()) <= set(domain["values"])
            updated = memory | {i: v}
            if name == "alias_frame_witness":
                assert i == j and updated[j] != memory[j]
            elif name == "alias_order_witness":
                assert i == j and (updated | {j: w}) != (memory | {j: w} | {i: v})
            else:
                assert name == "restored_trace_witness"
                assert updated[i] != memory[i] and (updated | {i: memory[i]}) == memory
            counts[name] += 1
    assert set(counts.values()) == {2}
    trailing = []
    for name, case in frame["sort_controls"].items():
        for engine, result in case["engines"].items():
            assert result["exit"] != 0 and "(error" in result["stdout"]
            if result["stdout"].splitlines()[-1] == "sat":
                trailing.append(f"{engine}:{name}")
    return {"model_cases": counts, "sort_controls_with_trailing_sat": sorted(trailing)}


def intervals(receipt):
    """Replay numerical boundaries and a single write to a constant-zero memory."""
    counts = {}
    for name, case in receipt["cases"].items():
        answers = [case["z3"], case["cvc5"]]
        assert all(a["wire_sha256"] == sha256(case["wire"].encode()).hexdigest() for a in answers)
        if name == "joined":
            assert [a["status"] for a in answers] == ["unsat", "unsat"]
            continue
        for answer in answers:
            p = answer["finite_witness"]
            if name != "array_only":
                assert p["src"] + p["n"] <= p["dst"]
                assert 0 <= p["writeOffset"] < p["n"] and p["r"] == p["src"] + p["readOffset"]
                assert 0 <= p["readOffset"] <= p["n"]
                assert (p["readOffset"] == p["n"]) == (name == "inclusive_boundary")
                assert (p["w"] != p["dst"] + p["writeOffset"]) == (name == "missing_write_binding")
            if name != "arithmetic_only":
                assert {p["w"]: 1}.get(p["r"], 0) != 0
        counts[name] = len(answers)
    return counts


def compare_c(args, helper_path, old, new):
    """Regenerate stock C and reconcile the two documented line-marker conventions."""
    helper = runpy.run_path(str(ROOT / helper_path))
    commands, environment, _ = helper["tools"](args.tool_root)
    with TemporaryDirectory(prefix="llmlang-claim-c-") as path:
        root = Path(path)
        source, count = helper["checked_source"](args.source_archive, args.tree_metadata, root)
        assert count == 1010
        build = root / "build-upstream-default"
        subprocess.run([commands["cmake"], "-S", source, "-B", build, "-G", "Ninja",
                        "-C", source / "configs/X64_verified.cmake"],
                       env=environment, check=True, capture_output=True, timeout=40)
        subprocess.run([commands["ninja"], "-C", build, "-j2", "kernel_all_pp_wrapper"],
                       env=environment, check=True, capture_output=True, timeout=60)
        raw = (build / "kernel_all_pp.c").read_bytes()
        old_form, new_form = [], []
        for line in raw.splitlines(keepends=True):
            if str(root).encode() in line:
                assert re.match(rb'^# [0-9]+ "', line)
            old_form.append(line.replace(str(root).encode(), b"<BUILD_ROOT>"))
            new_form.append(line.replace(f"{source}/".encode(), b"<SOURCE>/")
                                .replace(f"{build}/".encode(), b"<BUILD>/"))
    data = {"build": sha256(b"".join(old_form)).hexdigest(),
            "cspec": sha256(b"".join(new_form)).hexdigest()}
    assert data == {"build": old["normalized_preprocessed_sha256"], "cspec": new["normalized_cspec_sha256"]}
    return data


def kernel(ci, metadata, build, cspec, args, helper_path):
    """Identify job, file and replay claims independently across the three X64 studies."""
    profile_jobs = Counter()
    for run in metadata["runs"].values():
        assert run["head_sha"] == ci["l4v_revision"] == cspec["l4v_revision"]
        for job in run["x64_jobs"]:
            assert job["head_sha"] == run["head_sha"] and job["conclusion"] == "success"
            assert any(step == {"name": "Proofs", "conclusion": "success"} for step in job["steps"])
            profile_jobs[job["name"]] += 1
    assert profile_jobs == {"Proof (X64)": 3, "Proof (X64, 1)": 3}
    stock, off = (build["profiles"][key] for key in ("upstream-default", "fastpath-disabled"))
    default, one = (cspec["artifacts"][key] for key in ("default", "1"))
    assert build["upstream_kernel_revision"] == cspec["kernel_revision"]
    assert build["verified_source_files"] == cspec["verified_kernel_sources"] == 1010
    assert stock["configuration"]["FASTPATH"] and not off["configuration"]["FASTPATH"]
    assert stock["elf_sha256"] != off["elf_sha256"]
    matched_c = compare_c(args, helper_path, stock, default)
    assert default["normalized_cspec_sha256"] != one["normalized_cspec_sha256"]
    assert default["generated_kernel_domains"] == "16" and one["generated_kernel_domains"] == "1"
    assert ci["local_sessions_replayed"] == build["proof_sessions_replayed"] == cspec["isabelle_sessions_replayed"] == 0
    return {"job_counts": profile_jobs, "local_sessions_replayed": 0,
            "regenerated_default_c_by_normalization": matched_c,
            "one_domain_changes_preprocessed_size_by_bytes": one["normalized_bytes"] - default["normalized_bytes"]}


def main():
    """Link the independent checks to immutable source identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("source_archive", "tree_metadata", "tool_root"):
        parser.add_argument(field, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    studies = [
        (SMT, "NATIVE-VCG-INCREMENTAL-01", "evidence.json"),
        (SMT, "SMT-ARRAY-FRAME-01", "evidence.json"),
        (SMT, "SMT-ARRAY-MODELS-01", "evidence.json"),
        (SMT, "SMT-ARRAY-INTERVALS-01", "evidence.json"),
        (X64, "SEL4-X64-UPSTREAM-CI-01", "evidence.json"),
        (X64, "SEL4-X64-UPSTREAM-CI-01", "metadata.json"),
        (X64, "SEL4-X64-BUILD-SCOPE-01", "evidence.json"),
        (X64, "SEL4-X64-CSPEC-INPUT-01", "evidence.json"),
    ]
    materials, identities = [], {}
    for directory, study, file in studies:
        path = f"{directory}/{study}/{file}"
        content, identities[path] = archived(path)
        materials.append(json.loads(content))
    helper_path = f"{X64}/SEL4-X64-BUILD-SCOPE-01/check.py"
    helper, identities[helper_path] = archived(helper_path)
    assert helper == (ROOT / helper_path).read_bytes()
    incremental_receipt, frame, models, ranged, ci, metadata, build, cspec = materials
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "inputs": identities,
                      "incremental": incremental(incremental_receipt), "finite_arrays": finite_arrays(frame, models),
                      "interval_witnesses": intervals(ranged),
                      "x64": kernel(ci, metadata, build, cspec, args, helper_path)},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
