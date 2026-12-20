"""Independently recompute archived outcomes for the complete pinned RT-13 report delta."""
import ast
from collections import Counter, defaultdict
from hashlib import sha1, sha256
from itertools import product
import json
import operator
from pathlib import Path
from random import Random
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "preregister.json").read_text())
PIN = PLAN["baseline"]
BASE = "research/compiler-and-translation/RT-13/"
PREFIX = "research/compiler-and-translation/PROTOTYPES/LLVM-PRESERVATION-01/"
SENTINEL = 0xABAD1234
INT32 = 1 << 31


def git(*args):
    return subprocess.check_output(["git", *args], timeout=20)


def blob(path, rev=PIN):
    return git("show", f"{rev}:{path}")


def study(folder, file="evidence.json"):
    return json.loads(blob(f"{BASE}{folder}-01/{file}"))


def digest(data):
    return sha256(data).hexdigest()


def canonical(data, *, sort=False):
    return json.dumps(data, sort_keys=sort, separators=(",", ":")).encode()


def inputs(folder, hashes):
    for path, identity in hashes.items():
        content = blob(BASE + folder + path)
        if isinstance(identity, dict):
            assert digest(content) == identity["sha256"] and len(content) == identity["bytes"], path
        else:
            assert digest(content) == identity, path


def signed(word):
    return word - 2 * INT32 if word >= INT32 else word


