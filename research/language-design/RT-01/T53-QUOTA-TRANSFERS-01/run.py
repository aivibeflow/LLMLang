"""Check hierarchy invariants, closure fairness and exact first replies across transfer histories."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

from model import projected, SAMPLE, traverse, valid_initial
from native import native_histories, publish

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T31 = HERE.parent / "T31-FIFO-MUTEX-01/run.py"
SUPPORT = runpy.run_path(str(T31))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "Transfers.template.tla"
FIELDS = ("caps", "use_amount", "outcome", "group", "left", "status", "charged", "spent", "spend_from", "replies")
SAMPLE_INPUT = ("    /\\ caps = <<4,3,2>> /\\ use_amount = <<2,1>> /\\ outcome = <<2,1>>\n"
                "    /\\ group = <<1,2>> /\\ left = <<3,1>>")
CONFIGS = {"safety": ("SafetySpec", False, True, ""),
           "progress": ("ProgressSpec", False, True, ""),
           "relocate": ("SafetySpec", True, True, "Invariant Safety is violated"),
           "no_close_x": ("ProgressSpec", False, False, "Temporal properties were violated"),
           "sample": ("SafetySpec", False, True, "")}


def digest(data):
    """Capture exact source and model identities."""
    return sha256(data).hexdigest()

def translate(expression):
    """Project the precise bounded arithmetic and comparison fragment of the guard IR."""
    op = expression["op"]
    if op in ("literal", "variable"):
        return SUPPORT["translate"](expression)
    operators = {"and": "/\\", "or": r"\/", "==": "=", "!=": "/=", "<=": "<=", ">": ">", "+": "+"}
    assert op in operators, expression
    return "(" + f" {operators[op]} ".join(map(translate, expression["args"])) + ")"


def tlc(jar, folder, module, case):
    """Run the exact selected model and keep a complete witness when a control fails."""
    folder.mkdir()
    spec, fault, close_x, expected = CONFIGS[case]
    if case == "sample":
        module = module.replace("\nMove(j)", SAMPLE_INPUT + "\n\nMove(j)", 1)
    cfg = (f"SPECIFICATION {spec}\nCONSTANTS RelocateSpending = {str(fault).upper()} "
           f"FairCloseX = {str(close_x).upper()}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n")
    if spec == "ProgressSpec":
        cfg += "PROPERTY Settled\n"
    (folder / "Transfers.tla").write_text(module)
    (folder / f"{case}.cfg").write_text(cfg)
    command = ["java", "-Xmx768m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "sample":
        command.extend(("-dump", "dot,actionlabels", "graph.dot"))
    proc = subprocess.run(command + ["Transfers"], cwd=folder, text=True, capture_output=True, timeout=150)
    rows = proc.stdout.splitlines()
    counts = [m for line in rows if (m := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert expected in proc.stdout and proc.returncode != 0, proc.stdout + proc.stderr
        begin = next(i for i, line in enumerate(rows) if expected in line)
        end = next(i for i, line in enumerate(rows[begin:], begin) if SUPPORT["COUNTS"].search(line))
        witness = [line for line in rows[begin:end] if not line.startswith("Finished checking temporal")]
    else:
        assert not proc.returncode and "No error has been found" in proc.stdout, proc.stdout + proc.stderr
    assert counts
    return {"exit": proc.returncode, "generated": int(counts[-1][1]), "distinct": int(counts[-1][2]),
            "pending": int(counts[-1][3]), "version": rows[0], "witness": witness}


def decode(text):
    """Read the ten state vectors from TLC's concrete state encoding."""
    fields = {k: tuple(json.loads(v.replace("<<", "[").replace(">>", "]")))
              for k, v in re.findall(r"\b(\w+) = (<<[^>]*>>)", text)}
    return tuple(fields[key] for key in FIELDS)


def compare(path):
    """Compare every labeled transition in the pinned complete sample graph."""
    states, rows = {}, []
    for line in path.read_text().splitlines():
        edge = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if edge:
            rows.append(edge.groups())
        elif node:
            states[node[1]] = decode(json.loads(node[2]))
    moved = {(states[a], states[b]) for a, b, _ in rows if a != b}
    expected, sizes, edges = traverse([SAMPLE], retain_edges=True)
    assert set(states.values()) == {projected(state) for state in expected}
    assert moved == edges
    return {"distinct": len(states), "first_edges": len(edges), "edge_rows": len(rows),
            "stuttering_replays": sizes["replay"]}


def main():
    """Replay Lean, full TLC safety and progress, and the separate native guard and thread checks."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean", "tlc"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    proof = HERE / "Accounting.lean"
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)],
                                     text=True, timeout=45).splitlines()
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert len(axioms) == 7 and all(set(row.partition("[")[2].rstrip("]").split(", ")) <= allowed
                                    for row in axioms if "[" in row)
    with TemporaryDirectory(prefix="llmlang-t53-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                module, exact, compiled = publish(client, PRICE, translate, TEMPLATE.read_text())
        finally:
            PRICE["shutdown_suite_daemons"]()
        histories = {name: native_histories(guards) for name, guards in compiled.items()}
        assert histories["O0"] == histories["O3"]
        runs = {case: tlc(args.tlc, work / case, module, case) for case in CONFIGS}
        sample = compare(work / "sample/graph.dot")
        logical, totals, _ = traverse(list(valid_initial()))
        assert len(logical) == runs["safety"]["distinct"] == runs["progress"]["distinct"]
        assert totals["first"] + totals["replay"] + totals["initial"] == runs["safety"]["generated"]
        bad = decode("\n".join(runs["relocate"]["witness"]).rsplit("State ", 1)[-1])
        origin = tuple(sum(cost for cost, g in zip(bad[1], bad[8], strict=True) if g == site) for site in (1, 2))
        assert bad[7] != origin and bad[6][0] == sum(bad[6][1:])
        unfair = "\n".join(runs["no_close_x"]["witness"])
        assert unfair.endswith("Stuttering")
        interval = decode(unfair.rsplit("State ", 2)[-2])
        assert interval[5][0] == 0 and interval[5][1] != 0
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Transfers.tla").write_text(module)
            for case in CONFIGS:
                destination = args.generated
                if case == "sample":
                    destination = args.generated / "sample"
                    destination.mkdir()
                    (destination / "Transfers.tla").write_bytes((work / case / "Transfers.tla").read_bytes())
                (destination / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"axioms": axioms, "production": exact, "native": histories, "tlc": runs,
                      "logical_counts": totals, "sample_graph": sample, "model_sha256": digest(module.encode()),
                      "python": platform.python_version(),
                      "tools": {name: digest(getattr(args, name).read_bytes()) for name in ("server", "tlc", "lean")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, proof, HERE / "native.py", HERE / "model.py", T31,
                          ROOT / "agent-test-tasks/examples/T53-hierarchical-quota-transfers.md")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
