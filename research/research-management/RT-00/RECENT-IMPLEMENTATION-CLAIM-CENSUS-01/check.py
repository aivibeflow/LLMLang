#!/usr/bin/env python3
"""Independently aggregate the material evidence in five exact implementation reports."""

import ast
from collections import Counter
import csv
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess

HERE = Path(__file__).resolve().parent
BASE = "04f9aaac6050cefc3edf97aad24be4bf406362e8"
PIN = "24ba4ca6322aafd5c279ce49121eb0be12edcd33"
REPORTS = {
    "D": ("formal-verification/RT-33", "VCG-INDEPENDENT-IO-DISCOVERY"),
    "M": ("formal-verification/RT-33", "VCG-MANDATORY-INDEPENDENT-IO"),
    "B": ("language-design/RT-01", "BAML-STAGED-PARSER"),
    "C": ("toolchain-and-collaboration/RT-11", "CONSUMED-CONTRACT-NATIVE-ACTION"),
    "G": ("toolchain-and-collaboration/RT-24", "SNAPSHOT-MAPPING-RECOVERY"),
}
ADRS = (
    "014-git-semantic-merge", "020-immutable-objects-and-implhash-calls",
    "039-unified-compilation-and-contract-verification", "076-target-profile-capability-bitset",
    "082-native-verification-ir-and-vcg",
)


def require(condition, detail):
    if not condition:
        raise SystemExit(f"Material claim evidence mismatch: {detail}")


def git(*args):
    return subprocess.check_output(["git", *args])


def digest(data):
    return sha256(data).hexdigest()


def report_path(key):
    direction, artifact = REPORTS[key]
    return f"research/{direction}/{direction.split('/')[-1]}-{artifact}.md"


def artifact_path(key, name):
    direction, artifact = REPORTS[key]
    return f"research/{direction}/{artifact}-01/{name}"


def select_reports():
    """Test the preregistered report denominator from both exact Git trees."""
    added = git("diff", "--diff-filter=A", "--name-only", BASE, PIN, "--", "research").decode().splitlines()
    eligible = {path for path in added if re.fullmatch(r"RT-[^/]+\.md", Path(path).name) and
                not path.startswith("research/research-management/")}
    require(eligible == {report_path(key) for key in REPORTS}, "exact five-report cohort")


def verify_baml(read, receipt):
    """Independently parse original JSON bytes and contrast first/last duplicate semantics."""
    record = receipt("B", "evidence")
    checks = {"runtime": record["packages"], "cases": Counter(), "generated_outcomes": Counter(),
              "strict_outcomes": Counter(), "strict_parsed": 0, "duplicate_first_value": 0}
    for name, hash_name in (("baml_src/main.baml", "baml_src_sha256"),
                            ("check.py", "checker_sha256"), ("preregister.json", "preregister_sha256")):
        require(digest(read(artifact_path("B", name))) == record[hash_name], (name, "BAML fixture pin"))
    for path, expected in record["source_sha256"].items():
        require(digest(read(path, record["pin"])) == expected, path)

    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError(key)
            result[key] = value
        return result

    for row in record["rows"]:
        raw = row["raw_reply"]
        case = row["case"]
        checks["cases"][case] += 1
        checks["generated_outcomes"][row["generated_gate"][0]] += 1
        checks["strict_outcomes"][row["strict_gate"][0]] += 1
        try:
            strict = json.loads(raw, object_pairs_hook=unique)
        except ValueError:
            strict = None
        require(strict == row["strict"], (case, "independent strict parse"))
        if strict is not None:
            checks["strict_parsed"] += 1
            require(strict == row["generated"] and row["strict_gate"] == row["generated_gate"], case)
        if case.startswith("duplicate"):
            first = json.loads(raw, object_pairs_hook=lambda pairs: dict(reversed(pairs)))
            last = json.loads(raw)
            require(first == row["generated"] and first != last, (case, "duplicate first/last discriminator"))
            checks["duplicate_first_value"] += 1
        elif case == "fenced":
            require(json.loads(raw.split("\n", 1)[1].rsplit("\n", 1)[0]) == row["generated"],
                    "fence-only normalization")
    require(len(record["rows"]) == record["generated_parses"] == 68 and
            checks["strict_parsed"] == record["strict_parses"] == 52 and
            checks["duplicate_first_value"] == 12 and
            checks["strict_outcomes"] == record["gate_counts"]["strict_gate"] and
            checks["generated_outcomes"] == record["gate_counts"]["generated_gate"] and
            checks["strict_outcomes"]["accepted"] == 12 and checks["generated_outcomes"]["accepted"] == 20,
            "BAML counts")
    require(all(record[key] == 0 for key in ("live_trials", "provider_calls", "publication_calls")),
            "BAML process-scope fields")
    report = read(report_path("B")).decode()
    require("Pydantic 2.12.5 and Pydantic Core 2.41.5" in report and
            record["packages"]["pydantic"] == "2.13.4" and record["packages"]["pydantic-core"] == "2.46.4" and
            'version(name) for name in ("baml-py", "pydantic", "pydantic-core")' in
            read(artifact_path("B", "check.py")).decode(), "BAML report/runner metadata disagreement")
    return checks