def divide(a, b):
    return (1 if a * b >= 0 else -1) * (abs(a) // abs(b))


def arith(family, a, b, flag):
    """Independent integer arithmetic and status, retained slot, and ordered callbacks."""
    if not flag:
        return 0, b, [a, b]
    x, y = signed(a), signed(b)
    if family == "checked_sdiv" and y == 0:
        return 2, SENTINEL, [a]
    n = x + y if family == "checked_sadd" else divide(x, y)
    if not -INT32 <= n < INT32:
        return 1, SENTINEL, [a]
    return 0, n % (2 * INT32), [a, n % (2 * INT32)]


def statistics(values, precision):
    ns = min(values), median(values), max(values)
    return [round(value / 1_000_000, precision) for value in ns]


def matched():
    folder = "MATCHED-BACKEND-MODES"
    runs = [study(folder, name) for name in ("evidence.json", "replay.json")]
    prior = study("JIT-SHARED-CONFORMANCE")
    source = (BASE + "cranelift-checked-add/run.py")
    assert "Random(20261124)" in blob(source).decode()
    assert all(digest(blob(PREFIX + file)) == value for file, value in prior["oracle_sources_sha256"].items())
    edges = (0, 1, 2, 3, INT32 - 2, INT32 - 1, INT32, INT32 + 1, 2 * INT32 - 2, 2 * INT32 - 1)
    enables = (0, 1, 2, INT32, 2 * INT32 - 1)
    random = Random(20261124)
    vectors = list(product(edges, edges, enables))
    vectors.extend((random.getrandbits(32), random.getrandbits(32), random.choice(enables)) for _ in range(4096))
    encoded = "".join(f"{a} {b} {flag}\n" for a, b, flag in vectors).encode()
    assert len(vectors) == 4596 and digest(encoded) == prior["input_sha256"]
    reference = [dict(zip(("status", "out_slot", "effects"), arith("checked_sadd", *row))) for row in vectors]
    trace = digest(canonical(reference, sort=True))
    assert trace == prior["reference_sha256"]
    reversed_rows = [i for i, row in enumerate(reference) if row["effects"] != row["effects"][::-1]]
    first = reversed_rows[0]
    want = reference[first]
    comparison = study(folder, "comparison.json")
    assert comparison["ledger_sha256"] == [digest(blob(f"{BASE}{folder}-01/{name}"))
                                           for name in ("evidence.json", "replay.json")]
    assert 'assert text_identity(args, candidate) == profiles[gcc_profile]["text"]' in blob(
        f"{BASE}{folder}-01/run.py").decode()
    times = defaultdict(list)
    jit = []
    for run in runs:
        inputs("", run["inputs"])
        assert run["inputs_sha256"] == digest(encoded) and run["oracle_sha256"] == trace
        for sample in run["samples"]:
            assert sample["cases"] == len(vectors) and sample["trace_sha256"] == trace
            times[sample["profile"]].append(sample["process_ns"])
            if sample["jit_ns"] is not None:
                assert sample["profile"] == "llvm-orc-O3"
                jit.append(sample["jit_ns"])
        assert Counter(s["profile"] for s in run["samples"]) == {name: 5 for name in run["profiles"]}
        for profile in run["profiles"]:
            fault = run["diagnostics"][profile]
            assert fault["mismatches"] == len(reversed_rows) == 3661
            assert fault["diagnostic"] == {"code": "OrderedEffectsMismatch", "input": list(vectors[first]),
                                           "expected": want, "actual": want | {"effects": want["effects"][::-1]}}
            data = run["profiles"][profile]
            if "elf" in data:
                assert data["needed"] == ["libc.so.6"]
                assert [row["origin"] for row in data["callback_locations"]] == [2, 7]
        failure = run["diagnostics"]
        assert [row["origin"] for row in failure["wrong-gcc-origin"]["observed"]] == [7, 7]
        assert "CRC mismatch" in failure["cross-release-sidecar"]
        assert ":7:5: error:" in failure["gcc-source-error"] and "unsupported integer operation" in failure["unsupported-source-shape"]
    for profile, first_run in runs[0]["profiles"].items():
        second_run = runs[1]["profiles"][profile]
        stable_keys = set(first_run) - {"build_ns", "split_ns"}
        assert all(first_run[k] == second_run[k] for k in stable_keys), profile
    for row in comparison["process"]:
        values = times[row["profile"]]
        assert row["samples"] == len(values) == 10
        scaled = [value / 1_000_000 for value in values]
        assert [row[f"{key}_ms"] for key in ("minimum", "median", "maximum")] == [min(scaled), median(scaled), max(scaled)]
    assert sum(map(len, times.values())) * len(vectors) == comparison["timed_oracle_cases"] == 275760
    return {"launches": 60, "cases": 275760, "ordered_faults_per_mode": len(reversed_rows),
            "first_fault_input": vectors[first], "trace_sha256": trace,
            "jit_min_median_max_ms": statistics(jit, 2),
            "process_min_median_max_ms": {key: statistics(rows, 2) for key, rows in times.items()}}


def descriptor(case, *, skip=False):
    """Derive the observable trace from a regular file and a selected descriptor."""
    exists = case["fd"] == "present"
    read_only = case["access"] == "read"
    bytes_after = b"sealed" if read_only else b""
    length = case["length"]
    events = []
    if not 0 <= length <= 3:
        status = 4
    else:
        good_write = exists and not read_only
        events.append(["write", "ok" if good_write else "bad-fd", length if good_write else -1])
        if good_write:
            bytes_after = b"abc"[:length]
        status = int(not good_write)
        if not skip:
            events.append(["close", "ok" if exists else "bad-fd"])
            status |= 2 * int(not exists)
            exists = False
    events.append(["probe", "ok" if exists else "bad-fd"])
    return {"events": events, "result": status, "bytes": bytes_after.hex()}


def normalize(raw, bad):
    order = []
    for event in raw["events"]:
        fields = [event["call"], {0: "ok", bad: "bad-fd"}[event["error"]]]
        if event["call"] == "write":
            fields.append(event["count"])
        order.append(fields)
    return {"events": order, "result": raw["result"], "bytes": raw["bytes"]}


def raw_events(raw):
    events = []
    for event in raw["syscall_returns"]:
        call, value = event["call"], event["raw_return"]
        row = {"call": call, "error": -value if value < 0 else 0}
        if call == "write":
            row["count"] = value if value >= 0 else -1
        events.append(row)
    return {"events": events, "result": raw["result"], "bytes": raw["bytes"]}


def fresh_native(cases, archive):
    """Compile exact archived C and independently check real Linux file observations."""
    with TemporaryDirectory(prefix="rt13-audit-") as work:
        root = Path(work)
        source = root / "lifecycle.c"
        source.write_bytes(blob(BASE + "REAL-DESCRIPTOR-LIFECYCLE-01/native.c"))
        for level in (0, 2):
            executable = root / "fixture"
            subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                            source, "-o", executable], check=True, timeout=20)
            for name, skip in [(item, False) for item in cases] + [("complete-write", True)]:
                case = cases[name]
                target = root / "file"
                target.write_bytes(b"sealed" if case["access"] == "read" else b"")
                raw = json.loads(subprocess.check_output([executable, target, case["access"], case["fd"],
                                                          str(case["length"]), str(int(skip))], timeout=5))
                raw["bytes"] = target.read_bytes().hex()
                assert normalize(raw, 9) == descriptor(case, skip=skip)
                assert raw == archive[level, "skip-close" if skip else name]
    return {"compiler": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
            "fresh_runs": 16}


