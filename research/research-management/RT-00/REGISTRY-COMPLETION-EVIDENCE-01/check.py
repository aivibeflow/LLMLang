#!/usr/bin/env python3
"""Reconcile recent completed criterion labels with independently checked scoped evidence."""

from collections import Counter, defaultdict
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess

HERE = Path(__file__).resolve().parent
BASE = "24ba4ca6322aafd5c279ce49121eb0be12edcd33"
PIN = "6855a0a2b6f65a743541d377dd8e5e19d8ca4232"
REGISTRY = "research/research-management/registry"
REPORTS = {
    "llvm-workload-coverage": ("c3", "compiler-and-translation/RT-13", "REPOSITORY-LLVM-WORKLOADS"),
    "runtime-migration-cleanup": ("c2", "language-design/RT-04", "RUNTIME-MIGRATION-CLEANUP"),
    "public-provider-binding": ("c3", "semantic-representation/RT-05", "PUBLIC-PROVIDER-LIFETIMES"),
    "operation-implementation-identity": ("c3", "semantic-representation/RT-05", "RECURSIVE-OPERATION-ENVELOPE"),
    "upstream-migration": ("c2", "toolchain-and-collaboration/RT-24", "UPSTREAM-PIN-MIGRATION"),
    "repository-index-round-trip": ("c3", "toolchain-and-collaboration/RT-27", "REPOSITORY-RANGE-LINEAGE"),
}
ADRS = (
    "014-git-semantic-merge", "016-compiler-bootstrap", "020-immutable-objects-and-implhash-calls",
    "024-package-directory-and-protobuf-dumps", "030-per-table-package-dumps", "063-structure-cleanup",
    "070-scheduling-effect-contracts",
)


def require(condition, detail):
    if not condition:
        raise SystemExit(f"Registry completion evidence mismatch: {detail}")


def git(*args, data=None):
    return subprocess.check_output(["git", *args], input=data)


def digest(data):
    return sha256(data).hexdigest()


def artifact(study, name):
    _, direction, stem = REPORTS[study]
    return f"research/{direction}/{stem}-01/{name}"


def report_path(study):
    _, direction, stem = REPORTS[study]
    if study == "upstream-migration":
        stem = f"LOCAL-{stem}"
    return f"research/{direction}/{Path(direction).name}-{stem}.md"


def registry_delta(read):
    """Recover each new completion, criterion and exact linked report from the two pins."""
    def entries(revision):
        paths = git("ls-tree", "-r", "--name-only", revision, REGISTRY).decode().splitlines()
        results = {}
        for path in paths:
            if not path.endswith(".json") or path.endswith("/archived-mvp.json"):
                continue
            for item in json.loads(read(path, revision))["studies"]:
                require(item["id"] not in results, (revision, "unique registry ID", item["id"]))
                results[item["id"]] = (path, item)
        return results

    before, after = entries(BASE), entries(PIN)
    plan = read("PLAN.md").decode().splitlines()
    delta = {}
    for study in sorted(before.keys() & after.keys()):
        old, new = before[study][1], after[study][1]
        if old["status"] == "completed" or new["status"] != "completed":
            continue
        require(study in REPORTS, (study, "unexpected newly completed study"))
        old_tests = {row["id"]: row for row in old["criteria"]}
        changes = [row for row in new["criteria"] if row["id"] not in old_tests or
                   old_tests[row["id"]]["status"] != "met"]
        expected_criterion, _, _ = REPORTS[study]
        require([row["id"] for row in changes] == [expected_criterion]
                and all(row["status"] == "met" and row["evidence"] for row in new["criteria"]),
                (study, "single newly met criterion and previous criteria retained"))
        changed = changes[0]
        prior = old_tests[changed["id"]]
        require(changed["test"] == prior["test"], (study, "unchanged criterion wording"))
        linked = [new["reports"][report] for report in changed["evidence"]]
        require(linked == [report_path(study)], (study, "exact supporting report path"))
        read(linked[0])
        line, = (i for i, content in enumerate(plan) if f"[Study `{study}`]" in content)
        checkbox = next(content for content in reversed(plan[:line + 1]) if content.startswith("- ["))
        require(checkbox.startswith("- [x]") and after[study][0] in plan[line], (study, "checked PLAN linkage"))
        delta[study] = {"registry_path": after[study][0], "report_path": linked[0], "plan_link_line": line + 1,
                        "from": old["status"], "to": new["status"], "criterion": changed["id"],
                        "criterion_test": changed["test"]}
    require(delta.keys() == REPORTS.keys(), "six exact completion transitions")
    return delta