def verify_io(read, receipt):
    """Compare exact source selector, original payloads and independent ELF/report boundaries."""
    summary = receipt("M", "evidence")
    managed = [receipt("M", f"raw-{seed}") for seed in (37, 91)]
    isolated = [receipt("D", f"raw-{seed}") for seed in (37, 91, 113)]
    published_comparison = receipt("D", "evidence")
    runtime = read("draft/build/server/tests/mcp_e2e.py", managed[0]["baseline"])
    module = ast.parse(runtime)
    exercise_io = next(node for node in module.body if isinstance(node, ast.FunctionDef)
                       and node.name == "exercise_io")
    calls = [call.args[0].id for call in ast.walk(exercise_io) if isinstance(call, ast.Call)
             and isinstance(call.func, ast.Attribute) and call.func.attr == "scenario"]
    require(calls == ["check_libc_io", "check_shared_errno"] == managed[0]["route"]["io_selector"],
            "source-derived I/O selection")
    for path, expected in managed[0]["route"]["current_workflows_sha256"].items():
        require(digest(read(path, managed[0]["baseline"])) == expected, path)
    workload_count = len(set(managed[0]["route"]["managed_cohort"].values()))
    require(workload_count == summary["retained_managed_job_count"] == 8, "eight selected legacy workload groups")

    inputs = [b"abc", b"abx", b"abc" + bytes(4093), b"abc" + bytes(4092) + b"\xff"]
    expected = {digest(payload): (len(payload), 0, "616263", "") if i % 2 == 0
                else (len(payload), 38, "", "") for i, payload in enumerate(inputs)}

    def profiles(values):
        for opt, data in values.items():
            obs = {row["input_sha256"]: (row["input_bytes"], row["exit"], row["stdout_hex"], row["stderr_hex"])
                   for row in data["cases"]}
            require(len(data["cases"]) == len(obs) == 4 and obs == expected, (opt, "exact payloads and outputs"))
            elf = data["elf"]
            require(elf["machine"] == 62 and not any(p in (2, 3) for p in elf["program_header_types"]) and
                    elf["artifact_bytes"] == {"O0": 21728, "O3": 13376}[opt], (opt, "static ELF observations"))
        return {key: value["elf"]["text_sha256"] for key, value in values.items()}

    def assumptions(values, nested):
        actual = [item["status"] if nested else item for item in values["syscalls"].values()]
        require(values["status"] == "PARTIALLY_VERIFIED" and len(actual) == 14 and set(actual) == {"ASSUMED"}
                and len(values["primitives"]) == 4 and set(values["primitives"].values()) == {"ASSUMED"},
                "retained assumptions and evidence class")

    for run in managed:
        for filename, expected_digest in run["fixture_sources_sha256"].items():
            path = f"draft/build/server/tests/{filename}"
            require(digest(read(path, run["baseline"])) == expected_digest, (path, "managed fixture exact identity"))
        obs = run["observations"]
        assumptions(obs["verification"], nested=True)
        require(obs["reimport"]["verification_status"] == "unchecked", "ordinary reimport")
        snapshots = {obs[key]["snapshot_id"] for key in ("publication", "reimport")}
        snapshots.update(p["request"]["snapshot_id"] for p in run["optimizations"].values())
        require(len(snapshots) == 1, "fresh publication, build and reimport exact identity")
        require(profiles(run["optimizations"]) == summary["stable_text_sha256"], "managed stable text")
    text_by_mode = {"restricted": set(), "managed": set()}
    identities = set()
    for run in isolated:
        require(all(run[key] == isolated[0][key] for key in (
            "baseline", "managed_archive_sha256", "path_tools_sha256", "tools_sha256",
        )), "same discovery route tools and archived source pin")
        groups = run["observations"]
        left, right = (groups[mode] for mode in text_by_mode)
        require(left["verification"] == right["verification"] and left["authored_impl"] == right["authored_impl"] and
                left["authored_impl"] == managed[0]["observations"]["authored"]["implementation"],
                "same authored subject across discovery modes")
        for mode, group in groups.items():
            assumptions(group["verification"][0], nested=False)
            require(group["reimport_status"] == "unchecked" and
                    group["phases"] == ["dependencies_loaded", "leaf_published"], (mode, "exact phases"))
            text = profiles(group["profiles"])
            text_by_mode[mode].add(tuple(text[opt] for opt in ("O0", "O3")))
            identities.add(group["snapshot"])
    restricted, restored = (next(iter(text_by_mode[mode])) for mode in text_by_mode)
    require(all(len(item) == 1 for item in text_by_mode.values()) and len(identities) == 6 and
            restored == tuple(summary["stable_text_sha256"][opt] for opt in ("O0", "O3")) and
            restricted[0] != restored[0] and restricted[1] == restored[1], "discovery text and identity contrast")
    forbidden = {"boogie", "dotnet", "java", "why3", "z3"}
    for mode, attempts in published_comparison["execve_attempts"].items():
        require(attempts["rustc"] == 2 and attempts["fixture O0"] == attempts["fixture O3"] == 4 and
                not forbidden.intersection(attempts), (mode, "retained process trace projection"))
    return {"selector": calls, "legacy_groups": workload_count, "managed_launches": len(managed) * 2 * len(inputs),
            "discovery_launches": len(isolated) * 2 * 2 * len(inputs), "distinct_discovery_snapshots": len(identities),
            "bounded_assumptions": {"primitives": 4, "syscalls": 14},
            "discovery_matches_managed_text": {"O0": False, "O3": True}}