def lifecycle():
    folder = "REAL-DESCRIPTOR-LIFECYCLE"
    cases = {row["id"]: row for row in study(folder, "criteria.json")["cases"]}
    ledger = study(folder)
    inputs(folder + "-01/", ledger["inputs"])
    archive = {}
    for row in ledger["results"]:
        expected = descriptor(cases[row["case"]])
        assert row["expected"] == expected == normalize(row["raw"], 9 if row["profile"] == "linux-x86_64" else 8)
        if row["profile"] == "linux-x86_64":
            archive[row["optimization"], row["case"]] = row["raw"]
    for row in ledger["controls"]:
        if row["control"] == "skip-close":
            assert normalize(row["raw"], 9 if row["profile"] == "linux-x86_64" else 8) == descriptor(cases["complete-write"], skip=True)
            if row["profile"] == "linux-x86_64":
                archive[row["optimization"], row["control"]] = row["raw"]
        else:
            assert row["control"] == "missing-import" and row["raw"] == {"error": "LinkError", "events": [], "bytes": ""}
    cells = Counter((r["profile"], r["optimization"]) for r in ledger["results"])
    assert len(cells) == len(ledger["artifacts"]) == 4 and set(cells.values()) == {7}
    assert Counter(r["control"] for r in ledger["controls"]) == {"skip-close": 4, "missing-import": 2}
    return cases, archive, {"archived_cases": len(ledger["results"]), "controls": len(ledger["controls"]),
                             "sizes": [row["bytes"] for row in ledger["artifacts"]]}


def hosted(cases, archive):
    directory = "REAL-DESCRIPTOR-LINUX-USER"
    ledger = study(directory)
    inputs("REAL-DESCRIPTOR-LIFECYCLE-01/", ledger["inputs"])
    inputs(directory + "-01/", ledger["study_files"])
    matrix = study(directory, "matrix-audit.json")
    source = blob(BASE + "TARGET-SUPPORT-MATRIX-01/matrix.json")
    assert digest(source) == matrix["source_sha256"]
    assert [row["id"] for row in matrix["profiles"]] == [row["id"] for row in json.loads(source)["profiles"]]
    assert len(matrix["profiles"]) == 11 and all(row["remaining"] for row in matrix["profiles"])
    for p in ledger["profiles"]:
        expected = (183, "/lib/ld-linux-aarch64.so.1") if p["target"].startswith("aarch64") else (243, "/lib/ld-linux-riscv64-lp64d.so.1")
        assert (p["elf_machine"], p["interpreter"]) == expected
        assert p["resolved_libc"] == "/lib/libc.so.6"
        assert set(cases) == {row["id"] for row in p["observations"]}
        for row in p["observations"]:
            assert row["raw"] == archive[p["level"], row["id"]]
            assert normalize(row["raw"], 9) == row["expected"] == descriptor(cases[row["id"]])
        assert p["skipped_close"] == archive[p["level"], "skip-close"]
        for key, expected_order in (("guest_syscalls", [("write", 3, 0), ("close", 0, 0), ("fcntl", -1, 9)]),
                                    ("skipped_guest_syscalls", [("write", 3, 0), ("fcntl", 0, 0), ("close", 0, 0)])):
            assert [(row["call"], row["result"], row["errno"]) for row in p[key]] == expected_order
            assert next(row for row in p[key] if row["call"] == "fcntl")["request"] == "F_GETFD"
    assert len(ledger["profiles"]) == 4 and ledger["replays"] == 2
    return {"ordinary": 28, "extra_traced": 8, "skip_controls": 4, "matrix_ids": len(matrix["profiles"]),
            "sizes": [p["artifact"]["bytes"] for p in ledger["profiles"]]}