def llvm_workloads(read, receipt):
    study = "llvm-workload-coverage"
    run = receipt(study)
    cases = receipt(study, "process-cases")
    i64 = range(-(1 << 63), 1 << 63)

    def expected(workload, data):
        if workload == "0001-hello-world":
            return 0, "Hello, world!\n", ""
        parsed = re.fullmatch(r"[ \t\r]*([+-]?\d+)[ \t\r]+([+*/-])[ \t\r]+([+-]?\d+)[ \t\r]*",
                              data.split("\n", 1)[0], flags=re.ASCII)
        if not parsed:
            return 1, "", "invalid input\n"
        lhs, symbol, rhs = int(parsed[1]), parsed[2], int(parsed[3])
        if lhs not in i64 or rhs not in i64:
            return 1, "", "invalid input\n"
        if symbol == "/":
            if rhs == 0:
                return 1, "", "division by zero\n"
            value = (abs(lhs) // abs(rhs)) * (-1 if (lhs < 0) != (rhs < 0) else 1)
        else:
            value = {"+": lhs + rhs, "-": lhs - rhs, "*": lhs * rhs}[symbol]
        if value not in i64:
            return 1, "", "arithmetic overflow\n"
        return 0, f"{value}\n", ""

    totals = {}
    counts = Counter()
    for field in ("toolchain_builds", "direct_aot_builds"):
        grouped = defaultdict(list)
        for row in run[field]:
            key = (row["workload"], row["level"])
            grouped[key].append(row)
            if field == "toolchain_builds":
                expect = {case["id"]: expected(row["workload"], case["stdin"]) for case in cases[row["workload"]]}
                observe = {case["id"]: (case["exit"], case["stdout"], case["stderr"]) for case in row["observations"]}
                require(observe == expect and len(observe) == len(row["observations"]) and len(row["compiler"]) == 1,
                        (key, "exact process outputs and compiler action"))
                counts[field] += len(observe)
            else:
                require(row["checked"] == 8 * run["boundary_inputs"][row["workload"]]["vectors"], key)
                counts[field] += row["checked"]
        require(len(grouped) == 4, (field, "four workload/intent cells"))
        for (workload, level), rows in grouped.items():
            require({r["trial"] for r in rows} == {1, 2, 3} and len(rows) == 3, (workload, "three matched trials"))
            result = {}
            for timer in ("build_ns", "process_ns"):
                samples = [r[timer] for r in rows]
                result[timer] = [min(samples), median(samples), max(samples)]
            result["artifact_bytes"] = {name: sorted({r["artifacts"][name]["bytes"] for r in rows})
                                        for name in rows[0]["artifacts"]}
            result["distinct_elf_digests"] = len({r["artifacts"]["artifact"]["sha256"] for r in rows})
            require(all(len(size) == 1 for size in result["artifact_bytes"].values()), (field, "stable sizes"))
            require(result["distinct_elf_digests"] == (3 if field == "toolchain_builds" else 1),
                    (field, "distinct identity boundary"))
            totals[f"{workload}/O{level}"] = result

    require(counts == {"toolchain_builds": 102, "direct_aot_builds": 118464}, "actual process and AOT counts")
    require({r["response"]["code"] for r in run["refusals"]} == {"InvalidArguments"} and
            len(run["refusals"]) == 4, "four explicit unsupported selectors")
    source_paths = set()
    for folder, info in run["inputs"].items():
        files = git("ls-tree", "-r", "--name-only", run["source_revision"], folder).decode().splitlines()
        require(len(files) == info["files"], (folder, "exact source denominator"))
        source_paths.update(files)
    require(len(source_paths) == 298, "shipped package and source spec paths")
    return {"counts": counts, "exact_package_and_spec_paths": len(source_paths), "cells": totals}


def task_cleanup(read, receipt):
    study = "runtime-migration-cleanup"
    summary = receipt(study)
    observations = []
    for seed in (37, 91):
        run = receipt(study, f"raw-{seed}")
        for path, expected in run["maintained_sources_sha256"].items():
            require(digest(read(path, run["baseline"])) == expected, (path, "source evidence pin"))
        require(digest(read(artifact(study, "observer.c"))) == run["observer_source_sha256"], "exact C fixture")
        require(run["publication"] == run["reimport_snapshot"] == run["build"]["snapshot_id"] and
                run["verification_status"] == "ASSUMPTIONS_RECORDED" and run["reimport"] == "unchecked" and
                run["direct_c_import_refusal"]["code"] == "ValidationFailed" and
                len(run["primitive_boundaries"]) == 10 and set(run["primitive_boundaries"].values()) == {"ASSUMED"},
                "ordinary retained route, ten assumed boundaries and negative")
        for cancelled, output in zip((True, False), run["observations"], strict=True):
            trace = ["acquire", "debit", "destination"]
            trace += ["request_cancel"] if cancelled else ["proceed", "credit"]
            trace += ["fail_cleanup", "drop_empty", "take_cancelled" if cancelled else "take_completed"]
            require(output["trace"] == trace and output["gate_balance"] == [10 - 2, 3]
                    and output["final_balance"] == [10 - 2, 3 + (0 if cancelled else 2)]
                    and (output["moved"], output["gate_owned"], output["outstanding"], output["cleanup_attempts"]) ==
                    (1, 1, 0, 1), (seed, "independent event/reference outcome"))
        require(run["observations"] == summary["observed_cases"], "stable saved cases")
        observations.extend(run["observations"])
    return {"saved_processes": 2, "matched_cases": len(observations), "ordered_evidence": summary["observed_cases"]}


def provider_lifetimes(read, receipt):
    study = "public-provider-binding"
    run = receipt(study)
    for filename, expected in run["fixture_source_sha256"].items():
        require(digest(read(artifact(study, filename))) == expected, "exact native provider fixture")
    require(run["public_boundary"]["verdict"] == "ASSUMPTIONS_RECORDED", "foreign evidence class")
    results = {}
    bad_value_projection = eof_false_negative = progress_false_negative = 0
    for variant, profiles in run["profiles"].items():
        counts = dict.fromkeys(("value", "progress", "cleanup"), 0)
        require(set(profiles) == {"0", "3"}, (variant, "two levels"))
        for entry in profiles.values():
            require({row["prefix"] for row in entry["rows"]} == {"", "X", "XY", "XYZ"} and len(entry["rows"]) == 4,
                    (variant, "four independent prefixes"))
            for row in entry["rows"]:
                value = row["value"] == 42
                progress = row["stream"] == row["prefix"] + "RC"
                cleanup = row["read_end_closed"] and row["write_end_closed"]
                require(row["end_of_file"] == row["write_end_closed"] and
                        row["public_disposition"] == {"value": value, "progress": progress, "cleanup": cleanup},
                        (variant, "separate value/progress/lifetime observations"))
                counts["value"] += value
                counts["progress"] += progress
                counts["cleanup"] += cleanup
                bad_value_projection += value and not (progress and cleanup)
                eof_false_negative += row["end_of_file"] and not cleanup
                progress_false_negative += progress and not cleanup
        results[variant] = counts
    require(results == run["satisfied_counts_of_eight"] and
            (bad_value_projection, eof_false_negative, progress_false_negative) == (24, 8, 16),
            "negative contract projections")
    return {"profiles": results, "calls": sum(row["value"] for row in results.values()),
            "false_accepts": {"value_only": bad_value_projection, "eof_only_cleanup": eof_false_negative,
                             "progress_only_cleanup": progress_false_negative}}


def recursive_provider(read, receipt):
    study = "operation-implementation-identity"
    run = receipt(study)
    for path, expected in run["source_sha256"].items():
        require(digest(read(path, run["pin"])) == expected, (path, "examined implementation pin"))
    rows = {tuple(row["axes"]): row for row in run["settings"]}
    require(len(rows) == len(run["settings"]) == 32 and run["inputs"] == [list(p) for p in product(range(6), range(5))],
            "full bounded cross-product")
    for (_, selected, exact, _, profile), row in rows.items():
        for provider, results in ((selected, row["selected_outputs"]), (exact, row["exact_outputs"])):
            outputs = []
            for fuel, word in run["inputs"]:
                trace = ("AB" * 3)[:fuel + 1]
                step = 2 if fuel % 2 and provider == "tuned" else 1
                value = (word + step) % 5 if profile == "wrap-five" else min(word + step, 4)
                outputs.append([value, trace])
            require(results == outputs, (selected, exact, profile, "independent parity oracle"))
    fields = {"operation", "current_member", "exact_member", "exact_caller", "binding", "snapshot"}
    expected_changes = {
        1: {"current_member", "binding", "snapshot"}, 2: {"exact_member", "exact_caller"},
        3: {"snapshot"}, 4: fields,
    }
    totals = Counter()
    for left, lrow in rows.items():
        for right, rrow in rows.items():
            if left >= right:
                continue
            different = [i for i, (a, b) in enumerate(zip(left, right, strict=True)) if a != b]
            if len(different) != 1 or different[0] == 0:
                continue
            axis, = different
            require({name for name in fields if lrow[name] != rrow[name]} == expected_changes[axis], (left, right))
            totals[axis] += 1
    require(set(totals.values()) == {16} and len(totals) == 4 and len(run["controls"]) == 8,
            "adjacent changes and both encoder refusal sets")
    return {"independent_output_comparisons": len(rows) * 30 * 2, "observed_axis_pairs": sum(totals.values()),
            "supplied_refusal_controls": len(run["controls"])}


def upstream_rehearsal(receipt):
    study = "upstream-migration"
    run, fixture = receipt(study), receipt(study, "fixture")
    require(run["pins"] == fixture["upstream_pins"], "exact upstream starting and target states")
    intended = fixture["intended_edits"]
    report = {}
    for case in run["cases"]:
        chain = case["observed_history"]
        for parent, child in zip(chain, chain[1:]):
            require(child["parents"] == [parent["oid"]], (case["case"], "exact linear prefix"))
        final = chain[-1]["tree"]
        missing = []
        for name, edit in intended.items():
            value = final.get(edit["path"], "")
            if "text" in edit:
                preserved = value == edit["text"]
            else:
                parse = re.fullmatch(r"window_(minutes|seconds)=(\d+)\n", value)
                preserved = parse is not None and int(parse[2]) * (60 if parse[1] == "minutes" else 1) == edit["seconds"]
            if not preserved:
                missing.append(name)
        conflict = case["conflict"]
        require(len(conflict["unmerged_paths"]) == case["conflict_count"] == 1 and
                [row["stage"] for row in conflict["stages"]] == [1, 2, 3] and
                sorted(missing) == case["lost_edit_ids"] and len(missing) == case["lost_edit_count"] and
                len(case["recovery_actions"]) == case["recovery_step_count"] and
                case["observed_upstream_main"] == run["pins"]["target-upstream"], case["case"])
        expected = fixture["expected_migrated_history"]
        matched = [{"message": item["message"], "tree": item["tree"]} for item in chain] == expected
        require(matched == case["history_matches_declared_migration"], (case["case"], "whole history"))
        report[case["case"]] = [1, len(missing), len(case["recovery_actions"]), matched]
    require(report == {"resolve": [1, 0, 4, True], "wrong-resolution": [1, 1, 4, False],
                       "abort": [1, 0, 2, False]}, "separate interference, intent and recovery counters")
    return report


def package_lineage(read, receipt):
    study = "repository-index-round-trip"
    run = receipt(study)
    versions = run["versions"]
    observations = run["observations"]
    require(set(versions) == observations.keys() == {"1", "2", "3"} and len(set(versions.values())) == 3,
            "exact published versions")
    require(all(row["reimported_snapshot"] == versions[number] and row["selection"]["version"] == number
                for number, row in observations.items()), "exact reconstructed selections")
    counts = {num: sum(info["count"] for info in row["rows"].values()) for num, row in observations.items()}
    first, second, third = (observations[num]["selection"] for num in ("1", "2", "3"))
    require(counts == {"1": 6, "2": 7, "3": 7} and first["implementation"] != second["implementation"] and
            second["implementation"] == third["implementation"] and
            second["binding_hash"] != third["binding_hash"], "frame sizes and preserved versus rebound identity")
    graph = run["git"]
    require(graph["alternate_commit"] != graph["commits"]["2"] and
            graph["alternate_parent"] != graph["commits"]["1"] and graph["alternate_has_same_tree"] and
            graph["both_range_routes_accept_equal_contents"] and graph["wrong_parent_is_refused"],
            "independent content/parent distinction in retained Git observation")
    require("checks actual stored bytes and binding selection" in read(report_path(study)).decode().replace("\n", " "),
            "the evidence boundary explicitly excludes compiler or runtime behavior")
    return {"genuine_frames": sum(counts.values()), "version_2_same_content_repeat_frames": counts["2"],
            "per_version_frames": counts, "alternate_parent_differs": True}


def main():
    inputs = {}
    blobs = {}

    def read(path, revision=PIN):
        address = f"{revision}:{path}"
        if address not in blobs:
            content = git("show", address)
            inputs[address] = {"blob": git("rev-parse", address).decode().strip(), "sha256": digest(content)}
            blobs[address] = content
        return blobs[address]

    def receipt(study, stem="evidence"):
        return json.loads(read(artifact(study, f"{stem}.json")))

    records = registry_delta(read)
    summaries = {
        "llvm-workload-coverage": llvm_workloads(read, receipt),
        "runtime-migration-cleanup": task_cleanup(read, receipt),
        "public-provider-binding": provider_lifetimes(read, receipt),
        "operation-implementation-identity": recursive_provider(read, receipt),
        "upstream-migration": upstream_rehearsal(receipt),
        "repository-index-round-trip": package_lineage(read, receipt),
    }
    authority_paths = git("ls-tree", "-r", "--name-only", PIN, "draft/adr").decode().splitlines()
    authority = {}
    for name in ADRS:
        path, = (path for path in authority_paths if Path(path).stem == name)
        status, = (line for line in read(path).decode().splitlines() if line.startswith("- **Status"))
        require("Accepted" in status, (name, "separate decision authority"))
        authority[name] = status
    structural = (HERE / "structural-warnings.json").read_bytes()
    shape = json.loads(structural)
    require(shape["reports_checked"] == 6 and shape["warnings"] == 45 and
            {item["path"]: len(item["warnings"]) for item in shape["reports"]} ==
            {report_path(key): count for key, count in (
                ("llvm-workload-coverage", 0), ("runtime-migration-cleanup", 7),
                ("public-provider-binding", 9), ("operation-implementation-identity", 11),
                ("upstream-migration", 10), ("repository-index-round-trip", 8),
            )}, "separate checked structural scope")
    read(".github/scripts/check_research_quality.py")
    output = {"schema": "llmlang.rt00.registry-completion-evidence.v1", "base": BASE, "checkpoint": PIN,
              "python": platform.python_version(), "git": git("--version").decode().strip(),
              "selected_studies": records, "results": summaries, "accepted_authority": authority,
              "structural_receipt_sha256": digest(structural), "exact_inputs": inputs}
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
