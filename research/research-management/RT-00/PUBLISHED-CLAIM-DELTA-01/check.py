"""Reconcile a fixed report census and audit selected archived evidence."""

import csv
import gzip
import hashlib
import json
import platform
import re
import subprocess
from collections import Counter
from functools import cache
from pathlib import Path, PurePosixPath


HERE = Path(__file__).resolve().parent
P = json.loads((HERE / "protocol.json").read_bytes())
REV = P["revision"]
START = P["start_exclusive"]
RT38 = "research/runtime-and-systems/RT-38/"
RT33 = "research/formal-verification/RT-33/"
RT11 = "research/toolchain-and-collaboration/RT-11/"
RT19 = "research/toolchain-and-collaboration/RT-19/"


def git(*args):
    return subprocess.check_output(["git", "-C", str(HERE.parents[3]), *args])


@cache
def load(path):
    return git("show", f"{REV}:{path}")


def parsed(path):
    raw = load(path)
    return json.loads(gzip.decompress(raw) if path.endswith(".gz") else raw)


def frozen_roster():
    eligibility = P["eligibility"]
    delta = git("diff", "--name-status", START, REV, "--", *eligibility["directions"]).decode()
    reports = {}
    for line in delta.splitlines():
        change, path = line.split("\t", 1)
        if re.search(eligibility["report_path_suffix_regex"], path):
            blob = git("rev-parse", f"{REV}:{path}").decode().strip()
            reports[path] = {"change": change, "blob": blob}
    assert reports == P["reports"]
    return reports


def added_lines(path):
    diff = git("diff", "--unified=0", START, REV, "--", path).decode()
    lines = set()
    for start, size in re.findall(r"^@@ .* \+(\d+)(?:,(\d+))? @@", diff, flags=re.MULTILINE):
        first = int(start)
        lines.update(range(first, first + int(size or "1")))
    return lines


def claim_map():
    reports = frozen_roster()
    labels = {path if not path.endswith("/REPORT.md") else str(PurePosixPath(*PurePosixPath(path).parts[-2:])): path
              for path in reports}
    labels = {PurePosixPath(key).name if not key.endswith("/REPORT.md") else key: value
              for key, value in labels.items()}
    assert len(labels) == len(reports)
    structural = json.loads((HERE / "structure.json").read_bytes())
    assert {row["path"] for row in structural["reports"]} == set(reports)
    warnings = {row["path"]: len(row["warnings"]) for row in structural["reports"]}
    assert sum(warnings.values()) == structural["warnings"]
    rows = []
    anchors = set()
    for item in csv.DictReader((HERE / "claims.tsv").open(encoding="utf-8"), delimiter="\t"):
        path = labels[item["report"]]
        line = int(item["line"])
        assert (path, line) not in anchors
        anchors.add((path, line))
        if reports[path]["change"] == "M":
            assert line in added_lines(path)
        text = load(path).decode().splitlines()[line - 1].strip()
        evidence = str(PurePosixPath(path).parent / item["evidence"])
        blob = git("rev-parse", f"{REV}:{evidence}").decode().strip()
        assert text and load(evidence)
        assert all(item[key] for key in ("result", "scope", "falsifier", "decision"))
        rows.append({"path": path, "line": line, "line_sha256": hashlib.sha256(text.encode()).hexdigest(),
                     "evidence": evidence, "evidence_git_blob": blob, "class": item["class"]})
    assert {row["path"] for row in rows} == set(reports)
    unflagged = sorted(path for path, count in warnings.items() if not count)
    return {
        "claims": rows, "claim_classes": dict(sorted(Counter(row["class"] for row in rows).items())),
        "report_roster": len(reports), "warnings": sum(warnings.values()), "unflagged_reports": unflagged,
        "unflagged_claim_groups": sum(row["path"] in unflagged for row in rows),
    }