def raw_linux(cases, archive):
    directory = "REAL-DESCRIPTOR-RAW-LINUX"
    ledger = study(directory)
    inputs(directory + "-01/", ledger["inputs"])
    inputs("REAL-DESCRIPTOR-LIFECYCLE-01/", ledger["comparison_inputs"])
    assert ledger["matrix_sha256"] == digest(blob(BASE + "TARGET-SUPPORT-MATRIX-01/matrix.json"))
    expected_traces = {
        "complete": [["openat", "opened"], ["write", 3], ["close", 0], ["probe", -9]],
        "skip-close": [["openat", "opened"], ["write", 3], ["probe", 0], ["close", 0]],
        "invalid-length": [["openat", "opened"], ["probe", 0], ["close", 0]],
    }
    for p in ledger["profiles"]:
        machine = p["inspection"]
        x64 = p["target"].startswith("x86_64")
        registers = {"openat": 257, "write": 1, "close": 3, "fcntl": 72, "exit": 60} if x64 else {
            "openat": 56, "write": 64, "close": 57, "fcntl": 25, "exit": 93}
        assert machine == {"machine": 62 if x64 else 183, "elf_type": "ET_EXEC", "has_interpreter": False,
                           "dynamic_dependencies": [], "undefined_symbols": [],
                           "syscalls": registers, "instruction": "syscall" if x64 else "svc"}
        for row in p["cases"]:
            normalized = raw_events(row["raw"])
            assert normalized == row["normalized"] == archive[p["level"], row["case"]]
            assert normalize(normalized, 9) == descriptor(cases[row["case"]])
        assert set(expected_traces) == {row["kind"] for row in p["external_trace_cases"]}
        for row in p["external_trace_cases"]:
            assert row["trace"] == {"status": "observed", "observations": expected_traces[row["kind"]]}
            alias = {"complete": "complete-write", "invalid-length": "reject-too-long"}.get(row["kind"], row["kind"])
            assert raw_events(row["raw"]) == archive[p["level"], alias]
    assert 'assert runs[0] == runs[1]' in blob(f"{BASE}{directory}-01/run.py").decode()
    assert len(ledger["profiles"]) == 4 and ledger["replay_roots"] == 2
    assert ledger["cross_machine_link"] == {"disposition": "refused", "reason": "is incompatible with"}
    return {"ordinary": 28, "extra_traced": 12, "skip_controls": 4,
            "sizes": [p["artifact"]["bytes"] for p in ledger["profiles"]]}


def expected_process(workload, text):
    if workload == "0001-hello-world":
        return 0, "Hello, world!\n", ""
    words = text.split("\n", 1)[0].split()
    operations = {"+": operator.add, "-": operator.sub, "*": operator.mul, "/": divide}
    if len(words) != 3 or words[1] not in operations:
        return 1, "", "invalid input\n"
    if not all(re.fullmatch(r"[+-]?[0-9]+", words[i]) for i in (0, 2)):
        return 1, "", "invalid input\n"
    x, y = int(words[0]), int(words[2])
    limit = 1 << 63
    if not (-limit <= x < limit and -limit <= y < limit):
        return 1, "", "invalid input\n"
    if words[1] == "/" and y == 0:
        return 1, "", "division by zero\n"
    value = operations[words[1]](x, y)
    if not -limit <= value < limit:
        return 1, "", "arithmetic overflow\n"
    return 0, f"{value}\n", ""


