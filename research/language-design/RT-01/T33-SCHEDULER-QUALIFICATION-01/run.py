"""Run TLC and an independent finite scheduler enumeration for T33."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

from oracle import Task, enumerate_states, next_states

HERE = Path(__file__).resolve().parent
BASELINE = "cd373a24920d0684d78089c946cf4196a10f8261"
CONFIGS = {"safety": None, "fairness": None, "no_dispatch": "Temporal properties were violated",
           "early": "Invariant Safety is violated", "omit_prewake": None}
COUNTS = re.compile(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue")


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def check_tlc(tlc, scratch, kind, diagnostic):
    """Record normalized TLC result, exact state counts and counterexample text."""
    work = scratch / kind
    work.mkdir()
    fixture_config = "safety" if kind == "omit_prewake" else kind
    shutil.copyfile(HERE / f"{fixture_config}.cfg", work / f"{kind}.cfg")
    source = (HERE / "Scheduler.tla").read_text()
    if kind == "omit_prewake":
        clause = r"WakeBeforePark(t, g) \/ WakeParked(t, g)"
        assert source.count(clause) == 1
        source = source.replace(clause, "WakeParked(t, g)")
    (work / "Scheduler.tla").write_text(source)
    command = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(tlc), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{kind}.cfg", "Scheduler"]
    if kind in ("safety", "omit_prewake"):
        command[command.index("-config"):command.index("-config")] = ("-dump", "dot,actionlabels", "graph.dot")
    result = subprocess.run(command, cwd=work, capture_output=True, text=True, timeout=60)
    lines = result.stdout.splitlines()
    if diagnostic:
        start = next(i for i, line in enumerate(lines) if diagnostic in line)
        finish = next(i for i in range(start, len(lines)) if COUNTS.search(lines[i]))
        witness = [line for line in lines[start:finish]
                   if not line.startswith("Finished checking temporal properties")]
        assert result.returncode != 0, result.stdout
    else:
        assert result.returncode == 0 and "Model checking completed. No error has been found." in result.stdout, result.stdout
        witness = []
    counts = [COUNTS.search(line) for line in lines if COUNTS.search(line)]
    assert counts, result.stdout + result.stderr
    return {"version": lines[0], "exit": result.returncode, "diagnostic": diagnostic, "witness": witness,
            "generated": int(counts[-1][1]), "distinct": int(counts[-1][2]), "pending": int(counts[-1][3])}


def compare_graph(path, *, incomplete=False):
    """Compare every concrete TLC state and labeled graph edge independently."""
    states, edges = {}, []
    names = {"admit": "Admit", "dispatch": "Claim", "cancel": "Cancel", "wake": "WakeParked",
             "wake_early": "WakeBeforePark", "park": "Park", "arm": "Arm", "body_exit": "BodyExit",
             "settle": "Settle", "finish": "Finish"}
    for line in path.read_text().splitlines():
        transition = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        if transition:
            edges.append(transition.groups())
            continue
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if not node:
            continue
        text = json.loads(node[2])
        jobs = []
        chunks = re.findall(r'([AB]) \|->\s+\[(.*?)\]', text, flags=re.S)
        assert [key for key, _ in chunks] == ["A", "B"], text
        for _, chunk in chunks:
            r = dict(re.findall(r'(\w+) \|-> ("[^"]*"|\w+)', chunk))
            jobs.append(Task(
                phase=json.loads(r["phase"]), location=json.loads(r["location"]),
                worker={"none": -1, "X": 0, "Y": 1}[json.loads(r["owner"])],
                claims=int(r["claims"]), cancelled=r["cancel"] == "TRUE",
                generation=int(r["wait"]), signalled=r["pending"] == "TRUE",
                armed_before=int(r["bodyUsed"] == "TRUE") + 2 * int(r["cleanupUsed"] == "TRUE"),
                cleaned=r["cleaned"] == "TRUE", outcome=json.loads(r["outcome"]),
            ))
        queue = tuple(ord(key) - ord("A") for key in re.findall(r'"([AB])"', text.split("queue = ", 1)[1]))
        states[node[1]] = (tuple(jobs), queue)
    assert len(set(states.values())) == len(states)
    concrete = {(states[left], action, states[right]) for left, right, action in edges}
    expected = {(state, names[name], after) for state in states.values() for name, _, after in next_states(state)}
    only_graph = concrete - expected
    only_oracle = expected - concrete
    difference = {"graph_only": len(only_graph), "oracle_only": len(only_oracle)}
    labels = sorted({action for _, action, _ in only_oracle})
    assert not only_graph, (difference, next(iter(only_graph), None))
    if incomplete:
        assert only_oracle and labels == ["WakeBeforePark"], (difference, labels)
    else:
        assert not only_oracle, (difference, next(iter(only_oracle), None))
    return {"state_count": len(states), "graph_rows": len(edges), "unique_edges": len(concrete),
            "different_edges": difference, "missing_action_classes": labels}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tlc", type=lambda p: Path(p).resolve())
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    reference = enumerate_states()
    mutation = enumerate_states(early=True)
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-t33-") as root:
        outcomes = {config: check_tlc(args.tlc, Path(root), config, diagnostic) for config, diagnostic in CONFIGS.items()}
        graph = compare_graph(Path(root) / "safety" / "graph.dot")
        omitted = compare_graph(Path(root) / "omit_prewake" / "graph.dot", incomplete=True)
    for name in ("safety", "fairness"):
        assert outcomes[name]["distinct"] == reference["distinct"] and outcomes[name]["pending"] == 0
        assert outcomes[name]["generated"] == 1 + graph["graph_rows"]
    assert graph["state_count"] == reference["distinct"]
    assert graph["unique_edges"] == reference["edges"]
    assert any("Stuttering" in line or "Back to state" in line for line in outcomes["no_dispatch"]["witness"])
    assert mutation["first_safety_failure"][-1][0] == "settle"
    print(json.dumps({
        "schema": "llmlang-t33-scheduler-qualification/1", "source_revision": BASELINE,
        "sources": {name: sha(HERE / name) for name in ("Scheduler.tla", "oracle.py", "run.py",
                                                        *(f"{kind}.cfg" for kind in CONFIGS if kind != "omit_prewake"))},
        "host": {"python": platform.python_version(), "kernel": platform.release(), "machine": platform.machine(),
                 "java": subprocess.check_output(["java", "-version"], stderr=subprocess.STDOUT, text=True).splitlines()[0]},
        "tlc_sha256": sha(args.tlc), "workers": 1, "seed": 5503, "fingerprint_polynomial": 0,
        "independent_reference": reference, "independent_early_failure": mutation,
        "independent_graph_comparison": graph, "projected_omission_control": omitted,
        "tlc": outcomes,
    }, indent=2))


if __name__ == "__main__":
    main()
