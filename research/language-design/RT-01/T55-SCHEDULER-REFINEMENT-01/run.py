"""Check the split executor against the abstract 0012 machine and actual guard-driven races."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

from model import Job, enumerate_abstract
from native import native, publish

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T31 = HERE.parent / "T31-FIFO-MUTEX-01/run.py"
SUPPORT = runpy.run_path(str(T31))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "Concrete.template.tla"
ABSTRACT = HERE / "Abstract.tla"
FIELDS = ("p", "w", "e", "used", "reg", "pending", "cancel", "result", "cleaned", "wakes")
CONFIG = {
    "safety": ("SafetySpec", "Refinement", (False, False, False, True), ""),
    "progress": ("ProgressSpec", "Settled", (False, False, False, True), ""),
    "lost": ("SafetySpec", "Refinement", (True, False, False, True), "Action property"),
    "duplicate": ("SafetySpec", "", (False, True, False, True), "Invariant Safety is violated"),
    "early": ("SafetySpec", "", (False, False, True, True), "Invariant Safety is violated"),
    "starvation": ("ProgressSpec", "Settled", (False, False, False, False), "Temporal properties were violated"),
}


def digest(raw):
    """Pin exact data and tool identities."""
    return sha256(raw).hexdigest()


def decode(text):
    """Decode the complete timer, execution-right and publication observation in a TLC state."""
    record_start = text.index("jobs =")
    rows = re.findall(r"\[([^\[\]]+)\]", text[record_start:])
    ready_text = re.search(r"ready = (\{[^}]*\}|\d+\.\.\d+)", text)
    assert ready_text, text
    members = list(map(int, re.findall(r"\d+", ready_text[1])))
    ready = frozenset(range(members[0], members[1] + 1) if ".." in ready_text[1] else members)
    jobs = []
    for row in rows:
        data = {key: int(number) for key, number in re.findall(r"(\w+) \|-> (\d+)", row)}
        jobs.append(Job(*(data[field] for field in FIELDS)))
    assert len(jobs) == 2 and ready == frozenset(t for t, job in enumerate(jobs, 1) if job.phase == 0)
    return tuple(jobs)


def compare(path, expected):
    """Match the complete state and successor sets against the separately implemented abstract machine."""
    states, rows = {}, []
    for line in path.read_text().splitlines():
        arc = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if arc:
            rows.append(arc.groups())
        elif node:
            states[node[1]] = decode(json.loads(node[2]))
    distinct = {(states[left], states[right]) for left, right, _ in rows if left != right}
    assert set(states.values()) == expected[0] and distinct == expected[1], (len(states), len(distinct))
    return {"states": len(states), "state_changing_edges": len(distinct), "raw_edges": len(rows),
            "unlabeled_stutters": sum(a == b for a, b, _ in rows)}


def tlc(jar, folder, source, case):
    """Run the bounded refinement or progress case, preserving actual negative witnesses."""
    spec, property_, settings, expected = CONFIG[case]
    folder.mkdir()
    constants = " ".join(f"{name} = {str(value).upper()}" for name, value in
                         zip(("LostWake", "DoubleClaim", "EarlyPublish", "FairDispatch"), settings, strict=True))
    config = (f"SPECIFICATION {spec}\nCONSTANTS {constants}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n"
              + (f"PROPERTY {property_}\n" if property_ else ""))
    (folder / "Abstract.tla").write_bytes(ABSTRACT.read_bytes())
    (folder / "Concrete.tla").write_text(source)
    (folder / f"{case}.cfg").write_text(config)
    command = ["java", "-Xmx640m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        command.extend(("-dump", "dot,actionlabels", "graph.dot"))
    proc = subprocess.run(command + ["Concrete"], cwd=folder, text=True, capture_output=True, timeout=155)
    rows = proc.stdout.splitlines()
    counts = [match for row in rows if (match := SUPPORT["COUNTS"].search(row))]
    witness = []
    if expected:
        assert expected in proc.stdout and proc.returncode != 0, proc.stdout + proc.stderr
        begin = next(i for i, row in enumerate(rows) if expected in row)
        end = next(i for i, row in enumerate(rows[begin:], begin) if SUPPORT["COUNTS"].search(row))
        witness = [row for row in rows[begin:end] if not row.startswith("Finished checking temporal")]
    else:
        assert proc.returncode == 0 and "No error has been found" in proc.stdout, proc.stdout + proc.stderr
    assert counts
    return {"version": rows[0], "distinct": int(counts[-1][2]), "exit": proc.returncode, "witness": witness}


def counterexamples(runs):
    """Check the exact distinguishing final observation of each actual TLC failure."""
    endpoints = {}
    for name in ("lost", "duplicate", "early", "starvation"):
        witness = "\n".join(runs[name]["witness"])
        sections = re.split(r"State \d+:", witness)
        block = sections[-2] if name == "starvation" else sections[-1]
        endpoints[name] = decode(block)
    assert any(job.phase == 2 and job.wakes == 1 and job.pending == 0 for job in endpoints["lost"])
    first, second = endpoints["duplicate"]
    assert first.worker == second.worker and first.worker != 0
    assert any(job.phase == 6 and job.cleaned == 0 for job in endpoints["early"])
    assert any(job.phase == 0 for job in endpoints["starvation"])
    return endpoints


def main():
    """Check Lean transition facts, actual TLC refinement and distinct native execution traces."""
    parser = argparse.ArgumentParser(description=__doc__)
    for item in ("server", "lean", "tlc"):
        parser.add_argument(item, type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    proof = HERE / "Refinement.lean"
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)],
                                     timeout=45, text=True).splitlines()
    assert len(axioms) == 5 and all(row.endswith("[propext]") for row in axioms)
    expected = enumerate_abstract()
    with TemporaryDirectory(prefix="llmlang-t55-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                source, guards, modes = publish(client, PRICE, SUPPORT["translate"], TEMPLATE.read_text())
        finally:
            PRICE["shutdown_suite_daemons"]()
        histories = {mode: native(functions, expected[1]) for mode, functions in modes.items()}
        assert histories["O0"] == histories["O3"]
        trials = {case: tlc(args.tlc, work / case, source, case) for case in CONFIG}
        graph = compare(work / "safety/graph.dot", expected)
        assert graph["states"] == trials["progress"]["distinct"]
        endpoints = counterexamples(trials)
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Concrete.tla").write_text(source)
            (args.generated / "Abstract.tla").write_bytes(ABSTRACT.read_bytes())
            for case in CONFIG:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"axioms": axioms, "model_sha256": digest(source.encode()), "graph": graph,
                      "bindings": guards, "native": histories, "tlc": trials, "counterexample_endpoints": endpoints,
                      "python": platform.python_version(),
                      "tools": {name: digest(getattr(args, name).read_bytes()) for name in ("server", "lean", "tlc")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, ABSTRACT, proof, HERE / "model.py", HERE / "native.py", T31,
                          ROOT / "examples/0012-scheduler-cancellation.md",
                          ROOT / "agent-test-tasks/examples/T55-scheduler-refinement.md")}}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