def pinned_tree(ledger):
    files = 0
    rev = ledger["source_revision"]
    for name, receipt in ledger["inputs"].items():
        entries = git("ls-tree", "-rz", rev, "--", name).split(b"\0")[:-1]
        rows = []
        for entry in entries:
            identity, full_path = entry.decode().split("\t", 1)
            mode, kind, oid = identity.split()
            assert (mode, kind) == ("100644", "blob")
            exact = git("cat-file", "blob", oid)
            assert sha1(b"blob " + str(len(exact)).encode() + b"\0" + exact).hexdigest() == oid
            rows.append([full_path, oid, digest(exact), len(exact)])
        assert receipt["files"] == len(rows)
        assert receipt["bytes"] == sum(row[3] for row in rows)
        assert digest(canonical(rows)) == receipt["roster_sha256"]
        if "snapshot_id" in receipt:
            assert json.loads(blob(f"{name}/package.json", rev))["snapshot_id"] == receipt["snapshot_id"]
        files += len(rows)
    return files


def boundary_vectors(ledger):
    tree = ast.parse(blob(PREFIX + "llvm_integer_probe.py").decode())
    boundaries, = [ast.literal_eval(node.value) for node in tree.body if isinstance(node, ast.Assign)
                   and any(isinstance(target, ast.Name) and target.id == "_BOUNDARIES" for target in node.targets)]
    random = Random(ledger["boundary_vector_seed"])
    pairs = list(product(boundaries, repeat=2))
    pairs.extend((random.getrandbits(32), random.getrandbits(32)) for _ in range(256))
    previous = study("SHARED-LLVM-MODES")["workloads"]
    for family, row in ledger["boundary_inputs"].items():
        lines = [str(2 * len(pairs))]
        for a, b, flag in ((a, b, flag) for a, b in pairs for flag in (0, 1)):
            status, slot, effects = arith(family, a, b, flag)
            words = [a, b, flag, status, slot, len(effects), *effects]
            lines.append(" ".join(map(str, words + [0] * (8 - len(words)))))
        assert digest(("\n".join(lines) + "\n").encode()) == row["oracle_sha256"]
        assert len(lines) - 1 == row["vectors"] == 1234 and row == previous[family]


def workloads():
    directory = "REPOSITORY-LLVM-WORKLOADS"
    ledger = study(directory)
    cases = study(directory, "process-cases.json")
    assert pinned_tree(ledger) == 298
    boundary_vectors(ledger)
    measurements = defaultdict(list)
    toolchain_cases = direct_cases = 0
    generated_sources = defaultdict(set)
    for row in ledger["toolchain_builds"]:
        key = row["workload"], row["level"]
        measurements[key].append(row)
        workload = row["workload"]
        case_plan = cases[workload]
        assert [r["id"] for r in row["observations"]] == [r["id"] for r in case_plan]
        for observation, case in zip(row["observations"], case_plan, strict=True):
            assert tuple(observation[field] for field in ("exit", "stdout", "stderr")) == expected_process(workload, case["stdin"])
        compiler, = row["compiler"]
        flags = [flag for flag in compiler["args"] if flag.startswith("opt-level=")]
        assert flags == (["opt-level=3"] if row["level"] == 3 else [])
        assert "x86_64-unknown-linux-gnu" in compiler["args"]
        generated_sources[workload].add(compiler["source_sha256"])
        assert row["request"]["snapshot_id"] == ledger["inputs"][f"draft/examples/{workload}"]["snapshot_id"]
        assert row["request"]["optimize"] == bool(row["level"])
        assert row["process_ns"] == sum(obs["wall_ns"] for obs in row["observations"])
        toolchain_cases += len(row["observations"])
    for row in ledger["direct_aot_builds"]:
        measurements[row["workload"], row["level"]].append(row)
        assert row["checked"] == 8 * ledger["boundary_inputs"][row["workload"]]["vectors"]
        direct_cases += row["checked"]
    summaries = {}
    for (workload, level), rows in measurements.items():
        assert sorted(row["trial"] for row in rows) == [1, 2, 3]
        native = "compiler" in rows[0]
        artifacts = [row["artifacts"] for row in rows]
        for name in artifacts[0]:
            assert len({row[name]["bytes"] for row in artifacts}) == 1
            assert len({row[name]["sha256"] for row in artifacts}) == (3 if native else 1)
        summaries[f"{workload}/O{level}"] = {
            "build_ms": statistics([row["build_ns"] for row in rows], 3),
            "process_ms": statistics([row["process_ns"] for row in rows], 3),
            "sizes": {name: info["bytes"] for name, info in artifacts[0].items()},
        }
    assert all(len(sources) == 1 for sources in generated_sources.values())
    assert all(summaries[f"{workload}/O3"]["sizes"]["artifact"] < summaries[f"{workload}/O0"]["sizes"]["artifact"]
               for workload in cases)
    assert len(measurements) == 8 and toolchain_cases == 102 and direct_cases == 118464
    assert not ledger["api_schema"]["additionalProperties"]
    assert set(ledger["api_schema"]["properties"]).isdisjoint({"backend", "mode"})
    refused = set()
    for row in ledger["refusals"]:
        request, response = row["request"], row["response"]
        key, = set(request) - {"snapshot_id", "target"}
        assert response["code"] == "InvalidArguments" and f"unknown field `{key}`" in response["message"]
        refused.add((request["snapshot_id"], key, request[key]))
    snapshots = [row["snapshot_id"] for name, row in ledger["inputs"].items() if name.startswith("draft/examples/")]
    assert refused == {(snapshot, key, value) for snapshot in snapshots for key, value in (("backend", "llvm"), ("mode", "jit"))}
    return {"recorded_files": 298, "shipped_processes": toolchain_cases, "direct_oracle_checks": direct_cases,
            "api_refusals": len(refused), "timing": summaries}


