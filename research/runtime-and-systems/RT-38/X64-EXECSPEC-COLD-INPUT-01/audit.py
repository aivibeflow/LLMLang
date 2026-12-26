"""Check exact ExecSpec dependencies, fresh input identity, and scoped resource observations."""

from collections import deque
from hashlib import sha256
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
RT = HERE.parent
INPUTS = RT / "SEL4-X64-PROOF-INPUT-READY-01/evidence.json"
OFFICIAL = RT / "X64-OFFICIAL-JOB-LOGS-01/public-excerpts.json"
CENSUS = RT / "X64-PROOF-ADMISSION-CENSUS-01/theory-edges.jsonl"
ROW = re.compile(r"Finished\s+(\S+)\s+passed\s+\((\d+:\d+:\d+) real, (\d+:\d+:\d+) cpu,\s+([0-9.]+)GB\)")


def read(path):
    return json.loads(path.read_bytes())


def digest(data):
    return sha256(data).hexdigest()


def session_closure(start, declarations):
    seen, pending = set(), deque([start])
    while pending:
        session = pending.popleft()
        if session in seen:
            continue
        seen.add(session)
        if session in declarations:
            node = declarations[session]
            pending.extend((node["parent"], *node["imports"]))
    return {"local": sorted(seen & declarations.keys()), "external": sorted(seen - declarations.keys())}


def commands():
    raw = (HERE / "upstream-execspec-dry-run.log").read_text()
    assert "Testing for L4V_ARCH='X64', L4V_FEATURES='', L4V_PLAT='', INPUT_NUM_DOMAINS=''" in raw
    names = re.findall(r"(?m)^([\w-]+)\n  #> cd ", raw)
    assert names == ["isabelle", "Lib", "kernel-config", "haskell-translator", "ASpec-files", "ExecSpec"]
    assert "make ExecSpec" in raw
    return names


def seconds(time):
    hours, minutes, second = map(int, time.split(":"))
    return hours * 3600 + minutes * 60 + second


def official(names):
    upstream = read(INPUTS)
    broader = upstream["regression"]["detail"]
    result = {}
    for job, archived in read(OFFICIAL).items():
        all_rows = {}
        for line in archived["test_rows"]:
            match = ROW.search(line["text"])
            assert match
            target, wall, cpu, memory = match.groups()
            assert target not in all_rows
            all_rows[target] = {"line": line["line"], "real_seconds": seconds(wall),
                                "cpu_seconds": seconds(cpu), "sampled_pss_gib": memory}
        heaps = {}
        for line in archived["restored_heap_entries"]:
            observed = line["text"].split()[-1]
            name = observed.rsplit("/", 1)[-1]
            if name in {"Word_Lib", "Lib", "ExecSpec", "ASpec", "Refine", "CSpec", "CRefine"}:
                heaps[name] = {"line": line["line"], "provider": observed.rsplit("/", 2)[-2]}
        assert all(name in heaps for name in ("Word_Lib", "Lib", "ExecSpec"))
        groups = {}
        for label, selected in (("ExecSpec_regression", names), ("full_selected_regression", broader)):
            samples = {name: all_rows[name] for name in selected}
            largest = max(samples, key=lambda key: float(samples[key]["sampled_pss_gib"]))
            groups[label] = {"rows": samples, "sum_real_seconds": sum(row["real_seconds"] for row in samples.values()),
                             "sum_cpu_seconds": sum(row["cpu_seconds"] for row in samples.values()),
                             "largest_sampled_pss_gib": samples[largest]["sampled_pss_gib"],
                             "largest_sample": largest}
        result[job] = {"restored_heaps": heaps, "groups": groups}
    return result


def own_generated_inputs():
    runs = {}
    for label in ("first", "second"):
        record = read(HERE / f"preparation-{label}.json")
        manifest = (HERE / f"{label}-inputs.sha256").read_bytes()
        assert digest(manifest) == record["proof_input_manifest_sha256"]
        listed = {line.split("  ", 1)[1]: line.split("  ", 1)[0] for line in manifest.decode().splitlines()}
        assert len(listed) == 76
        assert all(row["sha256"] == listed[name] for name, row in record["design_files"].items())
        assert record["config"]["exact_machine_theory_sha256"] == listed["spec/machine/X64/Kernel_Config.thy"]
        assert record["config"]["definitions"]["numDomains"]["value"] == "16"
        assert record["config"]["definitions"]["CONFIG_FASTPATH"]["value"] == "True"
        assert record["config"]["definitions"]["config_ARCH_X86_64"]["value"] == "True"
        assert record["local_isabelle_sessions_executed"] == 0
        runs[label] = record
    left, right = runs.values()
    for key in ("design_files", "tools", "source_commits", "git_tree_roots", "word_setup"):
        assert left[key] == right[key]
    for key in left["config"].keys() - {"exact_machine_theory_sha256", "theory_bytes"}:
        assert left["config"][key] == right["config"][key]
    assert left["config"]["exact_machine_theory_sha256"] != right["config"]["exact_machine_theory_sha256"]
    assert left["design_bytes"] == right["design_bytes"] == 667617
    return runs


def main():
    names = commands()
    previous = read(INPUTS)
    declarations = previous["declared_sessions"]["local"]
    measured = own_generated_inputs()
    closures = {name: session_closure(name, declarations) for name in previous["regression"]["requested"]}
    selected = closures["ExecSpec"]
    assert len(selected["local"]) < min(len(row["local"]) for name, row in closures.items() if name != "ExecSpec")
    edges = [json.loads(line) for line in CENSUS.read_text().splitlines()]
    generated = {edge["paths"][0] for edge in edges
                 if "ExecSpec" in edge["contexts"] and edge["resolution"] == "generated"}
    unresolved = [edge for edge in edges if "ExecSpec" in edge["contexts"] and edge["resolution"] == "unresolved"]
    assert len(unresolved) == 1 and unresolved[0]["name"] == "Kernel_Config"
    assert unresolved[0]["from"] == "spec/machine/X64/Platform.thy"
    assert all(path in measured["first"]["design_files"] for path in generated)
    smoke = read(HERE / "host-sample.json")
    disk_use_change = smoke["available_before_pull_bytes"] - smoke["available_after_pull_bytes"]
    assert disk_use_change == 3873284096
    print(json.dumps({
        "declared_session_closures": closures, "observed_execspec_regression_selection": names,
        "tracked_execspec_generated_import_targets": sorted(generated),
        "previously_unavailable_edge_now_prepared": unresolved[0],
        "official_warm_jobs": official(names),
        "one_hosted_smoke_pull_disk_use_change_bytes": disk_use_change,
        "cold_execspec_sessions_executed": 0,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