def verify_action(read, receipt):
    """Evaluate raw built-object counts, path dependence and exact source/contract distinctions."""
    record = receipt("C", "evidence")
    source = record["exact_source_relationship"]
    for filename, expected_digest in record["fixture_sha256"].items():
        require(digest(read(artifact_path("C", filename))) == expected_digest, (filename, "RT-11 fixture identity"))
    for filename, expected_digest in record["sources_sha256"].items():
        require(digest(read(filename, record["pin"])) == expected_digest, (filename, "RT-11 source identity"))
    ids = source["provider_identities"].values()
    require(all(len({ident[k] for ident in ids}) == 1 for k in ("api", "provided", "supply")) and
            len({ident["required"] for ident in ids}) == 3, "provider builds retain implementation and public contract")
    require(source["baseline"]["edge"]["callee_impl_hash"] == source["edited"]["edge"]["callee_impl_hash"] and
            all(source["baseline"]["edge"][k] != source["edited"]["edge"][k]
                for k in ("caller_impl_hash", "required_contract_hash")) and
            source["baseline"]["boogie_source_sha256"] != source["edited"]["boogie_source_sha256"] and
            source["baseline"]["status"] == source["edited"]["status"] == "VERIFIED", "actual call and proof change")
    require(source["weak"]["status"] == "UNKNOWN" and source["weak_commit"] == "VerificationFailed" and
            source["stale_dependency"]["code"] == "Conflict", "action refusal contrasts")
    observations = record["native_comparison"]["observations"]
    for group in observations.values():
        for row in group.values():
            require((row["compiler_invocations"], row["result"], row["build_report"]) == (1, 41, "unchecked"),
                    "stable result projection")
    for key in ("generated", "executable_section_sha256", "exports"):
        require(observations["fresh"]["edited"][key] == observations["primed"]["edited"][key] ==
                observations["primed"]["repeat"][key], (key, "stable edited observable"))
    require({val["code"] for val in record["native_comparison"]["refusal"].values()} == {"InvalidArguments"},
            "remote argument rejected by ordinary API")
    producer = read(artifact_path("C", "check.py")).decode()
    require("remote_offer" in producer and "InvalidArguments" in producer, "remote-offer control source")

    controls = record["action_comparison"]
    require(controls["provider_only_projection_aliases_actual_edit"] and
            all(row == {"named_changes": True, "positional_changes": True}
                for row in controls["detached_action_encoders"].values()) and
            controls["authority_claim_control"] == {"different_receipt_scope": True, "same_compilation_action": True},
            "candidate identity contrasts")
    by_seed = {}
    for seed in (37, 91):
        raw = receipt("C", f"samples-{seed}")
        pairs = raw["pairs"]
        require(len(pairs) == 3 and raw["unit"] == "ns", "matched timing samples")
        edited = [pair["samples"][route]["edited"] for pair in pairs for route in ("fresh", "primed")]
        archives = {row["archive_sha256"] for row in edited}
        objects = {tuple(sorted(row["native_object_sha256"].items())) for row in edited}
        samples = [row for pair in pairs for route in pair["samples"].values() for row in route.values()]
        require(len(samples) == 12 and len(archives) == len(objects) == 6 and
                all((row["native_object_source_path_occurrences"], row["rust_metadata_source_path_occurrences"]) ==
                    (2, 1) for row in samples), "full identities and path-bearing samples")
        timings = {}
        for route in ("fresh", "primed"):
            durations = [pair["samples"][route]["edited"]["elapsed_ns"] for pair in pairs]
            timings[route] = [min(durations), median(durations), max(durations)]
        by_seed[str(seed)] = {"subjects": len(samples), "edited_distinct_objects": len(objects),
                              "min_median_max_ns": timings}
    return by_seed