def reports():
    checker = {}
    script = ".github/scripts/check_research_quality.py"
    code = blob(script)
    exec(compile(code, script, "exec"), checker)
    changed = git("diff", "--name-only", "--diff-filter=A", PLAN["delta_base"], PIN, "--", BASE).decode().splitlines()
    paths = sorted(path for path in changed if re.fullmatch(r"RT-13-.+\.md", Path(path).name))
    assert paths == [f"{BASE}RT-13-{name}.md" for name in PLAN["roster"]]
    ledger = json.loads((HERE / "claims.json").read_text())
    result = {}
    stage6 = json.loads(blob("research/research-management/registry/stage-6.json"))
    authorities = {f"{x['id']}/{c['id']}": c["status"] for x in stage6["studies"] for c in x["criteria"]}
    for name, path in zip(PLAN["roster"], paths, strict=True):
        text = blob(path).decode()
        warnings = checker["inspect"](text)
        assert not warnings
        lines = text.splitlines()
        claims = []
        for index, claim in enumerate(ledger[name], 1):
            start = [i + 1 for i, line in enumerate(lines) if claim["anchor"] in line]
            assert len(start) == 1, (name, claim, start)
            assert all(claim[field] for field in ("class", "check", "limit", "falsifier", "decision"))
            claims.append({"ledger_row": index, "line": start[0],
                           "decision": claim["decision"], "decision_status": authorities[claim["decision"]]})
        assert len(claims) >= 4
        source = f"{BASE}{name}-01/evidence.json"
        result[name] = {"report_blob": git("rev-parse", f"{PIN}:{path}").decode().strip(), "warnings": warnings,
                        "receipt_sha256": digest(blob(source)), "claims": claims}
    assert len(result) == len(ledger)
    return {"structural_checker_sha256": digest(code), "reports": result}


def main():
    assert len(sys.argv) == 1
    inventory = reports()
    cases, archive, lifecycle_result = lifecycle()
    outputs = {"matched": matched(), "lifecycle": lifecycle_result | fresh_native(cases, archive),
               "hosted": hosted(cases, archive), "raw_linux": raw_linux(cases, archive), "workloads": workloads()}
    print(json.dumps({"baseline": PIN, "inventory": inventory, "independent_outcomes": outputs},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