def latest_init_to_sipi(events):
    init = [int(line[:11]) for line in events if "Deliver INIT IPI" in line]
    sipi = [int(line[:11]) for line in events if "Deliver Start Up IPI" in line]
    return sipi[-1] - init[-1]


def read_register(response, pattern):
    match = re.search(pattern, response, flags=re.MULTILINE)
    return int(match[1].replace("_", ""), 16)


def vmxon_steps(observation):
    raw = observation["raw"]
    result = {}
    for event in observation["events"]:
        if event["name"] != "vmxon":
            continue
        cpu = event["cpu"]
        _, selection, before, control, _, step, after = raw[event["trace_index"]:event["trace_index"] + 7]
        assert (selection["command"], before["command"], control["command"], step["command"], after["command"]) == (
            f"cpu {cpu}", "r", "creg", f"step {cpu} 1", "r")
        assert read_register(control["response"], r"^CR4=0x([0-9a-f]+)") & (1 << 13)
        rip = r"^rip: ([0-9a-f_]+)"
        advance = read_register(after["response"], rip) - read_register(before["response"], rip)
        flags = read_register(after["response"], r"^eflags: 0x([0-9a-f]+)")
        assert advance == 6 and not (flags & ((1 << 6) | 1))
        result[cpu] = advance
    return result


def kernel():
    path = RT38 + "PC99-COMBINED-MANIFEST-01/"
    detailed = parsed(path + "raw-observation.json")["states"]
    coarse = parsed(path + "coarse-observation.json")["states"]
    comparison = {}
    for name in detailed:
        fine, sparse = detailed[name], coarse[name]
        assert fine["elf_sha256"] == sparse["elf_sha256"]
        assert fine["configuration_sha256"] == sparse["configuration_sha256"]
        fine_events = fine["observation"]["events"]
        sparse_events = sparse["observation"]["events"]
        endpoints = {"boot_node", "user_probe"}
        fine_present = endpoints & {event["name"] for event in fine_events}
        sparse_present = endpoints & {event["name"] for event in sparse_events}
        fine_vmxon = vmxon_steps(fine["observation"])
        assert fine_present == endpoints
        if name == "combined":
            assert sorted(fine_vmxon) == [0, 1] and not sparse_present
            assert {event["name"] for event in fine_events} >= {"vtd_init", "vtd_zero_units"}
            assert len({state["elf_sha256"] for state in detailed.values()}) == 2
            io_count = next(event["trace_index"] for event in fine_events if event["name"] == "vtd_init_num_iopts")
            args = fine["observation"]["raw"][io_count + 2]
            assert args["command"] == "r" and read_register(args["response"], r"^rdi: ([0-9a-f_]+)") == 0
        else:
            assert not fine_vmxon and sparse_present == endpoints
        comparison[name] = {
            "vmxon_instruction_advances_by_cpu": fine_vmxon,
            "coarse_endpoints": sorted(sparse_present),
            "detailed_endpoints": sorted(fine_present),
            "init_sipi_tick_delta_detailed": latest_init_to_sipi(fine["observation"]["apic_log"]),
            "init_sipi_tick_delta_coarse": latest_init_to_sipi(sparse["observation"]["apic_log"]),
        }
    assert comparison["combined"]["init_sipi_tick_delta_detailed"] == 5
    assert comparison["combined"]["init_sipi_tick_delta_coarse"] == 0
    fs = parsed(RT38 + "PC99-IRQ-FS-CONTEXT-01/raw-observation.json")["runs"]
    assert len(fs) == 4
    for name, run in fs.items():
        linked = run["linked"]
        for inst in ("store_bytes", "load_bytes"):
            assert int.from_bytes(bytes.fromhex(linked[inst])[-4:], "little") == linked["slot_offset"] == 0x2F0
        expected_base = run["user"]["tls_value"] if name.endswith("/write") else 0
        marker = int.from_bytes(bytes.fromhex(run["user"]["marker_bytes"]), "little") if expected_base else 0
        assert all(int.from_bytes(bytes.fromhex(run["memory"][key]), "little") == expected_base
                   for key in ("saved-slot", "restore-slot"))
        for register, expected in {"r13": expected_base, "r15": marker}.items():
            samples = [int(line.split(": ")[1].replace("_", ""), 16) for line in run["trace"]
                       if line.startswith(register + ": ")]
            assert samples[-1] == expected
    return {"combined_observer": comparison, "fs_runs": len(fs)}