def verify_git_recovery(read, receipt):
    """Cross-check caller-preserving outcomes and count archived process exits by exact phase."""
    record = receipt("G", "evidence")
    runner = ast.parse(read(artifact_path("G", "run.py")))
    require(any(isinstance(node, ast.FunctionDef) and node.name == "one_crash" for node in runner.body),
            "named local recovery producer")
    expected_archive = read(
        "research/toolchain-and-collaboration/RT-24/COMMON-IDENTITY-HISTORIES-01/evidence.json", record["baseline"]
    )
    require(digest(expected_archive) == record["archived_historical_evidence_sha256"], "common histories identity")
    require(digest(read(artifact_path("G", "scope.md"))) == record["scope_sha256"], "frozen recovery scope")
    old = record["archived_history_outcomes"]
    cases = record["recovery_cases"]
    policies = ("stable_entity", "explicit_lineage", "scoped_slot")
    expected = {
        "body_edit": ("compatibility_required",) * 3,
        "independent_duplicate": ("unchanged_pin",) * 3,
        "merge": ("unresolved", "compatibility_required", "unresolved"),
        "presentation_rename": ("unchanged_pin",) * 3,
        "same_value_recreation_in_slot": ("unresolved", "unresolved", "lifetime_changed"),
        "scoped_move": ("authority_required", "authority_required", "unresolved"),
        "split": ("unresolved", "multiple_successors", "unresolved"),
    }
    phases = {
        "partial_export": (False, False, False), "prepared": (True, False, False),
        "published": (True, True, False), "finalized": (True, True, True),
    }
    require(cases.keys() == expected.keys() and cases.keys() <= old.keys(), "all seven retained histories")
    counts = Counter()
    clones = 0
    for name, group in cases.items():
        require(set(group) == set(policies), (name, "all three candidate policies"))
        for policy, route in zip(policies, expected[name], strict=True):
            case = group[policy]
            mapping = case["mapping"]
            require(mapping["before"] == old[name]["before"] and mapping["candidate"] == old[name]["after"],
                    (name, policy, "exact archived before and after"))
            require(all(c["old_pin"] == c["preserved_pin"] and c["old_caller_hash"] == c["selected_caller_hash"] and
                        c["retarget_proposal"] == route for c in mapping["callers"]), (name, policy, route))
            require(case["exits"].keys() == phases.keys(), (name, policy, "complete stages"))
            commits = set()
            for phase, expected_states in phases.items():
                item = case["exits"][phase]
                states = tuple(item["checkpoint"][key] for key in ("prepared", "git_published", "result_recorded"))
                recovered = item["recovered"]
                require(states == expected_states and item["process_exit"] == 37 and item["repeat_identical"] and
                        recovered["status"] == "committed" and recovered["snapshot"] == old[name]["after"]["snapshot"] and
                        recovered["mapping_revision"] == mapping["mapping_revision"], (name, policy, phase))
                commits.add(recovered["commit"])
                counts[phase] += 1
                clones += item["fresh_clone"]
            require(len(commits) == 1, (name, policy, "same commit from all interruption points"))
    for name in ("presentation_rename", "same_value_recreation_in_slot"):
        before, after = (old[name][key] for key in ("before", "after"))
        require(before["snapshot"] == after["snapshot"] and before["tree"] != after["tree"], name)
    require(clones == 21 and set(counts.values()) == {21} and sum(counts.values()) == 84 and
            len(record["negative_controls"]) == 6 and record["divergent_control"]["merge_tree_exit"] == 1 and
            set(record["divergent_control"]["policies"].values()) == {"unresolved_conflict_no_publication"},
            "full bounded recovery product")
    return {"histories": len(cases), "policies": len(policies), "exits": counts, "independent_clones": clones,
            "six_negative_controls": record["negative_controls"]}


