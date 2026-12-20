#!/usr/bin/env python3
"""Recompute release replay dispositions from selector, live log, and JUnit."""
import argparse
import ast
import hashlib
import json
import re
from pathlib import Path
from xml.etree import ElementTree

REGRESSION = """AInvs ASpec ASpec-files BaseRefine CBaseRefine CKernel CParser
CRefine CSpec ExecSpec Lib Refine c-kernel haskell-translator isabelle kernel-config""".split()
ARCHITECTURE = "Testing for L4V_ARCH='X64', L4V_FEATURES='', L4V_PLAT='', INPUT_NUM_DOMAINS=''"
PINS = ("12c300e75bb0ca0c82f76496fafacd7e614c0aba", "62e345c240a15671484530b4e6e069ce266c28d7")
PROTOCOL = "1413dd321938d2116d93df7d56411e91563ae61e"

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def selector_order(text):
    lines = text.splitlines()
    assert lines[0] == ARCHITECTURE
    assert "16 tests selected:" in lines
    names = [line for line in lines[lines.index("16 tests selected:") + 1:]
             if re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]*", line)]
    assert sorted(names) == sorted(REGRESSION), names
    return names

def selected_commands(text, order):
    records = {}
    active = None
    for line in text.splitlines():
        if line in order:
            active = line
            records[active] = {}
        elif active and line.startswith("  #> cd "):
            records[active]["directory"] = line.removeprefix("  #> cd ")
        elif active and line.startswith("  #> "):
            records[active]["command"] = line.removeprefix("  #> ")
        elif active and line.startswith("  -- depends: "):
            records[active]["dependencies"] = ast.literal_eval(line.removeprefix("  -- depends: "))
    assert list(records) == order
    assert all(set(row) == {"command", "directory", "dependencies"} for row in records.values())
    assert len({row["command"] for row in records.values()}) == len(order)
    return records

def session_observations(names, log):
    indexed = {name: {"build_starts": [], "build_finishes": [], "failure_markers": [],
                      "completed_theories": set()} for name in names}
    for i, line in enumerate(log.splitlines(), 1):
        start = re.match(r"^(?:Building|Running) (\S+) \.\.\.", line)
        finish = re.match(r"^Finished (\S+) \(", line)
        failed = re.match(r"^(\S+) FAILED(?:\s|$)", line)
        theory = re.match(r"^\S+: theory ([^.\s]+)\.(\S+) 100%(?:\s|$)", line)
        for match, key in ((start, "build_starts"), (finish, "build_finishes"),
                           (failed, "failure_markers")):
            if match and match[1] in indexed:
                indexed[match[1]][key].append(i)
        if theory and theory[1] in indexed:
            indexed[theory[1]]["completed_theories"].add(theory[0].split()[2])
    for row in indexed.values():
        row["completed_theories"] = sorted(row["completed_theories"])
        if row["failure_markers"]:
            disposition = "failure marker present"
        elif row["build_finishes"]:
            disposition = "finished session marker"
        elif row["build_starts"]:
            disposition = "started without observed finish"
        elif row["completed_theories"]:
            disposition = "theories processed through another session"
        else:
            disposition = "no execution observed"
        row["disposition"] = disposition
    return indexed

def regression_observations(order, log, junit_text):
    live = {}
    for match in re.finditer(r"^  Finished (\S+)\s+(passed|FAILED|TIMEOUT|STUCK|SKIPPED|CANCELLED|ERROR)\b", log, re.M):
        assert match[1] in order and match[1] not in live
        live[match[1]] = match[2]
    final = {}
    if junit_text:
        for case in ElementTree.fromstring(junit_text).findall("testcase"):
            name = case.get("name")
            assert name in order and name not in final
            errors = case.findall("error")
            failures = case.findall("failure")
            if errors:
                final[name] = {"status": errors[0].get("type"), "detail": (errors[0].text or "").splitlines()[:1]}
            elif failures:
                final[name] = {"status": "failure"}
            else:
                final[name] = {"status": "passed"}
            if name in live:
                assert (live[name] == "passed") == (final[name]["status"] == "passed"), name
        assert list(final) == order
    rows = {name: {"live": live.get(name), "junit": final.get(name)} for name in order}
    return rows, [name for name in live if live[name] != "SKIPPED"]

def recompute(path, subject_dir):
    common_artifacts = {
        "subjects.json", "source-roster.json", "selector.log", "selector.exit",
        "selector-missing-cparser.log", "selector-missing-cparser.exit",
        "system-heaps.sha256",
    }

    def locate(name):
        directory = subject_dir if name in common_artifacts else path
        return directory / name

    def read(name):
        artifact = locate(name)
        return artifact.read_text() if artifact.is_file() else ""
    selector = read("selector.log")
    negative = read("selector-missing-cparser.log")
    assert read("selector.exit").strip() == "0"
    assert read("selector-missing-cparser.exit").strip() == "2"
    assert "depend on removed tests: CRefine" in negative
    order = selector_order(selector)
    bound = json.loads(read("subjects.json"))
    assert tuple(bound["pins"][name]["commit"] for name in ("l4v", "seL4")) == PINS
    assert bound["architecture"] == "X64/PC99" and bound["protocol_commit"] == PROTOCOL
    source = json.loads(read("source-roster.json"))
    names = sorted(set(source["local"]) | set(source["external"]))
    log = read("replay.log")
    labels = session_observations(names, log)
    regression, completion_order = regression_observations(order, log, read("junit.xml"))
    selected = selected_commands(selector, order)
    command_names = {row["command"]: name for name, row in selected.items()}
    execution_order = []
    for cmd in re.findall(r"^    command: (.+)$", log, re.M):
        cmd = re.sub(r" \[[^\]]+\]$", "", cmd)
        if cmd not in command_names:
            raise ValueError(f"launcher issued an undeclared command {cmd!r}")
        execution_order.append(command_names[cmd])
    assert len(execution_order) == len(set(execution_order))
    assert completion_order == execution_order[:len(completion_order)]
    for name in execution_order:
        regression[name]["started"] = True
    build_plan = sorted(set(re.findall(r"^Session \S+/(\S+)(?:\s|$)", log, re.M)))
    inherited_heaps = {}
    for line in read("system-heaps.sha256").splitlines():
        checksum, path_name = line.split(maxsplit=1)
        inherited_heaps[Path(path_name).name] = checksum
    return {"subject": bound, "selector_order": order, "isabelle_reported_plan": build_plan,
            "inherited_system_heap_sha256": inherited_heaps,
            "source_declarations": source["local"], "sessions": labels,
            "regression": regression, "regression_commands": selected,
            "regression_execution_order": execution_order, "regression_completion_order": completion_order,
            "launcher_exit": read("replay.exit").strip() or None,
            "raw_sha256": {name: digest(locate(name)) for name in
                           ("subjects.json", "source-roster.json", "selector.log",
                            "selector-missing-cparser.log", "replay.log", "replay.exit", "junit.xml",
                            "system-heaps.sha256")
                           if locate(name).is_file()}}

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("artifacts", type=Path)
    parser.add_argument("--check", type=Path)
    parser.add_argument("--subject-dir", type=Path)
    args = parser.parse_args()
    receipt = recompute(args.artifacts, args.subject_dir or args.artifacts)
    if args.check:
        assert receipt == json.loads(args.check.read_text()), "receipt differs from raw evidence"
    print(json.dumps(receipt, indent=2, sort_keys=True))