def bazel():
    run = parsed(RT11 + "ACTION-BAZEL-CONSUMER-01/replay.json")
    assert len(run["cases"]) == 4
    statuses = {case["actual_action"]["dependencies"]["Directory"]["status"] for case in run["cases"].values()}
    assert statuses == {404}
    roots, commands = set(), set()
    outcomes = {}
    for name, case in run["cases"].items():
        action = case["actual_action"]
        assert action["key"].startswith(hashlib.sha256(bytes.fromhex(action["action_hex"])).hexdigest())
        root = action["dependencies"]["Directory"]
        roots.add(root["digest"])
        commands.add(action["dependencies"]["Command"]["digest"])
        launch = case["reader"]["spawn"]
        assert launch["cacheHit"] and not case["writer"]["spawn"]["cacheHit"]
        assert launch["actualOutputs"] == case["writer"]["spawn"]["actualOutputs"]
        object_role = next(item for item in launch["actualOutputs"] if item["path"].endswith("/choice.o"))
        assert object_role["digest"]["hash"] == case["clean"]["receipt"]["object"]["sha256"]
        assert len(launch["actualOutputs"]) == 2 and case["reader"]["probe"] == case["clean"]["probe"]
        outcomes[name] = {"native": case["reader"]["probe"], "host_paths": len(case["clean"]["source_discovery"]["observed_host_files"])}
    assert len(roots) == 4 and len(commands) == 1
    access = run["authority"]
    assert access["direct_ac_status"] == {"retained_reader": 200, "revoked": 401}
    assert access["retained_reader"]["spawn"]["cacheHit"]
    assert access["revoked"]["exit"] == 0 and access["revoked"]["spawn"]["runner"] == "local"
    assert not access["revoked"]["spawn"]["cacheHit"]
    return {"outputs": outcomes, "distinct_input_roots": len(roots), "revoked_fallback": True}


def metadata():
    path = RT11 + "ORDINARY-RUSTC-METADATA-CONSUMER-01/"
    run = parsed(path + "replay.json")
    earlier = parsed(path + "preliminary.json")
    assert earlier["cases"] == run["cases"]
    cases = run["cases"]
    stdout = {case["stdout"] for case in cases.values() if "stdout" in case}
    assert stdout == {"0,0,7,0,0,7,1,2,7,0,0,7,1,2,7\n"}
    executed = [case for case in cases.values() if "stdout" in case]
    assert len(executed) == 6 and all(case["exit"] == 0 for case in executed)
    groups = {}
    for label in ("direct", "transitive"):
        binaries = {case["compiled"]["sha256"] for name, case in cases.items()
                    if name.startswith(label + "_") and "stdout" in case}
        assert len(binaries) == 1
        groups[label] = binaries.pop()
    assert len(set(groups.values())) == 2
    refused = [case for case in cases.values() if case["exit"]]
    assert len(refused) == 3 and all(case["compiled"] is None for case in refused)
    errors = Counter(error["code"] for case in refused for error in case["errors"] if error["code"])
    assert errors == {"E0432": 1, "E0460": 2}
    headers = run["headers"]
    warm, fresh, v1 = (headers[key] for key in ("warm_edited", "fresh_edited", "warm_base"))
    assert warm["crate_hash"] == fresh["crate_hash"] != v1["crate_hash"]
    assert warm["sha256"] != fresh["sha256"]
    return {"executed": len(executed), "distinct_executable_groups": len(set(groups.values())), "refusals": errors,
            "rmeta_delta_bytes": warm["bytes"] - fresh["bytes"],
            "root_offset_delta_bytes": warm["root_offset"] - fresh["root_offset"]}