def main():
    select_reports()
    exact_inputs = {}
    contents = {}

    def read(path, revision=PIN):
        address = f"{revision}:{path}"
        if address not in contents:
            blob = git("show", address)
            exact_inputs[address] = {"blob": git("rev-parse", address).decode().strip(), "sha256": digest(blob)}
            contents[address] = blob
        return contents[address]

    def receipt(key, stem):
        return json.loads(read(artifact_path(key, f"{stem}.json")))

    claims = {}
    coverage = Counter()
    classes = Counter()
    for item in csv.DictReader((HERE / "claims.tsv").open(), delimiter="\t"):
        key, claim = item["report"], item["id"]
        path = report_path(key)
        line = int(item["line"])
        text = read(path).decode().splitlines()[line - 1]
        for reference in item["evidence"].split("+"):
            filename = reference.split(":", 1)[0]
            read(artifact_path(key, filename))
        require(claim not in claims and all(item.values()) and text.strip(), (claim, "exact claim location"))
        claims[claim] = {"path": path, "line": line, "line_sha256": digest(text.encode()),
                         "class": item["class"], "affected_decision": item["affected_decision"]}
        coverage[key] += 1
        classes[item["class"]] += 1
    require(set(coverage) == REPORTS.keys() and len(claims) == 30, "material ledger coverage")
    authorities = {}
    for adr in ADRS:
        path = f"draft/adr/{adr}.md"
        source = read(path).decode().splitlines()
        status = next(line for line in source if line.startswith("- **Status"))
        require("Accepted" in status, (adr, "decision authority"))
        authorities[adr] = status
    out = {
        "schema": "llmlang.rt00.implementation-claim-census.v1", "base": BASE, "checkpoint": PIN,
        "git": git("--version").decode().strip(), "python": platform.python_version(),
        "report_count": len(REPORTS), "claim_counts": coverage, "classes": classes, "claims": claims,
        "archived_authority_statuses": authorities, "claims_tsv_sha256": digest((HERE / "claims.tsv").read_bytes()),
        "independent": {"baml": verify_baml(read, receipt), "io": verify_io(read, receipt),
                        "action": verify_action(read, receipt), "snapshot_recovery": verify_git_recovery(read, receipt)},
        "exact_inputs": exact_inputs,
    }
    print(json.dumps(out, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