def restart():
    counts = Counter()
    for seed in (37, 91):
        record = parsed(RT19 + f"TRACKED-IMPORT-RESTART-01/evidence-{seed}.json")
        assert set(record["routes"]) == {"http", "mcp-stdio"}
        for route in record["routes"].values():
            counts["sequences"] += 1
            assert route["stale"] == {"code": "StaleRevision", "message": "current revision is 1"}
            counts["stale_refusals"] += 1
            assert route["workspaces_before"] == route["workspaces_after"]
            assert {name: row["revision"] for name, row in route["workspaces_after"].items()} == {"edited": 1, "sibling": 0}
            counts["workspaces"] += len(route["workspaces_after"])
            assert route["old_after_restart"] == {name: row["spg"] for name, row in route["imported"].items()}
            for view in (route["imported"], route["refreshed"]):
                for row in view.values():
                    source, spg = row["git_source"], row["spg"]
                    assert (source["helper"], source["main"], source["dependencies"]) == (
                        spg["helper"], spg["main"], spg["manifest"]["dependencies"])
                    counts["git_spg_agreements"] += 1
            for checkout in ("checkout_old", "checkout_fresh"):
                assert route[checkout]["status"] == ""
                counts["tracked_files"] += len(route[checkout]["files"])
    return dict(counts)


def verification():
    scope = {}
    for seed in (37, 91):
        data = parsed(RT33 + f"VCG-COMPOSITION-PHASE-01/timings-{seed}.json")
        repeat_solver_counts = [sum(phase["category"] == "solver" for phase in case["native"][1]["phases"])
                                for case in data["cases"]]
        assert repeat_solver_counts == [0, 1, 0, 1, 0]
        audit = parsed(RT33 + f"VCG-CROSS-PARENT-WRITES-01/audit-{seed}.json")
        max_violations = {name: max(goal["violations"] for goal in row["goals"])
                          for name, row in audit["cases"].items()}
        assert max_violations == {"negative_parent": 15, "redirected": 3, "reference": 0, "reordered": 3}
        scope[str(seed)] = {"repeat_solver_calls": repeat_solver_counts, "finite_max_violations": max_violations}
    path = RT33 + "VCG-MIGRATION-EVIDENCE-REVIEW-01/"
    coverage = parsed(path + "coverage.json")
    cases = parsed(path + "live-37.json.gz")["cases"]
    passed = sum(case["disposition"] == "passed" for case in cases.values())
    assert passed == 5 and len(cases) == 6 and coverage["qualified_whole_managed_groups"] == 0
    prefix = cases["check_stdlib_read_prefix"]
    assert [rpc["method"] for rpc in prefix["rpc"]] == ["import_package"] * 4 + ["verify_workspace"]
    scalar = prefix["rpc"][-1]["evidence"]
    assert scalar["status"] == "ERROR" and "Boogie was not found" in scalar["diagnostic"]
    statuses = Counter(row["status"] for row in scalar["syscall_checks"])
    assert statuses == {"PROVED_UNDER_ASSUMPTION": 6}
    assert prefix["actual_direct_z3_checks_by_operation"] == {"verify_workspace": 21}
    return {"bounded_checks": scope, "managed_groups": coverage["required_graph"]["managed_provisioning_instances"],
            "whole_groups_qualified": coverage["qualified_whole_managed_groups"], "selected_passes": passed,
            "selected_scenarios": len(cases), "scalar_direct_z3_checks": 21, "scalar_assumption_rows": statuses}


if __name__ == "__main__":
    print(json.dumps({
        "revision": REV, "python": platform.python_version(), "census": claim_map(),
        "kernel": kernel(), "bazel": bazel(), "metadata": metadata(), "restart": restart(),
        "verification": verification(),
    }, indent=2, sort_keys=True))
